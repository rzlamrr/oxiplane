#!/usr/bin/env python3
"""Turn runtime traces into a report, and compare two builds.

    trace_report.py show RUN_DIR
    trace_report.py compare RUN_DIR BASE CANDIDATE [--noise SAME_BUILD_DIR]

RUN_DIR is what scripts/perf/trace.py wrote: `environment.json` and one
`<scenario>/<label>-<number>.json` per run with its raw samples. `show`
writes `report.json` and `report.md` next to them. The exit code is 1 when
any run is incomplete, whatever the numbers say.

The rules (docs/performance.md): a difference counts once its median passes
the larger of 3 % and the noise, the 95th percentile of the differences
between a build and itself over at least 20 pairs.
"""

import argparse
import json
import math
import pathlib
import statistics
import sys

SCHEMA = 1
FLOOR = 0.03
NOISE_PAIRS = 20
MIN_LAUNCHES = 10
MIN_SWITCHES = 200

LAUNCH_MARKS = ("main", "first_render", "presented", "auth_ready", "chats_loaded",
                "chat_list", "chat_list_presented", "conversation", "conversation_presented",
                "network_ready")
CORE = ("filtering", "turnover", "burst", "kept")
IDLE_PHASES = ("foreground", "background", "tray")


class Incomplete(Exception):
    """A run that must not be read as a result."""


def percentile(values, share):
    """The nearest-rank percentile, so it is always a measured value."""
    if not values:
        raise ValueError("no values")
    ordered = sorted(values)
    return ordered[max(0, math.ceil(share * len(ordered)) - 1)]


def read_startup(text):
    """{mark: unix microseconds} of an OXI_STARTUP_TRACE file."""
    marks = {}
    for line in text.splitlines():
        label, _, micros = line.partition(" ")
        if not micros.isdigit():
            raise Incomplete("a startup line is cut off")
        marks.setdefault(label, int(micros))
    if not marks:
        raise Incomplete("the startup trace is empty")
    return marks


def launch_sample(text, started_us):
    """Milliseconds from the process start to every mark."""
    marks = read_startup(text)
    missing = [mark for mark in LAUNCH_MARKS if mark not in marks]
    if missing:
        raise Incomplete("missing marks: " + ", ".join(missing))
    sample = {mark: (marks[mark] - started_us) / 1000 for mark in LAUNCH_MARKS}
    if min(sample.values()) < 0:
        raise Incomplete("a mark is earlier than the process start: the clock was changed")
    return sample


def read_trace(text):
    """The lines of an OXI_PERF_TRACE file, checked to be whole."""
    lines = []
    for line in text.splitlines():
        try:
            lines.append(json.loads(line))
        except ValueError:
            raise Incomplete("a trace line is cut off") from None
    if not lines:
        raise Incomplete("the trace is empty")
    if lines[0].get("kind") != "clock" or lines[0].get("version") != SCHEMA:
        raise Incomplete("the trace starts with no known clock line")
    if lines[-1].get("kind") != "end":
        raise Incomplete("the trace has no end: the run stopped early")
    frames = sum(1 for line in lines if line["kind"] == "frame")
    if frames != lines[-1]["frames"]:
        raise Incomplete("the trace lost frames")
    if not frames:
        raise Incomplete("no frame was presented")
    return lines


def marks_of(lines, name):
    return [line for line in lines if line["kind"] == "mark" and line["name"] == name]


def one_mark(lines, name):
    found = marks_of(lines, name)
    if len(found) != 1:
        raise Incomplete(f"mark {name!r} is there {len(found)} times")
    return found[0]


def navigation_sample(lines, laps, chats=20):
    measure = one_mark(lines, "measure")["at"]
    switches = [line for line in lines if line["kind"] == "switch" and line["input"] >= measure]
    want = laps * 2 * (chats - 1)
    if len(switches) != want:
        raise Incomplete(f"{len(switches)} of {want} chat switches")
    failed = sum(1 for line in switches if line["presented"] is None)
    if failed:
        raise Incomplete(f"{failed} chat switches never showed their chat")
    return {
        "latency_ms": [(line["presented"] - line["input"]) / 1000 for line in switches],
        "stale_frames": sum(line["stale_frames"] for line in switches),
        "drafts_lost": sum(1 for line in switches if line["draft_kept"] is False),
        "wrong_places": sum(1 for line in switches if line["place_right"] is False),
    }


def frame_samples(lines, first, last):
    frames = [line for line in lines
              if line["kind"] == "frame" and first <= line["presented"] <= last]
    if not frames:
        raise Incomplete("no frame was presented while measuring")
    return frames


def scrolling_sample(lines, seconds, rate):
    start, end = one_mark(lines, "measure"), one_mark(lines, "measured")
    scroll = [line for line in lines if line["kind"] == "scroll"]
    if len(scroll) != 1 or scroll[0]["events"] != seconds * rate:
        raise Incomplete("the wheel sequence is not the one asked for")
    if scroll[0]["rows"] < 10:
        raise Incomplete("the chat did not scroll")
    frames = frame_samples(lines, start["at"], end["at"])
    missed = [line["missed"] for line in frames if line["missed"] is not None]
    return {
        "frames": len(frames),
        "draw_ms": [(line["draw_end"] - line["draw_start"]) / 1000 for line in frames],
        "dirty_to_present_ms": [(line["presented"] - line["dirty"]) / 1000
                                for line in frames if line["dirty"] is not None],
        "missed_refreshes": sum(missed) if missed else None,
        "upload_bytes": end["upload_bytes"] - start["upload_bytes"],
        "late_events": scroll[0]["late_events"],
        "refresh_us": sorted({line["refresh_us"] for line in frames if line["refresh_us"]}),
    }


def idle_sample(lines, process):
    """`process` holds what the harness read outside, per phase."""
    names = [line["name"] for line in lines if line["kind"] == "mark"]
    want = [name for phase in IDLE_PHASES for name in (phase, "observed")] + ["end"]
    if names != want:
        raise Incomplete("the idle phases are not complete")
    marks = [line for line in lines if line["kind"] == "mark"]
    sample = {}
    for index, phase in enumerate(IDLE_PHASES):
        if phase not in process:
            raise Incomplete(f"the process was not read during {phase}")
        first, last = marks[2 * index], marks[2 * index + 1]
        sample[phase] = dict(process[phase], frames=last["frames"] - first["frames"])
    return sample


def soak_sample(lines, process, cycles):
    """`process` holds the memory the harness read after every cycle."""
    ends = [line for line in lines if line["kind"] == "cycle"]
    if [line["number"] for line in ends] != list(range(1, cycles + 1)) or len(
            process.get("after_mb", ())) != cycles:
        raise Incomplete("the soak cycles are not complete")
    return dict(process, textures=[line["textures"] for line in ends],
                foreground_tasks=[line["foreground_tasks"] for line in ends])


def trend(values):
    """How much a round adds: the median of the slopes between all rounds
    after the first fifth, which fill the caches."""
    kept = list(enumerate(values))[len(values) // 5:]
    return statistics.median((later - first) / (at - start)
                             for index, (start, first) in enumerate(kept)
                             for at, later in kept[index + 1:])


def core_sample(scenario, text):
    """What `perf_core` printed, checked to be the whole scenario."""
    try:
        sample = json.loads(text)
        if scenario == "filtering":
            right = [(int(size), row["hidden"]) for size, row in sample["chats"].items()] == [
                (chats, [chats // 50, chats // 10, chats]) for chats in (100, 1_000, 10_000)]
            fault = "a filter hid the wrong chats"
        elif scenario == "turnover":
            # 600 turns ask about every kept message and 100 new ones; each
            # 50th is hidden.
            right = {int(size): row["hidden"] for size, row in sample["kept"].items()} == {
                kept: 600 * -(-kept // 50) + 1_200 for kept in (40, 400, 4_000, 15_000)}
            fault = "a filter hid the wrong messages"
        elif scenario == "burst":
            right = (sample["turns"] and sample["events"] == 1_000 and sample["accounts"] == 2
                     and len(set(sample["digests"])) == 1 and set(sample["messages"]) == {1_200})
            fault = "an update was lost, doubled or out of order"
        else:
            right = list(sample["sizes"]) == ["empty", "half", "near_limit"] and all(
                len(set(row["messages"])) == 1 and len(set(row["edits"])) == 1
                and row["left_after_removal"] == 0 for row in sample["sizes"].values())
            fault = "a kept message did not come back, or stayed after its removal"
    except (ValueError, KeyError, TypeError):
        raise Incomplete("the scenario printed no whole result") from None
    if not right:
        raise Incomplete(fault)
    return sample


def core_metrics(scenario, sample):
    if scenario == "burst":
        turns = sample["turns"]
        return {"parse_ms": sample["parse_ms"], "total_ms": sample["total_ms"],
                "held_bytes": sample["held_bytes"],
                "longest_turn_ms": max(turn["ms"] for turn in turns),
                "oldest_event_ms": turns[-1]["oldest_ms"],
                "peak_queue_depth": max(turn["depth"] for turn in turns), "turns": len(turns)}
    if scenario == "turnover":
        out = {}
        for size, row in sample["kept"].items():
            out.update({f"{size}_{name}": value for name, value in {**row["turn"], **row["cost"]}.items()})
            out[f"{size}_kept_matched_again"] = row["kept_matched_again"]
        return out
    out = {}
    for size, row in sample["chats" if scenario == "filtering" else "sizes"].items():
        for step, cost in row["steps"].items():
            for name, value in cost.items():
                out[f"{size}_{step}_{name}"] = value
        if "file_bytes" in row:
            out[f"{size}_file_bytes"] = row["file_bytes"]
    return out


def metrics(scenario, sample):
    """One number per metric of a run; what reports and comparisons use."""
    if scenario.startswith("launch"):
        return {f"{mark}_ms": sample[mark] for mark in LAUNCH_MARKS}
    if scenario == "navigation":
        return {"latency_p50_ms": percentile(sample["latency_ms"], 0.50),
                "latency_p95_ms": percentile(sample["latency_ms"], 0.95),
                "stale_frames": sample["stale_frames"],
                "drafts_lost": sample["drafts_lost"],
                "wrong_places": sample["wrong_places"]}
    if scenario.startswith("scroll"):
        out = {"frames": sample["frames"]}
        for name in ("draw_ms", "dirty_to_present_ms"):
            for share in (50, 95, 99):
                if sample[name]:
                    out[f"{name[:-3]}_p{share}_ms"] = percentile(sample[name], share / 100)
        out["missed_refreshes"] = sample["missed_refreshes"]
        out["upload_mb"] = sample["upload_bytes"] / 1e6
        out["late_events"] = sample["late_events"]
        return out
    if scenario == "idle":
        return {f"{phase}_{name}": value
                for phase in IDLE_PHASES for name, value in sample[phase].items()}
    if scenario == "soak":
        out = {"peak_mb": sample["peak_mb"]}
        for name in ("after_mb", "textures", "foreground_tasks", "threads"):
            values = sample[name]
            if None not in values:
                out[f"last_{name}"] = values[-1]
                out[f"{name}_per_cycle"] = trend(values)
        return out
    if scenario in CORE:
        return core_metrics(scenario, sample)
    raise ValueError(scenario)


# Metrics near zero: a share of them says nothing, so they compare by count.
COUNTS = ("stale_frames", "drafts_lost", "wrong_places", "missed_refreshes", "late_events",
          "frames", "cpu_ms_per_s", "wakeups_per_s", "main_wakeups_per_s",
          "allocations", "matched_again", "queue_depth", "turns",
          "_per_cycle", "textures", "foreground_tasks", "threads")


def is_count(metric):
    return metric.endswith(COUNTS)


def load(folder):
    """(environment, {scenario: {label: [run]}})."""
    folder = pathlib.Path(folder)
    environment = json.loads((folder / "environment.json").read_text())
    if environment.get("schema") != SCHEMA:
        raise SystemExit("this report was written by another version of the harness")
    scenarios = {}
    for path in sorted(folder.glob("*/*-*.json")):
        run = json.loads(path.read_text())
        scenarios.setdefault(run["scenario"], {}).setdefault(run["label"], []).append(run)
    for labels in scenarios.values():
        for runs in labels.values():
            runs.sort(key=lambda run: run["number"])
    return environment, scenarios


def summary(runs):
    """Median, least and most of every metric over the complete runs."""
    good = [run["metrics"] for run in runs if "metrics" in run]
    out = {}
    for name in good[0] if good else ():
        values = [run[name] for run in good if run.get(name) is not None]
        if values:
            out[name] = {"median": statistics.median(values), "min": min(values),
                         "max": max(values), "runs": len(values)}
        else:
            out[name] = None
    return out


def shortfalls(environment, scenarios):
    """What keeps a report from being a result, in words."""
    problems = []
    for scenario in environment["scenarios"]:
        for label in environment["builds"]:
            runs = scenarios.get(scenario, {}).get(label, [])
            if len(runs) != environment["runs"][scenario]:
                problems.append(f"{scenario} {label}: {len(runs)} of "
                                f"{environment['runs'][scenario]} runs were recorded")
            for run in runs:
                if "metrics" not in run:
                    problems.append(f"{scenario} {label} run {run['number']}: {run['incomplete']}")
    ends = {run["sample"]["digests"][0] for runs in scenarios.get("burst", {}).values()
            for run in runs if "sample" in run}
    if len(ends) > 1:
        problems.append("burst: the same updates did not end in the same state in every run")
    return problems


def cautions(environment, scenarios):
    """What a complete report still does not show."""
    notes = []
    for scenario, labels in scenarios.items():
        for label, runs in labels.items():
            if scenario.startswith("launch") and len(runs) < MIN_LAUNCHES:
                notes.append(f"{scenario} {label}: {len(runs)} launches, a result needs {MIN_LAUNCHES}")
            if scenario == "navigation":
                events = sum(len(run["sample"]["latency_ms"]) for run in runs if "sample" in run)
                if events < MIN_SWITCHES:
                    notes.append(f"{scenario} {label}: {events} switches, a result needs {MIN_SWITCHES}")
    if environment.get("quick"):
        notes.append("a quick run: shorter than the scenarios are defined, not for comparisons")
    if environment.get("software_rendering") and set(scenarios) - set(CORE):
        notes.append("rendered in software: frame times say little about a real GPU")
    if "scroll-animated" in scenarios and not environment.get("video_decoder"):
        notes.append("scroll-animated: no video decoder was found, so clips and video stickers stood still")
    if environment["source"]["dirty"]:
        notes.append("the checkout had uncommitted changes")
    return notes


def number(value):
    if value is None:
        return "not reported"
    if isinstance(value, int) or float(value).is_integer():
        return f"{value:,.0f}"
    return f"{value:,.2f}"


def markdown(environment, scenarios, problems, notes):
    out = ["# Runtime traces", ""]
    out.append("**Incomplete: not a result.**" if problems else "All runs are complete.")
    out += [""] + [f"- {line}" for line in problems]
    if notes:
        out += ["", "Read with care:", ""] + [f"- {line}" for line in notes]
    machine, source = environment["machine"], environment["source"]
    out += ["", "| | |", "|---|---|",
            f"| Commit | `{source['commit']}`{' with changes' if source['dirty'] else ''} |",
            f"| Lock file | `{source['lock_sha256'][:16]}` |",
            f"| Toolchain | {source['rustc']} |",
            f"| Build | {environment['build_flags']} |"]
    out += [f"| {name.replace('_', ' ').capitalize()} | {value} |" for name, value in machine.items()]
    out.append(f"| Fixture | version {environment['fixture']}, seed {environment['seed']} |")
    for label, build in environment["builds"].items():
        out.append(f"| Build {label} | {build['bytes']:,} bytes, `{build['sha256'][:16]}` |")
    for label, build in environment.get("core_builds", {}).items():
        out.append(f"| Core of {label} | {build['bytes']:,} bytes, `{build['sha256'][:16]}` |")
    for scenario, labels in scenarios.items():
        out += ["", f"## {scenario}", ""]
        for label, runs in labels.items():
            out += [f"{label}, {len(runs)} runs:", "", "| Metric | Median | Least | Most |",
                    "|---|--:|--:|--:|"]
            for name, row in summary(runs).items():
                cells = [row[key] for key in ("median", "min", "max")] if row else [None] * 3
                out.append(f"| {name} | " + " | ".join(number(cell) for cell in cells) + " |")
            out.append("")
    return "\n".join(out).rstrip() + "\n"


def show(folder):
    environment, scenarios = load(folder)
    problems = shortfalls(environment, scenarios)
    notes = cautions(environment, scenarios)
    folder = pathlib.Path(folder)
    report = {"schema": SCHEMA, "complete": not problems, "problems": problems, "notes": notes,
              "environment": environment,
              "scenarios": {scenario: {label: summary(runs) for label, runs in labels.items()}
                            for scenario, labels in scenarios.items()}}
    (folder / "report.json").write_text(json.dumps(report, indent=2, sort_keys=True) + "\n")
    text = markdown(environment, scenarios, problems, notes)
    (folder / "report.md").write_text(text)
    return text, not problems


def paired(base, candidate, metric):
    """(base, candidate) of every pair of runs that both have `metric`."""
    other = {run["number"]: run for run in candidate}
    pairs = []
    for run in base:
        twin = other.get(run["number"])
        if twin and "metrics" in run and "metrics" in twin:
            values = run["metrics"].get(metric), twin["metrics"].get(metric)
            if None not in values:
                pairs.append(values)
    return pairs


def deltas(pairs, metric):
    """Differences of the pairs: a count for counters, else a share."""
    if is_count(metric):
        return [candidate - base for base, candidate in pairs]
    return [(candidate - base) / base for base, candidate in pairs if base]


def noise_of(folder):
    """{(scenario, metric): (95th percentile of the differences, pairs)}."""
    environment, scenarios = load(folder)
    builds = list(environment["builds"].values())
    builds += environment.get("core_builds", {}).values()
    if len(environment["builds"]) != 2 or len({build["sha256"] for build in builds}) != 1 + bool(
            environment.get("core_builds")):
        raise SystemExit("--noise needs a run of one build against itself")
    if shortfalls(environment, scenarios):
        raise SystemExit("--noise needs a complete run")
    first, second = environment["builds"]
    out = {}
    for scenario, labels in scenarios.items():
        for metric in labels[first][0]["metrics"]:
            found = deltas(paired(labels[first], labels[second], metric), metric)
            if found:
                out[scenario, metric] = percentile([abs(delta) for delta in found], 0.95), len(found)
    return environment, out


SAME_GROUND = ("machine", "video_decoder", "fixture", "seed", "quick", "settings", "build_flags")


def verdict(delta, metric, noise):
    if noise is None or noise[1] < NOISE_PAIRS:
        return "no noise estimate"
    limit = noise[0] if is_count(metric) else max(FLOOR, noise[0])
    if abs(delta) <= limit:
        return "within noise"
    worse = delta < 0 if metric == "frames" else delta > 0
    return "worse" if worse else "better"


def judged(folder, base, candidate, noise_folder=None):
    """(environment, problems, rows) of one build against another. A row is one
    metric of one scenario with both medians, the median difference, the noise
    estimate (or None) and the verdict."""
    environment, scenarios = load(folder)
    problems = shortfalls(environment, scenarios)
    for label in (base, candidate):
        if label not in environment["builds"]:
            raise SystemExit(f"no build {label!r} in this run")
    noise = {}
    if noise_folder:
        other, noise = noise_of(noise_folder)
        differs = [key for key in SAME_GROUND if other.get(key) != environment.get(key)]
        if differs:
            raise SystemExit("the noise was measured under other conditions: " + ", ".join(differs))
    rows = []
    for scenario, labels in scenarios.items():
        if base not in labels or candidate not in labels:
            continue
        good = [run["metrics"] for run in labels[base] if "metrics" in run]
        for metric in good[0] if good else ():
            pairs = paired(labels[base], labels[candidate], metric)
            found = deltas(pairs, metric)
            if not found:
                continue
            delta = statistics.median(found)
            estimate = noise.get((scenario, metric))
            rows.append({"scenario": scenario, "metric": metric,
                         "base": statistics.median(pair[0] for pair in pairs),
                         "candidate": statistics.median(pair[1] for pair in pairs),
                         "delta": delta, "noise": estimate, "pairs": len(found),
                         "verdict": verdict(delta, metric, estimate)})
    return environment, problems, rows


def shown_delta(value, metric):
    return f"{value:+,.2f}" if is_count(metric) else f"{value:+.1%}"


def compare(folder, base, candidate, noise_folder=None):
    _, problems, rows = judged(folder, base, candidate, noise_folder)
    out = [f"# {candidate} against {base}", "",
           "**Incomplete: not a result.**" if problems else "All runs are complete.", ""]
    out += [f"- {line}" for line in problems]
    scenario = None
    for row in rows:
        if row["scenario"] != scenario:
            scenario = row["scenario"]
            out += ["", f"## {scenario}", "",
                    f"| Metric | {base} | {candidate} | Median difference | Noise | Pairs | |",
                    "|---|--:|--:|--:|--:|--:|---|"]
        metric, noise = row["metric"], row["noise"]
        out.append(
            f"| {metric} | {number(row['base'])} | {number(row['candidate'])} "
            f"| {shown_delta(row['delta'], metric)} "
            f"| {shown_delta(noise[0], metric)[1:] if noise else 'unknown'} | {row['pairs']} "
            f"| {row['verdict']} |")
    return "\n".join(out) + "\n", not problems


def main(argv=None):
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawTextHelpFormatter)
    commands = parser.add_subparsers(dest="command", required=True)
    command = commands.add_parser("show")
    command.add_argument("folder")
    command = commands.add_parser("compare")
    command.add_argument("folder")
    command.add_argument("base")
    command.add_argument("candidate")
    command.add_argument("--noise", metavar="SAME_BUILD_DIR")
    args = parser.parse_args(argv)
    if args.command == "show":
        text, complete = show(args.folder)
    else:
        text, complete = compare(args.folder, args.base, args.candidate, args.noise)
    print(text)
    return 0 if complete else 1


if __name__ == "__main__":
    sys.exit(main())
