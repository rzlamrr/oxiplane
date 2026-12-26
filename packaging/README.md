# Packaging

Oxiplane packages target Windows and Linux. The recipes below build from
Oxiplane releases.

| Folder | What it is |
|---|---|
| `chocolatey/` | `make-package.py`, which writes the Chocolatey package for a release |
| `windows/` | `oxi.iss`, the Inno Setup script for `oxi-windows-x86_64-setup.exe` |
| `aur/` | `make-pkgbuild.py`, which writes the Arch User Repository package `oxi-bin` for a release |
| `flatpak/` | The Flatpak manifest; CI builds it for every release and the site serves it as Oxiplane's own Flatpak repo |

## One-time setup

These publish to places outside this repository, so they are done once by
hand. After that every channel follows new releases by itself.

1. **Flatpak.** Oxiplane has its own Flatpak repo on the site. Add the signing key, kept outside the repo, as the
   `FLATPAK_GPG_KEY` secret: `gh secret set FLATPAK_GPG_KEY -R rzlamrr/oxiplane
   < ~/.config/oxi-release/flatpak-signing.asc`. See `flatpak/README.md`.

2. **Chocolatey.** Sign up at community.chocolatey.org, copy the API key
   from the account page and add it as the `CHOCO_API_KEY` secret of this
   repository. `chocolatey.yml` then pushes every stable release; run it by
   hand with `push` checked for the current one. Chocolatey's moderators
   review each version before it is listed.

3. **AUR.** Sign up at aur.archlinux.org and add the public key
   `~/.config/oxi-release/aur_ed25519.pub` under My Account > SSH Public
   Key. Add the private key as the `AUR_SSH_KEY` secret: `gh secret set
   AUR_SSH_KEY -R rzlamrr/oxiplane < ~/.config/oxi-release/aur_ed25519`.
   Then run `aur.yml` by hand with `push` checked: the first push creates
   `oxi-bin`, and every stable release after that updates it.

Windows package managers: Chocolatey only, by the owner's decision of
3 November 2026. Oxiplane is not offered on winget or Scoop.
