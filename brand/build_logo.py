"""Draws the Drop Air logo (brand/logo.svg): the Wi-Fi symbol that sends off a paper plane.

    python brand/build_logo.py

The plane is a real folded dart: a small 3D model (two wings, a spine fold, a keel) that is
projected and lit, so every facet gets its own honest shade. Everything is static vector
shapes, so it stays clear from 16 px up. Ids and classes are the hooks that the start-up
animation (build_intro.py, build_splash.py) uses.
"""
import math
from pathlib import Path

import numpy as np

OUT = Path(__file__).resolve().parent / "logo.svg"

# ---------------------------------------------------------------- the Wi-Fi symbol
DOT = (170, 350)
BARS = ((62, 25), (108, 27), (154, 29))  # radius, stroke width; quarter arcs from straight up to straight right

# ---------------------------------------------------------------- the paper plane (hand-folded dart, flying up and right)
P = {
    "nose": (448, 70),
    "wl": (236, 170),      # upper wing tip
    "fold": (322, 226),    # where the wing folds into the body
    "tail": (352, 338),    # rear point of the keel
    "flap": (300, 286),    # the small folded flap
    "wr": (392, 250),      # under-wing, peeking out on the right
}
P = {k: (x + 40, y - 30) for k, (x, y) in P.items()}
import numpy as np


def hexc(c):
    return "#%02x%02x%02x" % tuple(c)


def arc(cx, cy, r, a0, a1):
    p0 = (cx + r * math.cos(math.radians(a0)), cy + r * math.sin(math.radians(a0)))
    p1 = (cx + r * math.cos(math.radians(a1)), cy + r * math.sin(math.radians(a1)))
    return f"M{p0[0]:.1f} {p0[1]:.1f}A{r} {r} 0 0 1 {p1[0]:.1f} {p1[1]:.1f}"


# bounding box of the art, to centre it on the tile
xs = [DOT[0] - 22, DOT[0] + BARS[-1][0] + BARS[-1][1] / 2] + [p[0] for p in P.values()]
ys = [DOT[1] + 22, DOT[1] - BARS[-1][0] - BARS[-1][1] / 2] + [p[1] for p in P.values()]
CENTRE = ((min(xs) + max(xs)) / 2, (min(ys) + max(ys)) / 2)
SCALE = min(340 / (max(xs) - min(xs)), 340 / (max(ys) - min(ys)))


def poly(keys):
    return " ".join(f"{P[k][0]:.1f},{P[k][1]:.1f}" for k in keys)


FACETS = [
    ("under", ("nose", "wr", "tail"), ("#2a63e0", "#1b43b3")),
    ("body", ("nose", "fold", "tail"), ("#6bb3ff", "#3c82f0")),
    ("flap", ("fold", "flap", "tail"), ("#2f6be3", "#1d3f9c")),
    ("left", ("nose", "wl", "fold"), ("#ffffff", "#cfe5ff")),
]
plane_faces, defs_faces = [], []
for name, keys, (c0, c1) in FACETS:
    a_, b_ = P[keys[0]], P[keys[-1]]
    defs_faces.append(f'<linearGradient id="f-{name}" gradientUnits="userSpaceOnUse" x1="{a_[0]}" y1="{a_[1]}" x2="{b_[0]}" y2="{b_[1]}"><stop offset="0" stop-color="{c0}"/><stop offset="1" stop-color="{c1}"/></linearGradient>')
    plane_faces.append(f'<polygon id="face-{name}" points="{poly(keys)}" fill="url(#f-{name})" stroke="url(#f-{name})"/>')

def seg(a, b):
    return f"M{P[a][0]} {P[a][1]}L{P[b][0]} {P[b][1]}"

spine = seg("nose", "fold")
edge_top = seg("wl", "nose")
edge_right = seg("nose", "wr")
keel_edge = seg("fold", "tail")
shadow = " ".join(f"{P[k][0] + 22},{P[k][1] + 30}" for k in ("nose", "wl", "fold", "flap", "tail", "wr"))

bars = "\n      ".join(
    f'<path class="bar" pathLength="1" d="{arc(*DOT, r, -90, 0)}" stroke-width="{w}"/>' for r, w in BARS
)
svg = f'''<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 512 512" width="512" height="512" role="img" aria-label="Drop Air">
  <defs>
    <linearGradient id="g-tile" x1="0" y1="0" x2="1" y2="1"><stop offset="0" stop-color="#1c2434"/><stop offset=".6" stop-color="#0e121a"/><stop offset="1" stop-color="#0a0d13"/></linearGradient>
    <radialGradient id="g-sheen" cx=".28" cy=".12" r=".85"><stop offset="0" stop-color="#6f9bff" stop-opacity=".18"/><stop offset=".6" stop-color="#2b4a96" stop-opacity=".04"/><stop offset="1" stop-color="#000" stop-opacity="0"/></radialGradient>
    <linearGradient id="g-rim" x1="0" y1="0" x2="1" y2="1"><stop offset="0" stop-color="#b4d0ff" stop-opacity=".5"/><stop offset=".5" stop-color="#9ec4ff" stop-opacity=".06"/><stop offset="1" stop-color="#3d8bfd" stop-opacity=".6"/></linearGradient>
    <linearGradient id="g-sig" gradientUnits="userSpaceOnUse" x1="{DOT[0] - 30}" y1="{DOT[1] + 30}" x2="{DOT[0] + 170}" y2="{DOT[1] - 170}"><stop offset="0" stop-color="#2f78f2"/><stop offset="1" stop-color="#8fd6ff"/></linearGradient>
    <filter id="soft" x="-30%" y="-30%" width="170%" height="170%"><feGaussianBlur stdDeviation="9"/></filter>
    {chr(10).join("    " + d for d in defs_faces).strip()}
  </defs>
  <g id="tile">
    <rect x="24" y="24" width="464" height="464" rx="112" fill="url(#g-tile)"/>
    <rect x="24" y="24" width="464" height="464" rx="112" fill="url(#g-sheen)"/>
    <rect x="25.5" y="25.5" width="461" height="461" rx="110.5" fill="none" stroke="url(#g-rim)" stroke-width="3"/>
  </g>
  <g id="art" transform="translate(256 256) scale({SCALE:.4f}) translate({-CENTRE[0]:.1f} {-CENTRE[1]:.1f})">
    <g id="wifi">
      <circle id="dot" cx="{DOT[0]}" cy="{DOT[1]}" r="21" fill="#2f78f2"/>
      <g id="bars" fill="none" stroke="url(#g-sig)" stroke-linecap="round" stroke-dasharray="1 2">
      {bars}
      </g>
    </g>
    <g id="plane" stroke-linejoin="round" stroke-width="8">
      <polygon id="shadow" points="{shadow}" fill="#02050c" opacity=".55" filter="url(#soft)"/>
      {chr(10).join("      " + f for f in plane_faces).strip()}
      <g id="folds" fill="none" stroke-linecap="round">
        <path d="{spine}" stroke="#1e48b8" stroke-opacity=".35" stroke-width="2.4"/>
        <path d="{keel_edge}" stroke="#12318a" stroke-opacity=".45" stroke-width="2"/>
        <path d="{edge_top}" stroke="#ffffff" stroke-opacity=".9" stroke-width="2.6"/>
        <path d="{edge_right}" stroke="#e6f2ff" stroke-opacity=".55" stroke-width="2"/>
      </g>
    </g>
  </g>
</svg>
'''
OUT.write_text(svg, encoding="utf-8")
print("wrote", OUT.name, "| art scale", round(SCALE, 3), "| plane tip", tuple(round(x) for x in P["nose"]), "| wing tips", tuple(round(x) for x in P["wl"]), tuple(round(x) for x in P["wr"]))
