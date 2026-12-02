"""Draws the installer artwork from brand/logo-512.png.

    python installer/make_wizard_images.py
"""
from pathlib import Path

from PIL import Image, ImageDraw, ImageFilter, ImageFont

here = Path(__file__).resolve().parent
logo = Image.open(here.parent / "brand/logo-512.png").convert("RGBA")
FONT = Path("C:/Windows/Fonts")


def font(name, size):
    try:
        return ImageFont.truetype(str(FONT / name), size)
    except OSError:
        return ImageFont.load_default()


def large(scale):
    """The tall panel on the welcome and finish pages (164 x 314 at 100%)."""
    w, h = 164 * scale, 314 * scale
    top, bottom = (22, 26, 34), (9, 11, 15)
    panel = Image.new("RGB", (w, h))
    pixels = panel.load()
    for y in range(h):
        mix = y / (h - 1)
        row = tuple(round(top[i] + (bottom[i] - top[i]) * mix) for i in range(3))
        for x in range(w):
            pixels[x, y] = row
    # one soft blue glow behind the mark, nothing else
    glow = Image.new("RGBA", (w, h), (0, 0, 0, 0))
    ImageDraw.Draw(glow).ellipse((w * .1, h * .06, w * .9, h * .06 + w * .8), fill=(47, 126, 245, 70))
    panel = Image.alpha_composite(panel.convert("RGBA"), glow.filter(ImageFilter.GaussianBlur(w * .16)))
    mark = logo.resize((int(w * .72), int(w * .72)), Image.LANCZOS)
    panel.alpha_composite(mark, ((w - mark.width) // 2, int(h * .11)))
    draw = ImageDraw.Draw(panel)
    name_font, small_font = font("segoeuib.ttf", int(21 * scale)), font("segoeui.ttf", int(10.5 * scale))
    y = int(h * .11 + mark.height + 18 * scale)
    draw.text((w / 2, y), "Drop Air", font=name_font, fill=(240, 242, 246), anchor="mt")
    for index, line in enumerate(("Share files across", "your Wi-Fi. No cloud.")):
        draw.text((w / 2, y + 34 * scale + index * 15 * scale), line, font=small_font, fill=(155, 163, 177), anchor="mt")
    return panel.convert("RGB")


def small(scale):
    """The little mark in the header of the other pages (55 x 55 at 100%)."""
    size = 55 * scale
    tile = Image.new("RGB", (size, size), (18, 19, 22))
    mark = logo.resize((int(size * .86), int(size * .86)), Image.LANCZOS)
    tile = tile.convert("RGBA")
    tile.alpha_composite(mark, ((size - mark.width) // 2, (size - mark.height) // 2))
    return tile.convert("RGB")


for scale, suffix in ((1, ""), (1.5, "-150"), (2, "-200")):
    big = large(2).resize((int(164 * scale), int(314 * scale)), Image.LANCZOS)
    big.save(here / f"wizard-large{suffix}.png", optimize=True)
    little = small(4).resize((int(55 * scale), int(55 * scale)), Image.LANCZOS)
    little.save(here / f"wizard-small{suffix}.png", optimize=True)
print("wrote", *sorted(p.name for p in here.glob("wizard-*.png")))
