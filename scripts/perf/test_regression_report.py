"""The regression report must name growth and never pass a partial run.

Run: python3 -m unittest discover -s scripts/perf -p 'test_regression_report.py'
"""
import contextlib
import io
import json
import shutil
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import package_sizes  # noqa: E402
import regression_report as report  # noqa: E402
import test_package_sizes as packages  # noqa: E402
from test_trace_report import write_run  # noqa: E402

LINUX = packages.LINUX
TARGETS = {"linux-x86_64": LINUX, "linux-aarch64": LINUX, "windows-x86_64": packages.WINDOWS}


def history(base, head):
    """Commits "c1", "c2", ... in one line; anything else is off it."""
    if base[:1] != "c" or head[:1] != "c" or int(base[1:]) > int(head[1:]):
        return None
    return int(head[1:]) - int(base[1:])


class Regressions(unittest.TestCase):
    put, tar, zip = packages.PackageSizes.put, packages.PackageSizes.tar, packages.PackageSizes.zip

    def setUp(self):
        temp = tempfile.TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        self.root = Path(temp.name)

    def measure(self, folder, commit, bigger=(), targets=TARGETS, extra=()):
        """Real size reports of small packages, `bigger` files enlarged."""
        out = self.root / folder
        for target in targets:
            pkg = self.root / "build" / folder / target / f"oxi-{target}"
            for name in [*TARGETS[target], *extra]:
                data = name.encode() * 10
                self.put(pkg, name, data + bytes(200_000) if name in bigger else data)
            archive = (self.zip if target.startswith("windows") else self.tar)(pkg)
            args = ["--target", target, "--staging", pkg, "--archive", archive,
                    "--out", out / f"oxi-{target}-sizes.json", "--meta", f"commit={commit}"]
            with contextlib.redirect_stdout(io.StringIO()), contextlib.redirect_stderr(io.StringIO()):
                self.assertEqual(package_sizes.main([str(a) for a in args]), 0)
        return out

    def build(self, current, **kw):
        return report.build_report(current, history=history, **kw)

    def test_the_same_package_has_nothing_to_explain(self):
        base = self.measure("base", "c1")
        text, flags, problems = self.build(self.measure("now", "c3"), baselines=base, previous=base)
        self.assertEqual((flags, problems), ([], []))
        self.assertIn("Nothing grew", text)
        self.assertIn("2 commits before this build", text)
        self.assertIn("speed and memory: not measured here", text)

    def test_an_enlarged_file_is_named_against_both(self):
        base = self.measure("base", "c1")
        earlier = self.measure("earlier", "c2")
        now = self.measure("now", "c3", bigger=("lib/libtdjson.so",), extra=())
        text, flags, problems = self.build(now, baselines=base, previous=earlier)
        self.assertEqual(problems, [])
        for when in ("since the baseline", "since the previous build"):
            self.assertIn(f"linux-x86_64, {when}: the tdlib part grew by 200,000 bytes", flags)
            self.assertIn(f"linux-x86_64, {when}: Unpacked files grew by 200,000 bytes", flags)
        self.assertIn("| `lib/libtdjson.so` | changed | +200,000 |", text)
        self.assertIn("to explain", text)

    def test_a_new_file_is_flagged_however_small(self):
        base = self.measure("base", "c1")
        now = self.measure("now", "c2", extra=("licenses/new.txt",))
        _, flags, _ = self.build(now, baselines=base)
        self.assertIn("linux-x86_64, since the baseline: new file `licenses/new.txt` (160 bytes)", flags)

    def test_a_missing_target_is_never_clean(self):
        base = self.measure("base", "c1")
        now = self.measure("now", "c2", targets=["linux-x86_64", "linux-aarch64"])
        text, _, problems = self.build(now, baselines=base)
        self.assertEqual(len(problems), 1)
        self.assertIn("windows-x86_64: no size report", problems[0])
        self.assertIn("Incomplete", text)
        self.assertNotIn("Nothing grew", text)
        with contextlib.redirect_stdout(io.StringIO()):
            self.assertEqual(report.main(["--sizes", str(now), "--baselines", str(base)]), 1)

    def test_a_package_without_a_helper_leaves_the_report_incomplete(self):
        # package_sizes refuses it, so no size report reaches this one.
        pkg = self.root / "lacking" / "oxi-linux-x86_64"
        for name in LINUX:
            if name != "ffprobe":
                self.put(pkg, name, b"x")
        with self.assertRaisesRegex(package_sizes.Incomplete, "ffprobe"):
            package_sizes.build_report("linux-x86_64", pkg, self.tar(pkg))

    def test_a_stale_baseline_is_refused(self):
        base = self.measure("base", "gone")
        now = self.measure("now", "c2")
        _, _, problems = self.build(now, baselines=base)
        self.assertEqual(len(problems), 3)
        self.assertIn("stale", problems[0])
        # A baseline may say which commit on main it measured.
        for path in base.glob("*.json"):
            data = json.loads(path.read_text())
            path.write_text(json.dumps(dict(data, main_commit="c1")))
        self.assertEqual(self.build(now, baselines=base)[2], [])

    def test_a_build_with_no_earlier_one_says_so(self):
        base = self.measure("base", "c1")
        (self.root / "none").mkdir()
        text, _, problems = self.build(self.measure("now", "c2"), baselines=base, previous=self.root / "none")
        self.assertEqual(problems, [])
        self.assertIn("linux-x86_64: no earlier build to compare with", text)

    def test_another_compressor_skips_the_previous_build_but_not_the_baseline(self):
        base = self.measure("base", "c1")
        other = self.measure("other", "c1")
        for path in other.glob("*.json"):
            data = json.loads(path.read_text())
            path.write_text(json.dumps(dict(data, build=dict(data["build"], compressor="new"))))
        now = self.measure("now", "c2")
        text, _, problems = self.build(now, baselines=base, previous=other)
        self.assertEqual(problems, [])
        self.assertIn("differs in compressor, so it was not compared", text)
        self.assertIn("not comparable", self.build(now, baselines=other)[2][0])

    def test_targets_from_two_commits_are_not_one_build(self):
        base = self.measure("base", "c1")
        now = self.measure("now", "c2")
        other = self.measure("other", "c3", targets=["windows-x86_64"])
        shutil.copy(other / "oxi-windows-x86_64-sizes.json", now)
        self.assertIn("different commits", self.build(now, baselines=base)[2][0])

    def test_a_slow_trace_is_flagged_and_a_broken_one_is_incomplete(self):
        base = self.measure("base", "c1")
        now = self.measure("now", "c2")
        write_run(self.root / "noise", [10.0] * 20, [10.1] * 20, builds=("a", "a"))
        write_run(self.root / "slow", [10.0] * 5, [13.0] * 5)
        text, flags, problems = self.build(
            now, baselines=base, traces=(self.root / "slow", "base", "candidate"), noise=self.root / "noise")
        self.assertEqual(problems, [])
        self.assertIn("scroll-text draw_p95_ms is +30.0% worse: repeat it before acting", flags)
        write_run(self.root / "cut", [10.0] * 5, [10.0] * 5, broken={("candidate", 2)})
        for folder in (self.root / "cut", self.root / "absent"):
            text, _, problems = self.build(now, baselines=base, traces=(folder, "base", "candidate"))
            self.assertTrue(problems, folder)
            self.assertIn("Incomplete", text)

    def test_the_committed_baselines_are_in_this_history(self):
        baselines = Path(report.__file__).with_name("baselines")
        for path in baselines.glob("*.json"):
            data = json.loads(path.read_text())
            self.assertRegex(data["main_commit"], r"^[0-9a-f]{40}$", path.name)


class History(unittest.TestCase):
    def test_counts_commits_and_refuses_an_unknown_one(self):
        with tempfile.TemporaryDirectory() as repo:
            def git(*args):
                return subprocess.run(
                    ["git", "-C", repo, "-c", "user.name=t", "-c", "user.email=t@example.com",
                     "-c", "commit.gpgsign=false", *args], check=True, capture_output=True, text=True).stdout.strip()

            git("init", "-q")
            commits = []
            for message in ("one", "two", "three"):
                git("commit", "-q", "--allow-empty", "-m", message)
                commits.append(git("rev-parse", "HEAD"))
            self.assertEqual(report.commits_behind(commits[0], commits[2], repo), 2)
            self.assertIsNone(report.commits_behind(commits[2], commits[0], repo))
            self.assertIsNone(report.commits_behind("0" * 40, commits[2], repo))


if __name__ == "__main__":
    unittest.main()
