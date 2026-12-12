#!/usr/bin/env bash
# Moves, resizes, maximizes, closes and reopens the real window with the mouse.
# Run inside an X server with a window manager:  test_drag_x11.sh <DropAir>
set -uo pipefail
program=$1 port=8791 failed=0
export PORT=$port DROP_AIR_DATA_DIR=$(mktemp -d) DROP_AIR_NO_DISCOVERY=1 DROP_AIR_NO_UPDATE_CHECK=1
"$program" > drag.log 2>&1 &
app=$!
trap 'kill $app 2>/dev/null' EXIT
check() { if eval "$2"; then echo "ok   $1"; else echo "FAIL $1"; failed=1; fi; }
for _ in $(seq 1 60); do grep -q "window ready" drag.log && break; sleep 1; done
check "window ready" 'grep -q "window ready" drag.log'
sleep 4
window() { xdotool search --onlyvisible --name '^Drop Air$' 2>/dev/null | head -1; }
geometry() { eval "$(xdotool getwindowgeometry --shell "$(window)")"; }
drag() { # from x y by dx dy
  xdotool mousemove "$1" "$2"; sleep 0.3; xdotool mousedown 1; sleep 0.2
  for i in 1 2 3 4 5 6 7 8; do xdotool mousemove $(($1 + $3 * i / 8)) $(($2 + $4 * i / 8)); sleep 0.08; done
  sleep 0.3; xdotool mouseup 1; sleep 1.5
}
import -window root gui-x11-window.png
geometry; x=$X y=$Y w=$WIDTH h=$HEIGHT
drag $((x + 420)) $((y + 30)) 130 60
geometry; check "dragging the title bar moves the window" "[ $X -ne $x ] && [ $Y -ne $y ]"
x=$X y=$Y w=$WIDTH h=$HEIGHT
drag $((x + w - 2)) $((y + h - 2)) -90 -70
geometry; check "dragging the corner resizes the window" "[ $WIDTH -lt $w ] && [ $HEIGHT -lt $h ]"
w=$WIDTH h=$HEIGHT
drag $((X + 2)) $((Y + HEIGHT / 2)) 50 0
geometry; check "dragging the left edge resizes the window" "[ $WIDTH -lt $w ]"
w=$WIDTH
xdotool mousemove $((X + 420)) $((Y + 30)) click --repeat 2 --delay 120 1; sleep 2
geometry; check "double click maximizes" "[ $WIDTH -ge 1590 ]"
import -window root gui-x11-maximized.png
xdotool mousemove $((X + 420)) $((Y + 30)) click --repeat 2 --delay 120 1; sleep 2
geometry; check "double click restores" "[ $WIDTH -lt 1590 ]"
xdotool mousemove $((X + WIDTH - 28)) $((Y + 27)) click 1; sleep 3
check "close button hides the window" '[ -z "$(window)" ] && kill -0 $app'
curl -sf -X POST -H "Host: 127.0.0.1:$port" "http://127.0.0.1:$port/api/admin/show" >/dev/null; sleep 6
check "the window opens again" '[ -n "$(window)" ]'
cat drag.log
exit $failed
