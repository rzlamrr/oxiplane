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

Filtering, update bursts and kept messages need no window and run from an
example of the core library. Add `--core` to include them, or give it alone:

```bash
cargo build --locked --release --no-default-features --example perf_core
python3 scripts/perf/trace.py --core base=target/release/examples/perf_core --out /tmp/perf-core
```

`--quick` takes a few minutes and only shows that everything works. The full
set takes about 45 minutes for one build. Name scenarios at the end to run a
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
| `soak` | 30 cycles of four pictures in the viewer, sticker and emoji panel, search, ten chat switches, and another account and back | 1 |
| `filtering` | Turning rules on, changing them, blocking a sender, and showing or hiding one chat's messages, with 100, 1,000 and 10,000 chats | 10 |
| `turnover` | 40 to 15,000 messages asked about at every redraw while 60,000 others pass by, 100 a redraw | 10 |
| `burst` | 1,000 messages, edits, reactions and deletions at once for each of two accounts | 10 |
| `kept` | Saving, reading back and removing 0, 2,500 and 5,000 kept messages | 10 |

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

- **Soak**: `after_mb` is the memory 3 seconds after a cycle, `_per_cycle` how
  much each cycle adds once the first fifth has filled the caches. A leak is a
  rise that goes on. `foreground_tasks` counts tasks on the main thread that
  have not ended; `threads` stands in for background work, on Linux only.
- **Filtering** counts allocations and bytes, which are the same every run on
  one build, so a single run shows a change in work. A change of rules judges
  every chat's preview, a change in one chat only that one
  (`session_filters_tests.rs` checks the number).
- **Turnover**: `longest_ms` is the slowest redraw's filtering, and
  `kept_matched_again` counts messages that stayed but were matched with the
  expressions again because their answer had been forgotten.
- **Burst**: updates are taken in with the app's own time limits, 8 ms a turn
  for the account on screen and 4 ms for the other. `longest_turn_ms` is how
  long a key press may have to wait for the updates; drawing comes on top and
  is not in it. `held_bytes` is the memory both accounts hold afterwards.
  Both accounts must end in the same state in every run, or the report is
  incomplete.
- **Kept messages**: of a save, only `rows` (listing what is kept) is on the
  main thread; `lines` (the text), `seal` and `write` are on the settings
  writer thread. Then `read`, `open` and `parse` on a worker, and `restore` on
  the main thread. `peak_bytes` is the most memory a step held at
  once.

"Presented" is when the frame left the app, not when the display lit up. With
`display: Xvfb` the GPU is software: such frame times find regressions in our
own code but say nothing about a real GPU. `launch-fresh` is a new profile, not
a cold file cache; the harness does not clear the system's caches. The fake
TDLib answers at once, so launch times leave out the real one's own work. In
the soak, changing accounts is only the screen's part: no TDLib client starts
or stops. GPU use is not recorded; read it with the profilers below.

## Raw samples

A run folder holds `environment.json` (commit, lock hash, toolchain, build
flags, machine, build hashes), one JSON file per run with every sample, and
`report.json` and `report.md`. Keep the whole folder with any claim you make.

To put a comparison in one report with the package sizes, see
[decisions/regression-reporting.md](decisions/regression-reporting.md).

## Find the cause

Use a build with symbols and the same optimization: `release` with line tables,
not `canary`, which is optimized less. Do not use its timings as
the result: confirm an improvement with a run that has no profiler attached.

```bash
export CARGO_PROFILE_RELEASE_DEBUG=line-tables-only CARGO_PROFILE_RELEASE_STRIP=none
cargo build --locked --release --features frame-profiler --bin oxi
B=target/release/oxi
python3 scripts/perf/trace.py --runs 1 --build base=$B --out /tmp/p1 --wrap "perf record -g -o /tmp/perf.data" scroll-text
python3 scripts/perf/trace.py --runs 1 --build base=$B --out /tmp/p2 --wrap "samply record --save-only -o /tmp/profile.json" scroll-text
python3 scripts/perf/trace.py --runs 1 --build base=$B --out /tmp/p3 --wrap "heaptrack -o /tmp/heap" --timeout 600 scroll-text
```

Windows, in an administrator PowerShell, with the Windows Performance Toolkit:

```powershell
$env:CARGO_PROFILE_RELEASE_DEBUG = "line-tables-only"
cargo build --locked --release --features frame-profiler --bin oxi
wpr -start CPU -start GPU -filemode
python scripts\perf\trace.py --runs 1 --build base=target\release\oxi.exe --out C:\perf\p1 scroll-text
wpr -stop C:\perf\scroll.etl
$env:_NT_SYMBOL_PATH = "$PWD\target\release"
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
