"use strict";
const $ = id => document.getElementById(id);
const query = new URLSearchParams(location.search);

function stored(key, make) {
  try {
    let value = localStorage.getItem(key);
    if (!value && make) { value = make(); localStorage.setItem(key, value); }
    return value || "";
  } catch (_) { return make ? make() : ""; }
}
const hex = n => [...crypto.getRandomValues(new Uint8Array(n))].map(b => b.toString(16).padStart(2, "0")).join("");
const clientId = stored("dropAirClientId", () => hex(12));
function describeDevice() {
  const ua = navigator.userAgent;
  const iPad = /iPad/.test(ua) || (/Macintosh/.test(ua) && navigator.maxTouchPoints > 1);
  const name = /iPhone/.test(ua) ? "iPhone" : iPad ? "iPad"
    : /Android/.test(ua) ? (/Mobile/.test(ua) ? "Android phone" : "Android tablet")
    : /Windows/.test(ua) ? "Windows PC" : /Macintosh/.test(ua) ? "Mac" : /CrOS/.test(ua) ? "Chromebook" : /Linux/.test(ua) ? "Linux PC" : "Browser";
  const pick = pattern => (ua.match(pattern) || [])[1] || "";
  const ios = pick(/(?:iPhone OS|CPU OS) (\d+[_.]\d+)/).replace("_", ".") || (iPad ? pick(/Version\/(\d+\.\d+)/) : "");
  // Chrome on Android reports the placeholder model "K"; other browsers may give the real one.
  const model = pick(/Android [\d.]+; (?!K\)|wv\))([^;)]+?)(?: Build|\)|;)/);
  const android = /; K\)/.test(ua) ? "" : pick(/Android (\d+)/);
  const os = name === "iPhone" || name === "iPad" ? `iOS ${ios}`.trim()
    : name.startsWith("Android") ? [`Android ${android}`.trim(), model].filter(Boolean).join(" · ")
    : name === "Windows PC" ? "Windows" : name === "Mac" ? "macOS" : "";
  const browser = /SamsungBrowser/.test(ua) ? "Samsung Internet" : /Edg(e|A|iOS)?\//.test(ua) ? "Edge" : /OPR\//.test(ua) ? "Opera"
    : /Firefox|FxiOS/.test(ua) ? "Firefox" : /Chrome|CriOS/.test(ua) ? "Chrome" : /Safari/.test(ua) ? "Safari" : "Unknown";
  return { name, os, browser, screen: `${screen.width} × ${screen.height}` };
}
const myDevice = describeDevice();
let key = query.get("k") || "";
let code = query.get("code") || "";
let state = null;
// Chosen devices, remembered until unselected. Empty means everyone.
let targets = []; // [{kind:"host"|"client"|"peer", id, name, icon}]
try {
  const saved = JSON.parse(localStorage.getItem("dropAirTargets") || localStorage.getItem("dropAirTarget"));
  targets = (Array.isArray(saved) ? saved : [saved]).filter(device => device?.id);
} catch (_) {}
const isTarget = id => targets.some(device => device.id === id);
const namesOf = devices => devices.length > 2 ? `${devices.length} devices` : devices.map(device => device.name).join(" and ");
const routeLabel = to => !to ? "" : to === clientId ? " · just for you" : " · private send";
let pickTarget = null;
const peerLinks = new Map();

const authQuery = () => `k=${encodeURIComponent(key)}${code ? `&code=${encodeURIComponent(code)}` : ""}`;

async function api(path, { method = "GET", body } = {}) {
  const headers = { "X-Drop-Air-Key": key, "X-Drop-Air-Code": encodeURIComponent(code) };
  if (body !== undefined) headers["Content-Type"] = "application/json";
  const response = await fetch(path, { method, headers, body: body === undefined ? undefined : JSON.stringify(body), cache: "no-store" });
  const data = await response.json().catch(() => ({}));
  if (!response.ok) throw Object.assign(new Error(data.error || `Request failed (${response.status})`), { status: response.status });
  return data;
}

function toast(message) {
  const el = $("toast");
  const host = document.querySelector("dialog[open]") || document.body;
  if (el.parentNode !== host) host.append(el);
  el.textContent = message;
  el.hidden = false;
  clearTimeout(toast.timer);
  toast.timer = setTimeout(() => { el.hidden = true; }, 3200);
}
const report = error => toast(error.message || "Something went wrong");
const motion = () => !matchMedia("(prefers-reduced-motion: reduce)").matches;
function remove(button, path) {
  const row = button.closest(".item");
  row.classList.add("leave");
  api(path, { method: "DELETE" }).then(() => setTimeout(refresh, 280)).catch(error => { row.classList.remove("leave"); report(error); });
}
function closeDialog(dialog) {
  if (!dialog.open) return;
  if (!motion()) return dialog.close();
  dialog.classList.add("closing");
  setTimeout(() => { dialog.classList.remove("closing"); dialog.close(); }, 200);
}

function confirmBox(title, text, yes) {
  const dialog = $("confirmDialog");
  $("confirmTitle").textContent = title;
  $("confirmText").textContent = text;
  $("confirmYes").textContent = yes;
  dialog.returnValue = "no";
  dialog.showModal();
  return new Promise(resolve => dialog.addEventListener("close", () => resolve(dialog.returnValue === "yes"), { once: true }));
}

// A folder arrives as one .zip. After saving it, ask whether to unpack it into a folder.
async function offerUnpack(saved) {
  const stem = saved.replace(/\.(7z|zip)$/i, "");
  if (!await confirmBox("Unpack this folder?", `${saved} is a packed folder. Unpack it into your Downloads folder with the same folder structure (${stem})? The archive is removed afterwards.`, "Unpack")) return;
  toast("Unpacking…");
  api("/api/admin/unpack", { method: "POST", body: { file: saved } })
    .then(result => toast(`Unpacked to Downloads/${result.folder}`)).catch(report);
}

function human(bytes) {
  const units = ["B", "KB", "MB", "GB", "TB"];
  let i = 0;
  while (bytes >= 1024 && i < units.length - 1) { bytes /= 1024; i++; }
  return `${bytes >= 100 || i === 0 ? Math.round(bytes) : bytes.toFixed(1)} ${units[i]}`;
}
const duration = s => s < 60 ? `${Math.ceil(s)} s` : s < 3600 ? `${Math.ceil(s / 60)} min` : `${(s / 3600).toFixed(1)} h`;
function ago(seconds) {
  const diff = Date.now() / 1000 - seconds;
  return diff < 60 ? "just now" : diff < 3600 ? `${Math.floor(diff / 60)} min ago` : diff < 86400 ? `${Math.floor(diff / 3600)} h ago` : new Date(seconds * 1000).toLocaleDateString();
}
const TYPES = { image: "jpg jpeg png gif webp heic bmp svg avif", video: "mp4 mov mkv avi webm m4v", audio: "mp3 wav flac m4a ogg aac",
  zip: "zip rar 7z tar gz xz", code: "js ts py rs c cpp h java html css json xml yml yaml sh ps1 bat" };
function typeIcon(name) {
  const ext = name.split(".").pop().toLowerCase();
  return Object.keys(TYPES).find(type => TYPES[type].split(" ").includes(ext)) || "file";
}

function el(tag, props = {}, ...children) {
  const node = document.createElement(tag);
  Object.assign(node, props);
  node.append(...children.filter(Boolean));
  return node;
}
function icon(name) {
  const svg = document.createElementNS("http://www.w3.org/2000/svg", "svg");
  const use = document.createElementNS("http://www.w3.org/2000/svg", "use");
  use.setAttribute("href", `#i-${name}`);
  svg.setAttribute("aria-hidden", "true");
  svg.append(use);
  return svg;
}
function iconButton(name, label, onclick, extra = "") {
  const button = el("button", { className: `icon ${extra}`, type: "button", title: label, onclick }, icon(name));
  button.setAttribute("aria-label", label);
  return button;
}

// Phones reach Drop Air over plain http, where navigator.clipboard does not exist, so copying
// uses a real text field that is selected the way iOS and Android both accept.
function copyWithField(text) {
  const area = el("textarea", { value: text, readOnly: true });
  area.setAttribute("aria-hidden", "true");
  area.style.cssText = "position:fixed;top:0;left:0;width:2em;height:2em;padding:0;border:0;opacity:0;font-size:16px;z-index:-1";
  (document.querySelector("dialog[open]") || document.body).append(area);
  area.focus({ preventScroll: true });
  area.select();
  area.setSelectionRange(0, text.length);
  let ok = false;
  try { ok = document.execCommand("copy"); } catch (_) {}
  area.remove();
  return ok;
}
// Last resort: show the text selected so a long press can copy it.
function copyByHand(text) {
  const dialog = el("dialog", { className: "copy-dialog" });
  const area = el("textarea", { value: text, readOnly: true, rows: 5 });
  area.style.cssText = "width:100%;font-size:16px;border-radius:12px;padding:10px;background:var(--raised);color:var(--ink);border:1px solid var(--line)";
  const close = el("button", { className: "btn primary", type: "button", onclick: () => { dialog.close(); dialog.remove(); } }, "Done");
  dialog.append(el("div", { className: "dialog-head" }, el("h2", {}, "Copy this")), el("p", { className: "muted" }, "Press and hold the text, then choose Copy."), area, el("div", { className: "row" }, close));
  document.body.append(dialog);
  dialog.showModal();
  area.focus();
  area.select();
  area.setSelectionRange(0, text.length);
}
async function copy(text) {
  // Everything that needs the tap's permission happens before the first await.
  if (navigator.clipboard && window.isSecureContext) {
    try { await navigator.clipboard.writeText(text); return toast("Copied"); } catch (_) {}
  }
  if (copyWithField(text)) return toast("Copied");
  copyByHand(text);
}

/* ---------- rendering ---------- */

const seen = { files: new Set(), texts: new Set(), nodes: new Set(), first: true };
const signatures = {};
function changed(name, value) {
  const next = JSON.stringify(value);
  if (signatures[name] === next) return false;
  signatures[name] = next;
  return true;
}
const enter = (set, id) => { const fresh = !seen.first && !set.has(id); set.add(id); return fresh; };

// Fixed spots on the rings, filled in order so devices don't jump around.
const SPOTS = [[25, 40], [75, 40], [11, 56], [89, 56], [36, 30], [64, 30]];

function renderRadar() {
  const devices = [
    ...state.clients.filter(c => !c.ids.includes(clientId)).map(c => ({ kind: "client", ids: c.ids, id: c.id, name: c.name, sub: (c.os || "Connected").split(" · ")[0], icon: /PC|Mac|Browser|Chromebook/.test(c.name) ? "pc" : "phone" })),
    ...state.peers.map(p => ({ kind: "peer", id: p.device_id, name: p.device_name, sub: peerLinks.has(p.device_id) ? "Paired" : "Nearby PC", icon: "pc" })),
  ].slice(0, SPOTS.length);
  if (!state.admin) devices.unshift({ kind: "host", id: "host", name: state.device_name, sub: "Host PC", icon: "pc" });
  // A host cannot send to itself, e.g. a choice left over from using the phone view.
  if (state.admin) targets = targets.filter(device => device.kind !== "host");
  for (const chosen of targets) {
    const moved = devices.find(d => d.id !== chosen.id && d.ids?.includes(chosen.id));
    if (moved) chosen.id = moved.id;
  }
  renderTargets(devices);

  $("radarHint").textContent = targets.length ? `Sending only to ${namesOf(targets)} until you unselect`
    : devices.length ? (matchMedia("(pointer: coarse)").matches || !state.admin ? "Tap a device to always send to it" : "Drop files on a device to send only to it") : "No devices yet. Tap the QR button to connect your phone.";
  if (!changed("radar", [devices, targets, state.admin])) return;

  const me = el("div", { className: "node me" }, el("b", {}, icon(state.admin ? "pc" : "phone")),
    el("span", { textContent: state.admin ? state.device_name : "This device" }));
  me.style.left = "50%";
  me.style.top = "46%";
  $("nodes").replaceChildren(me, ...devices.map((device, index) => {
    const node = el("button", { className: "node", type: "button" }, el("b", {}, icon(device.icon)),
      el("span", { textContent: device.name }), el("small", { textContent: device.sub }));
    node.style.left = `${SPOTS[index][0]}%`;
    node.style.top = `${SPOTS[index][1]}%`;
    node.dataset.id = device.id;
    if (enter(seen.nodes, device.id)) node.classList.add("new");
    if (isTarget(device.id)) node.classList.add("selected");
    // The host gets a details sheet for connected devices; everywhere else a tap selects or unselects.
    node.onclick = device.kind === "client" && state.admin ? () => showDevice(device.id) : () => toggleTarget(device);
    node.ondragover = event => { event.preventDefault(); event.stopPropagation(); node.classList.add("over"); };
    node.ondragleave = () => node.classList.remove("over");
    node.ondrop = event => {
      event.preventDefault();
      event.stopPropagation();
      node.classList.remove("over");
      filesFromDrop(event.dataTransfer).then(files => send(files, [device]));
    };
    return node;
  }));
}

function showDevice(id) {
  const client = state.clients.find(c => c.id === id);
  if (!client) return;
  const minutes = Math.floor(client.connected_seconds / 60);
  $("deviceName").textContent = client.name;
  $("deviceFacts").replaceChildren(...[["System", client.os || "Unknown"], ["Browser", client.browser || "Unknown"], ["Screen", client.screen || "Unknown"],
    ["Address", client.ip], ["Connected", minutes ? `${minutes} min` : "just now"]]
    .flatMap(([label, value]) => [el("dt", { textContent: label }), el("dd", { textContent: value })]));
  const device = { kind: "client", id, name: client.name, icon: /PC|Mac|Browser|Chromebook/.test(client.name) ? "pc" : "phone" };
  $("deviceSelect").textContent = isTarget(id) ? "Unselect" : "Select";
  $("deviceSelect").onclick = () => { $("deviceDialog").close(); toggleTarget(device); };
  $("deviceSend").onclick = () => {
    $("deviceDialog").close();
    pickTarget = [device];
    $("picker").click();
  };
  $("kickBtn").onclick = async () => {
    $("deviceDialog").close();
    if (!await confirmBox(`Remove ${client.name}?`, "It is blocked until you quit Drop Air or allow it again in Settings. The QR code changes.", "Remove")) return;
    api(`/api/admin/kick/${id}`, { method: "POST" }).then(() => { toast(`${client.name} removed`); setTargets(targets.filter(chosen => chosen.id !== id)); refresh(); }).catch(report);
  };
  $("deviceDialog").showModal();
  $("deviceDialog").focus();
}

function renderBlocked() {
  const blocked = state.blocked || [];
  if (!changed("blocked", blocked)) return;
  $("blockedList").replaceChildren(...blocked.map(device => el("div", { className: "blocked" },
    el("span", { textContent: `Removed: ${device.name} (${device.ip})` }),
    el("button", { className: "btn small", type: "button", textContent: "Allow again",
      onclick: () => api("/api/admin/unblock", { method: "POST", body: { ip: device.ip } }).then(refresh).catch(report) }))));
}

function renderTrusted() {
  const trusted = state.trusted || [];
  if (!changed("trusted", trusted)) return;
  $("trustedList").replaceChildren(...trusted.map(pc => el("div", { className: "blocked" },
    el("span", { textContent: `Always allowed: ${pc.name}` }),
    el("button", { className: "btn small", type: "button", textContent: "Remove",
      onclick: () => api("/api/admin/untrust", { method: "POST", body: { device_id: pc.device_id } }).then(refresh).catch(report) }))));
}

function setTargets(next) {
  targets = next.map(device => ({ kind: device.kind, id: device.id, name: device.name, icon: device.icon }));
  try {
    localStorage.setItem("dropAirTargets", JSON.stringify(targets));
    localStorage.removeItem("dropAirTarget");
  } catch (_) {}
  signatures.radar = signatures.targets = "";
  if (state) renderRadar();
}
const toggleTarget = device => setTargets(isTarget(device.id) ? targets.filter(chosen => chosen.id !== device.id) : [...targets, device]);

// "Send to" buttons above the drop zone, any number can be chosen. A chosen device that
// went away stays chosen, so files meant for some are never quietly shared with everyone.
function renderTargets(devices) {
  const here = new Set(devices.map(device => device.id));
  const away = targets.filter(device => !here.has(device.id));
  $("targetLabel").textContent = !targets.length ? "Everyone connected can download them"
    : `Only for ${namesOf(targets)}${away.length ? ` (${namesOf(away)} not connected right now)` : ""}`;
  $("textInput").placeholder = targets.length ? `Send text only to ${namesOf(targets)}…` : "Send text or a link…";
  if (!changed("targets", [devices.map(d => [d.id, d.name]), targets])) return;
  const chip = (label, iconName, pressed, onclick, offline) => {
    const button = el("button", { type: "button", onclick, className: offline ? "offline" : "" }, iconName && icon(pressed ? "check" : iconName), label);
    button.setAttribute("aria-pressed", pressed);
    return button;
  };
  const choices = [...devices, ...away];
  $("toBar").hidden = !choices.length;
  $("toBar").replaceChildren(el("span", { textContent: "Send to" }), chip("Everyone", "", !targets.length, () => setTargets([])),
    ...choices.map(device => chip(device.name, device.icon, isTarget(device.id), () => toggleTarget(device), !here.has(device.id))));
}

// Who an id belongs to, for "to iPhone and iPad" under things you sent.
function recipients(to) {
  if (!to) return "everyone";
  const names = to.split(",").map(id => id === "host" ? state.device_name : state.clients.find(c => c.ids.includes(id))?.name || "a device");
  return namesOf([...new Set(names)].map(name => ({ name })));
}

const pathPart = name => name.split("/").map(encodeURIComponent).join("/");
const fileUrl = file => `/files/${pathPart(file.name)}?${authQuery()}`;

// Pictures show themselves; everything else gets an icon for its type.
function fileBadge(file) {
  const type = typeIcon(file.name);
  const badge = el("span", { className: `type ${type}` });
  if (type === "image" && file.size < 8 * 1024 * 1024 && !/\.(heic|svg)$/i.test(file.name)) {
    const picture = el("img", { src: fileUrl(file), alt: "", loading: "lazy", onerror: () => { badge.classList.remove("thumb"); badge.replaceChildren(icon(type)); } });
    badge.classList.add("thumb");
    badge.append(picture);
  } else badge.append(icon(type));
  return badge;
}

const trash = (label, path) => iconButton("trash", label, event => remove(event.currentTarget, path), "del");
let arrivals = []; // things from other people that showed up in this refresh

function markNew(row, set, id, item) {
  if (!enter(set, id)) return row;
  row.classList.add(item.mine ? "enter" : "fresh");
  if (!item.mine) arrivals.push(item);
  return row;
}

function fileRow(file) {
  const url = fileUrl(file);
  let get;
  if (state.admin) {
    get = iconButton("download", `Save ${file.name} to Downloads`, () =>
      api(`/api/admin/save/${pathPart(file.name)}`, { method: "POST" })
        .then(result => {
          toast(`Saved to Downloads as ${result.filename}`);
          if (/\.(7z|zip)$/i.test(result.filename)) offerUnpack(result.filename);
        }).catch(report));
  } else {
    get = el("a", { className: "icon accent", href: url, download: file.name, title: `Download ${file.name}`,
      onclick: () => toast(`Downloading ${file.name}. Check your browser's downloads.`) }, icon("download"));
    get.setAttribute("aria-label", `Download ${file.name}`);
  }
  const who = file.mine ? ` · to ${recipients(file.to)}` : `${file.from_name ? ` · from ${file.from_name}` : ""}${routeLabel(file.to)}`;
  const row = el("li", { className: "item" }, fileBadge(file),
    el("div", { className: "meta" }, el("span", { className: "name", textContent: file.name, title: file.name }),
      el("span", { className: "sub", textContent: `${human(file.size)} · ${ago(file.modified)}${who}` })),
    el("div", { className: "actions" }, file.mine ? null : get,
      file.mine || !state.public_url ? null : iconButton("copy", "Copy download link", () => copy(new URL(url, state.public_url).href), "copy-link"),
      trash(`Delete ${file.name}`, `/api/files/${pathPart(file.name)}`)));
  return markNew(row, seen.files, `${file.name}|${file.modified}`, file);
}

function textRow(item) {
  const who = item.mine ? ` · to ${recipients(item.to)}` : `${item.from_name ? ` · from ${item.from_name}` : ""}${routeLabel(item.to)}`;
  const row = el("li", { className: "item text-item" },
    el("div", { className: "meta" }, el("div", { className: "text-body", textContent: item.text }), el("span", { className: "sub", textContent: ago(item.created) + who })),
    el("div", { className: "actions" }, iconButton("copy", "Copy text", () => copy(item.text)), trash("Delete text", `/api/text/${encodeURIComponent(item.id)}`)));
  return markNew(row, seen.texts, item.id, item);
}

function renderLists() {
  const names = state.clients.map(c => [c.id, c.name]);
  if (!changed("lists", [state.files, state.texts, state.admin, names, Math.floor(Date.now() / 60000)])) return;
  arrivals = [];
  $("texts").replaceChildren(...state.texts.filter(t => !t.mine).map(textRow));
  $("files").replaceChildren(...state.files.filter(f => !f.mine).map(fileRow));
  const sent = [...state.texts.filter(t => t.mine).map(t => [t.created, textRow, t]), ...state.files.filter(f => f.mine).map(f => [f.modified, fileRow, f])]
    .sort((a, b) => b[0] - a[0]);
  $("sent").replaceChildren(...sent.map(([, row, item]) => row(item)));
  $("sentHead").hidden = !sent.length;
  $("sentCount").textContent = sent.length;
  if (arrivals.length) announce(arrivals);
}

// A card drops in from the top and paper planes fly in from the sender.
function announce(items) {
  const first = items[0];
  const from = first.from_name || "another device";
  const isText = first.text !== undefined;
  const card = $("incoming");
  const title = items.length > 1 ? `${items.length} new items from ${from}` : isText ? `Message from ${from}` : `File from ${from}`;
  card.replaceChildren(el("span", { className: "type" }, icon(isText ? "send" : typeIcon(first.name))),
    el("span", {}, el("strong", { textContent: title }), el("small", { textContent: isText ? first.text : first.name })));
  card.className = "incoming";
  card.hidden = false;
  card.onclick = () => { card.hidden = true; $("tabReceive").click(); $("receiveTitle").scrollIntoView({ behavior: "smooth", block: "start" }); };
  clearTimeout(announce.timer);
  announce.timer = setTimeout(() => {
    card.classList.add("leaving");
    announce.timer = setTimeout(() => { card.hidden = true; }, 320);
  }, 4500);
  if (!motion() || document.hidden) return;
  const me = $("nodes").querySelector(".me b");
  if (!me) return;
  const sender = [...$("nodes").querySelectorAll(".node:not(.me)")].find(node => node.querySelector("span").textContent === from);
  const end = center(me);
  const start = sender ? center(sender.querySelector("b")) : [end[0], -30];
  const bend = [(start[0] + end[0]) / 2, Math.max(start[1], end[1]) + 70];
  const angle = Math.atan2(end[1] - start[1], end[0] - start[0]) * 180 / Math.PI + 45;
  for (let trail = 0; trail < 4; trail++) {
    const size = 1 - trail * .2;
    effect("plane", start, [
      { at: start, transform: `rotate(${angle}deg) scale(.4)`, opacity: 0 },
      { at: bend, transform: `rotate(${angle}deg) scale(${1.5 * size})`, opacity: 1 - trail * .27, offset: .5 },
      { at: end, transform: `rotate(${angle}deg) scale(${.5 * size})`, opacity: 0 },
    ], { duration: 850, delay: trail * 55, easing: "cubic-bezier(.45,.05,.35,1)" });
  }
  [800, 940, 1080].forEach(delay => ripple(end, delay, 3));
  me.animate([{ transform: "scale(1)" }, { transform: "scale(1.35)" }, { transform: "scale(.9)" }, { transform: "scale(1)" }],
    { duration: 520, delay: 800, easing: "ease-out" });
}

function renderRequests() {
  const requests = state.requests || [];
  if (!changed("requests", requests)) return;
  $("requests").replaceChildren(...requests.map(request => {
    const decide = (decision, always = false) => api(`/api/admin/pair/${request.id}`, { method: "POST", body: { decision, always } }).then(refresh).catch(report);
    return el("div", { className: "notice" },
      el("div", {}, el("strong", { textContent: `${request.device_name} wants to connect.` }), el("span", { textContent: ` ${request.address}` })),
      el("div", { className: "row" }, el("button", { className: "btn", textContent: "Decline", onclick: () => decide("decline") }),
        el("button", { className: "btn", textContent: "Allow once", onclick: () => decide("accept") }),
        el("button", { className: "btn primary", textContent: "Always allow", onclick: () => decide("accept", true) })));
  }));
}

function render() {
  const others = state.clients.filter(c => !c.ids.includes(clientId)).length;
  const missing = state.network_fallback && ({ ethernet: "Ethernet", wifi: "Wi-Fi" })[state.settings?.network_mode];
  $("status").textContent = missing ? `${missing} not connected, using another network` : !state.public_url ? ({ ethernet: "No Ethernet connection", wifi: "No Wi-Fi connection" })[state.settings?.network_mode] || "No network connection" : others ? `${others} device${others > 1 ? "s" : ""} connected` : "Ready on your network";
  $("status").className = others ? "on" : "ready";
  $("settingsBtn").classList.toggle("has-update", !!state.update);
  $("limit").textContent = `Up to ${state.limit_label}`;
  $("settingsBtn").hidden = $("folderBtn").hidden = !state.admin;
  $("networkBtn").hidden = !state.admin || state.edition === "python";
  const networkLabel = ({ ethernet: "Ethernet only", wifi: "Wi-Fi only" })[state.settings?.network_mode] || "Automatic";
  $("networkBtn").title = $("networkBtn").ariaLabel = `Connection: ${networkLabel}. Click to switch.`;
  $("networkBtn").querySelector("use").setAttribute("href", ({ ethernet: "#i-ethernet", wifi: "#i-wifi" })[state.settings?.network_mode] || "#i-auto");
  $("allBtn").hidden = state.files.filter(f => !f.mine).length < 2;
  $("finalNotice").hidden = state.edition !== "python";
  $("switchRust").hidden = !state.admin;
  $("shareUrl").textContent = state.public_url || "No address is available for the selected connection.";
  $("copyLink").disabled = !state.public_url;
  $("qrImage").hidden = !state.public_url;
  $("qrHelp").textContent = state.public_url ? "Scan with a device on the same network." : "Connect the selected network or switch connections.";
  $("qrTimer").hidden = !state.public_url;
  const left = state.seconds_remaining;
  $("qrTimer").textContent = `New code in ${Math.floor(left / 60)}:${String(left % 60).padStart(2, "0")}`;
  if (state.public_url) {
    const qr = `/qr.svg?url=${encodeURIComponent(state.public_url)}`;
    if ($("qrImage").getAttribute("src") !== qr) $("qrImage").src = qr;
  } else $("qrImage").removeAttribute("src");
  renderRadar();
  renderLists();
  renderRequests();
  renderBlocked();
  renderTrusted();
  const count = state.files.filter(f => !f.mine).length + state.texts.filter(t => !t.mine).length;
  $("emptyReceive").hidden = count > 0;
  $("tabCount").hidden = !count;
  $("tabCount").textContent = count;
  const rules = [state.cleanup_minutes ? `files after ${state.cleanup_minutes} min` : "",
    state.text_ttl_minutes ? `text after ${state.text_ttl_minutes} min` : ""].filter(Boolean).join(", ");
  $("expiry").textContent = rules ? `Removed automatically: ${rules}` : "";
  $("discoveryStatus").textContent = state.discovery_status;
  $("about").textContent = `Drop Air ${state.version} · ${state.edition === "rust" ? "Rust" : "Python"} edition`;
  seen.first = false;
}

/* ---------- polling ---------- */

function showGate(wrongCode) {
  $("gate").hidden = false;
  $("gateTitle").textContent = wrongCode ? "Enter access code" : "This link has expired";
  $("gateText").textContent = wrongCode ? "Ask the person hosting Drop Air for the code." : "Scan the current QR code on the host PC.";
  $("gateCode").hidden = $("gateForm").querySelector("button").hidden = !wrongCode;
}

let timer = 0;
let busy = false;
async function refresh() {
  clearTimeout(timer);
  if (busy) return;
  busy = true;
  try {
    state = await api(`/api/state?${new URLSearchParams({ client_id: clientId, ...myDevice })}`);
    if (state.session_key) key = state.session_key;
    $("gate").hidden = true;
    render();
    settleSplash(state.boot_id);
    reportReady();
  } catch (error) {
    if (error.status) settleSplash();
    if (error.message === "code not found") showGate(true);
    else if (error.message === "invalid session link") showGate(false);
    else if (error.message === "sharing is off") {
      showGate(false);
      $("gateTitle").textContent = "Sharing is off";
      $("gateText").textContent = "Open Drop Air on the PC. This page continues by itself if it was connected before, otherwise scan the new QR code.";
    }
    else if (error.message === "removed by host") {
      showGate(false);
      $("gateTitle").textContent = "You were removed";
      $("gateText").textContent = "The host disconnected this device.";
    }
    else { $("status").textContent = "Reconnecting…"; $("status").className = ""; }
  } finally {
    busy = false;
    clearTimeout(timer);
    // Hidden pages poll rarely to keep CPU and battery use low.
    timer = setTimeout(refresh, document.hidden ? 15000 : 1200);
  }
}
document.addEventListener("visibilitychange", () => {
  document.body.classList.toggle("paused", document.hidden);
  if (!document.hidden) refresh();
});
/* ---------- start-up animation ---------- */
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
  if (!motion()) return finish(); // reduced motion: no animation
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
  }, motion() ? 350 : 120);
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
window.dropAirResume = refresh;

/* ---------- sending ---------- */

const queue = [];
let active = 0;

// The secret a PC gave us after "Always allow", so it does not have to ask again.
function trustStore(deviceId, token) {
  try {
    const all = JSON.parse(localStorage.getItem("dropAirTrust")) || {};
    if (token) { all[deviceId] = token; localStorage.setItem("dropAirTrust", JSON.stringify(all)); }
    return all[deviceId] || "";
  } catch (_) { return ""; }
}

async function pairWith(device) {
  const cached = peerLinks.get(device.id);
  if (cached) {
    // The other PC changes its key every few minutes, so check an old link before using it.
    if (Date.now() - cached.checked < 60000) return cached;
    const params = new URLSearchParams({ k: cached.key });
    if (cached.code) params.set("code", cached.code);
    try {
      if ((await fetch(`${cached.origin}/api/state?${params}`, { signal: AbortSignal.timeout(3000) })).ok) { cached.checked = Date.now(); return cached; }
    } catch (_) {}
    peerLinks.delete(device.id);
  }
  const base = `/api/discovery/${device.id}/pair`;
  const body = { device_id: state.device_id, device_name: state.device_name, trust_token: trustStore(device.id) };
  const { request } = await api(base, { method: "POST", body });
  if (request.decision === "pending") toast(`Asking ${device.name} to accept…`);
  for (let tries = 0; tries < 80; tries++) {
    if (tries || request.decision === "pending") await new Promise(resolve => setTimeout(resolve, 1500));
    const result = await api(`${base}/${request.id}`);
    if (result.decision === "accepted") {
      const url = new URL(result.share_url);
      const link = { origin: url.origin, key: url.searchParams.get("k"), code: url.searchParams.get("code") || "", checked: Date.now() };
      peerLinks.set(device.id, link);
      if (result.trust_token) trustStore(device.id, result.trust_token);
      return link;
    }
    if (result.decision === "declined") break;
  }
  throw new Error(`${device.name} did not accept`);
}

// Splits the chosen devices into this host's pages and other Drop Air PCs (which must accept first).
async function routes(to) {
  const local = to.filter(device => device.kind !== "peer");
  const list = !to.length || local.length ? [{ ids: local.map(device => device.id).join(","), devices: local, peer: null }] : [];
  for (const device of to.filter(chosen => chosen.kind === "peer")) {
    try {
      if (!state.peers.some(p => p.device_id === device.id)) throw new Error(`${device.name} is not nearby right now`);
      list.push({ ids: "", devices: [device], peer: await pairWith(device) });
    } catch (error) { report(error); }
  }
  return list;
}

// What another PC accepts. Asking first avoids sending gigabytes only to be turned away
// (the browser then just sees a dropped connection and cannot read the reason).
async function peerLimit(peer) {
  if (peer.limit !== undefined) return peer.limit;
  try {
    const params = new URLSearchParams({ k: peer.key });
    if (peer.code) params.set("code", peer.code);
    const answer = await (await fetch(`${peer.origin}/api/state?${params}`)).json();
    peer.limit = answer.limit_bytes ? { bytes: answer.limit_bytes, label: answer.limit_label } : null;
  } catch (_) { peer.limit = null; }
  return peer.limit;
}

// Files from a dropped or chosen folder carry their path inside it (Photos/trip/a.jpg).
const relName = file => file.relPath || file.webkitRelativePath || file.name;
async function filesFromDrop(data) {
  // The entries must be taken synchronously; the drop data is gone after the first await.
  const entries = [...(data.items || [])].map(item => item.webkitGetAsEntry?.()).filter(Boolean);
  if (!entries.some(entry => entry.isDirectory)) return [...data.files];
  const found = [];
  const walk = async (entry, path) => {
    if (entry.isFile) {
      const file = await new Promise((resolve, reject) => entry.file(resolve, reject));
      file.relPath = path + entry.name;
      found.push(file);
      return;
    }
    const reader = entry.createReader();
    for (let batch = await new Promise((ok, bad) => reader.readEntries(ok, bad)); batch.length; batch = await new Promise((ok, bad) => reader.readEntries(ok, bad))) {
      for (const child of batch) await walk(child, `${path}${entry.name}/`);
    }
  };
  for (const entry of entries) await walk(entry, "");
  if (!found.length) toast("That folder is empty");
  return found;
}

/* ---------- a folder travels as one zip ---------- */
// The zip is built here from the chosen files and sent as a single file, with the folder
// structure inside. Files are stored, not compressed (fast, and games and media do not shrink).
const CRC_TABLE = (() => {
  const table = new Uint32Array(256);
  for (let n = 0; n < 256; n++) {
    let c = n;
    for (let k = 0; k < 8; k++) c = c & 1 ? 0xEDB88320 ^ (c >>> 1) : c >>> 1;
    table[n] = c >>> 0;
  }
  return table;
})();
async function crc32(file, onBytes) {
  let crc = 0xFFFFFFFF;
  const reader = file.stream().getReader();
  for (;;) {
    const { done, value } = await reader.read();
    if (done) break;
    for (let i = 0; i < value.length; i++) crc = CRC_TABLE[(crc ^ value[i]) & 0xFF] ^ (crc >>> 8);
    onBytes(value.length);
  }
  return (crc ^ 0xFFFFFFFF) >>> 0;
}
function bytes(size, fill) {
  const array = new Uint8Array(size);
  fill(new DataView(array.buffer), array);
  return array;
}
function dosTime(milliseconds) {
  const d = new Date(milliseconds || Date.now());
  return [(d.getHours() << 11) | (d.getMinutes() << 5) | (d.getSeconds() >> 1), ((Math.max(d.getFullYear(), 1980) - 1980) << 9) | ((d.getMonth() + 1) << 5) | d.getDate()];
}
async function zipFolder(top, files, onBytes = () => {}) {
  const MAX = 0xFFFFFFFF, text = new TextEncoder();
  const parts = [], central = [];
  let offset = 0, centralSize = 0;
  for (const file of files) {
    const name = text.encode(relName(file));
    const crc = await crc32(file, onBytes);
    const [time, date] = dosTime(file.lastModified);
    const big = file.size >= MAX, far = offset >= MAX;
    const localExtra = big ? bytes(20, v => { v.setUint16(0, 1, true); v.setUint16(2, 16, true); v.setBigUint64(4, BigInt(file.size), true); v.setBigUint64(12, BigInt(file.size), true); }) : new Uint8Array(0);
    const local = bytes(30 + name.length + localExtra.length, (v, b) => {
      v.setUint32(0, 0x04034b50, true); v.setUint16(4, big ? 45 : 20, true); v.setUint16(6, 0x0800, true); v.setUint16(8, 0, true);
      v.setUint16(10, time, true); v.setUint16(12, date, true); v.setUint32(14, crc, true);
      v.setUint32(18, big ? MAX : file.size, true); v.setUint32(22, big ? MAX : file.size, true);
      v.setUint16(26, name.length, true); v.setUint16(28, localExtra.length, true);
      b.set(name, 30); b.set(localExtra, 30 + name.length);
    });
    const wide = (big ? 16 : 0) + (far ? 8 : 0);
    const extra = wide ? bytes(4 + wide, v => {
      v.setUint16(0, 1, true); v.setUint16(2, wide, true);
      let at = 4;
      if (big) { v.setBigUint64(at, BigInt(file.size), true); v.setBigUint64(at + 8, BigInt(file.size), true); at += 16; }
      if (far) v.setBigUint64(at, BigInt(offset), true);
    }) : new Uint8Array(0);
    central.push(bytes(46 + name.length + extra.length, (v, b) => {
      v.setUint32(0, 0x02014b50, true); v.setUint16(4, (3 << 8) | 45, true); v.setUint16(6, big || far ? 45 : 20, true);
      v.setUint16(8, 0x0800, true); v.setUint16(10, 0, true); v.setUint16(12, time, true); v.setUint16(14, date, true); v.setUint32(16, crc, true);
      v.setUint32(20, big ? MAX : file.size, true); v.setUint32(24, big ? MAX : file.size, true);
      v.setUint16(28, name.length, true); v.setUint16(30, extra.length, true);
      v.setUint32(38, (0o100644 << 16) >>> 0, true); v.setUint32(42, far ? MAX : offset, true);
      b.set(name, 46); b.set(extra, 46 + name.length);
    }));
    parts.push(local, file);
    offset += local.length + file.size;
  }
  for (const entry of central) centralSize += entry.length;
  const wideEnd = files.length >= 0xFFFF || offset >= MAX || centralSize >= MAX;
  parts.push(...central);
  if (wideEnd) {
    parts.push(bytes(56, v => {
      v.setUint32(0, 0x06064b50, true); v.setBigUint64(4, 44n, true); v.setUint16(12, 45, true); v.setUint16(14, 45, true);
      v.setBigUint64(24, BigInt(files.length), true); v.setBigUint64(32, BigInt(files.length), true);
      v.setBigUint64(40, BigInt(centralSize), true); v.setBigUint64(48, BigInt(offset), true);
    }));
    parts.push(bytes(20, v => { v.setUint32(0, 0x07064b50, true); v.setBigUint64(8, BigInt(offset + centralSize), true); v.setUint32(16, 1, true); }));
  }
  parts.push(bytes(22, v => {
    v.setUint32(0, 0x06054b50, true);
    v.setUint16(8, wideEnd ? 0xFFFF : files.length, true); v.setUint16(10, wideEnd ? 0xFFFF : files.length, true);
    v.setUint32(12, wideEnd ? MAX : centralSize, true); v.setUint32(16, wideEnd ? MAX : offset, true);
  }));
  return new File(parts, `${top}.zip`, { type: "application/zip" });
}
// Files that came from a folder (they carry a path) are zipped, one zip per top folder.
async function packFolders(files) {
  const folders = new Map(), loose = [];
  for (const file of files) {
    const path = relName(file);
    if (!path.includes("/")) { loose.push(file); continue; }
    const top = path.split("/")[0];
    if (!folders.has(top)) folders.set(top, []);
    folders.get(top).push(file);
  }
  for (const [top, list] of folders) {
    const total = list.reduce((sum, file) => sum + file.size, 0);
    let done = 0, drawn = 0;
    const sub = el("span", { className: "sub", textContent: `Zipping ${list.length} files · ${human(total)}` });
    const fill = el("i");
    const row = el("li", { className: "item enter" }, el("span", { className: "type" }, icon("folder")),
      el("div", { className: "meta" }, el("span", { className: "name", textContent: `${top}.zip` }), sub, el("div", { className: "bar" }, fill)));
    $("queue").append(row);
    try {
      loose.push(await zipFolder(top, list, count => {
        done += count;
        const now = performance.now();
        if (now - drawn < 80 && done < total) return;
        drawn = now;
        fill.style.transform = `scaleX(${total ? done / total : 1})`;
        sub.textContent = `Zipping ${Math.round(total ? done * 100 / total : 100)}% · ${human(done)} of ${human(total)}`;
      }));
    } finally {
      fill.style.transform = "scaleX(1)";
      row.classList.add("leave");
      setTimeout(() => row.remove(), 300);
    }
  }
  return loose;
}

async function send(files, to = targets) {
  if (!files.length || !state) return;
  files = await packFolders(files);
  const tooBig = files.find(file => file.size > state.limit_bytes);
  if (tooBig) return toast(`${tooBig.name} is larger than ${state.limit_label}`);
  const wanted = await routes([...to]);
  if (!wanted.length) return;
  launch(wanted.flatMap(route => route.devices));
  for (const route of wanted) {
    const limit = route.peer ? await peerLimit(route.peer) : null;
    for (const file of files) {
      if (limit && file.size > limit.bytes) {
        toast(`${file.name} is ${human(file.size)}, but ${namesOf(route.devices)} only accepts files up to ${limit.label}. On that PC open Settings, then Sharing, then Largest file, and pick a bigger size. Your own setting does not matter here.`);
        continue;
      }
      const job = { file, route, xhr: null, done: false };
      job.sub = el("span", { className: "sub", textContent: `Waiting · ${human(file.size)}` });
      job.fill = el("i");
      job.row = el("li", { className: "item enter" }, el("span", { className: "type" }, icon(typeIcon(file.name))),
        el("div", { className: "meta" }, el("span", { className: "name", textContent: relName(file) }), job.sub, el("div", { className: "bar" }, job.fill)),
        iconButton("x", `Cancel ${file.name}`, () => { job.cancelled = true; job.xhr ? job.xhr.abort() : finish(job, "Cancelled", "bad"); }, "del"));
      $("queue").append(job.row);
      queue.push(job);
    }
  }
  pump();
}

/* ---------- send animation ---------- */

const center = element => {
  const box = element.getBoundingClientRect();
  return [box.left + box.width / 2, box.top + box.height / 2];
};
function effect(className, [x, y], keyframes, options) {
  const element = className === "plane" ? icon("send") : document.createElement("div");
  element.classList.add(className);
  document.body.append(element);
  const place = frame => ({ ...frame, transform: `translate(${frame.at ? frame.at[0] : x}px, ${frame.at ? frame.at[1] : y}px) translate(-50%, -50%) ${frame.transform || ""}`, at: undefined });
  element.animate(keyframes.map(place), { fill: "both", ...options }).onfinish = () => element.remove();
}
function ripple(point, delay = 0, size = 2.4) {
  effect("burst", point, [{ transform: "scale(.3)", opacity: .9 }, { transform: `scale(${size})`, opacity: 0 }], { duration: 650, delay, easing: "ease-out" });
}

// Paper planes with a short trail fly from the drop zone to every receiver, which then
// lights up. Sending to everyone also sends a wave out from this device.
function launch(devices) {
  if (!motion() || document.hidden) return;
  const drop = $("drop").getBoundingClientRect();
  const me = $("nodes").querySelector(".me b");
  if (!me) return;
  const nodes = [...$("nodes").querySelectorAll(".node:not(.me)")];
  const aims = devices.length ? nodes.filter(node => devices.some(device => device.id === node.dataset.id)) : nodes;
  const goals = aims.length ? aims.map(node => node.querySelector("b")) : [me];
  const start = drop.width ? [drop.left + drop.width / 2, drop.top + drop.height / 3] : center(me);
  if (!devices.length) [0, 140, 280].forEach(delay => ripple(center(me), delay, 6));
  ripple(start, 0, 3);
  goals.forEach((goal, index) => {
    const end = center(goal);
    const side = end[0] < start[0] ? -1 : 1;
    const bend = [(start[0] + end[0]) / 2 + side * 70, Math.min(start[1], end[1]) - 40];
    const angle = Math.atan2(end[1] - start[1], end[0] - start[0]) * 180 / Math.PI + 45;
    for (let trail = 0; trail < 4; trail++) {
      const size = 1 - trail * .2;
      effect("plane", start, [
        { at: start, transform: "rotate(0deg) scale(.4)", opacity: 0 },
        { at: bend, transform: `rotate(${angle}deg) scale(${1.5 * size})`, opacity: 1 - trail * .27, offset: .5 },
        { at: end, transform: `rotate(${angle}deg) scale(${.5 * size})`, opacity: 0 },
      ], { duration: 820, delay: index * 120 + trail * 55, easing: "cubic-bezier(.45,.05,.35,1)" });
    }
    const arrive = index * 120 + 760;
    ripple(end, arrive);
    ripple(end, arrive + 130);
    goal.animate([{ transform: "scale(1)" }, { transform: "scale(1.3)" }, { transform: "scale(.92)" }, { transform: "scale(1)" }],
      { duration: 460, delay: arrive, easing: "ease-out" });
  });
}

function pump() {
  while (active < 4 && queue.length) {
    const job = queue.shift();
    if (job.cancelled) continue;
    active++;
    start(job);
  }
}

// A queued file may start long after its link was made.
async function start(job) {
  const { peer, devices } = job.route;
  if (peer) {
    try { Object.assign(peer, await pairWith(devices[0])); }
    catch (error) { active--; finish(job, error.message, "bad"); return pump(); }
  }
  if (job.cancelled) { active--; return pump(); }
  upload(job);
}

function finish(job, message, tone) {
  if (job.done) return;
  job.done = true;
  job.sub.textContent = message;
  job.sub.className = `sub ${tone}`;
  if (tone === "good") {
    job.fill.style.transform = "scaleX(1)";
    job.row.classList.add("success");
    job.row.querySelector(".type").replaceChildren(icon("check"));
  }
  const wait = tone === "good" ? 2500 : 8000;
  setTimeout(() => job.row.classList.add("leave"), wait);
  setTimeout(() => job.row.remove(), wait + 300);
}

/* ---------- speed graph ---------- */
// Measures what this device sends; the last 60 seconds are drawn, finished files are remembered.
const speedSamples = Array(120).fill(0);
const running = new Set();
let speedLog = [];
try { speedLog = JSON.parse(localStorage.getItem("dropAirSpeeds")) || []; } catch (_) {}

function drawSpeed() {
  const now = speedSamples[speedSamples.length - 1];
  const top = Math.max(...speedSamples);
  const step = 600 / (speedSamples.length - 1);
  const line = speedSamples.map((value, i) => `${i ? "L" : "M"}${(i * step).toFixed(1)} ${(119 - (top ? value / top : 0) * 111).toFixed(1)}`).join("");
  $("speedGraph").querySelector(".line").setAttribute("d", line);
  $("speedGraph").querySelector(".area").setAttribute("d", `${line}L600 120L0 120Z`);
  $("speedNow").textContent = `${human(now)}/s`;
  $("speedPeak").textContent = top ? `Peak ${human(top)}/s` : "Nothing is being sent";
  $("speedScale").textContent = top ? `Top of graph: ${human(top)}/s` : "";
}

function drawSpeedLog() {
  const best = Math.max(1, ...speedLog.map(entry => entry.speed));
  $("speedLog").replaceChildren(...speedLog.map(entry => {
    const bar = el("i");
    bar.style.width = `${entry.speed / best * 100}%`;
    return el("li", {}, el("span", { className: "name", textContent: entry.name, title: entry.name }),
      el("span", { className: "sub", textContent: `${human(entry.size)} to ${entry.to} · ${ago(entry.at)}` }),
      el("b", { textContent: `${human(entry.speed)}/s` }), bar);
  }));
}

function logSpeed(job) {
  const seconds = Math.max((performance.now() - job.started) / 1000, .001);
  speedLog = [{ name: relName(job.file), size: job.file.size, speed: job.file.size / seconds, to: job.route.devices.length ? namesOf(job.route.devices) : "everyone", at: Date.now() / 1000 }, ...speedLog].slice(0, 8);
  try { localStorage.setItem("dropAirSpeeds", JSON.stringify(speedLog)); } catch (_) {}
  if (!$("speedPanel").hidden) drawSpeedLog();
}

setInterval(() => {
  speedSamples.shift();
  speedSamples.push([...running].reduce((sum, job) => sum + (job.speed || 0), 0));
  if (!$("speedPanel").hidden) drawSpeed();
}, 500);

function showSpeed(on) {
  $("speedPanel").hidden = !on;
  $("speedBtn").setAttribute("aria-pressed", on);
  $("speedBtn").title = $("speedBtn").ariaLabel = on ? "Hide speed graph" : "Show speed graph";
  try { localStorage.setItem("dropAirSpeedGraph", on ? "1" : ""); } catch (_) {}
  if (on) { drawSpeed(); drawSpeedLog(); }
}
$("speedBtn").onclick = () => showSpeed($("speedPanel").hidden);

function upload(job) {
  const { file, route } = job;
  const { peer, devices } = route;
  const xhr = job.xhr = new XMLHttpRequest();
  const params = new URLSearchParams({ name: relName(file), from: clientId });
  if (route.ids) params.set("to", route.ids);
  if (peer) { params.set("k", peer.key); if (peer.code) params.set("code", peer.code); }
  xhr.open("POST", `${peer ? peer.origin : ""}/api/upload?${params}`);
  xhr.setRequestHeader("Content-Type", "application/octet-stream");
  if (!peer) {
    xhr.setRequestHeader("X-Drop-Air-Key", key);
    xhr.setRequestHeader("X-Drop-Air-Code", encodeURIComponent(code));
  }
  job.started = performance.now();
  running.add(job);
  const samples = [[job.started, 0]];
  xhr.upload.onprogress = event => {
    const now = performance.now();
    samples.push([now, event.loaded]);
    while (samples.length > 2 && now - samples[0][0] > 3000) samples.shift();
    const speed = (event.loaded - samples[0][1]) / Math.max((now - samples[0][0]) / 1000, .001);
    job.speed = speed;
    job.fill.style.transform = `scaleX(${file.size ? event.loaded / file.size : 1})`;
    job.sub.textContent = `${human(event.loaded)} of ${human(file.size)} · ${human(speed)}/s · ${speed ? duration((file.size - event.loaded) / speed) : "…"} left`;
  };
  xhr.upload.onload = () => { job.speed = 0; };
  xhr.onloadend = () => {
    active--;
    running.delete(job);
    let data = {};
    try { data = JSON.parse(xhr.responseText); } catch (_) {}
    if (xhr.status >= 200 && xhr.status < 300) {
      logSpeed(job);
      finish(job, devices.length ? `Sent to ${namesOf(devices)}` : state.peers.length ? "Shared here. Select the other PC to send it there" : "Sent to everyone", "good");
    }
    else {
      if (peer) peerLinks.delete(devices[0].id);
      finish(job, job.cancelled ? "Cancelled" : data.error === "missing file" ? `${namesOf(devices)} runs an older Drop Air` : data.error || (peer ? `Connection to ${namesOf(devices)} was lost. Check its largest-file setting and free disk space.` : "Upload failed"), "bad");
    }
    pump();
    refresh();
  };
  xhr.send(file);
}

/* ---------- inputs ---------- */

$("pickBtn").onclick = () => { pickTarget = null; $("picker").click(); };
$("picker").onclick = () => { $("picker").value = ""; };
$("pickFolderBtn").onclick = () => { pickTarget = null; $("folderPicker").click(); };
$("folderPicker").onclick = () => { $("folderPicker").value = ""; };
$("folderPicker").onchange = () => {
  const files = [...$("folderPicker").files];
  if (!files.length) return toast("That folder is empty");
  send(files, targets);
};
$("picker").onchange = () => { send([...$("picker").files], pickTarget || targets); pickTarget = null; };

const drop = $("drop");
let depth = 0;
window.addEventListener("dragenter", () => { depth++; drop.classList.add("over"); });
window.addEventListener("dragleave", () => { if (--depth <= 0) drop.classList.remove("over"); });
window.addEventListener("dragover", event => event.preventDefault());
window.addEventListener("drop", event => {
  event.preventDefault();
  depth = 0;
  drop.classList.remove("over");
  filesFromDrop(event.dataTransfer).then(files => send(files));
});

// Text and pasted text go where "Send to" says, like files.
async function sendText(text) {
  const wanted = await routes([...targets]);
  if (!wanted.length) return false;
  launch(wanted.flatMap(route => route.devices));
  for (const { ids, devices, peer } of wanted) {
    if (!peer) {
      await api("/api/text", { method: "POST", body: { text, to: ids, from: clientId } });
      continue;
    }
    const query = `k=${encodeURIComponent(peer.key)}${peer.code ? `&code=${encodeURIComponent(peer.code)}` : ""}`;
    const response = await fetch(`${peer.origin}/api/text?${query}`, { method: "POST", headers: { "Content-Type": "application/json" }, body: JSON.stringify({ text }) });
    if (!response.ok) { peerLinks.delete(devices[0].id); throw new Error(`${devices[0].name} did not take the text`); }
  }
  toast(targets.length ? `Text sent only to ${namesOf(targets)}` : "Text shared with everyone");
  await refresh();
}
$("textForm").onsubmit = event => {
  event.preventDefault();
  const text = $("textInput").value;
  if (text.trim()) sendText(text).then(sent => { if (sent !== false) $("textInput").value = ""; }).catch(report);
};
$("textInput").onkeydown = event => { if (event.key === "Enter" && (event.ctrlKey || event.metaKey)) $("textForm").requestSubmit(); };

const stamp = () => new Date().toISOString().slice(0, 19).replace(/[T:]/g, "-");
const named = file => file.name === "image.png" || !file.name ? new File([file], `pasted-${stamp()}.${(file.type.split("/")[1] || "bin")}`, { type: file.type }) : file;
// Sends whatever a paste event carries. Returns false when it carried nothing usable.
function sendPasted(data) {
  const files = [...data.files].map(named);
  const text = data.getData("text/plain");
  if (files.length) send(files);
  else if (text.trim()) sendText(text).catch(report);
  else return false;
  return true;
}
document.addEventListener("paste", event => {
  const box = event.target.closest?.("#pasteBox");
  const typing = !box && event.target.closest?.("input,textarea");
  // Text typed into a field pastes normally; a picture pasted there is sent.
  if (typing && !(event.target.id === "textInput" && event.clipboardData.files.length)) return;
  if (sendPasted(event.clipboardData)) {
    event.preventDefault();
    closeDialog($("pasteDialog"));
  }
});
// Some phone browsers insert the picture instead of handing it to the paste event, and
// keyboard clipboard suggestions (Gboard, iOS) insert text without any paste event.
const pasteText = () => $("pasteBox").innerText.replace(/ /g, " ");
async function takePasteBox() {
  const image = $("pasteBox").querySelector("img");
  if (image) {
    try {
      const blob = await (await fetch(image.src)).blob();
      send([named(new File([blob], "image.png", { type: blob.type }))]);
      closeDialog($("pasteDialog"));
    } catch (_) { toast("This picture could not be read. Use Choose files."); }
  } else if (pasteText().trim()) {
    sendText(pasteText()).catch(report);
    closeDialog($("pasteDialog"));
  }
  $("pasteBox").replaceChildren();
  $("pasteSend").hidden = true;
}
$("pasteBox").addEventListener("input", event => {
  if ($("pasteBox").querySelector("img")) return takePasteBox();
  const pasted = event.inputType === "insertFromPaste" || (event.data && event.data.length > 1 && !event.isComposing);
  if (pasted) return takePasteBox();
  $("pasteSend").hidden = !pasteText().trim();
});
$("pasteSend").onclick = takePasteBox;
function openPasteBox() {
  $("pasteBox").replaceChildren();
  $("pasteSend").hidden = true;
  $("pasteDialog").showModal();
  $("pasteBox").focus();
}
$("pasteBtn").onclick = async () => {
  // Reading the clipboard from a button only works on the host (http://127.0.0.1).
  // Phones reach Drop Air over plain http, where browsers do not allow it.
  if (!window.isSecureContext || !navigator.clipboard) return openPasteBox();
  try {
    const items = navigator.clipboard.read ? await navigator.clipboard.read() : [];
    for (const item of items) {
      const type = item.types.find(t => t.startsWith("image/"));
      if (type) return send([named(new File([await item.getType(type)], "image.png", { type }))]);
    }
    const text = await navigator.clipboard.readText();
    if (text.trim()) return await sendText(text);
    toast("Clipboard is empty");
  } catch (_) {
    openPasteBox();
  }
};

for (const [tab, name] of [[$("tabSend"), "send"], [$("tabReceive"), "receive"]]) {
  tab.onclick = () => {
    document.querySelector(".lanes").dataset.tab = name;
    document.querySelector(".tabs").dataset.tab = name;
    $("tabSend").setAttribute("aria-selected", name === "send");
    $("tabReceive").setAttribute("aria-selected", name === "receive");
  };
}

function setTheme(theme) {
  document.documentElement.dataset.theme = theme;
  try { localStorage.setItem("dropAirTheme", theme); } catch (_) {}
  document.querySelectorAll("[data-theme-value]").forEach(button => button.setAttribute("aria-pressed", button.dataset.themeValue === theme));
}
const currentTheme = () => document.documentElement.dataset.theme === "light" ? "light" : "dark";
$("themeBtn").onclick = () => setTheme(currentTheme() === "dark" ? "light" : "dark");
$("networkBtn").onclick = async () => {
  const mode = ({ auto: "ethernet", ethernet: "wifi", wifi: "auto" })[state.settings?.network_mode] || "ethernet";
  try {
    await api("/api/settings", { method: "POST", body: { network_mode: mode } });
    peerLinks.clear();
    toast(({ ethernet: "Ethernet only", wifi: "Wi-Fi only", auto: "Automatic" })[mode]);
    await refresh();
  } catch (error) { report(error); }
};
document.querySelectorAll("[data-theme-value]").forEach(button => { button.onclick = () => setTheme(button.dataset.themeValue); });
document.querySelectorAll("[data-close]").forEach(button => { button.onclick = () => closeDialog(button.closest("dialog")); });
document.querySelectorAll("dialog:not(#confirmDialog)").forEach(dialog => {
  // Escape closes with the same animation as the close button.
  dialog.addEventListener("cancel", event => { event.preventDefault(); closeDialog(dialog); });
});
$("allBtn").onclick = async () => {
  for (const button of $("files").querySelectorAll('.actions [title^="Save "], .actions a[download]')) {
    button.click();
    await new Promise(resolve => setTimeout(resolve, 350));
  }
};
$("qrBtn").onclick = () => { $("qrDialog").showModal(); $("qrDialog").focus(); };
$("copyLink").onclick = () => copy(state.public_url);
$("gateForm").onsubmit = event => { event.preventDefault(); code = $("gateCode").value.trim(); refresh(); };

/* ---------- host settings ---------- */

const form = $("settingsForm");
// Chips and custom inputs edit the same value; the inputs hold the truth.
const fields = () => [...form.querySelectorAll("input[name]")];
const field = name => form.querySelector(`input[name="${name}"]`);
function markChips() {
  document.querySelectorAll(".chips").forEach(group => {
    const value = Number(field(group.dataset.for).value);
    group.querySelectorAll("button").forEach(button => button.setAttribute("aria-pressed", Number(button.dataset.value) === value));
  });
}
const changedSettings = () => { markChips(); $("saveBar").hidden = false; };
document.querySelectorAll(".chips button").forEach(button => {
  button.onclick = () => {
    field(button.parentNode.dataset.for).value = button.dataset.value;
    changedSettings();
  };
});
form.addEventListener("input", changedSettings);
$("settingsBtn").onclick = () => {
  for (const input of fields()) {
    if (input.type === "checkbox") input.checked = !!state.settings[input.name];
    else input.value = state.settings[input.name] ?? "";
  }
  markChips();
  setTheme(currentTheme());
  $("saveBar").hidden = true;
  $("settingsDialog").showModal();
  $("settingsDialog").focus();
  if (state.admin) checkUpdates(false);
};
form.onsubmit = async event => {
  event.preventDefault();
  const body = {};
  for (const input of fields()) {
    body[input.name] = input.type === "checkbox" ? input.checked : input.type === "number" ? Number(input.value) : input.value;
  }
  try {
    const { settings } = await api("/api/settings", { method: "POST", body });
    code = settings.access_code;
    closeDialog($("settingsDialog"));
    setTimeout(() => toast("Settings saved"), 220);
    refresh();
  } catch (error) { report(error); }
};
document.querySelectorAll("[data-clean]").forEach(button => {
  button.onclick = async () => {
    const what = button.dataset.clean === "uploads" ? "all shared files" : "all shared text";
    $("settingsDialog").close();
    if (await confirmBox("Delete?", `This deletes ${what} on the host PC.`, "Delete")) {
      api("/api/admin/cleanup", { method: "POST", body: { target: button.dataset.clean } }).then(() => { toast("Cleared"); refresh(); }).catch(report);
    }
  };
});
$("rediscover").onclick = () => api("/api/admin/rediscover", { method: "POST" }).then(() => toast("Searching again")).catch(report);
$("firewall").onclick = () => api("/api/admin/firewall", { method: "POST" }).catch(report);
$("folderBtn").onclick = () => api("/api/admin/reveal", { method: "POST" }).catch(report);
$("quitBtn").onclick = async () => {
  $("settingsDialog").close();
  if (!await confirmBox("Quit Drop Air?", "Sharing stops and shared files are removed.", "Quit")) return;
  await api("/api/admin/quit", { method: "POST" }).catch(report);
  clearTimeout(timer);
  refresh = async () => {};
  $("gate").hidden = false;
  $("gateTitle").textContent = "Drop Air stopped";
  $("gateText").textContent = "You can close this window.";
  $("gateCode").hidden = $("gateForm").querySelector("button").hidden = true;
};

let updateOffered = false, updateSamples = [];
function showUpdate(status) {
  const phase = status.phase || "";
  if (status.message) $("updateText").textContent = status.message;
  const bar = $("updateProgress");
  bar.hidden = !status.running;
  if (phase === "downloading" || status.percent > 0) bar.value = status.percent;
  else bar.removeAttribute("value");
  let detail = "";
  if (status.running && phase === "downloading") {
    const now = performance.now();
    updateSamples.push([now, status.done]);
    while (updateSamples.length > 2 && now - updateSamples[0][0] > 3000) updateSamples.shift();
    const speed = (status.done - updateSamples[0][1]) / Math.max((now - updateSamples[0][0]) / 1000, .001);
    detail = `${human(status.done)} of ${human(status.total)} · ${human(speed)}/s`;
  } else updateSamples = [];
  $("updateDetail").textContent = detail;
  $("cancelUpdate").hidden = !status.cancellable;
  $("restartUpdate").hidden = phase !== "ready";
  $("checkUpdate").disabled = !!status.running;
  $("installUpdate").hidden = !updateOffered || status.running || phase === "ready" || phase === "installer";
  $("installUpdate").textContent = phase === "error" || phase === "cancelled" || phase === "manual" ? "Try again" : "Install";
}
async function watchUpdate() {
  for (;;) {
    const status = await api("/api/admin/update/status");
    showUpdate(status);
    if (!status.running) return status;
    await new Promise(resolve => setTimeout(resolve, 500));
  }
}
const INSTALL_TYPES = { "windows-setup": "Windows, installed", "windows-portable": "Windows, portable", "linux-portable": "Linux, portable", "linux-deb": "Linux, .deb package", flatpak: "Flatpak", unsupported: "this copy cannot update itself" };
async function checkUpdates(force) {
  if (force) $("updateText").textContent = "Checking…";
  try {
    const info = await api(`/api/admin/update${force ? "?force=1" : ""}`);
    updateOffered = info.update_available;
    $("updateText").textContent = info.message;
    $("updateVersions").textContent = `Installed ${info.current_version}${info.latest_version ? ` · available ${info.latest_version}, ${human(info.size)}` : ""} · ${INSTALL_TYPES[info.install_type] || ""}`;
    $("autoInstallRow").hidden = !info.automatic;
    $("updateNotes").textContent = info.notes || "";
    $("updateNotesBox").hidden = !info.notes;
  } catch (error) { $("updateText").textContent = error.message; }
  const status = await api("/api/admin/update/status").catch(() => null);
  if (!status) return;
  if (status.running) watchUpdate().catch(report);
  else showUpdate({ ...status, message: status.phase ? status.message : "" });
}
$("checkUpdate").onclick = () => checkUpdates(true);
async function install() {
  try {
    await api("/api/admin/update", { method: "POST" });
    updateOffered = true;
    await watchUpdate();
  } catch (error) { report(error); }
}
$("installUpdate").onclick = install;
$("cancelUpdate").onclick = () => api("/api/admin/update/cancel", { method: "POST" }).catch(report);
$("restartUpdate").onclick = async () => {
  try {
    await api("/api/admin/update/restart", { method: "POST" });
    $("updateText").textContent = "Restarting Drop Air…";
  } catch (error) { report(error); }
};

/* ---------- desktop window ---------- */

// Only the app's own window has this channel; a browser on another device never does.
const host = window.ipc && window.dropAirDesktop;
if (host && host.customFrame) {
  const root = document.documentElement, post = message => window.ipc.postMessage(message);
  root.dataset.frame = "custom";
  $("winctl").hidden = false;
  $("winMin").onclick = () => post("min");
  $("winMax").onclick = () => post("max");
  $("winClose").onclick = () => post("close");
  let maximized = false, grab = null;
  window.dropAirMaximized = value => {
    maximized = value;
    $("winMax").querySelector("use").setAttribute("href", value ? "#i-restore" : "#i-max");
    $("winMax").title = value ? "Restore" : "Maximize";
    $("winMax").setAttribute("aria-label", $("winMax").title);
  };
  const edgeAt = event => maximized ? "" : (event.clientY < 6 ? "n" : event.clientY > innerHeight - 6 ? "s" : "") + (event.clientX < 6 ? "w" : event.clientX > innerWidth - 6 ? "e" : "");
  const onBar = event => event.target.closest(".top") && !event.target.closest("button, a, input, select");
  document.addEventListener("mousedown", event => {
    if (event.button !== 0) return;
    const edge = edgeAt(event);
    if (edge) { event.preventDefault(); event.stopPropagation(); post(`resize ${edge}`); }
    else if (onBar(event) && event.detail === 1) grab = [event.clientX, event.clientY];
  }, true);
  // Moving starts only once the pointer moves, so a double click still reaches the page.
  document.addEventListener("mousemove", event => {
    const edge = edgeAt(event);
    root.style.cursor = edge ? `${edge}-resize` : "";
    if (grab && event.buttons === 1 && Math.hypot(event.clientX - grab[0], event.clientY - grab[1]) > 4) { grab = null; post("drag"); }
  });
  document.addEventListener("mouseup", () => { grab = null; });
  document.addEventListener("dblclick", event => { if (onBar(event) && !edgeAt(event)) post("max"); });
}
// Tells the app that the page really runs here: styles applied, scripts run, server answering.
let reported = false;
function reportReady() {
  if (reported || !host) return;
  reported = true;
  const facts = {
    styles: getComputedStyle(document.querySelector(".top")).display === "flex",
    api: true,
    frame: !$("winctl").hidden === !!host.customFrame,
    engine: (navigator.userAgent.match(/AppleWebKit\/[\d.]+/) || [""])[0],
    size: `${innerWidth}x${innerHeight}`,
    scale: devicePixelRatio,
  };
  window.ipc.postMessage(`ready ${JSON.stringify(facts)}`);
}
$("switchRust").onclick = async () => {
  if (!await confirmBox("Switch to the Rust version?", "Drop Air downloads the Rust installer, closes, and starts it. Your settings stay.", "Download and switch")) return;
  $("settingsDialog").showModal();
  $("settingsDialog").focus();
  $("installUpdate").hidden = true;
  install();
};
refresh();
try { if (localStorage.getItem("dropAirSpeedGraph")) showSpeed(true); } catch (_) {}
