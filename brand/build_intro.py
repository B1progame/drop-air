"""Builds brand/startup/index.html (the HyperFrames film) from brand/logo.svg."""
import re
import sys
from pathlib import Path

repo = Path(sys.argv[1])
svg = (repo / "brand/logo.svg").read_text(encoding="utf-8")


def between(start, end):
    i = svg.index(start)
    return svg[i : svg.index(end, i) + len(end)]


inner = svg[svg.index(">") + 1 : svg.rindex("</svg>")]
inner = inner.replace('id="tile"', 'id="tilegroup"')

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
      <svg id="base" viewBox="0 0 512 512" aria-label="Drop Air logo">
        {inner}
      </svg>
    </div>
    <div id="word" class="clip" data-start="4.85" data-duration="3.75" data-track-index="1"><span class="l">D</span><span class="l">r</span><span class="l">o</span><span class="l">p</span><span class="l"> </span><span class="l">A</span><span class="l">i</span><span class="l">r</span></div>
    <div id="tagline" class="clip" data-start="5.5" data-duration="3.1" data-track-index="2" data-var-text="tagline">Send files across your Wi-Fi. No cloud.</div>
  </div>
  <script>
    const tl = gsap.timeline({{ paused: true }});

    // 0.00: the tile eases in
    tl.fromTo("#base", {{ scale: 0.94, transformOrigin: "50% 50%" }}, {{ scale: 1, duration: 1.4, ease: "sine.inOut" }}, 0);
    tl.fromTo("#tilegroup", {{ opacity: 0 }}, {{ opacity: 1, duration: 0.8, ease: "sine.inOut" }}, 0);

    // 0.55: the Wi-Fi dot appears as a point, then the bars draw outward one after another
    tl.fromTo("#dot", {{ scale: 0, svgOrigin: "170 350" }}, {{ scale: 1, svgOrigin: "170 350", duration: 0.7, ease: "back.out(2)" }}, 0.55);
    tl.fromTo(".bar", {{ attr: {{ "stroke-dashoffset": 1 }} }}, {{ attr: {{ "stroke-dashoffset": 0 }}, duration: 1.15, ease: "sine.inOut", stagger: 0.22 }}, 0.95);

    // 2.55: the paper plane lifts out of the Wi-Fi and glides up to its place, banking as it goes
    tl.set("#plane", {{ opacity: 0 }}, 0);
    const lift = {{ x: -150, y: 150, s: 0.2, r: 18, b: 0 }};
    const planeEl = document.querySelector("#plane");
    const place = () => {{
      planeEl.setAttribute("transform", `translate(${{lift.x}} ${{lift.y + lift.b}}) translate(390 160) scale(${{lift.s}}) rotate(${{lift.r}}) translate(-390 -160)`);
    }};
    place();
    // x, y, scale and bank each ease differently, so the plane climbs first and then curves into place
    tl.to(lift, {{ x: 0, duration: 1.9, ease: "sine.inOut", onUpdate: place }}, 2.3);
    tl.to(lift, {{ y: 0, duration: 1.9, ease: "power2.out", onUpdate: place }}, 2.3);
    tl.to(lift, {{ s: 1, duration: 1.9, ease: "power2.out", onUpdate: place }}, 2.3);
    tl.to(lift, {{ r: -5, duration: 1.3, ease: "sine.inOut", onUpdate: place }}, 2.3);
    tl.to(lift, {{ r: 0, duration: 0.9, ease: "sine.inOut", onUpdate: place }}, 3.6);
    // once it has landed it keeps floating a little
    tl.to(lift, {{ b: -5, duration: 1.4, ease: "sine.inOut", yoyo: true, repeat: 2, onUpdate: place }}, 4.2);
    tl.fromTo("#plane", {{ opacity: 0 }}, {{ opacity: 1, duration: 0.7, ease: "sine.inOut" }}, 2.3);

    // 3.0: each bar answers with a light pulse as the plane leaves
    tl.fromTo(".bar", {{ opacity: 1 }}, {{ opacity: 0.55, duration: 0.35, ease: "sine.inOut", yoyo: true, repeat: 1, stagger: 0.12 }}, 2.5);

    // 4.05: a soft glint crosses the plane
    tl.fromTo("#folds", {{ opacity: 0.5 }}, {{ opacity: 1, duration: 0.5, ease: "sine.inOut", yoyo: true, repeat: 1 }}, 4.0);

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
