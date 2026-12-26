# Oxiplane's Flatpak

`id.my.rzlamrr.oxi.yml` builds the Flatpak. It does not compile
Oxiplane: it unpacks the Linux release tarball for each CPU
(`oxi-linux-<arch>-bundle.tar.gz`, made by `scripts/linux-package.sh`) into
`/app/lib/oxi`, links `/app/bin/oxi` to it, and renames the desktop file and
icons to the app id. The manifest uses the AppStream file alongside it.

Why a repackaged tarball and the reasons for each permission:
[docs/decisions/flatpak.md](../../docs/decisions/flatpak.md).

## Build and run locally (Linux)

Run `bash packaging/flatpak/bump.sh <release-tag>` from the repo root to
select an Oxiplane release before building.

```sh
flatpak remote-add --user --if-not-exists flathub https://dl.flathub.org/repo/flathub.flatpakrepo
flatpak install --user -y flathub org.flatpak.Builder
cd packaging/flatpak
flatpak run org.flatpak.Builder --user --install --force-clean \
  --install-deps-from=flathub build-dir id.my.rzlamrr.oxi.yml
flatpak run id.my.rzlamrr.oxi
```

Lint it:

```sh
flatpak run --command=flatpak-builder-lint org.flatpak.Builder manifest id.my.rzlamrr.oxi.yml
flatpak run --command=flatpak-builder-lint org.flatpak.Builder repo repo   # after a build with --repo=repo
```

CI (`.github/workflows/flatpak.yml`) does all of this for x86_64 and aarch64 on
every pull request that touches these files, on demand, and on every published
release. It also runs `oxi --version` and `ldd` on every binary inside the
sandbox. The build lint skips the screenshot errors listed in
`lint-exceptions.json`, which only a hosted screenshot mirror satisfies;
pull requests also skip the screenshot URL check, because the screenshots are
linked from `main` and a new one exists there only after the merge.

## Oxiplane's own repository

Each release runs `flatpak.yml`, which builds the manifest for both CPUs as
soon as the Linux tarballs exist. `release.yml` then signs
`oxi-linux-<arch>.flatpak` and attaches them to the draft. Publishing asks
the site to rebuild. The Pages job runs
`scripts/site-flatpak-repo.sh`: it imports the latest release's bundles into a
fresh OSTree repo signed with `FLATPAK_GPG_KEY`, and publishes

- `https://oxi.rzlamrr.my.id/flatpak/repo/`, the repo,
- `oxi.flatpakref`, which installs Oxiplane and the GNOME runtime it needs,
- `oxi.flatpakrepo`, which adds the repo only,
- `oxi.gpg`, the public key (also in `quill-repo.gpg` here).

The private key lives outside the repo, in
`~/.config/oxi-release/flatpak-signing.asc` on the owner's Mac. Losing it
means a new key, and every user re-adding the remote. For a release from before
this workflow, run `flatpak.yml` by hand with its tag.

## A new release

Nothing to do: `flatpak.yml` runs `bash packaging/flatpak/bump.sh <tag>` on
the published release before it builds. Run the same command and commit it
when the manifest in the repo should name a newer release, for example before
changing the manifest.
