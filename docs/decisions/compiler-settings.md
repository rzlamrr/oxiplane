# Compiler settings

Performance roadmap, task P05.

## Function names stay out of the Stable package

The Linux `oxi` carried a table of its function names, only read when a crash
report is written. The release build now links with everything, puts the table
in `oxi-linux-<arch>-symbols.tar.gz`, and strips it from the shipped files.
Stable releases get these archives as release files, as Beta already did, and
`oxi-windows-x86_64-symbols.zip` with the PDBs. Windows never shipped names, so
until now a Stable crash report from Windows could not be read at all.

- **The machine code is the same.** The strip runs on the linked file. Local
  `cargo build --release` keeps the names (`strip = "debuginfo"`).
- **Beta keeps its names** in the Linux executable, and has line numbers in its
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

Each Beta and Stable package job crashes the packaged app twice
(`oxi --test-crash panic|native <dir>`), and fails unless both reports get the
right function name back. On Linux it also compares build IDs.
