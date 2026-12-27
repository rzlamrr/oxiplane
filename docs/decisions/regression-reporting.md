# Regression reporting

Performance roadmap, task P13. Advisory: growth is listed, never blocked.

`scripts/perf/regression_report.py` reads the size reports the package jobs
already make ([package-size-inventory.md](package-size-inventory.md)) and
writes one report. `.github/workflows/size-report.yml` runs it after the
packages of the nightly `packaging` workflow (also "Run workflow" on a
branch) and of a Stable release, and puts it in the run summary and in the
`oxi-size-report` artifact. Pull request checks build no packages, so they
only gained the tool's own tests.

## What is compared

For each of the three targets:

- **Since the baseline**: `scripts/perf/baselines/`. This is the running
  total since the baseline was last set.
- **Since the previous build**: the newest successful `packaging` run on main
  at or before this commit. This shows growth that an earlier saving would
  hide in the total. Its artifacts expire, and then the report says there is
  none. A previous build with another profile, compressor or signing is
  skipped and listed as not covered.

Archive, installer, unpacked files and main executable are shown with byte and
percentage changes, then the parts and files that changed most.

Listed under "To explain": growth of more than 64 KiB in a total or a part
(the same code packaged twice moved an archive by about 400 bytes), every new
file, and every file in no known part.

## Incomplete

The job fails, and the report starts with "Incomplete: not a result", when a
target has no size report, a baseline is missing or unreadable, the builds
differ in profile, compressor or signing, the targets come from two commits,
or a baseline measured a commit that is not in this build's history (stale).
A package without one of its helpers gets no size report, so it lands here
too. A Stable release does not wait for this job.

## Baselines are never reset on their own

Nothing writes `scripts/perf/baselines/`. To move a baseline, replace the file
with the report of a Stable-profile package build and say why in the commit.
`main_commit` is the commit on main whose code was measured, needed because
that packaging run built a commit that did not stay in history. A report made
on main can leave it out: `build.commit` is then used.

## Speed and memory

No shared runner is a controlled machine, so CI measures no times. Measure two
builds on one machine as in [performance.md](../performance.md), then add them
to the report:

```bash
python3 -I scripts/perf/regression_report.py --sizes /path/to/oxi-sizes \
  --timing /tmp/perf-pair base new --noise /tmp/perf-noise
```

A metric is flagged when its median is worse by more than 3 % and the noise.
Repeat it before acting on it. An incomplete trace run, or one measured under
other conditions than the noise, makes the report incomplete. Without
`--noise` the metrics are counted as not judged.

## Reproduce a size report

Download a run's `oxi-<target>-sizes` artifacts and point `--sizes` at the
folder:

```bash
gh run download RUN_ID --pattern 'oxi-*-sizes' --dir /tmp/sizes
python3 -I scripts/perf/regression_report.py --sizes /tmp/sizes
```

The clone needs the history of the measured commit. Tests:
`python3 -m unittest discover -s scripts/perf -p 'test_regression_report.py'`.

## Parity checklist

The report sees bytes and times, not behaviour. A change says which of these
areas it touched and how it checked them. Before a Stable release, all of them
are checked. Never use a real account in an automated fixture.

| Area | Evidence |
|---|---|
| Install and recovery | Clean launch on each package target, upgrade with an existing profile, helpers found, update verified, a test crash with its function names |
| Messaging | Offline history, drafts, search, edit, delete, notifications, albums, filters, several windows, account switching |
| Privacy and storage | Locked start, retention exclusions, encrypted restore, logout cleanup, interrupted and failed saves |
| Rendering | Light and dark, high DPI, mixed scripts, emoji, code, animations, accessibility, screenshots, HDR where supported |
| Media | Audio, video, AV1 fallback, camera, voice notes, probes, edits, downloads, original-quality export |
| Calls and integrations | One-to-one and group calls, screen sharing, background audio, bots and mini apps, CLI and agent permissions |
| Distribution | Every architecture, helpers, native imports, licenses, source obligations, matching symbols, archive extraction |

## Left out

- No limit fails a build. That needs the report to have been quiet for a while.
- Canary and Beta packages are not compared: there is no baseline for their
  profiles.
- A stable release does not yet keep its sizes as the next baseline; that is a
  commit by hand.
- The touched parity areas are not worked out from the changed files.
