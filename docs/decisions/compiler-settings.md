# Compiler settings

Performance roadmap, task P05.

## Function names stay out of the Stable package

The Linux `oxi` carried a table of its function names, only read when a crash
report is written. The release build now links with everything, puts the table
in `oxi-linux-<arch>-symbols.tar.gz`, and strips it from the shipped files.
Stable releases get these archives as release files, as Canary does, and
`oxi-windows-x86_64-symbols.zip` with the PDBs. Windows never shipped names, so
until now a Stable crash report from Windows could not be read at all.

- **The machine code is the same.** The strip runs on the linked file. Local
  `cargo build --release` keeps the names (`strip = "debuginfo"`).
- **Canary keeps its names** in the Linux executable, and has line numbers in its
  archive. Stable's Linux archive has names, and line numbers for the standard
  library only: line tables for everything cost much more build memory.
- **Windows Stable is built with line tables.** A PDB without them lists only
  exported functions, and a frame got the name of whatever stood before it.
- **A panic report also lists its frames as offsets** (`oxi+0x1a2b`,
  `src/native_crash/call_stack.rs`). Without names the standard backtrace is
  only `<unknown>`. Native crash reports had offsets already.
- **The archives go out with the release**, signed and checksummed, because a
  workflow artifact expires and a report can come years later.

## Read a crash report

Take the `*-symbols` archive of the version the report names:

```bash
python3 scripts/symbolicate-crash.py crash-1766800000.txt oxi-linux-x86_64-symbols.tar.gz
python3 scripts/symbolicate-crash.py crash-1766800000.txt oxi-windows-x86_64-symbols.zip --exe oxi.exe
```

It needs `llvm-symbolizer`, or `addr2line` for Linux reports. The names are
wrong when the archive is from another version.

Each package job crashes the packaged app twice
(`oxi --test-crash panic|native <dir>`), and fails unless both reports get the
right function name back. On Linux it also compares build IDs.

## Optimization level and link-time optimization

The Linux x86_64 Stable executable is linked with full LTO. Everything else
keeps the profile in `Cargo.toml`: optimization level 3, thin LTO, one codegen
unit. Windows, arm64 and local builds do not change. Canary has its own profile,
below.

### What was tried

Each row is one release build of the app, against the settings in `Cargo.toml`.
"App file" is the Linux x64 `oxi` without its function names, or `oxi.exe`.

| Setting | App file, Linux x64 | App file, Windows | Speed on Linux x64 | Decision |
|---|--:|--:|---|---|
| Level 2 | -1% | -3% | no gain, slightly slower frames | no |
| Level `s` everywhere | -26% | -32% | every scrolling and launch pair slower | no |
| Level `z` everywhere | -30% | -39% | not measured: `s` is already slower | no |
| Level `s` for dependencies only | -5% | | scrolling frames 10% slower | no |
| Level `s` for the `oxi` crate only | -19% | -24% | see below | no |
| Full LTO | -5% | -3.5% | same or faster | **Linux x86_64 Stable** |

Level `s` for `oxi` alone left launch and scrolling nearly unchanged, but the
code the crate generates from its dependencies' generics is built at `s` too.
Sealing and opening kept messages took 2.3 times as long, and reading a burst
of updates 24% longer. That would be the biggest saving on offer if those paths
moved into a crate of their own that stays at level 3.

Full LTO, 10 to 12 pairs of runs: a burst of updates 7% faster, the first line
of `main` 9% sooner, text scrolling frames 5 to 7% shorter. Chat switching,
albums, filters and kept messages did not differ beyond noise. The build takes
about half again as long on Linux and needs 9.8 GB of memory instead of 7.6.

**Windows keeps thin LTO.** With full LTO, the UI build on GitHub's Windows
runner was still running when the job reached its 90-minute limit, so no
package was made. The Windows size above comes from a trial build without the
line tables that crash reports need, which took 55 minutes.

**arm64 keeps thin LTO.** Three of four full-LTO builds killed GitHub's 16 GB
arm64 runner, the level 3 one among them. The one that passed was at level `s`
and used 15.6 GB.

### Limits

- Speed was measured on a virtual screen with software rendering. Windows and
  arm64 were not timed.
- Sizes of the rejected settings are from builds on GitHub's runners; speed is
  from the same executables.

## Canary builds faster

Canary is built from pushes to `main`, and with Beta's settings (thin LTO, one
codegen unit) a run took about 52 minutes. The `canary` profile splits each
crate into 16 codegen units, and has no LTO across crates. Optimization stays at
level 3.

2026-12-29, one run each on GitHub's runners. "Beta" is the
`0.1.0-beta.1` run; both others have 16 codegen units and one commit more, which
changes no code outside the release channels.

| | Beta | 16 units, thin LTO | 16 units, no LTO across crates |
|---|--:|--:|--:|
| Build, Windows | 45 min 8 s | 25 min 28 s | **25 min 35 s** |
| Build, Linux x64 | 28 min 24 s | 20 min 7 s | **15 min 34 s** |
| Build, Linux arm64 | 24 min 25 s | 14 min 12 s | **15 min 23 s** |
| Zip, Windows | 76.3 MB | 77.7 MB | **76.0 MB** |
| Tarball, Linux x64 | 83.2 MB | 88.4 MB | **87.3 MB** |
| Tarball, Linux arm64 | 80.5 MB | 89.6 MB | **88.0 MB** |
| `oxi.exe` | 150.8 MB | 157.8 MB | **154.6 MB** |
| `oxi`, Linux x64 | 164.0 MB | 197.0 MB | **195.2 MB** |
| `oxi`, Linux arm64 | 151.6 MB | 187.9 MB | **184.3 MB** |

The codegen units save most of the time. LTO across crates made every package
larger and did not clearly change the build time: two runs with Beta's settings
differed by up to 4 minutes on their own. So it is off. A whole run took about
34 minutes.

Not measured: how much slower Canary runs than Stable. Do not judge Stable's
speed or size by a Canary.
