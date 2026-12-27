#!/usr/bin/env python3
"""List every byte an Oxiplane package ships, and what changed since a baseline.

    python3 -I scripts/perf/package_sizes.py --target linux-x86_64 \\
        --staging dist/linux/oxi-linux-x86_64 \\
        --archive dist/linux/oxi-linux-x86_64-bundle.tar.gz \\
        --out sizes.json [--markdown sizes.md] [--baseline old-sizes.json] \\
        [--download setup.exe] [--symbols symbols.tar.gz] [--meta profile=release]

The staging folder and the archive are read separately and must hold the same
files, or the run fails and writes no report. The report keeps these apart:

  archive.bytes     length of the archive file itself
  extracted_bytes   regular-file bytes the archive unpacks to; a hard link
                    adds nothing, a symlink never does
  packed_bytes      per file: its share of the archive. Exact for a zip. A
                    tar.gz is one stream, so there each file is compressed on
                    its own: good for ranking, not a sum of the archive.
  downloads         other files offered for the same package (the installer)
  symbols           separate debug symbols, never part of a total

Exit status: 0 report written, 1 the package is incomplete or inconsistent,
2 wrong usage. docs/decisions/package-size-inventory.md
"""
import argparse
import hashlib
import json
import os
import re
import stat
import sys
import tarfile
import zipfile
import zlib
from pathlib import Path

SCHEMA = 1
CHUNK = 1 << 20
TARGETS = ("linux-x86_64", "linux-aarch64", "windows-x86_64")
# Builds that differ in one of these are different things, not a size change.
LIKE_FOR_LIKE = ("profile", "compressor", "signed")

# First match wins. Paths are relative to the package folder.
GROUPS = [
    ("app", r"oxi(\.exe)?"),
    ("cli", r"oxi-cli(\.exe)?"),
    ("webview", r"oxi-webview(\.exe)?"),
    ("tdlib", r"(lib/libtdjson\.so|tdjson\.dll)"),
    ("calls", r"(lib/libquill_calls\.so|quill_calls\.dll)"),
    ("ffmpeg-tools", r"(ffmpeg|ffprobe)(\.exe)?"),
    (
        "ffmpeg-libs",
        r"(lib/libquillvideo\.so|quillvideo\.dll"
        r"|lib/lib(av[a-z]+|sw[a-z]+)\.so\.\d+|(av[a-z]+|sw[a-z]+)-\d+\.dll)",
    ),
    ("openssl", r"lib/lib(ssl|crypto)\.so\.\d+"),
    ("assets", r"share/(applications|icons)/.+"),
    ("notices", r"(licenses/.+|LICENSE|THIRD_PARTY\.md|THIRD_PARTY_LICENSES\.md)"),
    ("install", r"(install\.sh|README\.txt)"),
]
GROUP_NAMES = [name for name, _ in GROUPS] + ["unknown"]

FFMPEG = ("avcodec", "avformat", "avutil", "avfilter", "avdevice", "swscale", "swresample")
REQUIRED = {
    "linux": [
        r"oxi", r"oxi-webview", r"lib/libtdjson\.so", r"lib/libquill_calls\.so",
        r"lib/libquillvideo\.so", *(rf"lib/lib{n}\.so\.\d+" for n in FFMPEG),
        r"ffmpeg", r"ffprobe", r"lib/libssl\.so\.\d+", r"lib/libcrypto\.so\.\d+",
        r"share/applications/.+", r"share/icons/.+", r"install\.sh", r"README\.txt",
        r"LICENSE", r"THIRD_PARTY\.md", r"THIRD_PARTY_LICENSES\.md", r"licenses/.+",
    ],
    "windows": [
        r"oxi\.exe", r"oxi-cli\.exe", r"oxi-webview\.exe", r"tdjson\.dll", r"quill_calls\.dll",
        r"quillvideo\.dll", *(rf"{n}-\d+\.dll" for n in FFMPEG),
        r"ffmpeg\.exe", r"ffprobe\.exe", r"README\.txt",
        r"LICENSE", r"THIRD_PARTY\.md", r"THIRD_PARTY_LICENSES\.md", r"licenses/.+",
    ],
}  # fmt: skip


class Incomplete(Exception):
    """The package cannot be measured in full, so there is no report."""


def group_of(path):
    return next((name for name, rule in GROUPS if re.fullmatch(rule, path)), "unknown")


def measure(stream, pack=False):
    """(bytes, sha256, bytes when gzipped alone or None) of an open file."""
    size, digest = 0, hashlib.sha256()
    packer = zlib.compressobj(6, zlib.DEFLATED, 31) if pack else None
    packed = 0
    while chunk := stream.read(CHUNK):
        size += len(chunk)
        digest.update(chunk)
        if packer:
            packed += len(packer.compress(chunk))
    if packer:
        packed += len(packer.flush())
    return size, digest.hexdigest(), packed if pack else None


def measure_file(path):
    """A whole file that must exist and hold something."""
    path = Path(path)
    if not path.is_file():
        raise Incomplete(f"missing file: {path}")
    with path.open("rb") as stream:
        size, digest, _ = measure(stream)
    if size == 0:
        raise Incomplete(f"empty file: {path}")
    return {"name": path.name, "bytes": size, "sha256": digest}


# An inventory maps a path to {"kind": "file", bytes, sha256[, packed_bytes]},
# {"kind": "hardlink", "to", bytes, sha256} or {"kind": "symlink", "to"}.


def read_staging(root):
    root = Path(root)
    if root.is_symlink() or not root.is_dir():
        raise Incomplete(f"missing staging folder: {root}")
    found, first_path = {}, {}

    def fail(error):
        raise Incomplete(f"cannot read {error.filename}: {error.strerror}")

    paths = []
    for folder, dirs, files in os.walk(root, onerror=fail):
        links = [d for d in dirs if os.path.islink(os.path.join(folder, d))]
        paths += [Path(folder, name) for name in files + links]
    for full in sorted(paths, key=lambda p: p.relative_to(root).as_posix()):
        path, info = full.relative_to(root).as_posix(), full.lstat()
        if stat.S_ISLNK(info.st_mode):
            found[path] = {"kind": "symlink", "to": Path(os.readlink(full)).as_posix()}
            continue
        if not stat.S_ISREG(info.st_mode):
            raise Incomplete(f"not a regular file: {path}")
        inode = (info.st_dev, info.st_ino)
        if info.st_nlink > 1 and inode in first_path:
            link_to(found, path, first_path[inode])
            continue
        first_path[inode] = path
        with full.open("rb") as stream:
            size, digest, _ = measure(stream)
        found[path] = {"kind": "file", "bytes": size, "sha256": digest}
    check_symlinks(found, "the staging folder")
    return found


def link_to(found, path, first):
    source = found.get(first)
    if source is None or source["kind"] != "file":
        raise Incomplete(f"hard link {path} points at {first}, which is not a file")
    found[path] = {
        "kind": "hardlink", "to": first, "bytes": source["bytes"], "sha256": source["sha256"],
    }  # fmt: skip


def check_symlinks(found, where):
    """Every symlink ends at something inside the package."""
    for path, entry in found.items():
        if entry["kind"] != "symlink":
            continue
        target = os.path.normpath(os.path.join(os.path.dirname(path), entry["to"])).replace(os.sep, "/")
        inside = target in found or any(p.startswith(f"{target}/") for p in found)
        if entry["to"].startswith("/") or not inside:
            raise Incomplete(f"symlink {path} -> {entry['to']} leads nowhere in {where}")


def member_path(name, top):
    """The path inside the package folder; "" for the folder itself."""
    parts = [p for p in name.replace("\\", "/").split("/") if p not in ("", ".")]
    if ".." in parts or name.startswith(("/", "\\")) or not parts or parts[0] != top:
        raise Incomplete(f"archive entry outside {top}/: {name}")
    return "/".join(parts[1:])


def add(found, path, entry):
    if path in found or not path:
        raise Incomplete(f"archive lists {path or 'the package folder'} twice or as a file")
    found[path] = entry


def read_tar(archive, top):
    found = {}
    with tarfile.open(archive, "r:gz") as tar:
        for member in tar:
            path = member_path(member.name, top)
            if member.isdir():
                continue
            if member.issym():
                add(found, path, {"kind": "symlink", "to": member.linkname})
            elif member.islnk():
                if path in found:
                    raise Incomplete(f"archive lists {path} twice")
                link_to(found, path, member_path(member.linkname, top))
            elif member.isfile():
                size, digest, packed = measure(tar.extractfile(member), pack=True)
                add(found, path, {"kind": "file", "bytes": size, "sha256": digest, "packed_bytes": packed})
            else:
                raise Incomplete(f"archive entry is not a regular file: {path}")
    return found


def read_zip(archive, top):
    found = {}
    with zipfile.ZipFile(archive) as packed:
        for member in packed.infolist():
            path = member_path(member.filename, top)
            if member.is_dir() or member.filename.endswith("\\"):
                continue
            with packed.open(member) as stream:
                if stat.S_ISLNK(member.external_attr >> 16):
                    add(found, path, {"kind": "symlink", "to": stream.read().decode()})
                    continue
                size, digest, _ = measure(stream)
            entry = {"kind": "file", "bytes": size, "sha256": digest, "packed_bytes": member.compress_size}
            add(found, path, entry)
    return found


def read_archive(archive, top):
    name = Path(archive).name
    reader = read_tar if name.endswith(".tar.gz") else read_zip if name.endswith(".zip") else None
    if reader is None:
        raise Incomplete(f"unknown archive type: {name}")
    try:
        found = reader(archive, top)
    except (tarfile.TarError, zipfile.BadZipFile, zlib.error, EOFError, OSError, UnicodeError) as error:
        raise Incomplete(f"cannot read {name}: {error}") from error
    check_symlinks(found, name)
    return found


def payload(found):
    return sum(e["bytes"] for e in found.values() if e["kind"] == "file")


def content(entry):
    if entry["kind"] == "symlink":
        return "symlink", entry["to"]
    return entry["bytes"], entry["sha256"]


def check_same(staged, archived):
    problems = [f"only in the staging folder: {p}" for p in sorted(staged.keys() - archived.keys())]
    problems += [f"only in the archive: {p}" for p in sorted(archived.keys() - staged.keys())]
    problems += [
        f"different in the archive: {p}"
        for p in sorted(staged.keys() & archived.keys())
        if content(staged[p]) != content(archived[p])
    ]
    if problems:
        raise Incomplete("the archive is not the staging folder:\n  " + "\n  ".join(problems))


def check_required(found, target):
    files = [p for p, e in found.items() if e["kind"] != "symlink" and e["bytes"] > 0]
    missing = [r for r in REQUIRED[target.split("-")[0]] if not any(re.fullmatch(r, p) for p in files)]
    if missing:
        raise Incomplete("missing or empty in the package: " + ", ".join(m.replace("\\", "") for m in missing))


def duplicates(found):
    by_digest = {}
    for path, entry in sorted(found.items()):
        if entry["kind"] == "file" and entry["bytes"]:
            by_digest.setdefault(entry["sha256"], []).append(path)
    rows = [
        {"paths": paths, "bytes": found[paths[0]]["bytes"], "sha256": digest,
         "extra_bytes": found[paths[0]]["bytes"] * (len(paths) - 1)}
        for digest, paths in by_digest.items() if len(paths) > 1
    ]  # fmt: skip
    return sorted(rows, key=lambda r: (-r["extra_bytes"], r["paths"]))


def build_report(target, staging, archive, downloads=(), symbols=(), meta=None):
    whole = measure_file(archive)
    staged = read_staging(staging)
    archived = read_archive(archive, Path(staging).resolve().name)
    check_same(staged, archived)
    check_required(archived, target)
    groups = {name: {"files": 0, "bytes": 0, "packed_bytes": 0} for name in GROUP_NAMES}
    files = []
    for path, entry in sorted(archived.items()):
        group = group_of(path)
        files.append({"path": path, "group": group, **entry})
        groups[group]["files"] += 1
        if entry["kind"] == "file":
            groups[group]["bytes"] += entry["bytes"]
            groups[group]["packed_bytes"] += entry["packed_bytes"]
    extracted = payload(archived)
    # A zip stores a hard link as a second copy, so it unpacks to more.
    unlinked = sum(
        e["bytes"] for p, e in archived.items() if e["kind"] == "file" and staged[p]["kind"] == "hardlink"
    )
    linked = sum(
        e["bytes"] for p, e in archived.items() if e["kind"] == "hardlink" and staged[p]["kind"] == "file"
    )
    if payload(staged) + unlinked - linked != extracted:
        raise Incomplete(f"totals differ: {payload(staged)} staged, {extracted} in the archive")
    largest = sorted((f for f in files if f["kind"] == "file"), key=lambda f: (-f["bytes"], f["path"]))
    return {
        "schema": SCHEMA,
        "target": target,
        "build": dict(meta or {}),
        "archive": whole,
        "downloads": sorted((measure_file(d) for d in downloads), key=lambda d: d["name"]),
        "symbols": sorted((measure_file(s) for s in symbols), key=lambda s: s["name"]),
        "staged_bytes": payload(staged),
        "extracted_bytes": extracted,
        "packed_bytes_exact": Path(archive).name.endswith(".zip"),
        "groups": groups,
        "largest": [f["path"] for f in largest[:5]],
        "duplicates": duplicates(archived),
        "unknown": [f["path"] for f in files if f["group"] == "unknown"],
        "files": files,
    }


def load_baseline(path, report):
    try:
        base = json.loads(Path(path).read_text(encoding="utf-8"))
        if base["schema"] != SCHEMA:
            raise Incomplete(f"baseline {path} has schema {base['schema']}, not {SCHEMA}")
        for key in ("archive", "extracted_bytes", "groups", "files", "downloads", "symbols", "build"):
            base[key]
    except (OSError, ValueError, KeyError, TypeError) as error:
        raise Incomplete(f"cannot read baseline {path}: {error!r}") from error
    if base["target"] != report["target"]:
        raise Incomplete(f"baseline is for {base['target']}, this package for {report['target']}")
    for key in LIKE_FOR_LIKE:
        was, now = base["build"].get(key), report["build"].get(key)
        if was != now:
            raise Incomplete(f"baseline has {key} {was}, this package {now}: not comparable")
    return base


def compare(base, report):
    def own(entry):
        return entry["bytes"] if entry and entry["kind"] == "file" else 0

    old = {f["path"]: f for f in base["files"]}
    new = {f["path"]: f for f in report["files"]}
    changes = []
    for path in sorted(old.keys() | new.keys()):
        was, now = old.get(path), new.get(path)
        if was and now and was["kind"] == now["kind"] and content(was) == content(now):
            continue
        changes.append({
            "path": path,
            "group": (now or was)["group"],
            "change": "added" if not was else "removed" if not now else "changed",
            "before": own(was),
            "after": own(now),
            "delta": own(now) - own(was),
        })  # fmt: skip
    changes.sort(key=lambda c: (-abs(c["delta"]), c["path"]))
    total = report["extracted_bytes"] - base["extracted_bytes"]
    if sum(c["delta"] for c in changes) != total:
        raise Incomplete("the baseline's files do not add up to its total")
    return {
        "baseline_build": base["build"],
        "baseline_archive_sha256": base["archive"]["sha256"],
        "archive_delta": report["archive"]["bytes"] - base["archive"]["bytes"],
        "extracted_delta": total,
        "changes": changes,
    }


def num(value):
    return f"{value:,}"


def delta(before, after):
    if before is None:
        return "new"
    change = after - before
    return f"{change:+,} ({change / before:+.2%})" if before else f"{change:+,}"


def markdown(report, base=None):
    title = f"## Package sizes: {report['target']}"
    lines = [title, ""]
    if report["build"]:
        lines += [", ".join(f"{k}: `{v}`" for k, v in sorted(report["build"].items())), ""]
    head, rule = "| Total | Bytes |", "|---|---:|"
    lines += [head + " Change |", rule + "---:|"] if base else [head, rule]

    def row(cells, was, now):
        lines.append("| " + " | ".join([*cells, num(now)] + ([delta(was, now)] if base else [])) + " |")

    def named(key):
        old = {d["name"]: d["bytes"] for d in base[key]} if base else {}
        for item in report[key]:
            yield item, old.pop(item["name"], None)
        for name, size in sorted(old.items()):
            lines.append(f"| `{name}` | none now | {-size:+,} |")

    archive = report["archive"]
    row([f"Archive `{archive['name']}`"], base and base["archive"]["bytes"], archive["bytes"])
    for item, was in named("downloads"):
        row([f"Download `{item['name']}`"], was, item["bytes"])
    row(["Unpacked files"], base and base["extracted_bytes"], report["extracted_bytes"])
    for item, was in named("symbols"):
        row([f"Debug symbols, separate: `{item['name']}`"], was, item["bytes"])

    packed = "In the zip" if report["packed_bytes_exact"] else "Gzipped alone"
    lines += ["", f"| Part | Files | {packed} | Unpacked |" + (" Change |" if base else "")]
    lines += ["|---|---:|---:|---:|" + ("---:|" if base else "")]
    for name, group in sorted(report["groups"].items(), key=lambda g: (-g[1]["bytes"], g[0])):
        was = base["groups"].get(name, {"files": 0, "bytes": 0}) if base else None
        if group["files"] or (was and was["files"]):
            row([name, str(group["files"]), num(group["packed_bytes"])], was and was["bytes"], group["bytes"])

    by_path = {f["path"]: f for f in report["files"]}
    lines += ["", f"| Largest files | {packed} | Unpacked | Share |", "|---|---:|---:|---:|"]
    for path in report["largest"]:
        entry = by_path[path]
        share = entry["bytes"] / report["extracted_bytes"]
        lines.append(f"| `{path}` | {num(entry['packed_bytes'])} | {num(entry['bytes'])} | {share:.1%} |")

    if base:
        changes = report["comparison"]["changes"]
        lines += ["", f"Changed files: {len(changes)}"]
        if changes:
            lines += ["", "| File | Part | | Before | After | Change |", "|---|---|---|---:|---:|---:|"]
        for c in changes:
            lines.append(
                f"| `{c['path']}` | {c['group']} | {c['change']} | {num(c['before'])} "
                f"| {num(c['after'])} | {c['delta']:+,} |"
            )
    if report["duplicates"]:
        extra = sum(d["extra_bytes"] for d in report["duplicates"])
        lines += ["", f"Same content more than once ({num(extra)} bytes extra):", ""]
        lines += ["- " + ", ".join(f"`{p}`" for p in d["paths"]) for d in report["duplicates"]]
    if report["unknown"]:
        lines += ["", "**Not in any known part** (add them to `GROUPS` in scripts/perf/package_sizes.py):", ""]
        lines += [f"- `{p}` ({num(by_path[p].get('bytes', 0))} bytes)" for p in report["unknown"]]
    return "\n".join(lines) + "\n"


def meta_pair(text):
    key, eq, value = text.partition("=")
    if not key or not eq:
        raise argparse.ArgumentTypeError(f"expected KEY=VALUE, got {text!r}")
    return key, value


def main(argv=None):
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--target", required=True, choices=TARGETS)
    parser.add_argument("--staging", required=True, type=Path, help="the package folder before packing")
    parser.add_argument("--archive", required=True, type=Path, help="the .tar.gz or .zip made from it")
    parser.add_argument("--out", required=True, type=Path, help="JSON report")
    parser.add_argument("--markdown", type=Path, help="the same as tables")
    parser.add_argument("--baseline", type=Path, help="an earlier JSON report to compare with")
    parser.add_argument("--download", action="append", default=[], type=Path, help="another download of the package")
    parser.add_argument("--symbols", action="append", default=[], type=Path, help="separate debug symbols")
    parser.add_argument("--meta", action="append", default=[], type=meta_pair, metavar="KEY=VALUE")
    args = parser.parse_args(argv)
    outputs = [p for p in (args.out, args.markdown) if p]
    inputs = [p.resolve() for p in (args.archive, args.baseline, *args.download, *args.symbols) if p]
    staging = args.staging.resolve()
    if any(p.resolve() in inputs or staging in p.resolve().parents for p in outputs):
        parser.error("a report would overwrite an input or land in the staging folder")
    for path in outputs:
        path.unlink(missing_ok=True)  # an old report must not pass for this run's
    try:
        report = build_report(
            args.target, args.staging, args.archive, args.download, args.symbols, dict(args.meta)
        )
        base = load_baseline(args.baseline, report) if args.baseline else None
        if base:
            report["comparison"] = compare(base, report)
    except Incomplete as error:
        print(f"error: {error}", file=sys.stderr)
        return 1
    text = markdown(report, base)
    args.out.parent.mkdir(parents=True, exist_ok=True)
    with args.out.open("w", encoding="utf-8", newline="\n") as out:
        out.write(json.dumps(report, indent=1, sort_keys=True) + "\n")
    if args.markdown:
        args.markdown.parent.mkdir(parents=True, exist_ok=True)
        with args.markdown.open("w", encoding="utf-8", errors="backslashreplace", newline="\n") as out:
            out.write(text)
    if report["unknown"]:
        print(f"warning: not in any known part: {', '.join(report['unknown'])}", file=sys.stderr)
    print(
        f"{report['target']}: archive {num(report['archive']['bytes'])}, "
        f"unpacked {num(report['extracted_bytes'])} in {len(report['files'])} entries"
    )
    return 0


if __name__ == "__main__":
    sys.exit(main())
