#!/usr/bin/env bash
# Moves a real older bundle install to the new bundle and checks nothing is lost.
#   test_flatpak_migration.sh <old.flatpak> <new.flatpak> <new version>
set -uo pipefail
if [ -z "${IN_SESSION:-}" ]; then exec env IN_SESSION=1 dbus-run-session -- bash "$0" "$@"; fi
old=$1 new=$2 version=$3 id=io.github.B1progame.DropAir port=8794 failed=0
# the old version is part of the bundle's file name
previous=$(basename "$old" .flatpak); previous=${previous##*-}
check() { if eval "$2"; then echo "ok   $1"; else echo "FAIL $1"; failed=1; fi; }
api() { curl -sf -H "Host: 127.0.0.1:$port" "$@"; }
run() {
  flatpak run --env=PORT=$port --env=DROP_AIR_NO_DISCOVERY=1 --env=DROP_AIR_NO_UPDATE_CHECK=1 "$id" --headless > migrate.log 2>&1 &
  for _ in $(seq 1 60); do api "http://127.0.0.1:$port/api/state" >/dev/null && break; sleep 1; done
}
stop() { api -X POST "http://127.0.0.1:$port/api/admin/quit" >/dev/null; sleep 3; }
flatpak uninstall --user -y --delete-data "$id" >/dev/null 2>&1
flatpak install --user -y "$old"
run
api -X POST -H "Content-Type: application/json" -d '{"device_name":"Migrated PC","max_upload_gb":50}' "http://127.0.0.1:$port/api/settings" >/dev/null
check "$previous runs" 'api "http://127.0.0.1:$port/api/state" | grep -q "\"version\":\"$previous\""'
stop

# the documented way: remove the app (its data stays), install the new one
flatpak uninstall --user -y "$id"
flatpak install --user -y "$new"
run
state=$(api "http://127.0.0.1:$port/api/state")
check "the new version runs" 'echo "$state" | grep -q "\"version\":\"$version\""'
check "device name kept" 'echo "$state" | grep -q "Migrated PC"'
check "largest file setting kept" 'echo "$state" | grep -q "50 GB"'
stop
check "the install follows the update repository" 'flatpak remotes --user --columns=name,url | grep -q "b1progame.github.io/drop-air/repo"'
flatpak remotes --user --columns=name,url
flatpak uninstall --user -y "$id" >/dev/null
exit $failed
