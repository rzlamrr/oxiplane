"""Offline unit tests for scripts/release-assemble.py (run: python3 -m unittest discover -s scripts -p 'test_release_assemble.py')."""
import argparse
import contextlib
import importlib.util
import io
import json
import os
import tempfile
import unittest
from pathlib import Path

HERE = os.path.dirname(os.path.abspath(__file__))
spec = importlib.util.spec_from_file_location("release_assemble", os.path.join(HERE, "release-assemble.py"))
ra = importlib.util.module_from_spec(spec)
spec.loader.exec_module(ra)


class InstallNotes(unittest.TestCase):
    def test_installers_belong_to_oxiplane(self):
        self.assertNotIn("shinycake", ra.INSTALL)
        self.assertNotIn("macOS", ra.INSTALL)
        self.assertFalse(any("macos" in p["asset"] for p in ra.PACKAGES))
        for script in ("windows-install.ps1", "linux-web-install.sh"):
            self.assertIn(f"https://raw.githubusercontent.com/rzlamrr/oxiplane/main/scripts/{script}", ra.INSTALL)


class Channels(unittest.TestCase):
    SYMBOLS = ("oxi-linux-aarch64-symbols.tar.gz", "oxi-linux-x86_64-symbols.tar.gz", "oxi-windows-x86_64-symbols.zip")

    def build(self, version, extra=(), credentials="none"):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            assets = root / "assets"
            assets.mkdir()
            names = [p["asset"] for p in ra.PACKAGES]
            for name in (*names, "LGPL-SOURCES.txt", "oxi-source-x.tar.xz", *extra):
                (assets / name).write_bytes(b"x")
            changes = root / "changes.md"
            changes.write_text("* A change\n", encoding="utf-8")
            notes = root / "notes.md"
            args = argparse.Namespace(
                assets=str(assets), version=version, repo="rzlamrr/oxiplane",
                changes=str(changes), curated=None, previous_tag=None, credentials=credentials,
                notes_out=str(notes), date=None,
            )
            with contextlib.redirect_stdout(io.StringIO()):
                ra.build(args)
            return json.loads((assets / "latest.json").read_text(encoding="utf-8")), notes.read_text(encoding="utf-8")

    def test_canary_is_named_by_its_version(self):
        latest, notes = self.build("0.1.0-canary.7600")
        self.assertEqual((latest["tag"], latest["channel"]), ("v0.1.0-canary.7600", "canary"))
        self.assertTrue(latest["release_url"].endswith("/tag/v0.1.0-canary.7600"))
        # The one-line installers fetch the site's release, never a Canary.
        self.assertNotIn("linux-web-install.sh", notes)
        self.assertNotIn("Flatpak", notes)

    def test_beta_lists_its_symbols(self):
        latest, notes = self.build("0.1.0-beta.1", self.SYMBOLS)
        self.assertEqual((latest["tag"], latest["channel"]), ("v0.1.0-beta.1", "beta"))
        self.assertEqual([s["asset"] for s in latest["symbols"]], list(self.SYMBOLS))
        self.assertIn("`*-symbols` archives", notes)

    def test_stable_lists_its_symbols(self):
        latest, notes = self.build("0.1.0", self.SYMBOLS)
        self.assertEqual(latest["tag"], "v0.1.0")
        self.assertEqual([s["asset"] for s in latest["symbols"]], list(self.SYMBOLS))
        self.assertIn("`*-symbols` archives", notes)

    def test_canary_has_no_symbols(self):
        latest, notes = self.build("0.1.0-canary.7600")
        self.assertEqual(latest["symbols"], [])
        self.assertNotIn("`*-symbols` archives", notes)

    def test_only_a_credential_free_build_explains_credentials(self):
        heading = "\n\n## Telegram API credentials\n\n**This is a credential-free build.**"
        self.assertIn(heading, self.build("0.1.0")[1])
        notes = self.build("0.1.0", credentials="embedded")[1]
        self.assertNotIn("credentials", notes)
        self.assertNotIn("None", notes)


class DefuseMentions(unittest.TestCase):
    def test_bare_username_becomes_code(self):
        self.assertEqual(
            ra.defuse_mentions("- Inline @gif results download as soon as they arrive."),
            "- Inline `@gif` results download as soon as they arrive.",
        )
        self.assertEqual(ra.defuse_mentions("(@vote, @bing)"), "(`@vote`, `@bing`)")

    def test_leaves_code_emails_and_urls(self):
        for text in (
            "Run `@gif` in the composer",
            "mail idan@example.com",
            "https://t.me/@gif and https://github.com/@x",
            "```\n@gif\n```",
        ):
            self.assertEqual(ra.defuse_mentions(text), text)

    def test_keeps_changelog_credit(self):
        line = "* Inline @gif results load at once by @rzlamrr in https://github.com/rzlamrr/oxiplane/pull/880"
        self.assertEqual(
            ra.defuse_mentions(line),
            "* Inline `@gif` results load at once by @rzlamrr in https://github.com/rzlamrr/oxiplane/pull/880",
        )

        first = "* @rzlamrr made their first contribution in https://github.com/rzlamrr/oxiplane/pull/1"
        self.assertEqual(ra.defuse_mentions(first), first)

    def test_keeps_curated_contributor_credits(self):
        unchanged = (
            "- Shift+Insert pastes (#1614, #1619). Thanks to @pgiacome.",
            "- Feature (#1620). Thanks to @alice, @bob and @carol.",
            "- Feature (#1620). Thanks to @alice, @bob, and @carol.",
            "- Smooth wheel (#1517). Reported by @lowngly in #1507.",
            "- Smooth wheel (#1517). Reported by @lowngly in #1507. Thanks to @tomerbasat10-debug.",
        )
        for line in unchanged:
            self.assertEqual(ra.defuse_mentions(line), line)

        self.assertEqual(
            ra.defuse_mentions("- Inline @gif results (#1614). Thanks to @alice and @bob."),
            "- Inline `@gif` results (#1614). Thanks to @alice and @bob.",
        )


class ChangesSection(unittest.TestCase):
    def test_drops_owner_credit_and_keeps_contributors(self):
        changes = (
            "## What's Changed\n"
            "* Story editor by @rzlamrr in https://github.com/rzlamrr/oxiplane/pull/1532\n"
            "* Add *BSDs support by @twiligion in https://github.com/rzlamrr/oxiplane/pull/1552\n"
            "\n## New Contributors\n"
            "* @twiligion made their first contribution in https://github.com/rzlamrr/oxiplane/pull/1552"
        )
        self.assertEqual(
            ra.changes_section(changes, "v1"),
            "* Story editor in https://github.com/rzlamrr/oxiplane/pull/1532\n"
            "* Add *BSDs support by @twiligion in https://github.com/rzlamrr/oxiplane/pull/1552\n"
            "\n## New Contributors\n"
            "* @twiligion made their first contribution in https://github.com/rzlamrr/oxiplane/pull/1552",
        )


if __name__ == "__main__":
    unittest.main()
