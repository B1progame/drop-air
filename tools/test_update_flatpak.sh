#!/usr/bin/env bash
# A real Flatpak update through the portal, started from inside the app.
#   test_update_flatpak.sh <ostree repo> <flatpak-builder build dir> <public key> <gpg key id>
set -uo pipefail
if [ -z "${IN_SESSION:-}" ]; then exec env IN_SESSION=1 dbus-run-session -- bash "$0" "$@"; fi
repo=$1 build=$2 key=$3 keyid=$4 id=io.github.B1progame.DropAir port=8793 failed=0
check() { if eval "$2"; then echo "ok   $1"; else echo "FAIL $1"; failed=1; fi; }
work=$(mktemp -d)
cp -a "$repo" "$work/repo"; cp -a "$build" "$work/build"
flatpak uninstall --user -y "$id" >/dev/null 2>&1
flatpak remote-delete --user --force dropair-test >/dev/null 2>&1
flatpak remote-add --user --gpg-import="$key" dropair-test "file://$work/repo"
flatpak install --user -y dropair-test "$id"
before=$(flatpak info --user --show-commit "$id")

data="$HOME/.var/app/$id/data/DropAir"
mkdir -p "$data"
echo '{"device_name":"Keep me","auto_update_check":false}' > "$data/settings.json"
echo $port > "$data/preferred-port"

# publish a newer build
echo newer > "$work/build/files/share/dropair-test-marker"
flatpak build-export --gpg-sign="$keyid" "$work/repo" "$work/build"
flatpak permission-set flatpak updates "$id" yes

python3 "$(dirname "$0")/fake_releases.py" 8773 & fake=$!
flatpak run --env=DROP_AIR_NO_DISCOVERY=1 --env=DROP_AIR_RELEASES_URL=http://127.0.0.1:8773/releases "$id" --headless > flatpak-update.log 2>&1 &
api() { curl -sf -H "Host: 127.0.0.1:$port" "$@"; }
field() { python3 -c "import sys,json;print(json.load(sys.stdin).get('$1'))"; }
for _ in $(seq 1 60); do api "http://127.0.0.1:$port/api/state" >/dev/null && break; sleep 1; done
info=$(api "http://127.0.0.1:$port/api/admin/update?force=1"); echo "$info"
check "the app knows it is a Flatpak" '[ "$(echo "$info" | field install_type)" = flatpak ]'
api -X POST "http://127.0.0.1:$port/api/admin/update" >/dev/null
for _ in $(seq 1 120); do
  status=$(api "http://127.0.0.1:$port/api/admin/update/status"); [ "$(echo "$status" | field running)" = False ] && break; sleep 1
done
echo "$status"
check "the update is reported as installed" '[ "$(echo "$status" | field phase)" = ready ]'
after=$(flatpak info --user --show-commit "$id")
check "Flatpak really deployed the new commit" '[ -n "$after" ] && [ "$before" != "$after" ]'
api -X POST "http://127.0.0.1:$port/api/admin/update/restart" >/dev/null
sleep 12
status=$(api "http://127.0.0.1:$port/api/admin/update/status"); echo "after restart: $status"
check "the new instance is running" '[ "$(echo "$status" | field phase)" = "" ]'
check "settings survived" 'grep -q "Keep me" "$data/settings.json"'
api -X POST "http://127.0.0.1:$port/api/admin/quit" >/dev/null; sleep 2

# nothing newer in the repository: must not claim success
flatpak run --env=DROP_AIR_NO_DISCOVERY=1 --env=DROP_AIR_RELEASES_URL=http://127.0.0.1:8773/releases --env=DROP_AIR_DOWNLOAD_DIR="$HOME/Downloads" "$id" --headless >> flatpak-update.log 2>&1 &
for _ in $(seq 1 60); do api "http://127.0.0.1:$port/api/state" >/dev/null && break; sleep 1; done
api -X POST "http://127.0.0.1:$port/api/admin/update" >/dev/null
for _ in $(seq 1 120); do
  status=$(api "http://127.0.0.1:$port/api/admin/update/status"); [ "$(echo "$status" | field running)" = False ] && break; sleep 1
done
echo "$status"
check "without a newer commit it offers the file, not success" '[ "$(echo "$status" | field phase)" = manual ]'
api -X POST "http://127.0.0.1:$port/api/admin/quit" >/dev/null; sleep 2

kill $fake
flatpak uninstall --user -y "$id" >/dev/null
flatpak remote-delete --user --force dropair-test >/dev/null 2>&1
cat flatpak-update.log
exit $failed
