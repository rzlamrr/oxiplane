#!/usr/bin/env bash
# Crash the packaged Linux app on purpose and check that its report gets the
# function names back from the symbols archive, and that the archive belongs to
# these very executables (docs/decisions/compiler-settings.md).
#
#   check-crash-symbols.sh <package dir> <oxi-linux-*-symbols.tar.gz>
#
# Needs readelf and addr2line (binutils), or llvm-symbolizer.
set -euo pipefail

pkg="$(cd "$1" && pwd)"
work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT
mkdir "$work/symbols"
tar -C "$work/symbols" -xzf "$2"
here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"

build_id() { readelf -n "$1" | sed -n 's/.*Build ID: //p'; }

for name in oxi oxi-webview; do
  shipped="$(build_id "$pkg/$name")"
  [ -n "$shipped" ] || { echo "error: $name has no build ID" >&2; exit 1; }
  [ "$shipped" = "$(build_id "$work/symbols/$name.debug")" ] \
    || { echo "error: $name.debug is not from the shipped $name" >&2; exit 1; }
done

for kind in panic native; do
  mkdir "$work/$kind"
  # Dies of the crash, as it should.
  (cd "$work" && ulimit -c 0 && env -u LD_LIBRARY_PATH "$pkg/oxi" --test-crash "$kind" "$work/$kind") >/dev/null 2>&1 || true
  report="$(find "$work/$kind" -type f -name '*.txt')"
  [ -s "$report" ] || { echo "error: no report from the $kind crash" >&2; exit 1; }
  case "$kind" in
    panic) want='oxi::dev_cli::test_crash_panics' ;;
    native) want='oxi::dev_cli::test_crash_faults' ;;
  esac
  python3 -I "$here/symbolicate-crash.py" "$report" "$work/symbols" > "$work/named.txt"
  if ! grep -E '^([0-9]+ |.*\(\+0x)' "$work/named.txt" | grep -qF "$want"; then
    cat "$work/named.txt" >&2
    echo "error: the $kind crash report does not name $want" >&2
    exit 1
  fi
  echo "OK  the $kind crash names $want"
done
