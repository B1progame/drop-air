"""Draws the Drop Air logo as SVG from measured geometry (640 x 640 box, like the original PNG)."""
import math
import sys
from pathlib import Path

OUT = Path(sys.argv[1])


def circle_through(p1, p2, p3):
    (ax, ay), (bx, by), (cx, cy) = p1, p2, p3
    d = 2 * (ax * (by - cy) + bx * (cy - ay) + cx * (ay - by))
    ux = ((ax**2 + ay**2) * (by - cy) + (bx**2 + by**2) * (cy - ay) + (cx**2 + cy**2) * (ay - by)) / d
    uy = ((ax**2 + ay**2) * (cx - bx) + (bx**2 + by**2) * (ax - cx) + (cx**2 + cy**2) * (bx - ax)) / d
    return ux, uy, math.hypot(ax - ux, ay - uy)


def arc_path(cx, cy, r, a0, a1):
    """Clockwise arc from angle a0 to a1 (degrees, SVG orientation)."""
    p0 = (cx + r * math.cos(math.radians(a0)), cy + r * math.sin(math.radians(a0)))
    p1 = (cx + r * math.cos(math.radians(a1)), cy + r * math.sin(math.radians(a1)))
    large = 1 if (a1 - a0) % 360 > 180 else 0
    return f"M{p0[0]:.1f} {p0[1]:.1f}A{r:.1f} {r:.1f} 0 {large} 1 {p1[0]:.1f} {p1[1]:.1f}"


# Wi-Fi arcs: concentric with the ring (measured: radii 110 / 160 / 215 about the ring centre).
RC = (332, 322)
arcs = {"inner": (RC[0], RC[1], 111, -143, -108), "middle": (RC[0], RC[1], 160, -152, -100), "outer": (RC[0], RC[1], 214, -155, -94)}
RR = 185
ring = arc_path(RC[0], RC[1], RR, -87, 197.6)

svg = f'''<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 640 640" width="640" height="640" role="img" aria-label="Drop Air">
  <defs>
    <linearGradient id="tile" x1="0" y1="0" x2="1" y2="1">
      <stop offset="0" stop-color="#101827"/><stop offset=".55" stop-color="#090d16"/><stop offset="1" stop-color="#0a1426"/>
    </linearGradient>
    <linearGradient id="edge" x1="0" y1="0" x2="1" y2="1">
      <stop offset="0" stop-color="#b4d0ff" stop-opacity=".5"/><stop offset=".5" stop-color="#5d86d6" stop-opacity=".12"/><stop offset="1" stop-color="#2f7bff" stop-opacity=".75"/>
    </linearGradient>
    <linearGradient id="ring" gradientUnits="userSpaceOnUse" x1="330" y1="130" x2="150" y2="300">
      <stop offset="0" stop-color="#e6edff" stop-opacity=".9"/><stop offset="1" stop-color="#9fb2e6" stop-opacity=".62"/>
    </linearGradient>
    <linearGradient id="wave" gradientUnits="userSpaceOnUse" x1="150" y1="260" x2="310" y2="110">
      <stop offset="0" stop-color="#2b82ff"/><stop offset="1" stop-color="#5fc4ff"/>
    </linearGradient>
    <linearGradient id="wing" gradientUnits="userSpaceOnUse" x1="555" y1="168" x2="165" y2="345">
      <stop offset="0" stop-color="#ffffff"/><stop offset=".45" stop-color="#d5e6ff"/><stop offset="1" stop-color="#8aa7e2"/>
    </linearGradient>
    <linearGradient id="fold" gradientUnits="userSpaceOnUse" x1="470" y1="200" x2="300" y2="410">
      <stop offset="0" stop-color="#1fa4ff"/><stop offset=".55" stop-color="#0654f0"/><stop offset="1" stop-color="#0a35c9"/>
    </linearGradient>
    <linearGradient id="foldglow" gradientUnits="userSpaceOnUse" x1="240" y1="362" x2="330" y2="402">
      <stop offset="0" stop-color="#00f0ff"/><stop offset="1" stop-color="#00c8ff"/>
    </linearGradient>
    <linearGradient id="right" gradientUnits="userSpaceOnUse" x1="540" y1="190" x2="400" y2="480">
      <stop offset="0" stop-color="#f0f7ff"/><stop offset=".5" stop-color="#a9cbff"/><stop offset="1" stop-color="#3d9bff"/>
    </linearGradient>
    <linearGradient id="tail" gradientUnits="userSpaceOnUse" x1="270" y1="370" x2="285" y2="485">
      <stop offset="0" stop-color="#0233c8"/><stop offset="1" stop-color="#16a0ff"/>
    </linearGradient>
    <radialGradient id="sheen" cx=".3" cy=".15" r=".9">
      <stop offset="0" stop-color="#6f95e8" stop-opacity=".16"/><stop offset=".6" stop-color="#2b4a96" stop-opacity=".05"/><stop offset="1" stop-color="#000" stop-opacity="0"/>
    </radialGradient>
    <filter id="soft" x="-30%" y="-30%" width="160%" height="160%"><feGaussianBlur stdDeviation="10"/></filter>
    <filter id="hair" x="-10%" y="-10%" width="120%" height="120%"><feGaussianBlur stdDeviation="1.6"/></filter>
    <filter id="glow" x="-30%" y="-30%" width="160%" height="160%"><feGaussianBlur stdDeviation="22"/></filter>
  </defs>

  <rect x="45" y="45" width="550" height="542" rx="132" fill="url(#tile)"/>
  <rect x="45" y="45" width="550" height="542" rx="132" fill="url(#sheen)"/>
  <rect x="47" y="47" width="546" height="538" rx="130" fill="none" stroke="url(#edge)" stroke-width="4"/>

  <g id="ringshape">
    <path d="{ring}" fill="none" stroke="#7f9cf0" stroke-opacity=".35" stroke-width="30" stroke-linecap="round" filter="url(#soft)"/>
    <path d="{ring}" fill="none" stroke="url(#ring)" stroke-width="26" stroke-linecap="round"/>
  </g>

  <g id="waves" fill="none" stroke="url(#wave)" stroke-linecap="round">
    <path d="{arc_path(*arcs['inner'])}" stroke-width="30"/>
    <path d="{arc_path(*arcs['middle'])}" stroke-width="33"/>
    <path d="{arc_path(*arcs['outer'])}" stroke-width="35"/>
  </g>

  <g id="plane" stroke-linejoin="round" stroke-linecap="round">
    <polygon points="238,364 270,480 326,408" fill="#1c6dff" filter="url(#glow)" opacity=".75"/>
    <polygon points="170,336 552,172 324,405 436,481 270,480" fill="#2a78ff" filter="url(#glow)" opacity=".42"/>
    <polygon id="tailshape" points="240,367 268,478 322,411" fill="url(#tail)" stroke="url(#tail)" stroke-width="22"/>
    <path d="M232 372L262 478" stroke="#a6ecff" stroke-width="4" stroke-opacity=".9" filter="url(#hair)" fill="none"/>
    <polygon id="foldshape" points="243,361 551,174 324,402" fill="url(#fold)" stroke="url(#fold)" stroke-width="14"/>
    <path d="M246 363L322 399" stroke="url(#foldglow)" stroke-width="16" filter="url(#hair)" fill="none"/>
    <polygon id="wingshape" points="170,336 548,176 244,359" fill="url(#wing)" stroke="url(#wing)" stroke-width="20" opacity=".97"/>
    <polygon id="rightshape" points="548,176 326,404 436,478" fill="url(#right)" stroke="url(#right)" stroke-width="20" opacity=".96"/>
    <path d="M177 331L551 170" stroke="#ffffff" stroke-width="5" stroke-opacity=".85" filter="url(#hair)" fill="none"/>
    <path d="M240 360L549 176" stroke="#ffffff" stroke-width="4" stroke-opacity=".75" filter="url(#hair)" fill="none"/>
    <path d="M551 176L326 404" stroke="#ffffff" stroke-width="5" stroke-opacity=".9" filter="url(#hair)" fill="none"/>
    <path d="M548 190L444 470" stroke="#ffffff" stroke-width="4" stroke-opacity=".45" filter="url(#hair)" fill="none"/>
    <path d="M336 414L428 474" stroke="#ffffff" stroke-width="4" stroke-opacity=".55" filter="url(#hair)" fill="none"/>
  </g>
</svg>
'''
OUT.write_text(svg, encoding="utf-8")
print("wrote", OUT, file=sys.stderr)
