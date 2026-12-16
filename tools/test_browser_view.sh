#!/usr/bin/env bash
# A browser on another device (or on this PC) must never get the window's title bar.
#   test_browser_view.sh <DropAir>
set -euo pipefail
export PORT=8792 DROP_AIR_DATA_DIR=$(mktemp -d) DROP_AIR_NO_DISCOVERY=1 DROP_AIR_NO_UPDATE_CHECK=1
"$1" --headless > browser-server.log 2>&1 &
app=$!
trap 'kill $app 2>/dev/null' EXIT
for _ in $(seq 1 40); do curl -sf "http://127.0.0.1:$PORT/api/state" >/dev/null && break; sleep 0.5; done
for url in "http://127.0.0.1:$PORT/" "$(sed -n 2p browser-server.log)"; do
  google-chrome --headless=new --disable-gpu --no-sandbox --virtual-time-budget=9000 --dump-dom "$url" > dom.html 2>/dev/null
  grep -q 'id="winctl" hidden' dom.html
  ! grep -q 'data-frame' <(grep -o '<html[^>]*>' dom.html)
  grep -q 'Ready on your network\|connected\|Selected network unavailable' dom.html
  echo "ok   no window controls for a browser at ${url%%\?*}"
done
