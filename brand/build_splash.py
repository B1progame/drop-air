"""Puts the start-up animation (same story as brand/startup) into web/ as live vector code.

    python build_splash.py <repo>
"""
import re
import sys
from pathlib import Path

repo = Path(sys.argv[1])
svg = (repo / "brand/logo.svg").read_text(encoding="utf-8")


def between(start, end):
    i = svg.index(start)
    return svg[i : svg.index(end, i) + len(end)]


defs = between("<defs>", "</defs>")
tile = "\n      ".join(re.findall(r'<rect x="45"[^>]*/>|<rect x="47"[^>]*/>', svg))
ring = between('<g id="ringshape">', "</g>").replace("<path ", '<path pathLength="1" stroke-dasharray="1 2" stroke-dashoffset="0" ')
waves = between('<g id="waves"', "</g>").replace("<path ", '<path class="w" ')
plane = between('<g id="plane"', "</g>\n")
highlights = "".join(
    f'<path class="h" pathLength="1" d="{d}" stroke-width="{max(int(w) - 14, 8)}" stroke-dasharray="0.16 3" stroke-dashoffset="0.16" opacity="0"/>'
    for d, w in re.findall(r'd="([^"]+)" stroke-width="(\d+)"', waves)
)

inner = f"""{defs}
      <g id="tile">{tile}</g>
      {ring}
      {waves}
      <g id="hi" fill="none" stroke="#f2faff" stroke-linecap="round">{highlights}</g>
      <circle id="catch" cx="332" cy="322" r="185" fill="none" stroke="#bcd8ff" stroke-width="5" opacity="0"/>
      {plane}"""
# every id gets a prefix so nothing clashes with the page
ids = set(re.findall(r'id="([^"]+)"', inner))
for name in sorted(ids, key=len, reverse=True):
    inner = inner.replace(f'id="{name}"', f'id="sp-{name}"').replace(f"url(#{name})", f"url(#sp-{name})")

letters = "".join(f"<span>{c}</span>" if c != " " else "<span>&nbsp;</span>" for c in "Drop Air")
markup = f"""<div class="splash" id="splash" aria-hidden="true">
  <svg id="sp" viewBox="0 0 640 640" role="img" aria-label="Drop Air">
      {inner}
  </svg>
  <div class="splash-name" id="spName">{letters}</div>
</div>
"""

html_path = repo / "web/index.html"
html = html_path.read_text(encoding="utf-8")
i = html.index('<div class="splash" id="splash"')
j = html.index("</div>\n</div>\n", i) + len("</div>\n</div>\n")
html = html[:i] + markup + html[j:]
html_path.write_text(html, encoding="utf-8", newline="\n")

css_path = repo / "web/app.css"
css = css_path.read_text(encoding="utf-8")
i = css.index("/* ---------- start-up ---------- */")
END = "/* ---------- /start-up ---------- */" + chr(10)
old_end = "@keyframes slide{from{transform:translateX(-100%)}to{transform:translateX(200%)}}" + chr(10)
mid_end = ".splash-name span{display:inline-block;opacity:0}" + chr(10)
if END in css:
    j = css.index(END) + len(END)
elif old_end in css:
    j = css.index(old_end) + len(old_end)
else:
    j = css.index(mid_end) + len(mid_end)
css = css[:i] + """/* ---------- start-up ---------- */
.splash{position:fixed;inset:0;z-index:20;display:grid;place-content:center;justify-items:center;gap:6px;background:var(--bg);cursor:pointer;transition:opacity .4s var(--ease),visibility .4s}
.splash.done{opacity:0;visibility:hidden}
.splash svg{width:min(250px,56vw);height:auto;overflow:visible}
.splash svg g,.splash svg circle{transform-box:view-box}
.splash-name{display:flex;height:42px;font-size:34px;font-weight:750;letter-spacing:-.035em;color:var(--ink);white-space:pre}
.splash-name span{display:inline-block;opacity:0}
/* ---------- /start-up ---------- */
""" + css[j:]
css = css.replace(".splash.done{display:none}}", ".splash.done{display:none}.splash-name span{opacity:1}}")
css_path.write_text(css, encoding="utf-8", newline="\n")

js_path = repo / "web/app.js"
js = js_path.read_text(encoding="utf-8")
start_old = "// Keep the start-up animation on screen long enough to be seen once."
start_new = "/* ---------- start-up animation ---------- */"
i = js.index(start_new) if start_new in js else js.index(start_old)
j = js.index("window.dropAirResume = refresh;")
js = js[:i] + r'''/* ---------- start-up animation ---------- */
// The same story as the HyperFrames film in brand/startup, played live as vector code:
// the circle builds from a point at the top, the plane flies in from the left and is
// caught, all Wi-Fi bars pop out, a highlight runs along them, then the name appears.
const splash = $("splash");
const splashState = { ready: false, finished: false, hidden: false };
const E = {
  sine: t => -(Math.cos(Math.PI * t) - 1) / 2,
  cubic: t => (t < .5 ? 4 * t * t * t : 1 - Math.pow(-2 * t + 2, 3) / 2),
  quad: t => (t < .5 ? 2 * t * t : 1 - Math.pow(-2 * t + 2, 2) / 2),
};
const about = (x, y, scale, move = "") => `${move} translate(${x} ${y}) scale(${scale}) translate(${-x} ${-y})`;

function buildSplash() {
  const q = (selector, scope = splash) => [...scope.querySelectorAll(selector)];
  const ring = q("#sp-ringshape"), waves = q(".w"), marks = q(".h"), letters = q("#spName span");
  const plane = $("sp-plane"), shock = $("sp-catch"), logo = $("sp");
  const track = [];
  const add = (at, duration, ease, apply) => track.push({ at, duration, ease, apply });

  // every move eases in and out, and the steps overlap so the whole thing flows
  add(0, 800, E.sine, p => { logo.style.transform = `scale(${.92 + .08 * p})`; });
  add(60, 1200, E.sine, p => ring[0].querySelectorAll("path").forEach(path => path.setAttribute("stroke-dashoffset", .985 * (1 - p))));
  add(780, 950, E.quad, p => {
    plane.setAttribute("transform", `translate(${-625 * (1 - p)} ${32 * (1 - p)}) rotate(${-6 * (1 - p)} 320 320)`);
  });
  add(780, 380, E.sine, p => { plane.style.opacity = p; });
  add(1520, 260, E.sine, p => ring[0].setAttribute("transform", about(332, 322, 1 + .035 * p)));
  add(1780, 360, E.sine, p => ring[0].setAttribute("transform", about(332, 322, 1.035 - .035 * p)));
  add(1520, 220, E.sine, p => { shock.setAttribute("opacity", .55 * p); shock.setAttribute("transform", about(332, 322, 1 + .1 * p)); });
  add(1740, 540, E.sine, p => { shock.setAttribute("opacity", .55 * (1 - p)); shock.setAttribute("transform", about(332, 322, 1.1 + .2 * p)); });
  add(1520, 240, E.sine, p => plane.setAttribute("transform", about(320, 320, 1 + .03 * p)));
  add(1760, 360, E.sine, p => plane.setAttribute("transform", about(320, 320, 1.03 - .03 * p)));
  waves.forEach((wave, index) => add(1640 + index * 45, 540, E.quad, p => {
    wave.setAttribute("transform", about(332, 322, .82 + .18 * p));
    wave.setAttribute("opacity", p);
  }));
  marks.forEach((mark, index) => add(2180 + index * 30, 600, E.sine, p => {
    mark.setAttribute("stroke-dashoffset", .16 - 1.21 * p);
    mark.setAttribute("opacity", p < .25 ? p / .25 : p > .7 ? (1 - p) / .3 : 1);
  }));
  letters.forEach((letter, index) => add(2700 + index * 45, 340, E.sine, p => {
    letter.style.opacity = p;
    letter.style.filter = `blur(${8 * (1 - p)}px)`;
  }));
  const total = Math.max(...track.map(t => t.at + t.duration));
  const paint = time => {
    for (const t of track) t.apply(t.ease(Math.min(1, Math.max(0, (time - t.at) / t.duration))));
  };
  return { total, paint };
}

let splashClock = 0;
function playSplash() {
  if (!splash) return;
  const show = buildSplash();
  splash.show = show;
  show.paint(0);
  // ?splashFrame=<ms> freezes the animation at that moment (for screenshots and testing)
  if (query.has("splashFrame")) { show.paint(Number(query.get("splashFrame"))); splashState.hidden = true; return; }
  const finish = () => { cancelAnimationFrame(splashClock); show.paint(show.total); splashState.finished = true; maybeHideSplash(); };
  splash.finish = finish;
  if (!motion() || !query.has("desktop")) return finish(); // phones and the tray get a brief fade only
  const started = performance.now();
  const frame = now => {
    const time = now - started;
    show.paint(time);
    if (time < show.total) splashClock = requestAnimationFrame(frame);
    else { splashState.finished = true; maybeHideSplash(); }
  };
  splashClock = requestAnimationFrame(frame);
  splash.addEventListener("click", () => { splashState.ready = true; finish(); });
  document.addEventListener("keydown", () => { splashState.ready = true; finish(); }, { once: true });
}

function maybeHideSplash() {
  if (!splash || splashState.hidden || !splashState.ready || !splashState.finished) return;
  splashState.hidden = true;
  // a short hold on the finished logo, then fade out
  setTimeout(() => {
    splash.classList.add("done");
    setTimeout(() => splash.remove(), 500);
  }, query.has("desktop") && motion() ? 350 : 120);
}

// Called with the first answer from the app. Reopening the window from the tray (same
// app run) skips the full animation; only a fresh start plays it.
function settleSplash(bootId) {
  if (!splash || splashState.ready) return;
  let seen = "";
  try { seen = localStorage.getItem("dropAirBoot") || ""; localStorage.setItem("dropAirBoot", bootId || ""); } catch (_) {}
  splashState.ready = true;
  if (bootId && bootId === seen) splash.finish?.();
  maybeHideSplash();
}
playSplash();
''' + js[j:]
js = js.replace("    hideSplash();", "    settleSplash(state.boot_id);", 1).replace("    if (error.status) hideSplash();", "    if (error.status) settleSplash();", 1)
js_path.write_text(js, encoding="utf-8", newline="\n")
print("splash written")
