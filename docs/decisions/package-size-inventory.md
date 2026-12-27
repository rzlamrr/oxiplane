# Package size inventory

Performance roadmap, task P01. Measurement only: nothing the packages hold
changes.

`scripts/perf/package_sizes.py` lists every file a package ships, with its
part, size and SHA-256, and compares two such lists. The Linux and Windows
package jobs run it on what they just packed, put the tables in the run
summary and keep JSON and Markdown as `oxi-<target>-sizes`. So Canary,
Beta, Stable and nightly packages all have one, and nothing extra is built,
signed or published for it.

## What counts

- The archive's length and the files it unpacks to are separate totals. The
  Windows installer is a third number (a second download of the same files).
- The archive is read on its own and must hold exactly the staged files.
- A hard link's data counts once. A zip stores it twice, so there it unpacks
  to more. A symlink has no bytes, and must end inside the package.
- "In the zip" is exact. A tar.gz is one stream, so each file is gzipped
  alone instead: right for ranking, not a sum of the archive.
- Beta's separate debug symbols are listed but never in a total.
- A missing, empty or unreadable input, a missing part, or an archive that
  differs from the staging folder fails the job, and no report is written.
- A file no rule knows is counted under `unknown` with a warning. It does not
  fail the job: a new library should not stop a release. Add it to `GROUPS`.

## Stable-profile sizes, 2026-12-27

Packaging run 52068865744, app code of c4ab291ee, `release` profile, no
credentials, unsigned. The commit pins the toolchain (1.100.1), `Cargo.lock`
and the native revisions. Raw lists: `scripts/perf/baselines/`.

| Bytes | Windows x64 | Linux x64 | Linux arm64 |
|---|---:|---:|---:|
| Archive | 83,797,514 | 89,808,427 | 86,086,458 |
| Installer | 55,008,559 | | |
| Unpacked | 230,366,563 | 246,292,548 | 225,187,460 |

The five largest files, unpacked bytes (share), then compressed bytes:

| | Windows x64 | Linux x64 | Linux arm64 |
|---|---|---|---|
| 1 | `oxi.exe` 157,710,848 (68.5%), 54,079,853 | `oxi` 170,577,840 (69.3%), 59,575,561 | `oxi` 157,166,968 (69.8%), 57,852,201 |
| 2 | `tdjson.dll` 34,565,632 (15.0%), 13,709,208 | `libtdjson.so` 33,497,296 (13.6%), 12,694,292 | `libtdjson.so` 32,954,416 (14.6%), 12,482,801 |
| 3 | `quill_calls.dll` 17,749,504 (7.7%), 7,914,716 | `libquill_calls.so` 19,652,888 (8.0%), 8,710,853 | `libquill_calls.so` 16,053,152 (7.1%), 7,714,787 |
| 4 | `avcodec-63.dll` 11,303,936 (4.9%), 4,471,702 | `libavcodec.so.63` 9,002,800 (3.7%), 3,431,704 | `libavcodec.so.63` 6,172,416 (2.7%), 2,838,487 |
| 5 | `swscale-10.dll` 2,186,752 (0.9%), 734,682 | `libcrypto.so.3` 4,615,768 (1.9%), 1,825,739 | `libcrypto.so.3` 4,349,544 (1.9%), 1,724,494 |

Files with the same content cost under 40 KB on every target (license texts).

**Noise.** The same app code packaged twice (runs 52068358875 and
52068865744) unpacked to the same number of bytes on both Linux targets.
The archives differed by 419 bytes (x64) and 238 bytes (arm64). `oxi` has a
different digest at the same size. On Windows only the executables were
compared, and their sizes were equal. This is one pair of builds.

## Inside the app executable

Largest sections, bytes, then gzipped alone:

| | Windows x64 | Linux x64 | Linux arm64 |
|---|---:|---:|---:|
| Machine code | 115,632,128, 38,519,289 | 104,132,690, 42,458,348 | 85,016,928, 39,670,712 |
| Read-only data | 36,104,192, 11,103,079 | 14,770,880, 6,388,118 | 14,162,800, 6,093,020 |
| Symbol table (`.symtab`, `.strtab`) | none | 28,337,441, 3,854,671 | 35,131,132, 5,351,184 |

What this suggests for the next tasks. None of it has been tried:

- P04: machine code in `oxi` is the largest item on every target, about half
  of all unpacked bytes on Windows. Start there, before assets.
- P05: `strip = "debuginfo"` leaves the function names in the Linux `oxi`.
  They are 11.5% (x64) and 15.6% (arm64) of the unpacked package. Stable
  crash reports may read them, so moving them out needs the archived symbols
  and the symbolication test P05 asks for.
- P06: TDLib is the largest native library on every target, then the call
  library, then `avcodec`.

## Canary packages are debug builds

`release.yml` builds Canaries with the `dev` profile, and they are the only
packages published so far. They are much larger than Stable would be, and
their sizes or speed say nothing about Stable. 0.1.0-canary.7630:

| Bytes | Windows x64 | Linux x64 | Linux arm64 |
|---|---:|---:|---:|
| Archive | 100,234,770 | 160,566,120 | 172,656,156 |
| Unpacked | 309,695,331 | 707,782,828 | 670,506,748 |

The tool refuses to compare reports whose target, profile, compressor or
signing state differ.

## Compare a package with the baseline

```bash
python3 -I scripts/perf/package_sizes.py --target linux-x86_64 \
  --staging dist/linux/oxi-linux-x86_64 \
  --archive dist/linux/oxi-linux-x86_64-bundle.tar.gz \
  --baseline scripts/perf/baselines/oxi-linux-x86_64-sizes.json \
  --meta profile=release --meta compressor=tar-gzip-7z9 --meta signed=no \
  --out sizes.json --markdown sizes.md
```

A downloaded package works too: unpack it and pass the folder as `--staging`.
For stable-profile packages without a release, run the `packaging` workflow
on a branch. Tests: `python3 -m unittest discover -s scripts/perf -p
'test_package_sizes.py'`.

## Left out

- Nothing fails on growth. The comparison is
  [regression-reporting.md](regression-reporting.md). The baselines change only
  by a commit that says why.
- Beta packages were not built, so the symbols step has only been tested
  with fixture files.
