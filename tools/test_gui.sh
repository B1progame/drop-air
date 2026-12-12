#!/usr/bin/env bash
# Runs the app's window self test on a real X11 or Wayland server.
#   test_gui.sh x11|wayland <label> <command that starts Drop Air...>
# The command must pass DROP_AIR_UI_SELFTEST=1 on to the app.
set -uo pipefail
mode=$1 label=$2; shift 2
log="gui-$label.log"
if [ "$mode" = x11 ]; then
  dbus-run-session -- xvfb-run -a -s "-screen 0 1600x1000x24" bash -c 'openbox >/dev/null 2>&1 & sleep 2; exec timeout 240 "$@"' x "$@" > "$log" 2>&1
  status=$?
else
  export XDG_RUNTIME_DIR=${XDG_RUNTIME_DIR:-/tmp/xdg-test}
  mkdir -p "$XDG_RUNTIME_DIR"; chmod 700 "$XDG_RUNTIME_DIR"
  weston --backend=headless --socket="wl-$label" --width=1600 --height=1000 --idle-time=0 > "weston-$label.log" 2>&1 &
  weston=$!
  for _ in $(seq 1 50); do [ -S "$XDG_RUNTIME_DIR/wl-$label" ] && break; sleep 0.2; done
  env -u DISPLAY WAYLAND_DISPLAY="wl-$label" GDK_BACKEND=wayland dbus-run-session -- timeout 240 "$@" > "$log" 2>&1
  status=$?
  kill "$weston" 2>/dev/null
fi
echo "== $label (exit $status)"; cat "$log"
[ "$status" = 0 ] && grep -q "^selftest passed: 4 window cycles" "$log" && ! grep -q "^selftest FAIL" "$log"
