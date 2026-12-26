#!/usr/bin/env bash
# Publishes a draft release after checking that every file on it is exactly
# what the release workflow built (docs/decisions/release-secrets.md).
#
#   scripts/release-publish.sh v0.1.0-beta.1 [--check-only]
#
# Anyone with write access can replace a draft's files, and published
# releases are immutable, so a swap made before publishing would stay. The
# check: the draft's files must be exactly the workflow's `oxi-release-<tag>`
# artifact (plus, for Stable, the two Flatpak bundles and their signatures), from a
# release.yml run on main, each with the same SHA-256, each uploaded by
# github-actions; then every file's signature must verify. Owners publish
# Stable and Beta. The Canary job passes RELEASE_RUN_ID to publish its own draft.
set -euo pipefail
TAG=${1:?usage: release-publish.sh <tag> [--check-only]}
VERSION=${TAG#v}
MODE=${2:-}
REPO=${REPO:-rzlamrr/oxiplane}

work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
die() { echo "release-publish: $*" >&2; exit 1; }
sha256() { if command -v sha256sum >/dev/null; then sha256sum "$1"; else shasum -a 256 "$1"; fi | cut -d' ' -f1; }

[[ "$TAG" =~ ^v[0-9]+\.[0-9]+\.[0-9]+(-(beta|canary)\.[0-9]+)?$ ]] || die "unexpected release tag $TAG"
channel=${BASH_REMATCH[2]:-stable}
[ "$(gh release view "$TAG" -R "$REPO" --json isDraft --jq .isDraft)" = true ] || die "$TAG is not a draft"

# The newest artifact of that name made by release.yml on main.
run=${RELEASE_RUN_ID:-}
if [ -z "$run" ]; then
  run=$(gh api "repos/$REPO/actions/artifacts?name=oxi-release-$TAG&per_page=100" \
    --jq '[.artifacts[] | select(.expired | not) | select(.workflow_run.head_branch == "main")] | sort_by(.created_at) | last | .workflow_run.id // empty')
fi
[[ "$run" =~ ^[0-9]+$ ]] || die "no oxi-release-$TAG artifact from a run on main"
run_info=$(gh api "repos/$REPO/actions/runs/$run" --jq '[.path, .head_branch, .head_sha] | @tsv')
IFS=$'\t' read -r path branch commit <<< "$run_info"
[ "$path" = .github/workflows/release.yml ] && [ "$branch" = main ] || die "run $run is not release.yml on main"

gh run download "$run" -R "$REPO" -n "oxi-release-$TAG" -D "$work/release"
[ "$channel" = stable ] && prerelease=false || prerelease=true
[ "$(gh release view "$TAG" -R "$REPO" --json isPrerelease --jq .isPrerelease)" = "$prerelease" ] \
  || die "the draft's pre-release flag does not match the $channel channel"
if [ "$channel" = canary ]; then
  [ "$(gh release view "$TAG" -R "$REPO" --json targetCommitish --jq .targetCommitish)" = "$commit" ] \
    || die "the Canary draft does not point at the run's commit"
fi
if [ "$channel" = stable ]; then
  for name in oxi-flatpak-x86_64 oxi-flatpak-aarch64 oxi-flatpak-signatures; do
    gh run download "$run" -R "$REPO" -n "$name" -D "$work/release/release-out"
  done
fi

expected="$work/expected.txt"
for f in "$work"/release/release-out/*; do
  [ -f "$f" ] && printf '%s sha256:%s github-actions[bot]\n' "$(basename "$f")" "$(sha256 "$f")"
done | sort > "$expected"
id=$(gh api "repos/$REPO/releases" --paginate --jq ".[] | select(.tag_name == \"$TAG\") | .id" | head -n 1)
gh api "repos/$REPO/releases/$id/assets" --paginate \
  --jq '.[] | "\(.name) \(.digest) \(.uploader.login)"' | sort > "$work/actual.txt"

if ! diff -u "$expected" "$work/actual.txt"; then
  die "the draft's files differ from what run $run built (lines above: - built, + on the draft). Do not publish."
fi
echo "release-publish: $(wc -l < "$expected" | tr -d ' ') files match run $run"
# Drafts' files are not public, so check the signatures on the local copies.
for f in "$work"/release/release-out/*; do
  case "$f" in *.sig) continue ;; esac
  python3 -I "$(dirname "$0")/release_verify.py" file "$VERSION" "$f" || die "$(basename "$f") does not match its signature"
done

[ "$MODE" = --check-only ] && exit 0
gh release edit "$TAG" -R "$REPO" --draft=false
gh release view "$TAG" -R "$REPO" --json isDraft,isImmutable,url --jq '"published: draft=\(.isDraft) immutable=\(.isImmutable) \(.url)"' 2>/dev/null \
  || gh release view "$TAG" -R "$REPO" --json isDraft,url --jq '"published: draft=\(.isDraft) \(.url)"'
