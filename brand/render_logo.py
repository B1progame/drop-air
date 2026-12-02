"""Renders brand/logo.svg to transparent PNGs with headless Chrome.

    python brand/render_logo.py        (needs the Chrome that HyperFrames downloads, or set CHROME)
"""
import os
import subprocess
import sys
from pathlib import Path

here = Path(__file__).resolve().parent
default = Path.home() / ".cache/hyperframes/chrome/chrome-headless-shell"
chrome = Path(os.environ["CHROME"]) if os.environ.get("CHROME") else next(default.rglob("chrome-headless-shell.exe"))
for size in (128, 256, 512):
    page = here / f".render-{size}.html"
    page.write_text(f'<html><body style="margin:0;background:transparent"><img src="{(here / "logo.svg").as_uri()}" width="{size}" height="{size}" style="display:block"></body></html>', encoding="utf-8")
    out = here / f"logo-{size}.png"
    subprocess.run([str(chrome), "--headless", "--disable-gpu", "--hide-scrollbars", "--default-background-color=00000000",
                    f"--screenshot={out}", f"--window-size={size},{size}", page.as_uri()], check=True, capture_output=True, timeout=60)
    page.unlink()
    print("wrote", out.name, out.stat().st_size, "bytes")
