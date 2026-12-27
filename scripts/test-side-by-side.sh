#!/usr/bin/env bash
# Unit tests for the workers that build the vendored wgpu renderer's pipelines
# (third_party/gpui-renderer-wgpu/src/side_by_side.rs).
#
# The crate's own test target needs fonts from the Zed tree and naga, so the
# std-only module is built standalone with rustc --test; this runs on any host.
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
OUT="$(mktemp -d)"
trap 'rm -rf "$OUT"' EXIT
rustc --edition 2024 --test --crate-name side_by_side -o "$OUT/side_by_side" \
  "$ROOT/third_party/gpui-renderer-wgpu/src/side_by_side.rs"
"$OUT/side_by_side"
