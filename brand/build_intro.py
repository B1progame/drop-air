"""Builds brand/startup/index.html (the HyperFrames film) from brand/logo.svg."""
import re
import sys
from pathlib import Path

repo = Path(sys.argv[1])
svg = (repo / "brand/logo.svg").read_text(encoding="utf-8")


def between(start, end):
    i = svg.index(start)
    return svg[i : svg.index(end, i) + len(end)]


defs = between("<defs>", "</defs>")
tile = re.findall(r'<rect x="45"[^>]*/>|<rect x="47"[^>]*/>', svg)
tile_markup = "\n      ".join(tile)
ring = between('<g id="ringshape">', "</g>")
waves = between('<g id="waves"', "</g>")
highlights = "".join(
    f'<path class="wavehi" pathLength="1" d="{d}" stroke-width="{max(int(w) - 14, 8)}" stroke-dasharray="0.16 3" stroke-dashoffset="0.16" opacity="0"/>'
    for d, w in re.findall(r'd="([^"]+)" stroke-width="(\d+)"', waves)
)
plane = between('<g id="plane"', "</g>\n")

# every stroke that should draw itself gets pathLength=1
ring = ring.replace("<path ", '<path pathLength="1" ')
waves = waves.replace("<path ", '<path class="wave" pathLength="1" ')
ring = ring.replace('<path pathLength="1" d', '<path class="ring" pathLength="1" stroke-dasharray="1 2" d')

scene = f'''<template>
  <style>
    :root {{ --ground: #121316; --ink: #f0f2f6; --muted: #9ba3b1; --blue: #7cc8ff; }}
    #root {{ position: absolute; inset: 0; background: radial-gradient(1100px 700px at 50% 46%, #1a1f2b 0%, var(--ground) 70%); font-family: "Inter", sans-serif; overflow: hidden; }}
    #mark {{ position: absolute; left: 740px; top: 320px; width: 440px; height: 440px; }}
    #mark svg {{ position: absolute; inset: 0; width: 440px; height: 440px; overflow: visible; }}
    #word {{ position: absolute; left: 900px; top: 440px; height: 130px; display: flex; align-items: baseline; color: var(--ink); font-weight: 700; font-size: 132px; letter-spacing: -0.035em; line-height: 130px; white-space: pre; }}
    #tagline {{ position: absolute; left: 906px; top: 596px; color: var(--muted); font-weight: 400; font-size: 34px; letter-spacing: -0.005em; }}
  </style>
  <div id="root" data-composition-id="intro" data-width="1920" data-height="1080"
       data-composition-variables='[{{"id":"tagline","type":"string","label":"Tagline","default":"Send files across your Wi-Fi. No cloud."}}]'>
    <div id="mark" class="clip" data-start="0" data-duration="8.6" data-track-index="0">
      <svg id="base" viewBox="0 0 640 640" aria-label="Drop Air logo">
        {defs}
        <g id="tilegroup">
    {tile_markup}
        </g>
        {ring}
        {waves}
        <g id="wavehi" fill="none" stroke="#f2faff" stroke-linecap="round">{highlights}</g>
        <circle id="catch" cx="332" cy="322" r="185" fill="none" stroke="#bcd8ff" stroke-width="5" opacity="0"/>
      </svg>
      <svg id="planelayer" viewBox="0 0 640 640" aria-hidden="true">
        {plane}
      </svg>
    </div>
    <div id="word" class="clip" data-start="4.85" data-duration="3.75" data-track-index="1"><span class="l">D</span><span class="l">r</span><span class="l">o</span><span class="l">p</span><span class="l"> </span><span class="l">A</span><span class="l">i</span><span class="l">r</span></div>
    <div id="tagline" class="clip" data-start="5.5" data-duration="3.1" data-track-index="2" data-var-text="tagline">Send files across your Wi-Fi. No cloud.</div>
  </div>
  <script>
    const tl = gsap.timeline({{ paused: true }});

    // 0.00: the tile eases in
    tl.fromTo("#base", {{ scale: 0.92, transformOrigin: "50% 50%" }}, {{ scale: 1, duration: 1.3, ease: "sine.inOut" }}, 0);
    tl.fromTo("#tilegroup", {{ opacity: 0.55 }}, {{ opacity: 1, duration: 0.9, ease: "sine.inOut" }}, 0);

    // 0.10: the circle starts as a point at the top and builds itself around, slowly and evenly
    tl.fromTo(".ring", {{ attr: {{ "stroke-dashoffset": 0.985 }} }}, {{ attr: {{ "stroke-dashoffset": 0 }}, duration: 2.0, ease: "sine.inOut" }}, 0.1);

    // 1.30: the plane glides in from the left while the circle is still closing, and settles into it
    tl.fromTo("#planelayer", {{ x: -430, y: 22, rotation: -6, transformOrigin: "50% 50%" }},
      {{ x: 0, y: 0, rotation: 0, duration: 1.6, ease: "power2.inOut" }}, 1.3);
    tl.fromTo("#planelayer", {{ opacity: 0 }}, {{ opacity: 1, duration: 0.6, ease: "sine.inOut" }}, 1.3);
    tl.fromTo("#planelayer", {{ filter: "blur(6px)" }}, {{ filter: "blur(0px)", duration: 1.2, ease: "sine.inOut" }}, 1.3);

    // 2.55: the circle takes the plane in: one soft breath and a thin ring that spreads and fades
    tl.to("#ringshape", {{ scale: 1.035, svgOrigin: "332 322", duration: 0.45, ease: "sine.inOut" }}, 2.5);
    tl.to("#ringshape", {{ scale: 1, svgOrigin: "332 322", duration: 0.6, ease: "sine.inOut" }}, 2.95);
    tl.fromTo("#catch", {{ opacity: 0, scale: 1, svgOrigin: "332 322" }}, {{ opacity: 0.55, scale: 1.1, svgOrigin: "332 322", duration: 0.35, ease: "sine.inOut", immediateRender: false }}, 2.5);
    tl.to("#catch", {{ opacity: 0, scale: 1.3, svgOrigin: "332 322", duration: 0.9, ease: "sine.inOut" }}, 2.85);
    tl.to("#planelayer", {{ scale: 1.03, duration: 0.4, ease: "sine.inOut" }}, 2.5);
    tl.to("#planelayer", {{ scale: 1, duration: 0.6, ease: "sine.inOut" }}, 2.9);

    // 2.70: all Wi-Fi bars grow out together
    tl.fromTo(".wave", {{ opacity: 0, scale: 0.82, svgOrigin: "332 322" }}, {{ opacity: 1, scale: 1, svgOrigin: "332 322", duration: 0.9, ease: "power2.inOut", stagger: 0.07 }}, 2.7);

    // 3.55: a small highlight glides along all bars together
    tl.fromTo(".wavehi", {{ attr: {{ "stroke-dashoffset": 0.16 }} }}, {{ attr: {{ "stroke-dashoffset": -1.05 }}, duration: 1.0, ease: "sine.inOut", stagger: 0.05 }}, 3.55);
    tl.fromTo(".wavehi", {{ opacity: 0 }}, {{ opacity: 1, duration: 0.3, ease: "sine.inOut", stagger: 0.05 }}, 3.55);
    tl.to(".wavehi", {{ opacity: 0, duration: 0.35, ease: "sine.inOut", stagger: 0.05 }}, 4.25);

    // 4.20: the mark glides left and the name flows in, letter by letter
    tl.fromTo("#mark", {{ x: 0, scale: 1, transformOrigin: "50% 50%" }}, {{ x: -330, scale: 0.78, duration: 1.2, ease: "power2.inOut" }}, 4.2);
    tl.fromTo("#word .l", {{ opacity: 0, filter: "blur(10px)" }}, {{ opacity: 1, filter: "blur(0px)", duration: 0.55, ease: "sine.inOut", stagger: 0.07 }}, 4.85);
    tl.fromTo("#tagline", {{ opacity: 0, filter: "blur(6px)" }}, {{ opacity: 1, filter: "blur(0px)", duration: 0.7, ease: "sine.inOut" }}, 5.5);

    window.__timelines["intro"] = tl;
  </script>
</template>
'''
(repo / "brand/startup/compositions").mkdir(exist_ok=True)
(repo / "brand/startup/compositions/intro.html").write_text(scene, encoding="utf-8")

html = '''<!doctype html>
<html lang="en">
  <head>
    <meta charset="UTF-8" />
    <meta name="viewport" content="width=1920, height=1080" />
    <script src="https://cdn.jsdelivr.net/npm/gsap@3.15.0/dist/gsap.min.js"></script>
    <style>
      * { margin: 0; padding: 0; box-sizing: border-box; }
      html, body { width: 1920px; height: 1080px; overflow: hidden; background: #121316; }
    </style>
  </head>
  <body>
    <div id="root" data-composition-id="main" data-start="0" data-duration="8.6" data-width="1920" data-height="1080">
      <div id="intro" data-composition-id="intro" data-composition-src="compositions/intro.html" data-start="0" data-duration="8.6"
           data-track-index="0" data-track-kind="graphics" data-width="1920" data-height="1080"></div>
    </div>
    <script>
      const tl = gsap.timeline({ paused: true });
      window.__timelines["main"] = tl;
      tl.seek(0);
    </script>
  </body>
</html>
'''
out = repo / "brand/startup/index.html"
out.write_text(html, encoding="utf-8")
print("wrote", out)
