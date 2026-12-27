# App code and embedded files (P04)

Performance roadmap, task P04: what fills the `oxi` executable, and the parts
that could go without losing anything.

## Result

Packages, `release` profile, before (`package-size-inventory.md`) and after
(packaging run 52078370022). Only the app executable differs.

| Bytes | Windows x64 | Linux x64 | Linux arm64 |
|---|---:|---:|---:|
| Executable | -6,633,984 (4.2%) | -6,066,176 (3.6%) | -5,505,024 (3.5%) |
| Unpacked | -6,633,984 (2.9%) | -6,066,176 (2.5%) | -5,505,024 (2.4%) |
| Archive | -1,713,451 (2.0%) | -1,555,364 (1.7%) | -1,474,506 (1.7%) |
| Installer | -1,107,852 (2.0%) | | |

Each change alone, Linux x64, bytes saved by adding it to the ones above it.
"Compressed" is `gzip -9` of the executable. Two packages of the same code
differ by 419 bytes at most, so every row is real.

| Change | Executable | Compressed |
|---|---:|---:|
| Picture resizer for the two pixel types in use | 2,303,392 | 469,996 |
| TDLib schema without comments | 1,007,384 | 190,845 |
| No screenshot demos in optimized builds | 2,101,576 | 728,447 |
| One dialog scroll region | 252,288 | 32,939 |
| One `jiff` | 429,088 | 126,497 |

Speed: the launch traces (10 pairs, 20 same-build pairs for the noise, Linux
x64 with software rendering) show no difference beyond noise. Still open:
the other traces, and any speed on Windows and arm64.

## What is in it

Linux x64, `release-symbols`, commit 249dd941d. Function sizes come from the
symbol table and are grouped by the source file of the function, so a generic
counts for the file that defines it, not the one that uses it.

Machine code, 103.3 MB:

| Part | MB |
|---|---:|
| Oxiplane's own source (`src/`) | 36.6 |
| GPUI | 10.2 |
| `drop` glue, all crates | 4.1 |
| `fast_image_resize` | 2.3 |
| gpui-base, gpui-component | 2.8, 2.3 |
| zbus 6.7 and 5.19, Linux only | 1.9, 1.7 |
| zune-jpeg | 1.4 |
| naga | 1.3 |
| image | 1.2 |
| Sorting, 1,972 copies | 2.6 |

Embedded files of 200 KB and more (each is in there once):

| File | Bytes |
|---|---:|
| `schema/td_api.tl` | 1,301,111 |
| Code highlighting syntaxes (two-face) | 921,717 |
| `assets/onboarding/intro.mp4` | 869,653 |
| Widget sandbox, bytecode and source | 689,337 + 599,355 |
| `assets/spellcheck/en.txt` | 390,924 |
| Widget validator, bytecode and source | 342,811 + 274,854 |
| `assets/emoji/emoji-17.tsv` | 210,016 |

Fonts: none are embedded on Linux. All locales are plain text, 24 to 81 KB a
file.

## Choices

- **The resizer is called with its pixel type fixed.** `Resizer::resize` picks
  the type at run time, so the linker keeps every type and every CPU variant.
  Oxiplane resizes two. Same kernels: 400 random pictures came out byte for
  byte the same, and 12 Mpx to 1.2 Mpx took 10.2 ms (four channels) and
  8.1 ms (three) either way.
- **The schema loses its comments at build time.** `td_call` reads only the
  declarations; a test compares the result with the documented file.
- **Optimized builds have no screenshot demos.** They are developer fixtures.
  `build.rs` sets `cfg(demos)` for debug builds, `demo-capture`,
  `frame-profiler` and wasm. Elsewhere `register_demos!` turns each spec into
  an unused constant: it is still type-checked, but nothing links the
  fixtures. `--screenshot-demo` then says how to build with them.
- **The dialog scroll region is one function**, not a copy in each of 90
  dialogs.
- **One `jiff`.** GPUI used 0.2 for one debug timestamp, gpui-base and
  gpui-component use 1.x. Windows also carried two time zone databases.

## Looked at and left alone

- **resvg 0.49 and 0.51** (GPUI and Oxiplane). One version would turn on
  text and embedded pictures for the SVG files people send, which Oxiplane
  leaves off, and change how GPUI draws icons.
- **zbus 5 and 6** (Linux). AccessKit and GPUI's portal code need 5, the
  keyring and notification crates need 6. Moving either is an upgrade of its
  own.
- **EXR, TIFF, JPEG XL and the other decoders.** They read files people send.
- **The widget bundles' source** beside the bytecode is the fallback when the
  bytecode does not load. Packing it would shrink the unpacked app only.
- **Syntax definitions, word list, locales:** all used, and they already
  compress well in the packages.

To undo one part, revert its commit.
