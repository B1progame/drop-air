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

- **Flatpak** (Bazzite, Steam Deck, Fedora Atomic and any system with Flatpak), from Drop Air's signed repository:
  `flatpak install --user https://b1progame.github.io/drop-air/dropair.flatpakref`
  Or open that link with KDE Discover or GNOME Software. Updates arrive through your software store, `flatpak update`, or the button in Drop Air.
- **`DropAir-linux-x86_64-<version>.deb`** (Debian, Ubuntu, Mint, Pop!_OS): `sudo apt install ./DropAir-linux-x86_64-*.deb`.
- **`DropAir-linux-x86_64-<version>.tar.gz`** (any distribution): `tar xzf` it and run `./install.sh`. It installs into `~/.local` and needs no root. It needs WebKitGTK 4.1, GTK 3 and an app-indicator library (Debian and Ubuntu: `sudo apt install libwebkit2gtk-4.1-0 libgtk-3-0 libayatana-appindicator3-1`). `./uninstall.sh` removes it.

**Moving a 2.0.15 or older Flatpak** (installed from a downloaded file) to the repository keeps your settings:

```
flatpak uninstall --user io.github.B1progame.DropAir
flatpak install --user https://b1progame.github.io/drop-air/dropair.flatpakref
```

The window works on Wayland and X11 and has Drop Air's own title bar; `--native-frame` uses your desktop's instead. If the window stays blank or black, start it with `DROP_AIR_SOFTWARE_RENDERING=1`. The menu entry has right-click actions for the window and for a server without one. `DropAir --headless` runs only the server and prints the address to open in any browser (it does this on its own when there is no display). If your firewall is on, allow the Drop Air port on your local network.

## Updates

Drop Air looks for a new version after it starts and every few hours (Settings, Updates; this can be turned off). Each kind of install gets its own file: the Windows installer, the portable ZIP, the tar.gz, the `.deb` (your password is asked by the system) or Flatpak. A download is only installed when its SHA-256 matches, and a failed or cancelled update changes nothing. Portable copies and Flatpak can also install by themselves and apply the update after a restart.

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
