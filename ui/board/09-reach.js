/* Reaching a section (2.8, plan e91e53a929, audit 697f32c877).
 *
 * A board opened as a map at 12 to 19 % and said nothing of how to get
 * closer: the zoom was a wheel with a key held, or four letters; nothing on
 * it took the focus; a right-click did nothing; and the bar's controls went
 * past its edge once the chips were many. What is here, all of it in the
 * board's own chunk:
 *
 *   the bar      the title left, the controls right, both always there; the
 *                chips take what is between and fade where they are cut, and
 *                "9 sections ▾" lists every one (03-list.js draws it).
 *   the zoom     − 19 % + and Fit, in the bar. Double-click or Enter on a
 *                section zooms to it, as wide as it reads, from its top.
 *   the keys     Tab reaches the sections, the arrows go to the nearest one
 *                that way, Enter zooms, Space picks. One stop on Tab's way,
 *                as a toolbar is, not one a section.
 *   right-click  the foot bar's actions, for the section under the pointer.
 *   the names    above their sheet where there is room, else inside its top
 *                left corner (`gaps`): snyvi never moves a section Claude
 *                placed to make room for a name.
 *
 * What shuts the bar's boxes and the right-click's is the one rule every
 * menu goes by (ui/pop.js).
 */

/** The rule, once it is in; the boxes open without it until then. */
let menuRule = null;
import(`/assets/pop.js${new URL(import.meta.url).search}`).then(m => { menuRule = m; }, () => {});

/** Which of the bar's boxes is open: "secs", "hidden", "look", or "". */
let boxOpen = "";
const BOX = { secs: ["[data-bd-secs]", ".bd-secbox"], hidden: ["[data-bd-hidden]", ".bd-hidbox"], look: ["[data-bd-look]", ".bd-look"] };

/** Open or shut one of the bar's boxes, under its button. */
function boxToggle(k) {
  boxOpen = boxOpen === k ? "" : k;
  if (boxOpen) menuRule?.open({ btn: () => list && list.querySelector(BOX[k][0]), box: () => list && list.querySelector(BOX[k][1]),
    shut: () => { if (boxOpen === k) { boxOpen = ""; paintList(); } } });
  paintList();
  if (boxOpen) list.querySelector(`${BOX[k][1]} button`)?.focus({ preventScroll: true });
}

/** "9 sections ▾": every section on the board, in its order. */
function secsHtml(esc) {
  const fs = shown();
  if (!fs.length) return "";
  const on = boxOpen === "secs";
  return `<button type="button" class="bd-chip bd-secs" data-bd-secs aria-haspopup="true" aria-expanded="${on}" data-tip="Every section" data-tip-sub="press one to zoom to it">${fs.length}<span class="bd-wide"> ${fs.length === 1 ? "section" : "sections"}</span> <i aria-hidden="true">▾</i></button>` +
    (on ? `<div class="bd-boards bd-secbox" role="group" aria-label="Every section">` + fs.map(f =>
      `<button type="button" class="bd-brow${picked.includes(f.id) ? " bd-on" : ""}" data-bd-to="${esc(f.id)}"><span>${esc(f.name || f.id)}</span><span class="bd-quiet">${esc(sizeSaid(f))}</span></button>`).join("") + `</div>` : "");
}

/** The zoom, in the bar. The number is written by `reachMoved`. */
const zoomHtml = () => shown().length ? `<span class="bd-zoom" role="group" aria-label="Zoom">` +
  `<button type="button" data-bd-zoom="out" aria-label="Zoom out" data-tip="Zoom out" data-key="-">−</button><span class="bd-pct" aria-hidden="true"></span>` +
  `<button type="button" data-bd-zoom="in" aria-label="Zoom in" data-tip="Zoom in" data-key="+">+</button>` +
  `<button type="button" class="bd-fit" data-bd-zoom="fit" data-tip="Fit" data-tip-sub="the whole board" data-key="0">Fit</button></span>` : "";

/** A press on the sections list or the zoom. True when it was one. */
function reachClick(e) {
  if (e.target.closest("[data-bd-secs]")) { boxToggle("secs"); return true; }
  const to = e.target.closest("[data-bd-to]"), z = e.target.closest("[data-bd-zoom]");
  if (to) {
    const f = shown().find(x => x.id === to.dataset.bdTo);
    boxOpen = "";
    if (f) { pick(f.id, false); zoomTo(f); }
    paintList();
    if (f) elOf(f.id)?.focus({ preventScroll: true });
    return true;
  }
  if (!z) return false;
  if (z.dataset.bdZoom === "fit") { touched = true; fit(); return true; }
  touched = true;
  const r = host.getBoundingClientRect();
  zoomAt(z.dataset.bdZoom === "in" ? 1.25 : 0.8, r.left + r.width / 2, r.top + r.height / 2);
  return true;
}

/** Arrows in the sections list. */
function secsKey(e) {
  if (e.key !== "ArrowDown" && e.key !== "ArrowUp") return;
  const bs = [...list.querySelectorAll(".bd-secbox button, .bd-hidbox button")], i = bs.indexOf(e.target);
  if (i < 0) return;
  e.preventDefault(); e.stopPropagation();
  bs[(i + (e.key === "ArrowDown" ? 1 : bs.length - 1)) % bs.length].focus();
}

/* ---------- zooming to one ---------- */

/** Under the bar, with its name's line: where a section zoomed to starts. */
const READ_TOP = 72;
/** The foot bar's, at the other end. */
const FOOT_PX = 56;
/** Zoom to `f` to read it: its full width, never larger than life, from its
 *  top. One that is all in view then stands in the middle. */
function zoomTo(f) {
  if (!f || !host) return;
  const k = Math.max(ZOOM_MIN, Math.min(1, (hostBox.w - 2 * FIT_PAD) / Math.max(1, f.w))), h = heightOf(f) * k;
  const room = hostBox.h - READ_TOP - FOOT_PX;
  touched = true;
  view = { k, x: (hostBox.w - f.w * k) / 2 - f.x * k, y: READ_TOP + Math.max(0, (room - h) / 2) - f.y * k };
  applyView();
}

const elOf = id => world && world.querySelector(`:scope > .bd-frame[data-id="${CSS.escape(id)}"]`);

/** Two presses on one section are a double-click: the board has the pointer
 *  while it is down, so the browser's own is the board's, not the section's. */
let lastPress = null;
function pressed(id, e) {
  const was = lastPress, now = e.timeStamp;   // when it was pressed, not when a busy page got to it
  lastPress = { id, t: now, x: e.clientX, y: e.clientY };
  if (!was || !id || was.id !== id || now - was.t > 450 || Math.hypot(e.clientX - was.x, e.clientY - was.y) > 6) return;
  lastPress = null;
  zoomTo(shown().find(f => f.id === id));
}

/* ---------- the keys ---------- */

/** The section Tab stops at: the last one that had the focus, else the one
 *  picked, else the first. */
let stopAt = "";
function stops() {
  if (!world) return;
  const fs = shown();
  if (!fs.some(f => f.id === stopAt)) stopAt = (fs.find(f => picked.includes(f.id)) || fs[0] || {}).id || "";
  for (const f of fs) {
    const el = elOf(f.id);
    if (!el) continue;
    const t = f.id === stopAt ? 0 : -1;
    if (el.tabIndex !== t || !el.hasAttribute("tabindex")) el.tabIndex = t;
    el.setAttribute("aria-label", `${f.name || f.id}${picked.includes(f.id) ? ", picked" : ""}`);
  }
}

/** A section with the focus is in view: moved to as little as it takes. */
function seen(f) {
  const k = view.k, x0 = f.x * k + view.x, y0 = f.y * k + view.y, x1 = x0 + f.w * k, y1 = y0 + heightOf(f) * k;
  const by = (a, b, lo, hi) => (b - a > hi - lo || a < lo ? lo - a : b > hi ? hi - b : 0);
  const dx = x1 < 40 || x0 > hostBox.w - 40 || b2(x0, x1, hostBox.w) ? by(x0, x1, 16, hostBox.w - 16) : 0;
  const dy = y1 < READ_TOP + 40 || y0 > hostBox.h - 100 || b2(y0, y1, hostBox.h) ? by(y0, y1, READ_TOP, hostBox.h - 60) : 0;
  if (!dx && !dy) return;
  touched = true;
  view.x += dx; view.y += dy;
  applyView();
}
/** Cut by an edge though it would fit whole. */
const b2 = (a, b, size) => b - a < size - 40 && (a < 0 || b > size);

/** The nearest section from `f` the way the arrow points: what is straight
 *  ahead, beside any part of its side, before anything off to a side. */
function nearest(f, key) {
  const mid = g => ({ x: g.x + g.w / 2, y: g.y + heightOf(g) / 2 }), at = mid(f);
  const [ax, sign] = { ArrowRight: ["x", 1], ArrowLeft: ["x", -1], ArrowDown: ["y", 1], ArrowUp: ["y", -1] }[key], cross = ax === "x" ? "y" : "x";
  const span = g => (ax === "x" ? [g.y, g.y + heightOf(g)] : [g.x, g.x + g.w]), [s0, s1] = span(f);
  let best = null, bd = Infinity;
  const AHEAD = 1e6;
  for (const g of shown()) {
    if (g.id === f.id) continue;
    const m = mid(g), on = (m[ax] - at[ax]) * sign;
    if (on <= 0) continue;
    const [g0, g1] = span(g), off = Math.max(0, g0 - s1, s0 - g1);
    const d = (off ? AHEAD : 0) + on + 2 * off + Math.abs(m[cross] - at[cross]) * 0.1;
    if (d < bd) { bd = d; best = g; }
  }
  return best;
}

/** A key on a section, or on the board itself. True when it was one of ours. */
function reachKey(e) {
  const el = e.target.closest(".bd-frame");
  if (!el && e.target !== host) return false;
  const f = shown().find(x => x.id === (el ? el.dataset.id : ""));
  const go = g => { if (!g) return; stopAt = g.id; stops(); seen(g); elOf(g.id)?.focus({ preventScroll: true }); };
  if (/^Arrow/.test(e.key)) { go(f ? nearest(f, e.key) : shown().find(x => x.id === stopAt) || shown()[0]); return true; }
  if (!f) return false;
  if (e.key === "Enter") { pick(f.id, false); zoomTo(f); return true; }
  if (e.key === " ") { pick(f.id, e.shiftKey || (picked.length === 1 && picked[0] === f.id)); return true; }
  return false;
}

/** The focus came to a section, by Tab, an arrow or a press. */
function reachFocus(e) {
  // The browser scrolls what it focuses into view, and the board is moved
  // by its own hand only.
  host.scrollLeft = host.scrollTop = 0;
  const el = e.target.closest?.(".bd-frame");
  if (!el || el.dataset.id === stopAt) return;
  stopAt = el.dataset.id;
  stops();
}

/* ---------- a right-click ---------- */

/** The menu under the pointer, while it is open. */
let ctxEl = null;
function ctxShut() { ctxEl?.remove(); ctxEl = null; }

/** The foot bar's actions for the section right-clicked, which is picked by
 *  it, as a press is; one of several picked keeps them all. */
function reachMenu(e) {
  const el = e.target.closest?.(".bd-frame");
  if (!el || !board) return;
  e.preventDefault(); e.stopPropagation();
  const id = el.dataset.id;
  if (!picked.includes(id)) pick(id, false);
  const fs = pickedFrames(), r = host.getBoundingClientRect(), b = el.getBoundingClientRect();
  // By the menu key there is no pointer: the section's own corner.
  const key = e.button !== 2, x = key ? b.left + 12 : e.clientX, y = key ? b.top + 12 : e.clientY;
  const box = Object.assign(document.createElement("div"), { className: "bd-ctx" });
  box.setAttribute("role", "menu");
  box.setAttribute("aria-label", fs.map(f => f.name || f.id).join(", "));
  menuRule?.open({ from: el, back: el, box: () => ctxEl === box ? box : null, shut: () => { if (ctxEl === box) ctxShut(); } });
  ctxShut();
  box.innerHTML = `<div class="bd-ctx-h">${o.esc(fs.map(f => f.name || f.id).join(", "))}</div>` +
    (fs.length === 1 ? `<button type="button" role="menuitem" data-bd-act="zoom"><span>Zoom to it</span><kbd>Enter</kbd></button>` : "") +
    actsOf(fs).map(a => `<button type="button" role="menuitem" data-bd-act="${a.a}"${a.off ? " disabled" : ""}><span>${o.esc(a.menu || a.label)}</span></button>`).join("");
  box.addEventListener("click", e2 => {
    const a = e2.target.closest("[data-bd-act]");
    if (!a) return;
    ctxShut();
    if (a.dataset.bdAct === "zoom") { zoomTo(pickedFrames()[0]); el.focus({ preventScroll: true }); } else barClick(e2);
  });
  box.addEventListener("keydown", e2 => {
    const bs = [...box.querySelectorAll("button:not(:disabled)")], i = bs.indexOf(document.activeElement);
    const to = { ArrowDown: i + 1, ArrowUp: i - 1, Home: 0, End: -1 }[e2.key];
    if (e2.key === "Tab") { ctxShut(); el.focus({ preventScroll: true }); }
    else if (to != null) bs[(to + bs.length) % bs.length].focus();
    else { if (e2.key !== "Enter" && e2.key !== " ") return; e2.stopPropagation(); return; }
    e2.preventDefault(); e2.stopPropagation();
  });
  ctxEl = box;
  host.append(box);
  box.style.left = `${Math.max(4, Math.min(x - r.left, r.width - box.offsetWidth - 4))}px`;
  box.style.top = `${Math.max(4, Math.min(y - r.top, r.height - box.offsetHeight - 4))}px`;
  box.querySelector("button")?.focus({ preventScroll: true });
}

/* ---------- the names ---------- */

/** The room a name needs above its sheet, in screen pixels. */
const NAME_PX = 24;
/** The empty height above each section, in the board's pixels: to the foot
 *  of the nearest one that stands over any part of it. */
const gapOf = new Map();
function gaps() {
  gapOf.clear();
  const fs = shown();
  for (const f of fs) {
    let g = Infinity;
    for (const t of fs) {
      if (t === f || t.x >= f.x + f.w || t.x + t.w <= f.x || t.y >= f.y) continue;
      g = Math.min(g, Math.max(0, f.y - (t.y + heightOf(t))));
    }
    gapOf.set(f.id, g);
  }
}
/** Whether the name of `f` goes inside its sheet at this zoom. */
const nameIn = f => (gapOf.get(f.id) ?? Infinity) * view.k < NAME_PX;

/* ---------- with the view ---------- */

/** The view moved: the zoom said in the bar. */
function reachMoved() {
  const p = list && list.querySelector(".bd-pct"), t = `${Math.round(view.k * 100)} %`;
  if (p && p.textContent !== t) p.textContent = t;
}
/** The host was measured: a narrow board has the short bar. */
function reachSized() { host.classList.toggle("bd-slim", hostBox.w < 560); chipFade(); }

/** Which end of the chips goes on past what shows. */
function chipFade() {
  const c = list && list.querySelector(".bd-chips");
  if (!c) return;
  c.classList.toggle("bd-l", c.scrollLeft > 2);
  c.classList.toggle("bd-r", c.scrollLeft + c.clientWidth < c.scrollWidth - 2);
}

/** Every listener of this part, for as long as the board is open. */
function reachWire(on) {
  on("contextmenu", reachMenu);
  on("focusin", reachFocus);
}
function reachClose() { ctxShut(); boxOpen = ""; stopAt = ""; lastPress = null; gapOf.clear(); }

const REACH_CSS = `
/* The bar (2.8): the title and the controls keep their places whatever comes
   and goes; the chips have what is between, and fade where they are cut. */
.bd-title { flex: 0 1 auto; min-width: 60px; max-width: 34%; margin-right: 0; white-space: nowrap; }
.bd-title b { min-width: 0; font-weight: inherit; overflow: hidden; text-overflow: ellipsis; }
.bd-chips { position: relative; flex: 1 1 0; min-width: 0; display: flex; gap: 4px; align-items: center; height: 30px; overflow-x: auto; overflow-y: hidden; scrollbar-width: none; --l: 0px; --r: 0px;
  -webkit-mask: linear-gradient(90deg, transparent 0, #000 var(--l), #000 calc(100% - var(--r)), transparent 100%); mask: linear-gradient(90deg, transparent 0, #000 var(--l), #000 calc(100% - var(--r)), transparent 100%); }
.bd-chips::-webkit-scrollbar { display: none; }
.bd-chips.bd-l { --l: 28px; }
.bd-chips.bd-r { --r: 28px; }
.bd-right { flex: none; display: flex; gap: 4px; align-items: center; margin-left: 4px; }
.bd-look-b { margin-left: 0; }
.bd-chip i { font-style: normal; color: var(--fg-3); }
.bd-chip[aria-expanded="true"] { color: var(--fg); background: var(--bg-raise); box-shadow: inset 0 0 0 1px var(--fg-3); }
.bd-look-b[aria-expanded="true"] { box-shadow: inset 0 0 0 1px var(--fg-3); }
.bd-secbox { left: auto; right: 0; max-height: min(60vh, 420px); overflow-y: auto; overscroll-behavior: contain; }
.bd-secbox .bd-brow { flex: none; }
.bd-brow > :first-child { min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
.bd-brow:focus-visible { background: var(--rule); color: var(--fg); }
.bd-zoom { display: inline-flex; align-items: center; height: 26px; border-radius: var(--r-pill); background: var(--bg-raise); box-shadow: inset 0 0 0 1px var(--rule); color: var(--fg-2); font-size: var(--fs-small); }
.bd-zoom button { height: 26px; min-width: 26px; padding: 0 6px; border: 0; border-radius: var(--r-pill); background: none; color: inherit; font: inherit; cursor: pointer; }
.bd-zoom button:hover { color: var(--fg); background: var(--rule); }
.bd-zoom .bd-fit { padding: 0 10px; }
.bd-pct { min-width: 40px; text-align: center; color: var(--fg); font-variant-numeric: tabular-nums; }
.bd-slim .bd-chips > *, .bd-slim .bd-wide, .bd-slim .bd-pct { display: none; }
.bd-slim .bd-title { max-width: 45%; }
/* The names: never wider than their sheet, the size and version only on the
   one picked, and inside the sheet's corner where there is no room above. */
.bd-label { z-index: 1; max-width: calc(100% * var(--bd-k, 1)); box-sizing: border-box; overflow: hidden; }
.bd-name { min-width: 0; overflow: hidden; text-overflow: ellipsis; }
.bd-size, .bd-ver { flex: none; display: none; }
.bd-on .bd-size, .bd-on .bd-ver { display: inline; }
.bd-in > .bd-label { bottom: auto; top: 0; padding: 1px 7px; background: var(--bg-raise); box-shadow: 0 0 0 1px var(--rule-2); border-radius: 0 0 var(--r-xs) 0; transform-origin: 0 0; }
/* The focus, by a key: as the board's own ring, at any zoom. */
.bd-frame:focus { outline: none; }
.bd-frame:focus-visible > .bd-sheet { outline: calc(2px / var(--bd-k, 1)) solid var(--focus); outline-offset: calc(3px / var(--bd-k, 1)); }
.bd-on:focus-visible > .bd-sheet { outline-width: calc(3px / var(--bd-k, 1)); outline-style: double; outline-color: var(--accent); }
/* The right-click's menu, as the app's (menu.js #ctx). */
.bd-ctx { position: absolute; z-index: var(--z-pop, 40); min-width: 190px; max-width: 300px; padding: 4px; background: var(--bg-raise); border: 1px solid var(--rule); border-radius: var(--r-sm); box-shadow: var(--shadow); font-size: var(--fs-ui); cursor: default; }
.bd-ctx-h { padding: 4px 10px 5px; margin-bottom: 4px; border-bottom: 1px solid var(--rule); color: var(--fg-3); font-size: var(--fs-small); white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
.bd-ctx button { display: flex; align-items: baseline; justify-content: space-between; gap: 16px; width: 100%; padding: 5px 10px; border: 0; border-radius: var(--r-sm); background: none; color: var(--fg-2); font: inherit; text-align: left; cursor: pointer; }
.bd-ctx button:hover { background: var(--rule); }
.bd-ctx button:focus { background: var(--accent-bg); color: var(--accent); }
.bd-ctx button:disabled { opacity: .4; cursor: default; }
.bd-ctx button kbd { flex: none; min-width: 0; padding: 0; border: 0; background: none; color: var(--fg-3); }
`;
