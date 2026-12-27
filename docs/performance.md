# Runtime performance traces

`scripts/perf/trace.py` starts Oxiplane with the same synthetic account and the
same input every time, and records how long things took. `trace_report.py`
turns the records into a report, or compares two builds. Nothing here signs in,
opens your account folder or uses the network, and a report holds no message
text, names or local paths.

## Run it

Linux needs `xvfb` and `mesa-vulkan-drivers`. The app is drawn on a virtual
screen, so nothing covers it.

```bash
cargo build --locked --release --features frame-profiler --bin oxi
python3 scripts/perf/trace.py --quick --build base=target/release/oxi --out /tmp/perf-try
python3 scripts/perf/trace.py --build base=target/release/oxi --out /tmp/perf-base
```

`--quick` takes a few minutes and only shows that everything works. The full
set takes about 35 minutes for one build. Name scenarios at the end to run a
few: `... --out /tmp/perf-nav navigation scroll-text`. The output folder must
not exist yet, so an old trace is never read as a new one.

On Windows, in PowerShell with `python` 3.11 or later. Leave the window alone
while it runs, and give the display's refresh rate and scale:

```powershell
cargo build --locked --release --features frame-profiler --bin oxi
python scripts\perf\trace.py --build base=target\release\oxi.exe --out C:\perf\base --refresh 144 --scale 1.25
```

On a Linux desktop with a real GPU, add `--desktop --refresh 60`.

The exit code is 1 when any run is incomplete: a missing mark, a cut or empty
trace, a crash, a chat that never showed, too few wheel events, or a system
clock that moved. The report then says "Incomplete: not a result".

## Compare two builds

Both builds go into one run. They take turns, and swap who goes first.

```bash
python3 scripts/perf/trace.py --build base=/tmp/oxi-before --build new=/tmp/oxi-after --out /tmp/perf-pair
python3 scripts/perf/trace.py --runs 20 --build a=/tmp/oxi-before --build b=/tmp/oxi-before --out /tmp/perf-noise
python3 scripts/perf/trace_report.py compare /tmp/perf-pair base new --noise /tmp/perf-noise
```

The second command runs one build against itself. Its 95th percentile
difference over 20 pairs is the noise. A median difference counts when it is
larger than 3 % and larger than the noise. Counters near zero (stale frames,
missed refreshes, wakeups, idle CPU) compare by amount, not by share. Measure
the noise on the same machine with the same options, or `compare` refuses it.

## Scenarios

| Name | What happens | Runs |
|---|---|--:|
| `launch-fresh` | A real start with a new profile (the welcome already done) and a link to one chat, then a normal quit | 10 |
| `launch-returning` | The same with the profile an earlier launch left | 10 |
| `navigation` | Next and previous chat keys through 20 chats, after one warm lap; a draft must survive, and a chat left scrolled up must open at its latest messages again | 5 × 228 switches |
| `scroll-text`, `-albums`, `-emoji`, `-animated` | 60 seconds of 60 wheel events a second in one chat | 5 |
| `idle` | Untouched for 120 seconds in front, behind another window and in the tray, 30 seconds after each change | 1 |

GIF clips and video stickers in `scroll-animated` only move when the video
library is found beside the build, as in a package, or given with
`--video-lib`. The report says when it was not.

Launches run the ordinary app against `scripts/perf/fake_tdjson.rs`, a
stand-in for TDLib that answers from a seeded account. On Linux this works with
a normal release too. The other scenarios are offline demos
(`src/ui/demos/perf.rs`) that exist only in `frame-profiler` builds. The debug
overlay stays off.

## What the numbers mean

- **Launch marks** are milliseconds from the harness starting the process.
  `presented` is the first frame handed to the system. `conversation_presented`
  is the first frame after the linked chat has rows, so it can be read.
  `network_ready` is when TDLib reports a connection; it is recorded on its own
  and the others do not wait for it.
- **Navigation latency** runs from the key to the frame that shows that chat.
  `stale_frames` counts frames in between that still showed another chat.
- **Scrolling**: `draw` is the main thread's time for a frame,
  `dirty_to_present` runs from the change to the handover. `upload_mb` is
  picture and glyph data copied to the GPU; HDR stills are not counted.
  `missed_refreshes` needs a display that tells its rate; otherwise the report
  says "not reported". `late_events` counts wheel events the main thread took
  too late to keep the pace.
- **Memory** is PSS on Linux and private bytes on Windows. They measure
  different things, so never compare one with the other.
- **Wakeups** are voluntary context switches, on Linux only.

"Presented" is when the frame left the app, not when the display lit up. With
`display: Xvfb` the GPU is software: such frame times find regressions in our
own code but say nothing about a real GPU. `launch-fresh` is a new profile, not
a cold file cache; the harness does not clear the system's caches. The fake
TDLib answers at once, so launch times leave out the real one's own work.

## Raw samples

A run folder holds `environment.json` (commit, lock hash, toolchain, build
flags, machine, build hashes), one JSON file per run with every sample, and
`report.json` and `report.md`. Keep the whole folder with any claim you make.

## Find the cause

Use a build with symbols and the same optimization. Do not use its timings as
the result: confirm an improvement with a run that has no profiler attached.

```bash
cargo build --locked --profile release-symbols --features frame-profiler --bin oxi
B=target/release-symbols/oxi
python3 scripts/perf/trace.py --runs 1 --build base=$B --out /tmp/p1 --wrap "perf record -g -o /tmp/perf.data" scroll-text
python3 scripts/perf/trace.py --runs 1 --build base=$B --out /tmp/p2 --wrap "samply record --save-only -o /tmp/profile.json" scroll-text
python3 scripts/perf/trace.py --runs 1 --build base=$B --out /tmp/p3 --wrap "heaptrack -o /tmp/heap" --timeout 600 scroll-text
```

Windows, in an administrator PowerShell, with the Windows Performance Toolkit:

```powershell
cargo build --locked --profile release-symbols --features frame-profiler --bin oxi
wpr -start CPU -start GPU -filemode
python scripts\perf\trace.py --runs 1 --build base=target\release-symbols\oxi.exe --out C:\perf\p1 scroll-text
wpr -stop C:\perf\scroll.etl
$env:_NT_SYMBOL_PATH = "$PWD\target\release-symbols"
wpa C:\perf\scroll.etl
```

These recordings hold local paths and other programs' names. Do not share them
as they are.

`OXI_STARTUP_TRACE=<new file>` and `OXI_FRAME_PROFILE=1` also work by hand;
the second needs a `frame-profiler` build and shows the overlay.

## Changing a scenario

Raise `VERSION` in `trace_fixture.py` when the synthetic account or a scenario
changes, so that old and new reports are not compared. If a launch stops with
"never reached", add `--request-log /tmp/requests.txt` to see which TDLib
requests the stand-in has to answer.
