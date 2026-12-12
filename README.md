<p align="center">
  <img src="brand/logo-256.png" alt="Drop Air" width="128" height="128">
</p>

<h1 align="center">Drop Air</h1>

<p align="center">
  Send files and text between your Windows or Linux PC and any phone, tablet or computer on your Wi-Fi.<br>
  No cloud. No account. Nothing to install on the phone.
</p>

<p align="center">
  <a href="https://github.com/B1progame/drop-air/releases"><img alt="Download" src="https://img.shields.io/badge/Download-Releases-3d8bfd?style=flat-square&labelColor=121316"></a>
  <img alt="Rust" src="https://img.shields.io/badge/Rust-2.x-7cc8ff?style=flat-square&labelColor=121316">
  <img alt="Windows 10 and 11" src="https://img.shields.io/badge/Windows-10%20%7C%2011-7cc8ff?style=flat-square&labelColor=121316">
  <img alt="Linux x86-64" src="https://img.shields.io/badge/Linux-x86--64-7cc8ff?style=flat-square&labelColor=121316">
  <img alt="About 9 MB installed" src="https://img.shields.io/badge/Installed-about%209%20MB-7cc8ff?style=flat-square&labelColor=121316">
</p>

<p align="center">
  <img src="docs/startup.gif" alt="Drop Air start-up animation" width="640">
</p>

<p align="center">
  <img src="docs/ui-dark.png" alt="Drop Air on the PC, dark theme" width="860">
</p>

<p align="center">
  <img src="docs/ui-light.png" alt="Light theme" width="560">
  &nbsp;
  <img src="docs/ui-phone.png" alt="The same page on a phone" width="190">
</p>

> **The Python edition (1.x) is final and no longer updated.** All new features and fixes go into the Rust edition (2.x). To switch, open Drop Air and press **Switch to Rust**, or run the latest `DropAir-Setup-2.x.exe` from [Releases](https://github.com/B1progame/drop-air/releases). Your settings stay.

## How it works

1. **Start Drop Air** on your PC. It sits in the tray and shows a QR code.
2. **Scan the QR code** with your phone. The page opens in the browser; there is no app to install.
3. **Drop, paste or pick** files and text on either side. They show up on the other device at once.

## Highlights

- **Send to** one device, several, or everyone. Your choice is remembered until you change it.
- **Nearby devices** appear around your PC. Drop files straight onto one, and watch them fly there.
- **Receive and Sent by you** are separate lists, with picture previews.
- **Live speed and time left** while sending. Downloads can resume. Up to four uploads run at once.
- **Other Drop Air PCs** on your Wi-Fi can be found and sent to. Approve once, or choose **Always allow**.
- **Host controls**: see each device's system, browser and address, and remove any device.
- **Phone friendly**: a paste box for pictures and text, and a layout built for one hand.
- **Dark and light theme**, an optional access code, and automatic clean-up of old files.
- **Light on your PC**: closing the window frees its memory. After 10 minutes in the tray (you can change this), sharing turns off and old links stop working. Opening Drop Air turns it back on at once with a new QR code.

## Numbers

Measured on one Windows PC, sending a 1 GB file through the PC's network adapter. Over real Wi-Fi your router is usually the limit, so expect smaller gains there.

| | Drop Air 1.6.16 | Python 1.7 | Rust 2.x |
|---|---|---|---|
| Upload | 142 MB/s | 166 MB/s | **457 MB/s** |
| Download | 321 MB/s | 783 MB/s | 752 MB/s |
| Installed size | about 450 MB | about 36 MB | **about 9 MB** |
| Memory, window open | 143 MB | 195 MB | **96 MB** |
| Memory, hidden in the tray | 135 MB | 45 MB | **4 MB** |

## Download

| Edition | Installer | Updates |
|---|---|---|
| **Rust 2.x** (recommended) | `DropAir-Setup-2.x.exe`, or a portable ZIP | Yes |
| Python 1.7.5 (final) | `DropAir-Setup-1.7.5.exe` | No |

Both need Windows 10 or 11 (64-bit) with Microsoft Edge WebView2, which Windows 11 includes. The installers are not code-signed, so Windows may show a warning.

<p align="center">
  <img src="docs/installer-welcome.png" alt="The Drop Air installer" width="460">
</p>

### Linux

Pick one of the two files from the release:

- **`DropAir-linux-x86_64-<version>.deb`** (Debian, Ubuntu, Mint, Pop!_OS): double-click it, or `sudo apt install ./DropAir-linux-x86_64-*.deb`. It adds Drop Air to your app menu and installs the libraries it needs.
- **`DropAir-linux-x86_64-<version>.flatpak`** (Bazzite, Steam Deck, Fedora Atomic, and any system with Flatpak): install it for your user with
  `flatpak install --user ./DropAir-linux-x86_64-*.flatpak`. Do not double-click it in the software store: that tries a system-wide install and fails with "ConfigureRemote not allowed for user".
- **`DropAir-linux-x86_64-<version>.tar.gz`** (any distribution): `tar xzf` it and run `./install.sh`. It installs for your user into `~/.local`, with a menu entry, and needs no root. It needs WebKitGTK, GTK 3 and an app-indicator library (on Debian and Ubuntu: `sudo apt install libwebkit2gtk-4.1-0 libgtk-3-0 libayatana-appindicator3-1`). `./uninstall.sh` removes it.

The menu entry has right-click actions: **Open Drop Air window** and **Start server only (no window)**. From a terminal, `DropAir --headless` runs only the server and prints the address to open in any browser (it does this on its own when there is no display, for example over SSH), and `DropAir --window` forces the window.

For portable Linux installs, the Update button downloads the new version, checks its checksum, replaces the program and restarts it. A `.deb` install asks for your password through the system dialog (pkexec). Flatpak installations are managed by Flatpak, not by the application's executable updater. The in-app update button downloads a verified `.flatpak` bundle to Downloads and leaves Drop Air running. Close it before installing the bundle with `flatpak install --user --reinstall ./DropAir-linux-x86_64-<version>.flatpak` (use `--system` for system installs). If you installed from a configured Flatpak repository, prefer Discover or `flatpak update io.github.B1progame.DropAir`. No app data needs to be removed. If your firewall is on, allow the Drop Air port on your local network (for example `sudo ufw allow from 192.168.0.0/16`).

If Windows Firewall asks, allow Drop Air on **private** networks. Each PC picks its own random port (20000 to 48999) on first start and keeps it. Set the `PORT` environment variable to choose one yourself.

## Good to know

- **Folders** are zipped on the sending side and travel as one `.zip` with the folder structure inside. After you save it on the receiving PC, Drop Air asks whether to unpack it. A phone's or another PC's browser just gets the `.zip`.
- **Use it on networks you trust.** Traffic is plain HTTP. Links carry a session key that changes every 5 minutes and on every start, and you can add an access code in Settings. The code is part of the QR link, so it keeps out people who do not have the link, not people who can scan your QR code.
- **A private send is hidden, not encrypted.** Other devices do not see it in their lists.
- **Host controls only work on the host PC**, and not from other websites open in its browser.
- **Shared files and text are deleted** when Drop Air quits, and by default after 10 minutes. Data lives in `%LOCALAPPDATA%\DropAir` on Windows and `~/.local/share/DropAir` on Linux (or `data\` next to the program in the portable ZIP).

## Build from source

```powershell
# Rust edition (needs Rust and Inno Setup)
.\build.ps1 -Edition rust

# Python edition (final, for reference)
python -m venv .venv
.\build.ps1 -Edition python
```

Run without building: `cargo run --release` in `rust\`, or `python desktop_app.py` after `pip install -r requirements.txt`.

Tests: `python tools\test_api.py rust <DropAir.exe>`, `tools\test_peers.py`, `tools\test_tray.py` and `tools\test_self_delete.py`.

```
web\             the interface, shared by both editions
rust\            Rust server, tray app and window
app.py           Python server, same HTTP API
desktop_app.py   Python tray app and window
installer\       Inno Setup script and the wizard artwork
brand\           logo (SVG), the start-up film (HyperFrames) and the scripts that draw them
docs\            README images
tools\           end-to-end tests
```

Environment variables: `PORT`, `DROP_AIR_DATA_DIR`, `DROP_AIR_CODE`, `DROP_AIR_AUTO_CLEANUP_MINUTES`, `DROP_AIR_AUTO_CLEANUP_DAYS`, `DROP_AIR_AUTO_CLEANUP_MAX_FILES`, `DROP_AIR_MAX_UPLOAD_GB`, `DROP_AIR_TEXT_TTL_MINUTES`, `DROP_AIR_SESSION_TTL_SECONDS`.

## Brand

`brand/logo.svg` is the logo as a vector: a Wi-Fi symbol that sends off a folded paper plane. `brand/dropair-startup.mp4` is the start-up film, built with [HyperFrames](https://hyperframes.heygen.com): open `brand/startup` in it to edit. The same sequence runs live inside the app when it starts.
