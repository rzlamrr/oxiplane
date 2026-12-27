#!/usr/bin/env bash
# Takes the README and website screenshots from the real app, offline, with
# invented chats and generated art (the `ready-showcase` demo). Headless Linux:
# needs Xvfb, ImageMagick and a Vulkan driver (see .claude/skills/quill-run).
#
#   cargo build --features demo-capture --locked --bin oxi
#   scripts/readme-shots.sh OUT_DIR [NAME...]
#
# Writes 2398x1542 PNGs (a 1200x772 window at 2x). The committed copies are
# 2000x1286: WebP in docs/screenshots/readme, PNG in docs/screenshots/flatpak.
# Install a common Linux interface font (fonts-noto-core) so that the text does
# not fall back to DejaVu Sans.
set -euo pipefail

if [[ $# -lt 1 ]]; then
  echo "usage: $0 OUT_DIR [NAME...]" >&2
  exit 2
fi
out=$1
shift
bin=${OXI_BIN:-target/debug/oxi}
display=${SHOT_DISPLAY:-:97}
mkdir -p "$out"
work=$(mktemp -d)
app=
# The mouse starts in the middle of the display. Twice the window's width keeps
# it off the window, so nothing is drawn as hovered.
Xvfb "$display" -screen 0 4900x1544x24 >/dev/null 2>&1 &
xvfb=$!
cleanup() {
  [[ -z "$app" ]] || kill "$app" 2>/dev/null || true
  kill "$xvfb" 2>/dev/null || true
  rm -rf "$work"
}
trap cleanup EXIT
sleep 1

# shot NAME THEME KIND [VAR=VALUE...]
shot() {
  local name=$1 theme=$2 kind=$3 ready
  shift 3
  if [[ ${#only[@]} -gt 0 && " ${only[*]} " != *" $name "* ]]; then
    return
  fi
  ready="$work/.oxi-ready-$kind"
  rm -f "$ready"
  env DISPLAY="$display" GPUI_X11_SCALE_FACTOR=2 QUILL_REDUCED_MOTION=1 \
    OXI_DEMO_WINDOW_SIZE=1200x772 OXI_DEMO_WINDOW_ORIGIN=0,0 \
    OXI_DEMO_HIDE_STATUS=1 OXI_DEMO_LINGER_MS=60000 \
    OXI_DEMO_THEME="$theme" "$@" \
    "$bin" --screenshot-demo "$kind" "$work" >"$work/$name.log" 2>&1 &
  app=$!
  for _ in $(seq 1 120); do
    [[ -f "$ready" ]] && break
    sleep 1
  done
  if [[ ! -f "$ready" ]]; then
    echo "$name: the app did not get ready" >&2
    tail -n 20 "$work/$name.log" >&2
    exit 1
  fi
  sleep 4
  # Without a window manager the window's left border is 2 black pixels.
  DISPLAY="$display" import -window root -crop 2398x1542+2+0 +repage "$out/$name.png"
  kill "$app"
  wait "$app" 2>/dev/null || true
  app=
  echo "$out/$name.png"
}

only=("$@")
shot chat-dark dark ready-showcase OXI_DEMO_SHOWCASE=chat
shot channel-light light ready-showcase OXI_DEMO_SHOWCASE=channel
shot reactions-light light ready-showcase OXI_DEMO_SHOWCASE=reactions
shot viewer-dark dark ready-showcase OXI_DEMO_SHOWCASE=viewer OXI_DEMO_CAPTURE="$work"
shot look-dark dark ready-showcase OXI_DEMO_SHOWCASE=look
shot chat-light light ready-showcase OXI_DEMO_SHOWCASE=chat
shot poll-dark dark ready-showcase OXI_DEMO_SHOWCASE=poll
shot appearance-dark dark ready-showcase OXI_DEMO_SHOWCASE=appearance
shot oxi-dark dark ready-showcase OXI_DEMO_SHOWCASE=oxi
shot filters-dark dark ready-message-filters OXI_DEMO_FILTERS=settings
