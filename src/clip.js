const { invoke } = window.__TAURI__.core;
const { listen } = window.__TAURI__.event;
const $ = (id) => document.getElementById(id);
const esc = (s) => String(s ?? "").replace(/[&<>"]/g, (c) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;" })[c]);

const boot = await invoke("boot");
let items = boot.items;
let S = boot.settings;
if (boot.platform === "macos") document.querySelector("#opt-auto").previousElementSibling.textContent = "Start at login";

let toastT;
function toast(msg) {
  const t = $("toast");
  t.textContent = msg;
  t.classList.add("show");
  clearTimeout(toastT);
  toastT = setTimeout(() => t.classList.remove("show"), 2600);
}
const ago = (ms) => { const s = (Date.now() - ms) / 1000; return s < 45 ? "just now" : s < 3600 ? Math.round(s / 60) + " min ago" : s < 86400 ? Math.round(s / 3600) + " h ago" : Math.round(s / 86400) + " d ago"; };
const base = (p) => p.split(/[\\/]/).filter(Boolean).pop() || p;

function kindOf(it) {
  if (it.kind !== "text") return it.kind;
  const t = it.text.trim();
  if (/^(https?:\/\/|www\.)\S+$/i.test(t)) return "link";
  if (/[{};]\s*$|^\s*(const|let|fn|def|import|#include|function|class|public|<\w)/m.test(t) && t.includes("\n")) return "code";
  return "text";
}
function body(it) {
  const k = kindOf(it);
  if (it.kind === "image") return `<div class="thumb"><img src="${it.thumb}" alt="" /><span>${it.w}×${it.h}</span></div>`;
  if (it.kind === "files") return `<div class="files">${it.files.slice(0, 4).map((f) => `<div title="${esc(f)}"><b>${esc(base(f))}</b></div>`).join("")}${it.files.length > 4 ? `<div>+${it.files.length - 4} more</div>` : ""}</div>`;
  return `<div class="prev ${k === "code" ? "mono" : ""} ${k === "link" ? "link" : ""}">${esc(it.text.slice(0, 900))}</div>`;
}
function meta(it) {
  const k = kindOf(it);
  const label = { text: "TEXT", link: "LINK", code: "CODE", image: "IMAGE", files: it.files?.length > 1 ? `${it.files.length} FILES` : "FILE" }[k];
  const size = it.kind === "text" ? `${it.text.length.toLocaleString()} chars` : "";
  return `<span class="chip k-${k}">${label}</span>${it.source ? `<span class="src">from ${esc(it.source)}</span>` : ""}<span class="grow"></span>${size ? `<span class="sz">${size} · </span>` : ""}<span>${ago(it.t)}</span><button class="del" title="Remove from history">✕</button>`;
}
function render() {
  let html = "";
  for (let i = 0; i < 5; i++) {
    const it = items[i];
    html += it
      ? `<div class="slot ${i === 0 ? "top" : ""}" data-id="${it.id}" title="Click to copy"><div class="num">${i + 1}</div><div class="body"><div class="meta">${meta(it)}</div>${body(it)}</div></div>`
      : `<div class="slot empty"><div class="num">${i + 1}</div><div class="body">EMPTY</div></div>`;
  }
  $("slots").innerHTML = html;
  $("slots").querySelectorAll(".slot[data-id]").forEach((el) => {
    el.onclick = (e) => {
      if (e.target.closest(".del")) { invoke("delete_item", { id: el.dataset.id }); return; }
      copy(el.dataset.id, el);
    };
  });
}
async function copy(id, el) {
  try {
    await invoke("copy_item", { id });
    el = el || $("slots").querySelector(`.slot[data-id="${id}"]`);
    if (el) { const f = document.createElement("div"); f.className = "flash"; f.textContent = "COPIED"; el.appendChild(f); }
  } catch (e) { toast(String(e)); }
}

// ───── header controls ─────
function syncControls() {
  $("pin").classList.toggle("on", S.pinned);
  $("opt-pin").classList.toggle("on", S.pinned);
  $("opt-auto").classList.toggle("on", S.autostart);
  $("opt-persist").classList.toggle("on", S.persist);
  document.querySelectorAll(".dp").forEach((b) => b.classList.toggle("on", b.dataset.a === S.anchor));
}
const save = (patch) => { S = { ...S, ...patch }; syncControls(); invoke("set_settings", { settings: S }); };
$("pin").onclick = () => save({ pinned: !S.pinned });
$("opt-pin").onclick = () => save({ pinned: !S.pinned });
$("opt-auto").onclick = () => save({ autostart: !S.autostart });
$("opt-persist").onclick = () => save({ persist: !S.persist });
document.querySelectorAll(".dp").forEach((b) => (b.onclick = () => { save({ anchor: b.dataset.a }); closePops(); }));
const pops = { anchor: $("pop-anchor"), gear: $("pop-gear") };
function closePops() { Object.values(pops).forEach((p) => p.classList.add("hidden")); }
$("anchor").onclick = (e) => { e.stopPropagation(); const h = pops.anchor.classList.contains("hidden"); closePops(); if (h) pops.anchor.classList.remove("hidden"); };
$("gear").onclick = (e) => { e.stopPropagation(); const h = pops.gear.classList.contains("hidden"); closePops(); if (h) pops.gear.classList.remove("hidden"); };
document.addEventListener("mousedown", (e) => { if (!e.target.closest(".pop") && !e.target.closest(".ib")) closePops(); });
$("close").onclick = () => invoke("hide_window");
$("clear").onclick = () => { invoke("clear_history"); closePops(); };
$("quit").onclick = () => invoke("quit");

window.addEventListener("keydown", (e) => {
  if (e.key >= "1" && e.key <= "5" && !e.ctrlKey && !e.altKey) { const it = items[+e.key - 1]; if (it) copy(it.id); }
  if (e.key === "Escape") { if (!pops.anchor.classList.contains("hidden") || !pops.gear.classList.contains("hidden")) closePops(); else invoke("hide_window"); }
});

listen("history", (e) => { items = e.payload; render(); });
listen("settings", (e) => { S = e.payload; syncControls(); });
listen("layout", (e) => document.body.classList.toggle("horiz", !!e.payload));
listen("shown", () => { closePops(); render(); });
setInterval(render, 30000);

document.body.classList.toggle("horiz", S.anchor === "top" || S.anchor === "bottom");
// Windows' enlarged "Text size" can push the wordmark past the header: shrink just the wordmark to fit
function fitWordmark() {
  const wm = document.querySelector(".wordmark"), brand = document.querySelector(".brand"), logo = document.querySelector(".logo");
  wm.style.zoom = 1;
  const avail = brand.clientWidth - (document.body.classList.contains("horiz") ? 0 : (logo?.offsetWidth || 0) + 8);
  if (wm.scrollWidth > avail && avail > 0) wm.style.zoom = avail / wm.scrollWidth;
}
window.addEventListener("resize", fitWordmark);
new MutationObserver(fitWordmark).observe(document.body, { attributes: true, attributeFilter: ["class"] });
setTimeout(fitWordmark, 50);
syncControls();
render();
