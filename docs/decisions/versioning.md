# Versions and release channels

Decided 2026-12-26 (owner), before the first published release. It replaces
the date versions (`YEAR.MONTHDAY.COMMITS`), which said nothing about how
finished a build is and suited only Canary.

Changed 2026-12-29 (owner): there were three channels. Canary was a debug
build, and Beta an optimized build started by hand. The debug build is gone,
and the optimized one is now built from pushes and called Canary. Only
`0.1.0-beta.1` was published as a Beta.

| Channel | Version | Set by |
|---|---|---|
| Canary | `0.1.0-canary.7600` | the commit count, on a push to `main` |
| Stable | `0.1.0` | `version` in `Cargo.toml` |

The tag is the version with a `v` in front. `scripts/release_version.py`
computes versions, and refuses a Stable version that is already released.

## Cargo.toml holds the next version

It names the version being worked towards. After publishing Stable `0.1.0`,
raise it to `0.2.0` (or `0.1.1` for fixes only) in `Cargo.toml` and in the
`oxi` entry of `Cargo.lock`; builds use `--locked`.

## The version is the channel

Nothing else is stamped into a build. `Channel::of` in `src/version.rs` reads
the channel from the suffix, and build.rs refuses a suffix no channel uses.
What each channel is offered (`Channel::offers`, `src/updater/channel.rs`):

- Canary: newer Canaries, never Stable. A Stable build is only offered Stable
  ones, so that update would quietly take the user off Canary.
- Stable: newer Stable releases, from GitHub's latest release.

Changing channel means installing the other build. Canary looks up the newest
tags. Because N is the commit count, a Canary is newer than all before it.

Two kinds of older copies need a hand:

- Debug Canaries, up to `0.1.0-canary.7687`, do update. Their data was in
  `Oxiplane Debug`, so the user signs in again.
- `0.1.0-beta.1` knows no Canaries. It is next offered Stable `0.1.0`, unless
  the user installs a Canary.

## Only the newest ten Canaries are kept

After publishing a Canary, `release.yml` deletes the older ones and their tags
(`release_version.py prune-canaries`; `--dry-run` lists them). That keeps the
tag lookup small and leaves room for Stable in What's New, which reads the
newest 32 releases. It never touches a draft or a Stable release.

## Canary notes list commits

They cover the commits since the previous Canary, so a push straight to `main`
shows up, and so does one that got no Canary of its own because another was
still building. Stable lists merged pull requests, below the curated notes.

## Windows

File versions are four numbers, so `0.1.0-canary.7600` is `0.1.0.7600` and
`0.1.0` is `0.1.0.0`. The product version, the
installer and Settings > Apps show the full version.

## The date versions

`2026.x` is higher than `0.x` in semver, so a copy with a date version would
never be offered an update. None was published, and the one draft is gone:
never release a date version again.
