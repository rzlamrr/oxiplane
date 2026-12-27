#!/usr/bin/env python3
"""One advisory report on what got bigger or slower.

    python3 -I scripts/perf/regression_report.py --sizes DIR \
        [--previous DIR] [--baselines scripts/perf/baselines] \
        [--timing RUN_DIR BASE CANDIDATE [--noise SAME_BUILD_DIR]] \
        [--markdown report.md]

`--sizes` holds this build's `oxi-<target>-sizes.json` files, in any
subfolders. Each target is compared with the committed Stable baseline (the
change since the baseline was last set) and, with `--previous`, with an
earlier comparable build (the change since then). `--timing` adds a
trace_report.py comparison of two builds measured on one machine.

Growth never fails the run: it is listed for someone to explain. A report that
is missing something it must have says "Incomplete" and exits 1, so it can not
pass for a clean one. docs/decisions/regression-reporting.md
"""
import argparse
import json
import os
import subprocess
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import package_sizes  # noqa: E402
import trace_report  # noqa: E402
from package_sizes import Incomplete, delta, num  # noqa: E402

# Bytes of growth that need an explanation. The same code packaged twice moved
# an archive by about 400 bytes (docs/decisions/package-size-inventory.md).
GROWTH = 64 * 1024
TOP = 5
PARITY = "the parity checklist in docs/decisions/regression-reporting.md"


def commits_behind(base, head, repo="."):
    """How many commits `head` is ahead of `base`, or None when `base` is not
    in the history of `head` (or either is unknown)."""
    def git(*args):
        return subprocess.run(["git", "-C", str(repo), *args], capture_output=True, text=True)

    if git("merge-base", "--is-ancestor", base, head).returncode:
        return None
    return int(git("rev-list", "--count", f"{base}..{head}").stdout)


def find(folder, target):
    name = f"oxi-{target}-sizes.json"
    found = sorted(Path(folder).rglob(name)) if folder else []
    if len(found) > 1:
        raise Incomplete(f"{name} is there {len(found)} times under {folder}")
    return found[0] if found else None


def app_bytes(report):
    return report["groups"]["app"]["bytes"]


def against(old_path, report, history):
    """The difference of `report` from the report at `old_path`."""
    old = package_sizes.load_baseline(old_path, report)
    # `main_commit` names the commit on main whose code the baseline measured,
    # when the build itself ran on a commit that did not stay in history.
    was = old.get("main_commit") or old["build"].get("commit")
    now = report["build"].get("commit")
    if not was or not now:
        raise Incomplete(f"{old_path} or this build does not record its commit")
    behind = history(was, now)
    if behind is None:
        raise Incomplete(f"stale: {old_path} measured {was[:12]}, which is not in the history of {now[:12]}")
    diff = package_sizes.compare(old, report)
    totals = [
        ("Archive", old["archive"]["bytes"], report["archive"]["bytes"]),
        ("Unpacked files", old["extracted_bytes"], report["extracted_bytes"]),
        ("Main executable", app_bytes(old), app_bytes(report)),
    ]
    downloads = {d["name"]: d["bytes"] for d in old["downloads"]}
    for item in report["downloads"]:
        totals.append((f"Download `{item['name']}`", downloads.pop(item["name"], None), item["bytes"]))
    if downloads:
        raise Incomplete("this build lacks the download " + ", ".join(sorted(downloads)))
    none = {"bytes": 0}
    parts = [(name, old["groups"].get(name, none)["bytes"], group["bytes"])
             for name, group in report["groups"].items()]
    parts = sorted((p for p in parts if p[1] != p[2]), key=lambda p: (-abs(p[2] - p[1]), p[0]))
    flags = [f"{name} grew by {num(new - before)} bytes"
             for name, before, new in totals if before is not None and new - before > GROWTH]
    flags += [f"the {name} part grew by {num(new - before)} bytes"
              for name, before, new in parts if new - before > GROWTH and name != "app"]
    flags += [f"new file `{c['path']}` ({num(c['after'])} bytes)"
              for c in diff["changes"] if c["change"] == "added"]
    return {"commit": was, "behind": behind, "totals": totals, "parts": parts[:TOP],
            "files": [c for c in diff["changes"] if c["delta"]][:TOP], "flags": flags}


def size_section(target, title, diff):
    lines = [f"### {title}", "",
             f"Commit `{diff['commit'][:12]}`, {diff['behind']} commits before this build.", "",
             "| | Before | After | Change |", "|---|---:|---:|---:|"]
    for name, before, now in diff["totals"]:
        lines.append(f"| {name} | {num(before) if before is not None else ''} | {num(now)} | {delta(before, now)} |")
    if diff["parts"]:
        lines += ["", "| Part that changed most | Before | After | Change |", "|---|---:|---:|---:|"]
        lines += [f"| {name} | {num(before)} | {num(now)} | {delta(before, now)} |"
                  for name, before, now in diff["parts"]]
    if diff["files"]:
        lines += ["", "| File that changed most | | Change |", "|---|---|---:|"]
        lines += [f"| `{c['path']}` | {c['change']} | {c['delta']:+,} |" for c in diff["files"]]
    return lines + [""]


def differs(old_path, report):
    """The build settings in which the report at `old_path` is not like this one."""
    build = json.loads(old_path.read_text(encoding="utf-8"))["build"]
    return ", ".join(key for key in package_sizes.LIKE_FOR_LIKE if build.get(key) != report["build"].get(key))


def sizes(current, previous, baselines, history):
    """(sections, flags, problems, not covered, measured commits)."""
    sections, flags, problems, uncovered, commits = [], [], [], [], {}
    for target in package_sizes.TARGETS:
        try:
            path = find(current, target)
            if path is None:
                raise Incomplete("no size report: the package was not built or not measured")
            report = json.loads(path.read_text(encoding="utf-8"))
            build = report["build"]
            commits[target] = build.get("commit")
            sections += [f"## {target}", "",
                         ", ".join(f"{k}: `{v}`" for k, v in sorted(build.items())), ""]
            for name in report["unknown"]:
                flags.append(f"{target}: `{name}` is in no known part")
            compared = [("Since the baseline", find(baselines, target))]
            if compared[0][1] is None:
                raise Incomplete("no committed baseline")
            if previous:
                earlier = find(previous, target)
                if earlier:
                    compared.append(("Since the previous build", earlier))
                else:
                    uncovered.append(f"{target}: no earlier build to compare with")
            for title, old in compared:
                # A build packed or built another way is no earlier build to
                # measure from; only the baseline has to match.
                other = title != "Since the baseline" and differs(old, report)
                if other:
                    uncovered.append(f"{target}: the previous build differs in {other}, so it was not compared")
                    continue
                diff = against(old, report, history)
                sections += size_section(target, title, diff)
                flags += [f"{target}, {title.lower()}: {flag}" for flag in diff["flags"]]
        except (Incomplete, OSError, ValueError, KeyError, TypeError) as error:
            why = str(error) if isinstance(error, Incomplete) else f"unreadable report: {error!r}"
            problems.append(f"{target}: {why}")
    if not previous:
        uncovered.append("no earlier build was given: only the change since the baseline is shown")
    if len(set(commits.values())) > 1:
        problems.append("the targets were built from different commits: "
                        + ", ".join(f"{t} `{str(c)[:12]}`" for t, c in commits.items()))
    return sections, flags, problems, uncovered


def timing(folder, base, candidate, noise):
    """(sections, flags, problems, not covered)."""
    try:
        environment, problems, rows = trace_report.judged(folder, base, candidate, noise)
    except (SystemExit, OSError, ValueError, KeyError, TypeError) as error:
        return [], [], [f"timing: {error}"], []
    problems = [f"timing: {line}" for line in problems]
    if not rows:
        problems.append("timing: nothing was compared")
    machine = ", ".join(f"{k}: {v}" for k, v in environment["machine"].items())
    lines = ["## Timing", "",
             f"`{candidate}` against `{base}`, commit `{environment['source']['commit'][:12]}`, {machine}.", "",
             "| Scenario | Metric | Before | After | Change | |", "|---|---|--:|--:|--:|---|"]
    flags, unjudged = [], 0
    for row in rows:
        unjudged += row["verdict"] == "no noise estimate"
        if row["verdict"] in ("worse", "better"):
            change = trace_report.shown_delta(row["delta"], row["metric"])
            lines.append(f"| {row['scenario']} | {row['metric']} | {trace_report.number(row['base'])} "
                         f"| {trace_report.number(row['candidate'])} | {change} | {row['verdict']} |")
            if row["verdict"] == "worse":
                flags.append(f"{row['scenario']} {row['metric']} is {change} worse: repeat it before acting")
    within = sum(row["verdict"] == "within noise" for row in rows)
    lines += ["", f"{within} metrics are within noise.", ""]
    uncovered = [f"timing: {unjudged} metrics have no noise estimate and were not judged"] if unjudged else []
    return lines, flags, problems, uncovered


def build_report(current, previous=None, baselines=None, traces=None, noise=None, history=commits_behind):
    """(markdown, flags, problems)."""
    baselines = baselines or Path(__file__).with_name("baselines")
    sections, flags, problems, uncovered = sizes(current, previous, baselines, history)
    if traces:
        more, slow, broken, unknown = timing(*traces, noise)
        sections += more
        flags, problems, uncovered = flags + slow, problems + broken, uncovered + unknown
    else:
        uncovered.append("speed and memory: not measured here, they need a controlled machine "
                         "(docs/performance.md)")
    if problems:
        status = "**Incomplete: not a result.**"
    elif flags:
        status = "**Growth or slowdowns to explain.**"
    else:
        status = "Nothing grew beyond the limit in what was measured."
    lines = ["# Size and speed regressions", "", status, ""]
    for title, items in (("Missing", problems), ("To explain", flags), ("Not covered", uncovered)):
        if items:
            lines += [f"{title}:", ""] + [f"- {item}" for item in items] + [""]
    lines += [f"Behaviour is not checked here. Before a Stable release, go through {PARITY}.", ""]
    return "\n".join(lines + sections).rstrip() + "\n", flags, problems


def main(argv=None):
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--sizes", required=True, type=Path, help="this build's size reports")
    parser.add_argument("--previous", type=Path, help="an earlier build's size reports")
    parser.add_argument("--baselines", type=Path, help="default: scripts/perf/baselines")
    parser.add_argument("--timing", nargs=3, metavar=("RUN_DIR", "BASE", "CANDIDATE"))
    parser.add_argument("--noise", metavar="SAME_BUILD_DIR")
    parser.add_argument("--markdown", type=Path)
    args = parser.parse_args(argv)
    text, flags, problems = build_report(args.sizes, args.previous, args.baselines, args.timing, args.noise)
    if args.markdown:
        args.markdown.parent.mkdir(parents=True, exist_ok=True)
        args.markdown.write_text(text, encoding="utf-8", newline="\n")
    print(text)
    if os.environ.get("GITHUB_ACTIONS"):
        for flag in flags:
            print(f"::warning title=Size or speed to explain::{flag.replace('`', '')}")
        for problem in problems:
            print(f"::error title=Regression report incomplete::{problem.replace('`', '')}".split("\n")[0])
    return 1 if problems else 0


if __name__ == "__main__":
    sys.exit(main())
