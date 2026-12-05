"""Renders brand/logo.svg to PNGs and the Windows icon.

    python brand/make_icons.py        (needs the Chrome that HyperFrames downloads, or set CHROME)

Writes brand/logo-128|256|512.png, web/logo.png (header, tray and browser tab) and
assets/icon/drop_air_brand.ico (the program icon and the installer icon).
"""
import os
import subprocess
import shutil
from pathlib import Path

from PIL import Image

here = Path(__file__).resolve().parent
root = here.parent
default = Path.home() / ".cache/hyperframes/chrome/chrome-headless-shell"
chrome = Path(os.environ["CHROME"]) if os.environ.get("CHROME") else next(default.rglob("chrome-headless-shell.exe"))

for size in (128, 256, 512):
    page = here / f".render-{size}.html"
    page.write_text(f'<html><body style="margin:0;background:transparent"><img src="{(here / "logo.svg").as_uri()}" width="{size}" height="{size}" style="display:block"></body></html>', encoding="utf-8")
    out = here / f"logo-{size}.png"
    subprocess.run([str(chrome), "--headless", "--disable-gpu", "--hide-scrollbars", "--default-background-color=00000000",
                    f"--screenshot={out}", f"--window-size={size},{size}", page.as_uri()], check=True, capture_output=True, timeout=60)
    page.unlink()
shutil.copyfile(here / "logo-128.png", root / "web/logo.png")

big = Image.open(here / "logo-512.png").convert("RGBA")
icon = root / "assets/icon/drop_air_brand.ico"
big.save(icon, sizes=[(16, 16), (24, 24), (32, 32), (48, 48), (64, 64), (128, 128), (256, 256)])
print("wrote logo PNGs, web/logo.png and", icon.name, icon.stat().st_size, "bytes")
