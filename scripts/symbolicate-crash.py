#!/usr/bin/env python3
"""Put function names back into an Oxiplane crash report.

    python3 scripts/symbolicate-crash.py crash-1766800000.txt oxi-linux-x86_64-symbols.tar.gz
    python3 scripts/symbolicate-crash.py crash-1766800000.txt oxi-windows-x86_64-symbols.zip --exe oxi.exe

The symbols must come from the release the report names: each Canary and Stable
release has them for its own files only. An unpacked folder works too.
Windows also needs that release's oxi.exe (from the zip), because a PDB alone
does not say where the code is.

Needs llvm-symbolizer, or addr2line for Linux reports. Prints the report with
the names after each frame. Exits 1 when no frame got a name.
"""

from __future__ import annotations

import argparse
import re
import shutil
import subprocess
import sys
import tarfile
import tempfile
import zipfile
from pathlib import Path

# `oxi+0x1f` (panic reports, Windows) and `/path/oxi(+0x1f)[0x55..]` (glibc).
FRAME = re.compile(r"(?:^|[\s/\\])(?P<module>oxi(?:-cli|-webview)?)(?:\.exe)?(?:\+|\(\+)0x(?P<offset>[0-9a-fA-F]+)")
# Without line tables the place is unknown (`??:0`) or only a compile unit.
NO_LINE = re.compile(r" at (?:\?\?|\S+-cgu\.\d+):[\d?]+(?::\d+)?")
# The preferred load address of a 64-bit program; llvm-symbolizer wants it added.
PE_BASE_FIELD = 24 + 24


def unpack(source: Path, into: Path) -> Path:
    if source.is_dir():
        return source
    if zipfile.is_zipfile(source):
        with zipfile.ZipFile(source) as archive:
            archive.extractall(into)
    else:
        with tarfile.open(source) as archive:
            archive.extractall(into, filter="data")
    return into


def frames(report: str) -> list[tuple[str, int] | None]:
    """For each line of the report, its (module, address to look up)."""
    lines = report.splitlines()
    fault = fault_line(lines)
    found: list[tuple[str, int] | None] = []
    for index, line in enumerate(lines):
        match = FRAME.search(line)
        if not match:
            found.append(None)
            continue
        # A frame holds the address after its call, which can already belong
        # to the next function. One byte back is inside the call. The frame
        # that faulted holds the faulting instruction itself.
        offset = int(match["offset"], 16)
        found.append((match["module"], offset if index == fault else max(offset - 1, 0)))
    return found


def fault_line(lines: list[str]) -> int | None:
    """The line of the instruction that faulted, in a native crash report."""
    if not lines or "native crash" not in lines[0]:
        return None
    start = next((i for i, line in enumerate(lines) if line.startswith("backtrace:")), None)
    if start is None:
        return None
    if any(line.startswith("signal:") for line in lines[:start]):
        # Linux: our handler, then the C library's signal return, then the fault.
        libc = next((i for i, line in enumerate(lines) if i > start and "libc.so" in line), None)
        return None if libc is None else libc + 1
    return start + 1


def pe_image_base(exe: Path) -> int:
    data = exe.read_bytes()[:4096]
    header = int.from_bytes(data[0x3C:0x40], "little")
    if data[:2] != b"MZ" or data[header : header + 4] != b"PE\0\0":
        raise SystemExit(f"{exe} is not a Windows program")
    at = header + PE_BASE_FIELD
    return int.from_bytes(data[at : at + 8], "little")


def names(program: Path, addresses: list[int]) -> list[str]:
    """The innermost function first when the compiler merged several."""
    wanted = [hex(a) for a in addresses]
    tool = shutil.which("llvm-symbolizer")
    if tool:
        command = [tool, f"--obj={program}", "--demangle", "--inlines", *wanted]
    elif program.suffix == ".debug" and (tool := shutil.which("addr2line")):
        command = [tool, "-e", str(program), "-f", "-C", "-i", "-p", "-a", *wanted]
        text = subprocess.run(command, capture_output=True, text=True, check=True).stdout
        blocks = re.split(r"^0x[0-9a-f]+: ", text, flags=re.M)[1:]
        return [" < ".join(re.sub(r"^ \(inlined by\) ", "", l) for l in b.splitlines()) for b in blocks]
    else:
        raise SystemExit("llvm-symbolizer is needed (part of LLVM)")
    text = subprocess.run(command, capture_output=True, text=True, check=True).stdout
    result = []
    for block in text.strip("\n").split("\n\n"):
        lines = block.splitlines()
        # Pairs of function and file:line.
        result.append(" < ".join(f"{f} at {at}" for f, at in zip(lines[::2], lines[1::2])))
    return result


def symbolicate(report: str, symbols: Path, exe: Path | None, scratch: Path) -> tuple[str, int]:
    """The report with names, and how many frames got one."""
    by_line = frames(report)
    by_module: dict[str, list[int]] = {}
    for module, offset in dict.fromkeys(frame for frame in by_line if frame):
        by_module.setdefault(module, []).append(offset)
    known: dict[tuple[str, int], str] = {}
    for module, found in by_module.items():
        base = 0
        program = symbols / f"{module}.debug"
        pdb = symbols / f"{module.replace('-', '_')}.pdb"
        if pdb.is_file() and exe and module == exe.stem:
            # llvm-symbolizer looks for the PDB beside the program.
            program = scratch / exe.name
            shutil.copy(exe, program)
            shutil.copy(pdb, scratch / pdb.name)
            base = pe_image_base(program)
        if not program.is_file():
            continue
        for offset, name in zip(found, names(program, [base + o for o in found]), strict=True):
            # No name comes back as "??".
            if not name.startswith("??"):
                known[module, offset] = NO_LINE.sub("", name)
    lines = []
    for line, frame in zip(report.splitlines(), by_line, strict=True):
        name = known.get(frame)
        lines.append(f"{line}  {name}" if name else line)
    return "\n".join(lines) + "\n", len(known)


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("report", type=Path)
    parser.add_argument("symbols", type=Path, help="the release's *-symbols archive, or its unpacked folder")
    parser.add_argument("--exe", type=Path, help="that release's oxi.exe (Windows reports)")
    args = parser.parse_args()
    report = args.report.read_text(encoding="utf-8", errors="replace")
    with tempfile.TemporaryDirectory() as tmp:
        unpacked, scratch = Path(tmp, "symbols"), Path(tmp, "program")
        unpacked.mkdir()
        scratch.mkdir()
        text, count = symbolicate(report, unpack(args.symbols, unpacked), args.exe, scratch)
    sys.stdout.reconfigure(encoding="utf-8")
    sys.stdout.write(text)
    if not count:
        print("no frame got a name: are these the symbols of this release?", file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())
