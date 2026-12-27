# Profile-guided optimization: tried, not kept

Performance roadmap, task P12. Releases stay ordinary builds. No build setting
changed.

## What was tried

Linux x86_64 with the Stable settings (full LTO, one codegen unit), on commit
`a2c6e1f`, rustc 1.100.1, 4 cores and 16 GB, software rendering. The builds
have the `frame-profiler` feature, which the measuring tool needs, so they are
not the shipped executable itself.

The steps are those of the
[rustc book](https://doc.rust-lang.org/rustc/profile-guided-optimization.html):
build with `-Cprofile-generate`, run the training workloads, merge with
`llvm-profdata` from the `llvm-tools-preview` component, and build again with
`-Cprofile-use`. Always pass `--target`, so build scripts are not instrumented.

| Used for | Scenarios of `scripts/perf/trace.py` |
|---|---|
| Training, 2 runs each | `launch-fresh`, `launch-returning`, `navigation`, `scroll-text`, `scroll-albums`, `filtering`, `burst` |
| Held out | `scroll-emoji`, `scroll-animated`, `turnover`, `kept` |

## Result

Medians of paired runs, ordinary build against trained build.

| Held-out workload | Pairs | Result |
|---|--:|---|
| Emoji scrolling, frame time | 8 | no difference beyond noise |
| Animated scrolling, frame time | 8 | no difference beyond noise (no video decoder, so clips stood still) |
| Turnover, 40 and 400 messages | 20 | 3 to 4% slower (slower in 17 to 19 pairs) |
| Kept messages, listing and writing the text of a save | 20 | 31 to 41% slower (19 or 20 pairs); 9.3 to 12.1 ms for the text of a near-limit save |
| Kept messages, sealing and opening | 20 | 11 to 16% slower |

| Workload also used for training | Pairs | Result |
|---|--:|---|
| Launch with an earlier profile, to a readable chat | 16 | 192 to 176 ms (faster in 10 pairs) |
| Launch with a new profile | 16 | about 3% faster, within noise |
| Chat switching | 6 | no difference beyond noise |
| Text scrolling | 6 | draw time higher in 4 pairs, within the usual noise |
| Burst of updates, taking them in | 20 | 3% faster (17 pairs) |
| Burst of updates, reading them | 20 | 16% slower (all pairs) |

| Cost and size | Ordinary | Trained |
|---|--:|--:|
| Executable without function names | 131.5 MB | 124.2 MB (-5.6%) |
| The same, gzip -9 | 53.6 MB | 53.0 MB (-1.1%) |
| Build time of the app | 33 min | 27 min instrumented, about 10 min training, 37 min optimized |
| Least free memory while building, of 16 GB | 6.2 GB | 4.0 GB |

An instrumented build with full LTO ran out of memory on the 16 GB machine, so
the instrumented build used thin LTO.

## Why not

- The goal was faster use, and the held-out workloads show none. Some got
  clearly slower: code the training never runs is compiled for size. The app
  has far more paths than the scenarios drive, so this would reach users.
- The launch gain is small and was measured on workloads the build had trained
  on.
- The download shrinks by about 1%.
- Release builds would take more than twice as long, with a second build and a
  training run on a virtual screen. The Linux package job stops at 90 minutes,
  and Windows Stable already could not finish with full LTO.

## Worth another look when

Training can cover most of what people do, kept messages and sealing included,
with a way to check that it still does; or a profile from real use exists.
Measure on a real GPU before counting any frame time gain. Windows and arm64
were not tried.
