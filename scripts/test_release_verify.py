"""Offline unit tests for scripts/release_verify.py (run: python3 -m unittest discover -s scripts -p 'test_release_verify.py')."""
import io
import os
import sys
import unittest
import urllib.error
from unittest.mock import patch

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import release_verify as rv  # noqa: E402

URL = "https://github.com/rzlamrr/oxiplane/releases/download/v1.2.3/SHA256SUMS.txt.sig"


def http_error(code):
    return urllib.error.HTTPError(URL, code, "error", {}, io.BytesIO())


class Server:
    """Answers each request with the next queued error, then the body."""

    def __init__(self, *errors):
        self.errors = list(errors)
        self.requests = 0

    def __call__(self, req, timeout):
        self.requests += 1
        if self.errors:
            raise self.errors.pop(0)
        return io.BytesIO(b"signature")


class ReleaseGuard(unittest.TestCase):
    def setUp(self):
        self.key = rv.base64.b64encode(bytes(range(32))).decode()
        self.release = dict(tag_name="v1.2.3", draft=False, prerelease=False, assets=[])
        self.start(patch.object(rv, "LEGACY")).read_text.return_value = ""
        self.source = self.start(patch.object(rv.Path, "read_text"))
        self.configure("None")
        self.api = self.start(patch.object(rv, "gh_json"))
        self.start(patch("sys.stdout", new_callable=io.StringIO))

    def start(self, patcher):
        self.addCleanup(patcher.stop)
        return patcher.start()

    def configure(self, value):
        self.source.return_value = f"const RELEASE_KEY: Option<&str> = {value};"

    def audit(self, releases):
        self.api.return_value = releases
        return rv.main(["audit"])

    def test_before_first_release(self):
        for value in ("None", f'Some("{self.key}")'):
            self.configure(value)
            for releases in ([], [dict(self.release, draft=True)]):
                self.api.reset_mock()
                self.assertEqual(self.audit(releases), 0)
                self.api.assert_called_once_with(f"repos/{rv.REPO}/releases?per_page=100")

    def test_key_required_for_every_published_release(self):
        for prerelease in (True, False):
            with self.assertRaisesRegex(SystemExit, "published releases"):
                self.audit([dict(self.release, prerelease=prerelease)])

    def test_strict_commands(self):
        for command in ("file", "check", "pick", "public-key", "legacy"):
            with self.assertRaisesRegex(SystemExit, "no release signing key"):
                rv.main([command])
        self.api.assert_not_called()

    def test_bad_config(self):
        for value in ("", 'Some("AAAA")', 'Some("!")', 'Some("a")'):
            self.configure(value)
            with self.assertRaises(SystemExit):
                self.audit([])

    def test_bad_api_response(self):
        for response in (None, {}, [None], [{}], [dict(self.release, draft="true")], [dict(self.release, draft=True, assets=[None])]):
            with self.assertRaisesRegex(SystemExit, "malformed release list"):
                self.audit(response)
        self.api.side_effect = SystemExit("API unavailable")
        with self.assertRaisesRegex(SystemExit, "API unavailable"):
            self.audit([])

    def signed_release(self, prerelease):
        self.configure(f'Some("{self.key}")')
        return dict(self.release, prerelease=prerelease, assets=[
            dict(name="SHA256SUMS.txt", digest="sha256:" + "a" * 64),
            dict(name="SHA256SUMS.txt.sig", browser_download_url=URL),
        ])

    def test_invalid_signature_including_prerelease(self):
        with patch.object(rv, "fetch", return_value=b"invalid"):
            for prerelease in (True, False):
                self.assertEqual(self.audit([self.signed_release(prerelease)]), 1)
        self.assertEqual(self.api.call_count, 2)

    def test_latest_only_for_verified_stable(self):
        with patch.object(rv, "failures", return_value=[]):
            self.assertEqual(self.audit([self.signed_release(True)]), 0)
            self.api.assert_called_once()
            self.api.side_effect = [[self.signed_release(False)], dict(tag_name="v1.2.2")]
            self.assertEqual(rv.main(["audit"]), 1)
            self.api.assert_called_with(f"repos/{rv.REPO}/releases/latest")

    def test_canary_signature_uses_its_version_and_is_never_picked(self):
        canary = {"tag_name": "v0.1.0-canary.7600", "draft": False, "prerelease": True, "assets": [
            {"name": "f", "digest": "sha256:00"}, {"name": "f.sig", "browser_download_url": "u"}]}
        with patch.object(rv, "fetch", return_value=b"s"), patch.object(rv, "signature_ok", return_value=True) as ok:
            self.assertEqual(rv.failures(b"k", canary), [])
        self.assertEqual(ok.call_args.args[1], "0.1.0-canary.7600")
        self.assertIsNone(rv.pick(b"k", [canary, {**canary, "prerelease": False}]))

    def test_order_and_what_counts_as_stable(self):
        tags = ["v0.1.0-canary.9", "v0.1.0-canary.10", "v0.1.0", "v0.2.0-canary.11"]
        self.assertEqual(sorted(reversed(tags), key=rv.version_key), tags)
        for tag in ("v0.1.0-beta.1", "v0.1.0-rc.1", "0.1.0"):
            self.assertIsNone(rv.version_key(tag))
        releases = [dict(tag_name=t, draft=False, prerelease=False) for t in tags]
        self.assertEqual([r["tag_name"] for r in rv.stable(releases)], ["v0.1.0"])

    def test_legacy_snapshot(self):
        self.configure(f'Some("{self.key}")')
        self.assertEqual(self.audit([self.release]), 1)
        rv.LEGACY.read_text.return_value = "v1.2.3 (release)\n"
        self.assertEqual(self.audit([self.release]), 0)
        self.assertEqual(self.audit([]), 1)


class Fetch(unittest.TestCase):
    def setUp(self):
        self.waits = []

    def fetch(self, server):
        return rv.fetch(URL, open_url=server, wait=self.waits.append)

    def test_server_error_then_success_reads_the_file(self):
        server = Server(http_error(500), urllib.error.URLError("reset"))
        self.assertEqual(self.fetch(server), b"signature")
        self.assertEqual(server.requests, 3)

    def test_lasting_server_error_is_reported(self):
        server = Server(*[http_error(502)] * 10)
        with self.assertRaises(urllib.error.HTTPError):
            self.fetch(server)
        self.assertEqual(server.requests, len(rv.FETCH_WAITS) + 1)

    def test_missing_file_fails_at_once(self):
        server = Server(http_error(404))
        with self.assertRaises(urllib.error.HTTPError):
            self.fetch(server)
        self.assertEqual(server.requests, 1)
        self.assertEqual(self.waits, [])


if __name__ == "__main__":
    unittest.main()
