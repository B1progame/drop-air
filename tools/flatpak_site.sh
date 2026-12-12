#!/usr/bin/env bash
# Builds the web folder that serves the Flatpak repository (published with GitHub Pages).
#   flatpak_site.sh <ostree repo> <public key> <out folder> <site url>
set -euo pipefail
repo=$1 key=$2 out=$3 url=${4%/}
id=io.github.B1progame.DropAir
rm -rf "$out"; mkdir -p "$out"
cp -rL "$repo" "$out/repo"
gpg_key=$(base64 -w0 "$key")
cp "$key" "$out/dropair-repo.gpg"
cat > "$out/dropair.flatpakrepo" <<REPO
[Flatpak Repo]
Title=Drop Air
Url=$url/repo/
Homepage=https://github.com/B1progame/drop-air
GPGKey=$gpg_key
REPO
cat > "$out/dropair.flatpakref" <<REF
[Flatpak Ref]
Name=$id
Branch=master
Title=Drop Air
Url=$url/repo/
SuggestRemoteName=dropair
Homepage=https://github.com/B1progame/drop-air
RuntimeRepo=https://dl.flathub.org/repo/flathub.flatpakrepo
IsRuntime=false
GPGKey=$gpg_key
REF
cat > "$out/index.html" <<HTML
<!doctype html><html lang="en"><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1">
<title>Drop Air for Linux</title>
<style>body{font:16px/1.6 system-ui,sans-serif;background:#121316;color:#f0f2f6;max-width:640px;margin:48px auto;padding:0 20px}a{color:#7cc8ff}code{background:#23262d;padding:2px 6px;border-radius:6px;word-break:break-all}</style>
<h1>Drop Air for Linux</h1>
<p><a href="dropair.flatpakref">Install with your software store</a> (KDE Discover, GNOME Software), or:</p>
<p><code>flatpak install --user $url/dropair.flatpakref</code></p>
<p>Updates arrive through <code>flatpak update</code>, your software store, or inside Drop Air.</p>
</html>
HTML
touch "$out/.nojekyll"
