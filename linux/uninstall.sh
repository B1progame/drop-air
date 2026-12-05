#!/usr/bin/env sh
set -eu
bin="${XDG_BIN_HOME:-$HOME/.local/bin}"
share="${XDG_DATA_HOME:-$HOME/.local/share}"
rm -f "$bin/DropAir" "$share/applications/drop-air.desktop" "$share/icons/hicolor/256x256/apps/drop-air.png"
echo "Drop Air removed. Your shared data stays in $share/DropAir (delete it if you want)."
