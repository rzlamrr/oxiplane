# Native libraries and package compression

Performance roadmap, task P06. No feature, codec or format changes.

## Accepted

**Call library on Linux.** Its static parts (tg_owt, the codecs, tgcalls)
were linked as whole object files. They are now compiled with a section per
function and linked with `--gc-sections`. MSVC already does this on Windows.
On a local x86_64 build (gcc 13), with the same objects linked both ways:

| `libquill_calls.so`, stripped | Bytes | gzip -9 |
|---|---:|---:|
| Without | 20,046,232 | 8,830,434 |
| With | 15,851,080 | 7,163,243 |

It still exports only the 40 `qc_*` functions. The binding tests (load,
one-to-one, group, broadcast) and the app's call engine tests passed against
it. No test connects two real calls, so that stays a manual check.

**Archives.** The Windows zip and the Linux tarball are packed with 7-Zip's
Deflate at its highest level. The formats and the files inside are the same,
and the updater reads them with the same code. Repacking the 2026-12-27
baseline packages:

| Archive | Before | After |
|---|---:|---:|
| Windows x64 zip | 83,797,514 | 77,921,962 |
| Linux x64 tar.gz | 89,808,427 | 86,368,275 |

This only shrinks the download. Installed size is unchanged. Packing takes
about two minutes longer on Linux.

## Stable-profile test packaging

Packaging run 52120373080 on this branch (commit 38386eb), all three targets.

| Call library, bytes | Linux x64 | Linux arm64 |
|---|---:|---:|
| Before (2026-12-27 baseline) | 19,652,888 | 16,053,152 |
| After | 15,478,248 | 13,516,720 |

The calls tests above also passed against the x86_64 library from this run.
The updater's extraction read its Windows zip and Linux tarball, and the files
matched what `unzip` and `tar` unpack.

| Archive, bytes | Windows x64 | Linux x64 | Linux arm64 |
|---|---:|---:|---:|
| Old baseline | 83,797,514 | 89,808,427 | 86,086,458 |
| This run | 76,276,130 | 78,302,406 | 75,459,617 |

The difference between these two rows also holds the app executable changes
that landed in between, so it is not all from this task.

This run's reports are the new baselines in `scripts/perf/baselines/`: the old
ones were packed with another compressor, which the size report refuses to
compare.

## Rejected

**TDLib optimised for size.** Built with LTO at `-O3` (kept), `-O2` and
`-Os`, five alternating rounds of TDLib's `bench_tddb` and `bench_db` and a
loop of `td_execute` calls. Median speed against `-O3`:

| | `-O2` | `-Os` |
|---|---:|---:|
| Stripped library | -6% | -31% |
| Message database writes | -12% | -29% |
| Key-value stores | -8% to +3% | -6% to -53% |
| JSON calls | -4% (slower) | -38% (slower) |

**Identical code folding** (`gold --icf=safe`): 1.3% on TDLib and 2.3% on the
call library. Not worth moving the release link to another linker.

## Left as is

- **TDLib.** It already drops unused code and exports only its API.
- **FFmpeg.** The build already names each codec, format and filter. Removing
  any of them removes a supported format.
- **OpenSSL on Windows.** `tdjson.dll` and `quill_calls.dll` each link it
  statically. Sharing it means shipping more DLLs and changing how the package
  loads them. The saving was not measured.
- **Windows TDLib link-time code generation.** Not tried.
