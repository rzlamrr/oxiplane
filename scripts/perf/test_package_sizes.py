"""Offline unit tests for scripts/perf/package_sizes.py
(run: python3 -m unittest discover -s scripts/perf -p 'test_package_sizes.py')."""
import contextlib
import importlib.util
import io
import json
import os
import tarfile
import tempfile
import unittest
import zipfile
from pathlib import Path

spec = importlib.util.spec_from_file_location("package_sizes", Path(__file__).with_name("package_sizes.py"))
sizes = importlib.util.module_from_spec(spec)
spec.loader.exec_module(sizes)

FFMPEG = {"avcodec": 63, "avformat": 63, "avutil": 61, "avfilter": 12, "avdevice": 63, "swscale": 10, "swresample": 7}
NOTICES = ["LICENSE", "THIRD_PARTY.md", "THIRD_PARTY_LICENSES.md", "licenses/quill-calls/licenses/opus/COPYING"]
LINUX = [
    "oxi", "oxi-webview", "lib/libtdjson.so", "lib/libquill_calls.so", "lib/libquillvideo.so",
    *(f"lib/lib{n}.so.{v}" for n, v in FFMPEG.items()), "ffmpeg", "ffprobe",
    "lib/libssl.so.3", "lib/libcrypto.so.3", "share/applications/oxi.desktop",
    "share/icons/hicolor/16x16/apps/oxi.png", "install.sh", "README.txt", *NOTICES,
]  # fmt: skip
WINDOWS = [
    "oxi.exe", "oxi-cli.exe", "oxi-webview.exe", "tdjson.dll", "quill_calls.dll", "quillvideo.dll",
    *(f"{n}-{v}.dll" for n, v in FFMPEG.items()), "ffmpeg.exe", "ffprobe.exe", "README.txt", *NOTICES,
]  # fmt: skip


class PackageSizes(unittest.TestCase):
    def setUp(self):
        temp = tempfile.TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        self.root = Path(temp.name)

    def stage(self, names=LINUX, folder="a", top="oxi-linux-x86_64"):
        pkg = self.root / folder / top
        for name in names:
            self.put(pkg, name, name.encode() * 10)
        return pkg

    def put(self, pkg, name, data):
        path = pkg / name
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_bytes(data)
        return path

    def tar(self, pkg):
        out = pkg.parent / "bundle.tar.gz"
        with tarfile.open(out, "w:gz") as tar:
            tar.add(pkg, pkg.name)
        return out

    def zip(self, pkg):
        out = pkg.parent / "bundle.zip"
        with zipfile.ZipFile(out, "w", zipfile.ZIP_DEFLATED) as packed:
            for path in sorted(p for p in pkg.rglob("*") if p.is_file()):
                packed.write(path, f"{pkg.name}/{path.relative_to(pkg).as_posix()}")
        return out

    def run_tool(self, pkg, archive, *extra, target="linux-x86_64"):
        self.out = pkg.parent / "sizes.json"
        self.md = pkg.parent / "sizes.md"
        errors = io.StringIO()
        args = ["--target", target, "--staging", pkg, "--archive", archive, "--out", self.out, "--markdown", self.md]
        with contextlib.redirect_stderr(errors), contextlib.redirect_stdout(io.StringIO()):
            code = sizes.main([str(a) for a in [*args, *extra]])
        self.errors = errors.getvalue()
        return code

    def report(self, pkg, archive, *extra, **kw):
        self.assertEqual(self.run_tool(pkg, archive, *extra, **kw), 0, self.errors)
        return json.loads(self.out.read_text())

    def refuse(self, pkg, archive, message, *extra, **kw):
        self.assertEqual(self.run_tool(pkg, archive, *extra, **kw), 1)
        self.assertIn(message, self.errors)
        self.assertFalse(self.out.exists() or self.md.exists(), "a failed run left a report")

    def test_totals_match_the_files_and_the_archive(self):
        for names, pack, target in ((LINUX, self.tar, "linux-aarch64"), (WINDOWS, self.zip, "windows-x86_64")):
            with self.subTest(target):
                pkg = self.stage(names, target, f"oxi-{target}")
                archive = pack(pkg)
                report = self.report(pkg, archive, target=target)
                on_disk = sum(p.stat().st_size for p in pkg.rglob("*") if p.is_file())
                self.assertEqual(report["archive"]["bytes"], archive.stat().st_size)
                self.assertEqual((report["staged_bytes"], report["extracted_bytes"]), (on_disk, on_disk))
                self.assertEqual(sum(g["bytes"] for g in report["groups"].values()), on_disk)
                self.assertEqual([f["path"] for f in report["files"]], sorted(names))
                self.assertEqual(report["unknown"], [])

    def test_a_bigger_file_is_the_one_named(self):
        old, new = self.stage(), self.stage(folder="b")
        self.report(old, self.tar(old))
        baseline = self.out
        self.put(new, "lib/libtdjson.so", b"lib/libtdjson.so" * 10 + bytes(5000))
        report = self.report(new, self.tar(new), "--baseline", baseline)
        [change] = report["comparison"]["changes"]
        self.assertEqual((change["path"], change["group"], change["delta"]), ("lib/libtdjson.so", "tdlib", 5000))
        self.assertEqual(report["comparison"]["extracted_delta"], 5000)
        self.assertIn("| `lib/libtdjson.so` | tdlib | changed | 160 | 5,160 | +5,000 |", self.md.read_text())

    def test_added_removed_and_same_size_changes(self):
        old, new = self.stage(), self.stage(folder="b")
        self.put(old, "licenses/old.txt", b"12345")
        self.report(old, self.tar(old))
        baseline = self.out
        self.put(new, "licenses/new.txt", b"123")
        self.put(new, "oxi", b"xxx" * 10)
        changes = self.report(new, self.tar(new), "--baseline", baseline)["comparison"]["changes"]
        self.assertEqual(
            [(c["path"], c["change"], c["delta"]) for c in changes],
            [("licenses/old.txt", "removed", -5), ("licenses/new.txt", "added", 3), ("oxi", "changed", 0)],
        )

    def test_duplicates_and_unknown_files_are_listed(self):
        pkg = self.stage()
        self.put(pkg, "licenses/copy.txt", b"LICENSE" * 10)
        self.put(pkg, "lib/deep/er/surprise.bin", b"?" * 9)
        report = self.report(pkg, self.tar(pkg))
        [same] = report["duplicates"]
        self.assertEqual((same["paths"], same["extra_bytes"]), (["LICENSE", "licenses/copy.txt"], 70))
        self.assertEqual(report["unknown"], ["lib/deep/er/surprise.bin"])
        self.assertEqual(report["groups"]["unknown"]["bytes"], 9)
        self.assertIn("surprise.bin", self.errors)

    def test_links_are_counted_once(self):
        pkg = self.stage()
        plain = self.report(pkg, self.tar(pkg))["extracted_bytes"]
        os.link(pkg / "lib/libtdjson.so", pkg / "lib/libavextra.so.1")
        os.symlink("libssl.so.3", pkg / "lib/libssl.so.4")
        os.symlink("../lib", pkg / "licenses/lib")
        report = self.report(pkg, self.tar(pkg))
        self.assertEqual((report["staged_bytes"], report["extracted_bytes"]), (plain, plain))
        self.assertEqual(report["duplicates"], [])
        kinds = {f["path"]: f["kind"] for f in report["files"]}
        self.assertEqual(kinds["lib/libssl.so.4"], "symlink")
        self.assertEqual(kinds["licenses/lib"], "symlink")
        self.assertIn("hardlink", (kinds["lib/libtdjson.so"], kinds["lib/libavextra.so.1"]))

    def test_a_zip_stores_a_hard_link_twice(self):
        pkg = self.stage(WINDOWS, top="oxi-windows-x86_64")
        os.link(pkg / "oxi.exe", pkg / "licenses/oxi-again")
        report = self.report(pkg, self.zip(pkg), target="windows-x86_64")
        self.assertEqual(report["extracted_bytes"] - report["staged_bytes"], len("oxi.exe") * 10)

    def test_a_symlink_out_of_the_package_fails(self):
        for to in ("missing", "/etc/hosts", "../../outside"):
            with self.subTest(to):
                pkg = self.stage(folder=f"l{len(to)}")
                os.symlink(to, pkg / "lib/link")
                self.refuse(pkg, self.tar(pkg), "leads nowhere")

    def test_missing_inputs_fail(self):
        pkg = self.stage()
        archive = self.tar(pkg)
        self.refuse(pkg, pkg.parent / "none.tar.gz", "missing file")
        self.refuse(pkg.parent / "none", archive, "missing staging folder")
        self.refuse(pkg, archive, "missing file", "--download", self.root / "setup.exe")
        self.refuse(pkg, archive, "missing file", "--symbols", self.root / "symbols.tar.gz")
        self.refuse(pkg, archive, "cannot read baseline", "--baseline", self.root / "old.json")
        empty = self.put(self.root, "empty.tar.gz", b"")
        self.refuse(pkg, empty, "empty file")
        cut = self.put(self.root, "cut.tar.gz", archive.read_bytes()[:-200])
        self.refuse(pkg, cut, "cannot read cut.tar.gz")

    def test_a_package_without_a_part_fails(self):
        pkg = self.stage([n for n in LINUX if n != "lib/libcrypto.so.3"])
        self.refuse(pkg, self.tar(pkg), "lib/libcrypto.so")
        pkg = self.stage(folder="b")
        self.put(pkg, "oxi-webview", b"")
        self.refuse(pkg, self.tar(pkg), "oxi-webview")

    def test_the_archive_must_hold_the_staged_files(self):
        pkg = self.stage()
        archive = self.tar(pkg)
        self.put(pkg, "oxi", b"rebuilt")
        self.put(pkg, "licenses/late.txt", b"late")
        self.refuse(pkg, archive, "different in the archive: oxi")
        self.assertIn("only in the staging folder: licenses/late.txt", self.errors)

    def test_only_like_builds_compare(self):
        pkg = self.stage()
        archive = self.tar(pkg)
        self.report(pkg, archive, "--meta", "profile=release")
        baseline = self.out.rename(self.root / "base.json")
        self.refuse(pkg, archive, "not comparable", "--baseline", baseline, "--meta", "profile=dev")
        self.refuse(pkg, archive, "baseline is for", "--baseline", baseline, target="linux-aarch64")

    def test_symbols_and_downloads_stay_out_of_the_totals(self):
        pkg = self.stage()
        archive = self.tar(pkg)
        plain = self.report(pkg, archive)
        setup, symbols = self.put(self.root, "setup.exe", bytes(77)), self.put(self.root, "sym.tar.gz", bytes(99))
        report = self.report(pkg, archive, "--download", setup, "--symbols", symbols)
        self.assertEqual((report["downloads"][0]["bytes"], report["symbols"][0]["bytes"]), (77, 99))
        for key in ("archive", "extracted_bytes", "groups"):
            self.assertEqual(report[key], plain[key])


if __name__ == "__main__":
    unittest.main()
