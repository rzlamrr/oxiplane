"""Offline unit tests for scripts/release_version.py (run: python3 -m unittest discover -s scripts -p 'test_release_version.py')."""
import importlib.util
import unittest
from pathlib import Path

spec = importlib.util.spec_from_file_location("release_version", Path(__file__).resolve().parent / "release_version.py")
rv = importlib.util.module_from_spec(spec)
spec.loader.exec_module(rv)


class Compute(unittest.TestCase):
    def test_each_channel(self):
        self.assertEqual(rv.compute("canary", "0.1.0", 7600, []), "0.1.0-canary.7600")
        self.assertEqual(rv.compute("beta", "0.1.0", 7600, []), "0.1.0-beta.1")
        self.assertEqual(rv.compute("stable", "0.1.0", 7600, ["v0.1.0-beta.4"]), "0.1.0")

    def test_the_beta_number_counts_up_within_its_version(self):
        tags = ["v0.1.0-beta.9", "v0.1.0-beta.10", "v0.2.0-beta.3", "v0.1.0-canary.99", "v0.0.9", "emoji-sets-v1"]
        self.assertEqual(rv.compute("beta", "0.1.0", 1, tags), "0.1.0-beta.11")

    def test_a_released_version_needs_a_new_number(self):
        for channel in ("beta", "stable"):
            with self.assertRaisesRegex(ValueError, "already released"):
                rv.compute(channel, "0.1.0", 1, ["v0.1.0"])
        self.assertEqual(rv.compute("canary", "0.1.0", 1, ["v0.1.0"]), "0.1.0-canary.1")

    def test_cargo_holds_a_plain_version(self):
        for base in ("0.1.0-beta.1", "0.1", "01.0.0"):
            with self.assertRaisesRegex(ValueError, "must be X.Y.Z"):
                rv.compute("canary", base, 1, [])


class Previous(unittest.TestCase):
    TAGS = ["v0.1.0", "v0.1.0-beta.2", "v0.1.0-beta.10", "v0.1.0-canary.50", "v0.2.0-beta.1", "other"]

    def test_changes_start_at_the_last_release_its_users_had(self):
        for version, want in (
            ("0.2.0", "v0.1.0"),
            ("0.2.0-beta.2", "v0.2.0-beta.1"),
            ("0.2.0-beta.1", "v0.1.0"),
            ("0.1.0-beta.10", "v0.1.0-beta.2"),
            ("0.2.0-canary.60", "v0.1.0-canary.50"),
            ("0.1.0", None),
        ):
            self.assertEqual(rv.previous(version, self.TAGS), want, version)


class OldCanaries(unittest.TestCase):
    @staticmethod
    def release(tag, draft=False, prerelease=True):
        return {"tag_name": tag, "draft": draft, "prerelease": prerelease}

    def test_only_published_canaries_past_the_newest_go(self):
        releases = [self.release(f"v0.1.0-canary.{n}") for n in (98, 101, 99, 100)]
        releases += [
            self.release("v0.0.1-beta.1"),
            self.release("v0.0.1", prerelease=False),
            self.release("v0.0.1-canary.1", draft=True),
            self.release("v0.0.1-canary.2", prerelease=False),
            self.release("canary-v2026.1226.1"),
            self.release("emoji-sets-v1", prerelease=False),
        ]
        self.assertEqual(rv.old_canaries(releases, keep=2), ["v0.1.0-canary.99", "v0.1.0-canary.98"])
        self.assertEqual(rv.old_canaries(releases), [])


if __name__ == "__main__":
    unittest.main()
