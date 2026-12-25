# Oxiplane name, icon and updates

The app is Oxiplane. It is based on Quill (MIT), so Quill's licence and
copyright notices stay, and About credits Quill and AyuGram.

## Renamed

- Everything the app shows: windows, menus, dialogs, tray, notifications,
  all interface languages, the agent guide, `--version`, crash logs.
- The icon. `assets/icons/oxiplane.svg` and `tray-template.svg` are the
  sources; `tools/app-icons/make_icons.py`, then `make_variants.py`, write
  every other icon file.
- Links: source, notices, releases and update checks go to
  `rzlamrr/oxiplane`.

## Kept on purpose

- **The data folder** (`APP_DIR_NAME`, "Quill") and the names saved in it.
  Renaming it would sign people out and lose their settings. An official
  Quill on the same computer therefore uses the same folder and the same
  running-instance check: the two cannot run side by side.
- `SYSTEM_PROXY_COMMENT`, the Windows start-at-login value, the macOS
  keychain service and the app id `org.shinycake.quill`: they find what
  earlier runs saved.
- The crate, the built file (`quill`), `quill-cli`, the `quill agent`
  command, `QUILL_*` variables and icon file names. The packaging scripts
  depend on them. Rename them together when Oxiplane gets its own packages.
- Emoji packs still download from Quill's release, the only place that has
  them.

## Updates

- Checks ask `rzlamrr/oxiplane` for releases, and a release or package with
  any other address is refused, including a Quill update that was already
  downloaded.
- Quill's signing key is gone (`RELEASE_KEY` is `None`), so nothing can
  install itself, whatever the executable is called. To turn updates on,
  make an Ed25519 key, keep the private half as the release workflow's
  `UPDATE_SIGNING_KEY` and put the public half in `RELEASE_KEY`.
- Before a signing key exists, the release guard accepts only a successful
  GitHub response with no published releases. Drafts are ignored. Signing,
  package selection and verification always require a configured key.
  The unsigned release snapshot is empty because the emoji packs belong
  to Quill. The guard verifies prereleases too, but checks GitHub's latest
  pointer only when a stable signed release has passed verification.
- The `tg:` link handler counts `oxiplane.exe` as ours, next to `quill.exe`.
