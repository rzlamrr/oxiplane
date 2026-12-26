#!/usr/bin/env python3
"""Oxiplane's version rules (docs/decisions/versioning.md).

    X.Y.Z-canary.COMMITS   every push to main
    X.Y.Z-beta.N           the Nth Beta of X.Y.Z
    X.Y.Z                  Stable

X.Y.Z is `Cargo.toml`'s version: the one being worked towards. The tag is the
version with a `v` in front.

    release_version.py compute stable|beta|canary   this commit's version; every
                                                    release's tag on stdin
    release_version.py channel VERSION              stable, beta or canary
    release_version.py previous VERSION             the tag its changes start from
                                                    (reachable from HEAD), if any
    release_version.py prune-canaries [--dry-run]   delete all but the newest
                                                    Canary releases and their tags
"""
import json
import os
import re
import subprocess
import sys
import tomllib
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
REPO = os.environ.get("GITHUB_REPOSITORY", "rzlamrr/oxiplane")
NUMBER = r"(0|[1-9]\d*)"
VERSION = re.compile(rf"{NUMBER}\.{NUMBER}\.{NUMBER}(?:-(beta|canary)\.{NUMBER})?")
# Semver's order of one X.Y.Z: suffixes by name, then the plain version.
ORDER = {"beta": 0, "canary": 1, "stable": 2}
KEEP_CANARIES = 10


def parse(version: str):
    """(X, Y, Z, channel, N), or None when it is no version of ours."""
    m = VERSION.fullmatch(version)
    if not m:
        return None
    x, y, z, channel, n = m.groups()
    return int(x), int(y), int(z), channel or "stable", int(n or 0)


def of_tag(tag: str):
    return parse(tag[1:]) if tag.startswith("v") else None


def key(parsed):
    x, y, z, channel, n = parsed
    return x, y, z, ORDER[channel], n


def compute(channel: str, base: str, commits: int, tags) -> str:
    """The version to build. `tags` are those of every release, drafts too."""
    core = parse(base)
    if not core or core[3] != "stable":
        raise ValueError(f"Cargo.toml's version must be X.Y.Z, not {base}")
    if channel == "canary":
        return f"{base}-canary.{commits}"
    taken = [p for p in map(of_tag, tags) if p]
    if core in taken:
        raise ValueError(f"v{base} is already released: raise the version in Cargo.toml and Cargo.lock")
    if channel == "stable":
        return base
    betas = [p[4] for p in taken if p[:4] == (*core[:3], "beta")]
    return f"{base}-beta.{max(betas, default=0) + 1}"


def previous(version: str, tags):
    """The newest earlier tag users of this release may come from."""
    this = parse(version)
    channels = {"canary": ("canary",), "beta": ("beta", "stable"), "stable": ("stable",)}[this[3]]
    earlier = [(key(p), t) for t in tags if (p := of_tag(t)) and p[3] in channels and key(p) < key(this)]
    return max(earlier)[1] if earlier else None


def old_canaries(releases, keep=KEEP_CANARIES) -> list:
    """Tags of the published Canaries past the newest `keep`."""
    canaries = [
        (key(p), r["tag_name"]) for r in releases
        if r["draft"] is False and r["prerelease"] is True and (p := of_tag(r["tag_name"])) and p[3] == "canary"
    ]
    return [tag for _, tag in sorted(canaries, reverse=True)[keep:]]


def run(*cmd: str) -> str:
    return subprocess.run(cmd, check=True, capture_output=True, text=True, cwd=ROOT).stdout


def prune_canaries(dry_run: bool) -> int:
    pages = json.loads(run("gh", "api", "--paginate", "--slurp", f"repos/{REPO}/releases?per_page=100"))
    failed = 0
    for tag in old_canaries([release for page in pages for release in page]):
        print(f"{'would delete' if dry_run else 'deleting'} {tag}")
        if dry_run:
            continue
        done = subprocess.run(
            ["gh", "release", "delete", tag, "-R", REPO, "--cleanup-tag", "--yes"], capture_output=True, text=True
        )
        # Two Canaries can finish together and prune the same one.
        if done.returncode and "not found" not in done.stderr.lower():
            print(f"::warning::could not delete {tag}: {done.stderr.strip()}")
            failed = 1
    return failed


def main(argv) -> int:
    match argv:
        case ["compute", ("stable" | "beta" | "canary") as channel]:
            base = tomllib.loads((ROOT / "Cargo.toml").read_text(encoding="utf-8"))["package"]["version"]
            commits = int(run("git", "rev-list", "--count", "HEAD"))
            try:
                print(compute(channel, base, commits, sys.stdin.read().split()))
            except ValueError as error:
                sys.exit(f"::error::{error}")
        case ["channel", version]:
            if not (parsed := parse(version)):
                sys.exit(f"::error::{version} is not X.Y.Z, X.Y.Z-beta.N or X.Y.Z-canary.N")
            print(parsed[3])
        case ["previous", version] if parse(version):
            print(previous(version, run("git", "tag", "--merged", "HEAD").split()) or "")
        case ["prune-canaries"] | ["prune-canaries", "--dry-run"]:
            return prune_canaries(len(argv) == 2)
        case _:
            sys.exit(__doc__)
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
