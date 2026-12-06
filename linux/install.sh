#!/usr/bin/env sh
# Installs Drop Air for the current user (no root needed): ~/.local/bin, the menu entry and the icon.
set -eu
here=$(cd "$(dirname "$0")" && pwd)
bin="${XDG_BIN_HOME:-$HOME/.local/bin}"
share="${XDG_DATA_HOME:-$HOME/.local/share}"
mkdir -p "$bin" "$share/applications" "$share/icons/hicolor/256x256/apps"
install -m 755 "$here/DropAir" "$bin/DropAir"
install -m 644 "$here/drop-air.png" "$share/icons/hicolor/256x256/apps/drop-air.png"
sed "s|DROPAIR_EXEC|$bin/DropAir|" "$here/drop-air.desktop" > "$share/applications/drop-air.desktop"
command -v update-desktop-database >/dev/null 2>&1 && update-desktop-database "$share/applications" >/dev/null 2>&1 || true
echo "Drop Air installed. Start it from your app menu or run: $bin/DropAir"
echo "Needs: libwebkit2gtk-4.1-0 libgtk-3-0 libayatana-appindicator3-1. Drop Air updates itself from its Update button."
