"""The runtime report must not turn a broken run into a result.

Run: python3 -m unittest discover -s scripts/perf -p 'test_trace_report.py'
"""

import json
import pathlib
import sys
import tempfile
import unittest

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
import trace_fixture  # noqa: E402
import trace_report as report  # noqa: E402
from trace_report import Incomplete  # noqa: E402


def startup(missing=()):
    return "".join(f"{mark} {1_000_000 + 1000 * at}\n"
                   for at, mark in enumerate(report.LAUNCH_MARKS) if mark not in missing)


def frame(at, draw=2000, missed=0):
    return {"kind": "frame", "dirty": at - draw - 1000, "draw_start": at - draw - 500,
            "draw_end": at - 500, "presented": at, "invalidations": 1, "refresh_us": 16_667,
            "missed": missed}


def mark(name, at, frames=0, upload=0):
    return {"kind": "mark", "name": name, "at": at, "frames": frames, "upload_bytes": upload}


def trace(*lines):
    frames = sum(1 for line in lines if line["kind"] == "frame")
    whole = [{"kind": "clock", "unix_us": 5, "version": 1}, *lines, {"kind": "end", "frames": frames}]
    return "".join(json.dumps(line) + "\n" for line in whole)


def switch(at, latency=9000, **changes):
    line = {"kind": "switch", "chat": 1, "input": at, "presented": at + latency,
            "stale_frames": 0, "draft_kept": None, "place_right": None}
    return dict(line, **changes)


class Launch(unittest.TestCase):
    def test_times_count_from_the_process_start(self):
        sample = report.launch_sample(startup(), 990_000)
        self.assertEqual(sample["main"], 10)
        self.assertEqual(sample["first_render"], 11)

    def test_a_missing_mark_is_incomplete(self):
        with self.assertRaisesRegex(Incomplete, "conversation_presented"):
            report.launch_sample(startup(missing=["conversation_presented"]), 0)

    def test_an_empty_or_cut_trace_is_incomplete(self):
        for text in ("", "main 12\npresented"):
            with self.assertRaises(Incomplete):
                report.launch_sample(text, 0)

    def test_a_mark_before_the_start_is_a_changed_clock(self):
        with self.assertRaisesRegex(Incomplete, "clock"):
            report.launch_sample(startup(), 2_000_000)


class Traces(unittest.TestCase):
    def test_a_run_that_crashed_has_no_end(self):
        text = trace(frame(9000)).splitlines(True)
        with self.assertRaisesRegex(Incomplete, "no end"):
            report.read_trace("".join(text[:-1]))
        with self.assertRaisesRegex(Incomplete, "cut off"):
            report.read_trace("".join(text)[:-5])

    def test_no_frames_and_lost_frames(self):
        with self.assertRaisesRegex(Incomplete, "no frame"):
            report.read_trace(trace())
        text = trace(frame(9000), frame(19000)).splitlines(True)
        with self.assertRaisesRegex(Incomplete, "lost"):
            report.read_trace("".join(text[:1] + text[2:]))

    def test_navigation_wants_every_switch(self):
        lines = report.read_trace(trace(mark("measure", 0), frame(9000),
                                        *(switch(at * 100_000) for at in range(1, 5))))
        sample = report.navigation_sample(lines, laps=1, chats=3)
        self.assertEqual(sample["latency_ms"], [9.0] * 4)
        with self.assertRaisesRegex(Incomplete, "4 of 8"):
            report.navigation_sample(lines, laps=2, chats=3)

    def test_navigation_leaves_the_warm_lap_out(self):
        lines = report.read_trace(trace(switch(10, latency=90_000), mark("measure", 50), frame(9000),
                                        switch(100), switch(200, draft_kept=False)))
        sample = report.navigation_sample(lines, laps=1, chats=2)
        self.assertEqual(sample["latency_ms"], [9.0, 9.0])
        self.assertEqual(sample["drafts_lost"], 1)

    def test_a_switch_that_never_showed_is_incomplete(self):
        lines = report.read_trace(trace(mark("measure", 0), frame(9), switch(1), switch(2, presented=None)))
        with self.assertRaisesRegex(Incomplete, "never showed"):
            report.navigation_sample(lines, laps=1, chats=2)

    def test_scrolling_counts_only_the_measured_part(self):
        scroll = {"kind": "scroll", "events": 60, "rate": 60, "late_events": 0, "rows": 40}
        lines = report.read_trace(trace(
            frame(10_000, draw=9000), mark("measure", 11_000, upload=100), frame(20_000), frame(40_000, missed=2),
            mark("measured", 50_000, upload=700), scroll))
        sample = report.scrolling_sample(lines, seconds=1, rate=60)
        self.assertEqual((sample["frames"], sample["missed_refreshes"], sample["upload_bytes"]), (2, 2, 600))
        self.assertEqual(sample["draw_ms"], [2.0, 2.0])
        scroll["rows"] = 3
        lines[-2] = scroll
        with self.assertRaisesRegex(Incomplete, "did not scroll"):
            report.scrolling_sample(lines, seconds=1, rate=60)

    def test_idle_wants_every_phase_read(self):
        names = [name for phase in report.IDLE_PHASES for name in (phase, "observed")] + ["end"]
        lines = report.read_trace(trace(frame(1), *(mark(name, at, frames=at) for at, name in enumerate(names))))
        process = {phase: {"cpu_ms_per_s": 1.0} for phase in report.IDLE_PHASES}
        self.assertEqual(report.idle_sample(lines, process)["tray"]["frames"], 1)
        del process["background"]
        with self.assertRaisesRegex(Incomplete, "background"):
            report.idle_sample(lines, process)


def write_run(folder, base, candidate, builds=("a", "b"), broken=(), runs=None):
    """A recorded folder of one scroll metric per run."""
    folder = pathlib.Path(folder)
    (folder / "scroll-text").mkdir(parents=True)
    environment = {
        "schema": 1, "fixture": 1, "seed": 1, "scenarios": ["scroll-text"],
        "runs": {"scroll-text": runs or len(base)}, "quick": False, "settings": {}, "build_flags": "--release",
        "software_rendering": False, "machine": {"os": "Test"},
        "source": {"commit": "c", "dirty": False, "lock_sha256": "0" * 64, "rustc": "r"},
        "builds": {label: {"bytes": 1, "sha256": digest * 64}
                   for label, digest in zip(("base", "candidate"), builds)},
    }
    (folder / "environment.json").write_text(json.dumps(environment))
    for label, values in (("base", base), ("candidate", candidate)):
        for number, value in enumerate(values, 1):
            run = {"scenario": "scroll-text", "label": label, "number": number}
            if (label, number) in broken:
                run["incomplete"] = "the app ended early (exit code 1)"
            else:
                run["metrics"] = {"draw_p95_ms": value, "missed_refreshes": 0}
            (folder / "scroll-text" / f"{label}-{number:03}.json").write_text(json.dumps(run))


class Reports(unittest.TestCase):
    def setUp(self):
        holder = tempfile.TemporaryDirectory()
        self.addCleanup(holder.cleanup)
        self.root = pathlib.Path(holder.name)

    def test_a_slow_candidate_is_flagged(self):
        write_run(self.root / "noise", [10.0] * 20, [10.1] * 20, builds=("a", "a"))
        write_run(self.root / "run", [10.0] * 5, [11.0] * 5)
        text, complete = report.compare(self.root / "run", "base", "candidate", self.root / "noise")
        self.assertTrue(complete)
        self.assertRegex(text, r"draw_p95_ms .*\+10\.0% .*\| worse \|")
        self.assertRegex(text, r"missed_refreshes .*\| within noise \|")

    def test_a_small_difference_is_noise_and_no_estimate_says_so(self):
        write_run(self.root / "noise", [10.0] * 20, [10.0] * 20, builds=("a", "a"))
        write_run(self.root / "run", [10.0] * 5, [10.2] * 5)
        text, _ = report.compare(self.root / "run", "base", "candidate", self.root / "noise")
        self.assertRegex(text, r"draw_p95_ms .*\| within noise \|")
        text, _ = report.compare(self.root / "run", "base", "candidate")
        self.assertRegex(text, r"draw_p95_ms .*\| no noise estimate \|")

    def test_noise_must_come_from_one_build(self):
        write_run(self.root / "run", [10.0] * 20, [10.0] * 20)
        with self.assertRaises(SystemExit):
            report.noise_of(self.root / "run")

    def test_a_failed_or_missing_run_never_looks_complete(self):
        write_run(self.root / "failed", [10.0] * 3, [10.0] * 3, broken={("candidate", 2)})
        text, complete = report.show(self.root / "failed")
        self.assertFalse(complete)
        self.assertIn("**Incomplete: not a result.**", text)
        self.assertFalse(json.loads((self.root / "failed/report.json").read_text())["complete"])
        write_run(self.root / "short", [10.0] * 3, [10.0] * 3, runs=4)
        self.assertFalse(report.show(self.root / "short")[1])
        self.assertEqual(report.main(["show", str(self.root / "short")]), 1)

    def test_a_failed_run_drops_its_pair_only(self):
        write_run(self.root / "run", [10.0, 10.0, 10.0], [10.0, 99.0, 10.0], broken={("base", 2)})
        text, _ = report.compare(self.root / "run", "base", "candidate")
        self.assertRegex(text, r"draw_p95_ms .*\+0\.0% .*\| 2 \|")


class Fixture(unittest.TestCase):
    def test_the_account_is_the_same_every_time(self):
        first = trace_fixture.tdlib_script()
        self.assertEqual(first, trace_fixture.tdlib_script())
        for line in first.splitlines():
            when, body = line.split("\t")
            self.assertTrue(json.loads(body)["@type"], when)

    def test_percentiles_are_measured_values(self):
        self.assertEqual(report.percentile([3, 1, 2], 0.5), 2)
        self.assertEqual(report.percentile(range(1, 101), 0.95), 95)
        self.assertEqual(report.percentile([7], 0.99), 7)


if __name__ == "__main__":
    unittest.main()
