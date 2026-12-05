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


inner = svg[svg.index(">") + 1 : svg.rindex("</svg>")]

# every id gets a prefix so nothing clashes with the page
ids = set(re.findall(r'id="([^"]+)"', inner))
for name in sorted(ids, key=len, reverse=True):
    inner = inner.replace(f'id="{name}"', f'id="sp-{name}"').replace(f"url(#{name})", f"url(#sp-{name})")

letters = "".join(f"<span>{c}</span>" if c != " " else "<span>&nbsp;</span>" for c in "Drop Air")
markup = f"""<div class="splash" id="splash" aria-hidden="true">
  <svg id="sp" viewBox="0 0 512 512" role="img" aria-label="Drop Air">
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
// the Wi-Fi dot appears, the bars draw outward, the paper plane lifts out and glides up
// to its place, then the name appears.
const splash = $("splash");
const splashState = { ready: false, finished: false, hidden: false };
const E = {
  sine: t => -(Math.cos(Math.PI * t) - 1) / 2,
  cubic: t => (t < .5 ? 4 * t * t * t : 1 - Math.pow(-2 * t + 2, 3) / 2),
  quad: t => (t < .5 ? 2 * t * t : 1 - Math.pow(-2 * t + 2, 2) / 2),
  out2: t => 1 - Math.pow(1 - t, 2),
  back: t => 1 + 2.7 * Math.pow(t - 1, 3) + 1.7 * Math.pow(t - 1, 2),
};
const about = (x, y, scale, move = "") => `${move} translate(${x} ${y}) scale(${scale}) translate(${-x} ${-y})`;

function buildSplash() {
  const q = (selector, scope = splash) => [...scope.querySelectorAll(selector)];
  const bars = q(".bar"), letters = q("#spName span");
  const plane = $("sp-plane"), dot = $("sp-dot"), tile = $("sp-tile"), logo = $("sp");
  const track = [];
  const add = (at, duration, ease, apply) => track.push({ at, duration, ease, apply });

  // every move eases in and out, and the steps overlap so the whole thing flows
  add(0, 800, E.sine, p => { logo.style.transform = `scale(${.94 + .06 * p})`; tile.setAttribute("opacity", p); });
  add(300, 520, E.back, p => dot.setAttribute("transform", about(170, 350, p)));
  bars.forEach((bar, index) => add(620 + index * 160, 760, E.sine, p => bar.setAttribute("stroke-dashoffset", 1 - p)));
  const fly = { x: -150, y: 150, s: .2, r: 18, b: 0 };
  const place = () => plane.setAttribute("transform", `translate(${fly.x} ${fly.y + fly.b}) ${about(390, 160, fly.s)} rotate(${fly.r} 390 160)`);
  // x, y, scale and bank ease differently: the plane climbs first, then curves into place
  add(1300, 1500, E.sine, p => { fly.x = -150 * (1 - p); place(); });
  add(1300, 1500, E.out2, p => { fly.y = 150 * (1 - p); fly.s = .2 + .8 * p; place(); });
  add(1300, 1000, E.sine, p => { fly.r = 18 - 23 * p; place(); });
  add(2300, 500, E.sine, p => { fly.r = -5 + 5 * p; place(); });
  add(1300, 300, E.sine, p => { plane.style.opacity = p; });
  bars.forEach((bar, index) => add(1500 + index * 80, 420, E.sine, p => bar.setAttribute("opacity", 1 - .45 * Math.sin(Math.PI * p))));
  letters.forEach((letter, index) => add(2300 + index * 45, 360, E.sine, p => {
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
