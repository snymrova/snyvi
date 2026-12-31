/* ui/desk/41-zen-foot.js: a part of desk.js, one module. build.rs joins ui/desk/*.js in name
 * order (src/strip.rs `source`); SNYVI_UI_DIR serves the same join. */
// ---------- Zen's reach, its ground and its foot ----------

/* How far the ring goes is the reader's: this desk's panels, every desk of
 * this organization, or every organization. Kept on this machine, since it is
 * about how one works at it. Past one desk each panel wears its desk's name. */
const REACH = [["desk", "This desk"], ["org", "Every desk"], ["all", "Every organization"]];
const zenOrgs = () => (ctx.desks && ctx.desks.orgs) || [];
function zenReach() {
  const r = qGet(localStorage, "snyvi.zen.reach");
  return r === "all" ? (zenOrgs().length > 1 ? "all" : "org") : r === "org" ? "org" : "desk";
}
/** The choices, as menu rows (menu.js, the desk's ⋯; `actions`, the foot's). */
export function zenShows() {
  const on = zenReach();
  return REACH.filter(([k]) => k !== "all" || zenOrgs().length > 1).map(([k, label]) => ({
    label, on: k === on, about: k === "org" && zenOrgs().length > 1 ? "in this organization" : "", run: () => {
      qSet(localStorage, "snyvi.zen.reach", k);
      if (!zn.on) return;
      layout(); zenSettle();
      views.get(focused)?.body.focus({ preventScroll: true });
    },
  }));
}
export const zenWord = () => REACH.find(([k]) => k === zenReach())[1].toLowerCase();

/** The desks in reach, as the sidebar lists them. One another window shows is
 *  left out: two windows would fight over a panel's size. */
function zenDesks(d) {
  const reach = zenReach(), all = ctx.desks.desks, here = zenOrgs().find(o => o.desks.includes(d.id));
  if (reach === "desk" || !here) return [d];
  const others = ctx.win?.others || [];
  return zenOrgs().filter(o => o === here || (reach === "all" && !others.includes(o.id))).flatMap(o => all.filter(x => o.desks.includes(x.id)));
}
/** The desk's name on a panel, once the ring reaches past one desk. */
function zenBadgeOf(desk) {
  const reach = zenReach(), d = reach !== "desk" && ctx.desks.desks.find(x => x.id === desk);
  if (!d) return "";
  const o = reach === "all" && zenOrgs().find(x => x.desks.includes(desk));
  return o ? `${o.name} / ${d.name}` : d.name;
}
function zenBadge(v) {
  let el = v.el.querySelector(".zn-badge");
  const t = zenBadgeOf(v.desk);
  if (!t) { el?.remove(); return; }
  if (!el) { el = Object.assign(document.createElement("span"), { className: "zn-badge" }); v.el.querySelector(".pn-ren").after(el); }
  if (el.textContent !== t) el.textContent = t;
}

// ---------- the ground ----------

function zenHost() {
  const el = Object.assign(document.createElement("div"), { className: "zn" });
  el.innerHTML = `<svg class="zn-ground" aria-hidden="true"></svg><i class="zn-rip" aria-hidden="true"></i>` +
    `<div class="zn-foot"><div class="zn-row"><span class="zn-dots"></span><button type="button" class="zn-reach" aria-haspopup="menu" data-tip="What Zen goes round"></button></div><div class="zn-line"></div></div>`;
  el.addEventListener("click", e => {
    const s = e.target.closest("[data-zn]"), r = e.target.closest(".zn-reach");
    if (s) { e.stopPropagation(); zenTo(s.dataset.zn); }
    else if (r) { e.stopPropagation(); const b = r.getBoundingClientRect(); ctx.menu?.(r, b.left, b.top - 4, e.detail === 0); }
  });
  return el;
}
/** Raked gravel round the panel: lines drawn once for a size and then still.
 *  Further out they stand further apart, as they are raked. None runs under a
 *  side: it is see-through, and lines behind its text would be read with it. */
function zenGround(b) {
  const el = zn.host.querySelector(".zn-ground"), key = [b.W, b.H, b.x, b.y, b.w, b.h, ...zn.sides.keys()].map(Math.round).join();
  if (el.$key === key) return;
  el.$key = key;
  const far = Math.max(b.x, b.y, b.h - b.y - b.H) + 20;
  let s = "";
  for (let k = 1, o = 17; o < far; k++, o = k * 17 + k * k * .35) s += `<rect x="${(b.x - o).toFixed(1)}" y="${(b.y - o).toFixed(1)}" width="${(b.W + 2 * o).toFixed(1)}" height="${(b.H + 2 * o).toFixed(1)}" rx="${(8 + o).toFixed(1)}"/>`;
  const h = b.H * ZEN.scale, w = b.seen + 40, r = (x, y, w, h) => `<rect class="bed" x="${x.toFixed(1)}" y="${y.toFixed(1)}" width="${w.toFixed(1)}" height="${h.toFixed(1)}" rx="8"/>`;
  for (const side of zn.sides.keys()) s += r(side < 0 ? b.x - ZEN.gap - w : b.x + b.W + ZEN.gap, b.y + (b.H - h) / 2, w, h);
  el.innerHTML = s;
  Object.assign(zn.host.querySelector(".zn-rip").style, { left: b.x + "px", top: b.y + "px", width: b.W + "px", height: b.H + "px" });
}
/** One ripple, when a panel out of the middle begins to ask. */
function zenRipple() {
  if (calm()) return;
  zn.host.querySelector(".zn-rip").animate([{ transform: "scale(1)", opacity: 0 }, { opacity: .7, offset: .15 }, { transform: "scale(1.3)", opacity: 0 }], { duration: 1400, easing: "ease-out" });
}

// ---------- the foot ----------

/** The turns waiting on the reader, on every desk (ui/corner.js). */
const zenTurns = () => ctx.corner?.()?.asks?.(null) || [];
const zenAsks = v => !!needsYou(v) || zn.asks.has(v.id);
/** Whether Zen's foot says this ask already, so the head's line need not. */
const zenSays = w => zn.on && zn.asks.has(w.pane);

/** Dots for the desk the middle is of, a name and a count for each other one,
 *  and under them what a panel out of the middle asks. */
function zenFoot(ring, mid) {
  if (!zn.host || !mid) return;
  const { esc } = ctx, turns = zenTurns(), ids = new Set(ring.map(v => v.id)), had = zn.asks;
  zn.asks = new Set(turns.map(w => w.pane).filter(p => ids.has(p)));
  const asking = ring.filter(v => v !== mid && zenAsks(v));
  const desks = [];
  for (const v of ring) { const g = desks[desks.length - 1]; if (g && g.id === v.desk) g.vs.push(v); else desks.push({ id: v.desk, vs: [v] }); }
  const name = id => (ctx.desks.desks.find(x => x.id === id) || {}).name || "";
  const dot = (v, i, vs) => `<button type="button" data-zn="${v.id}" class="zn-dot${v === mid ? " on" : ""}${v !== mid && zenAsks(v) ? " ask" : ""}${i && v.pane.grp !== vs[i - 1].pane.grp ? " gap" : ""}" data-tip="${esc(short(v))}" aria-label="${esc(short(v))}"${v === mid ? ' aria-current="true"' : ""}></button>`;
  const html = desks.map(g => {
    if (g.id === mid.desk) return `<span class="zn-here">${desks.length > 1 ? `<b>${esc(name(g.id))}</b>` : ""}${g.vs.map(dot).join("")}</span>`;
    const a = g.vs.find(zenAsks), n = g.vs.length;
    return `<button type="button" data-zn="${(a || g.vs[0]).id}" class="zn-desk${a ? " ask" : ""}" data-tip="${esc(zenBadgeOf(g.id))}" data-tip-sub="${n === 1 ? "1 panel at work" : `${n} panels at work`}${a ? " · one needs you" : ""}">${esc(name(g.id))}<i>${n}</i></button>`;
  }).join("");
  const el = zn.host.querySelector(".zn-dots");
  if (el.$html !== html) {
    el.innerHTML = html; el.$html = html;
    const h = el.querySelector(".zn-here");
    if (h) el.scrollLeft = h.offsetLeft + h.offsetWidth / 2 - el.clientWidth / 2;
  }
  const reach = zn.host.querySelector(".zn-reach"), word = zenReach() === "desk" ? "This desk" : zenReach() === "org" ? "Every desk" : "Every organization";
  reach.hidden = ctx.desks.desks.length < 2;
  if (reach.textContent !== word) reach.textContent = word;
  zenLine(asking, turns);
  // A panel that asks now and did not: the ground says it once.
  const now = new Set(asking.map(v => v.id));
  if (zn.knew && [...now].some(id => !zn.knew.has(id))) zenRipple();
  zn.knew = now;
  if (had.size !== zn.asks.size) for (const s of zn.sides.values()) stripHead(s);
}
/** The newest question out of the middle, in the words it was asked in. */
function zenLine(asking, turns) {
  const { esc } = ctx, w = turns.find(x => asking.some(v => v.id === x.pane)), v = w ? asking.find(x => x.id === w.pane) : asking[0];
  const who = v && [zenReach() !== "desk" && deskOf(v)?.name, short(v)].filter(Boolean).join(" · ");
  const html = !v ? "" : `<button type="button" data-zn="${v.id}" data-tip="Turn to it" data-key="ctrl+alt+enter"><b>${esc(who)}</b> ${w ? `asks: ${esc(w.text)}` : "needs you"}</button>${asking.length > 1 ? `<span>and ${asking.length - 1} more</span>` : ""}`;
  const el = zn.host.querySelector(".zn-line");
  if (el.$html !== html) { el.innerHTML = html; el.$html = html; }
}
addEventListener("snyvi:asks", () => { const d = ctx && zn.on && current(); if (d) zenFoot(zenRing(d), views.get(focused)); });

/** ⌃⌥Enter: the next panel that asks, round from the middle; out of Zen, the
 *  next of this desk's. */
function nextAsk() {
  const d = current();
  if (!d) return;
  const ring = zn.on ? zenRing(d) : allPanes(d).map(p => views.get(p.id)).filter(Boolean), n = ring.length;
  const turns = new Set(zenTurns().map(w => w.pane)), i = ring.findIndex(v => v.id === focused);
  for (let k = 1; k < n; k++) {
    const v = ring[(i + k) % n];
    if (needsYou(v) || turns.has(v.id)) { focusPane(v.id); return; }
  }
  ctx.toast("No other panel asks", zn.on ? `of ${zenWord()}` : "on this desk");
}

/** Leaving: how long it was, and who still asks, in the head's line for a
 *  moment. Nothing for a look of under a minute that missed nothing. */
function zenLeft() {
  const d = current(), min = Math.floor((Date.now() - zn.since) / 60000);
  const asked = zenRing(d).filter(v => v.id !== focused && zenAsks(v)).map(v => short(v));
  if (!zn.since || (!min && !asked.length)) return;
  const long = min >= 60 ? `${Math.floor(min / 60)} h ${min % 60} min` : `${min} min`;
  const text = [min ? `${long} in Zen` : "Out of Zen", asked.length ? `${asked.slice(0, 2).join(" and ")}${asked.length > 2 ? ` and ${asked.length - 2} more` : ""} asked` : ""].filter(Boolean).join(" · ");
  zn.said = `<span class="dk-left-b" role="status"><span class="dk-left-t">${ctx.esc(text)}</span></span>`;
  clearTimeout(zn.saidT);
  zn.saidT = setTimeout(() => { zn.said = ""; const d = current(); if (d && reading == null) leftOffSlot(d); }, 8000);
}
const zenSaid = () => zn.said;

const ZEN_CSS = `
/* ---------- Zen ----------
 * The ground is the page's own side colour with lines raked into it from the
 * ink: every theme's, and no colour of its own. It is painted with the page
 * and stands still; only the panels and the one ripple move. */
.dk.zen { position: relative; }
.dk.zen > :is(.dk-head, .dk-grid) { position: relative; z-index: 2; }
.dk.zen > .dk-grid { align-self: center; margin: 10px 0 38px; }
.dk.zen > .dk-grid > .pn { border-radius: var(--r-md); border-color: var(--rule-2); box-shadow: var(--shadow); }
:root[data-view="desk"] #doc:has(> .dk.zen) { background: var(--bg-side); }
.zn { position: absolute; inset: 0 -16px -16px; z-index: 1; overflow: hidden; pointer-events: none; }
.zn-ground { position: absolute; inset: 0; width: 100%; height: 100%; }
.zn-ground rect { fill: none; stroke: color-mix(in srgb, var(--fg) 7%, transparent); }
.zn-ground .bed { fill: var(--bg-side); stroke: none; }
.zn-rip { position: absolute; box-sizing: border-box; border: 1.5px solid var(--warn); border-radius: var(--r-md); opacity: 0; }
.dk.zen > .dk-grid > .zn-out { position: absolute; inset: 0; z-index: 0; box-shadow: none; pointer-events: none; }
.dk.zen > .dk-grid > .pn:not(.zn-out) { z-index: 1; }
.zn-side { position: absolute; display: block; padding: 0; text-align: left; font: inherit; opacity: .5; border: 1px solid var(--rule-2); border-radius: var(--r-md); background: var(--pn-bg); overflow: hidden; pointer-events: auto; cursor: pointer; font-family: var(--pn-font); }
.zn-side:is(:hover, :focus-visible) { opacity: .72; }
.zn-side.ask { border-color: var(--warn); opacity: .8; }
.zn-side .pn-head { position: absolute; top: 0; left: 0; width: calc(100% / .86); box-sizing: border-box; transform: scale(.86); transform-origin: 0 0; font-family: var(--sans, inherit); }
.zn-side.l .pn-head, .zn-out.l > .pn-head { flex-direction: row-reverse; }
.zn-side.l .pn-state, .zn-out.l .pn-state { margin: 0 auto 0 0; }
.zn-cv { position: absolute; top: calc((28px + 4px) * .86); }
.zn-badge { flex: none; align-self: center; max-width: 180px; padding: 0 7px; box-sizing: border-box; border: 1px solid var(--rule-2); border-radius: var(--r-pill); font-family: var(--sans, inherit); font-size: var(--fs-micro); line-height: 16px; color: var(--fg-2); overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
.zn-badge:empty { display: none; }
.zn-foot { position: absolute; left: 0; right: 0; bottom: 0; height: 46px; display: flex; flex-direction: column; align-items: center; justify-content: center; gap: 3px; font-size: var(--fs-micro); color: var(--fg-3); font-variant-numeric: tabular-nums; }
.zn-row { display: flex; align-items: center; gap: 14px; max-width: calc(100% - 48px); height: 18px; pointer-events: auto; }
.zn-dots { position: relative; display: flex; align-items: center; gap: 12px; min-width: 0; overflow: hidden; white-space: nowrap; }
.zn-here { display: flex; align-items: center; flex: none; }
.zn-here b { margin-right: 4px; font-weight: 600; color: var(--fg-2); }
.zn-dot { width: 20px; height: 14px; display: grid; place-items: center; }
.zn-dot::before { content: ""; width: 6px; height: 6px; border-radius: var(--r-pill); background: var(--fg-3); opacity: .55; }
.zn-dot:hover::before { opacity: 1; }
.zn-dot.on::before { width: 16px; background: var(--fg); opacity: .85; }
.zn-dot.ask::before { background: var(--warn); opacity: 1; }
.zn-dot.gap { margin-left: 10px; }
.zn-desk, .zn-reach { flex: none; padding: 0 6px; height: 18px; border-radius: var(--r-xs); font-size: inherit; color: var(--fg-3); }
.zn-desk i { margin-left: 5px; font-style: normal; opacity: .8; }
.zn-desk.ask { color: var(--warn); font-weight: 600; }
.zn-reach { border: 1px solid var(--rule-2); }
:is(.zn-desk, .zn-reach):is(:hover, [aria-expanded="true"]) { color: var(--fg); background: var(--rule); }
.zn-line { display: flex; gap: 8px; max-width: min(760px, calc(100% - 48px)); height: 16px; line-height: 16px; pointer-events: auto; }
.zn-line button { min-width: 0; font-size: inherit; color: var(--fg-2); overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
.zn-line button:hover { color: var(--fg); }
.zn-line b { font-weight: 600; color: var(--warn); }
.zn-line span { flex: none; }
`;
