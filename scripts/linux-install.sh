#!/usr/bin/env bash
# Install this Oxiplane package for the current user (no root needed).
#   ./install.sh [prefix]     default prefix: ~/.local
# Copies the package to <prefix>/opt/oxi, links <prefix>/bin/oxi, and
# installs the desktop entry and icon. Remove with: ./install.sh --uninstall [prefix]
set -euo pipefail

HERE="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
MODE=install
if [[ "${1:-}" == --uninstall ]]; then MODE=uninstall; shift; fi
PREFIX="${1:-$HOME/.local}"
DEST="$PREFIX/opt/oxi"
APPS="$PREFIX/share/applications"
ICONS="$PREFIX/share/icons/hicolor"

if [[ "$MODE" == uninstall ]]; then
  rm -rf "$DEST"
  rm -f "$PREFIX/bin/oxi" "$APPS/oxi.desktop" "$APPS/id.my.rzlamrr.oxi.desktop" "$ICONS"/*/apps/oxi.png
  echo "Removed Oxiplane from $PREFIX (account data under ~/.local/share is untouched)."
  exit 0
fi

mkdir -p "$PREFIX/opt" "$PREFIX/bin" "$APPS" "$ICONS"
rm -rf "$DEST.new"
cp -a "$HERE" "$DEST.new"
rm -rf "$DEST"
mv "$DEST.new" "$DEST"
ln -sf "$DEST/oxi" "$PREFIX/bin/oxi"
# The entry's own Exec takes links; its "Quit Oxiplane" action passes --quit.
sed -e "s|^Exec=oxi --quit$|Exec=$DEST/oxi --quit|" -e "s|^Exec=oxi %u$|Exec=$DEST/oxi %u|" \
  "$HERE/share/applications/id.my.rzlamrr.oxi.desktop" > "$APPS/id.my.rzlamrr.oxi.desktop"
# Older installs (and a tg:// default chosen with them) used oxi.desktop. The
# window app_id is id.my.rzlamrr.oxi, so the new name is the real entry; keep
# the old name as a hidden alias only where it already existed.
if [ -f "$APPS/oxi.desktop" ]; then
  { cat "$APPS/id.my.rzlamrr.oxi.desktop"; echo "NoDisplay=true"; } > "$APPS/oxi.desktop.new"
  mv "$APPS/oxi.desktop.new" "$APPS/oxi.desktop"
fi
for icon in "$HERE"/share/icons/hicolor/*/apps/oxi.png; do
  size="$(basename "$(dirname "$(dirname "$icon")")")"
  mkdir -p "$ICONS/$size/apps"
  cp "$icon" "$ICONS/$size/apps/oxi.png"
done
command -v update-desktop-database >/dev/null && update-desktop-database "$APPS" || true
# The tg:// scheme handler is NOT claimed here: Oxiplane never becomes the default
# on its own. Users opt in from Settings (or pick it in their desktop settings);
# the .desktop file still advertises x-scheme-handler/tg so it stays selectable.
command -v gtk-update-icon-cache >/dev/null && gtk-update-icon-cache -q -t "$PREFIX/share/icons/hicolor" || true
echo "Installed Oxiplane to $DEST (command: $PREFIX/bin/oxi)."
