/* ui/desk/39-zen.js: a part of desk.js, one module. build.rs joins ui/desk/*.js in name
 * order (src/strip.rs `source`); SNYVI_UI_DIR serves the same join. */
// ---------- Zen: one panel in front, its neighbours at its sides ----------

/* Zen is what full view was, where there is room for it (plan 87dc423b3c).
 * Three places, however many panels are in the ring: the middle is a real
 * panel, and each side is a strip -- the part of its neighbour the window has
 * room to show, drawn small on a canvas of only those columns. No other panel
 * of the ring is drawn at all.
 *
 * A turn moves the keyboard at the press; the picture follows. The panel
 * coming in is the real one, laid over the strip it was at the strip's own
 * size and place, so nothing changes at the start but that it moves; the one
 * going out glides as itself and is a strip once it stands. Transform and
 * opacity only, so the compositor does the moving.
 *
 * The parts: the ring, the turn and the strips are here; a panel of a desk
 * that is not open is 40-peek.js; the ground, the foot, how far the ring
 * reaches and the styles are 41-zen-foot.js. */
const ZEN = { scale: .86, gap: 26, dim: .5, ms: 360, rest: 350, min: 900, ease: "cubic-bezier(.22,.8,.2,1)" };
/** What Zen holds: its box behind the grid, the two sides, the panel gliding
 *  out, the timer that ends a run of turns and whether one is on, when Zen
 *  was entered, and what the head says of it once it is left. */
const zn = { host: null, sides: new Map(), out: null, restT: 0, run: false, on: false, since: 0, said: "", saidT: 0, asks: new Set() };

const calm = () => matchMedia("(prefers-reduced-motion: reduce)").matches;
const zenRoom = () => (ctx.docEl.querySelector(".dk")?.clientWidth || 0) >= ZEN.min;

/** The ring, as the sidebar has them: by organization, desk, tab and slot.
 *  This desk's panels are all in it, stopped ones too; another desk's only
 *  while it runs or asks, since passing a panel never starts it. */
function zenRing(d) {
  const ring = [];
  for (const x of zenDesks(d)) {
    const at = g => (x.groups || []).findIndex(y => y.id === g);
    const ps = allPanes(x).filter(p => !isBack(p)).sort((a, b) => at(a.grp) - at(b.grp) || a.slot - b.slot);
    for (const p of ps) {
      const v = views.get(p.id);
      if (v) { v.desk = x.id; ring.push(v); } else if (x.id !== d.id && peekable(p)) ring.push(peekOf(p, x.id));
    }
  }
  return ring;
}
/** The panel `by` places round from `v`, or null when there is none. Two
 *  panels are a row and not a ring: the other one is on one side, not both. */
function zenNext(ring, v, by) {
  const n = ring.length, i = ring.indexOf(v);
  if (n < 2 || i < 0) return null;
  if (n === 2 && (by > 0) !== (i === 0)) return null;
  return ring[(i + by + n) % n];
}

/** Called first in `layout`: whether this desk is in Zen, and the grid's
 *  width for it, before the panel is put in it. */
function zenFrame(d, grid) {
  const dk = grid.closest(".dk"), on = full && reading == null && !viewOn && !!dk && zenRoom() && zenRing(d).length > 0;
  zn.on = on;
  dk?.classList.toggle("zen", on);
  if (!on) { grid.style.width = ""; zenOff(); return; }
  const w = dk.clientWidth + 32;
  grid.style.width = Math.round(Math.min(1180, Math.max(Math.min(600, w - 48), w * .64))) + "px";
  if (!zn.host || !zn.host.isConnected) {
    zenClear();
    zn.since ||= Date.now();
    zn.host = zenHost();
    dk.prepend(zn.host);
  }
}
/** Zen's own box and its strips gone, their pixels with them. */
function zenClear() {
  if (!zn.host) return;
  zenLand();
  for (const s of zn.sides.values()) stripDrop(s);
  zn.sides.clear();
  zn.host.remove(); zn.host = null;
}
/** Out of Zen: nothing of another desk is looked at any more, and every panel
 *  is measured again where it now is. */
function zenOff() {
  if (!zn.host) return;
  clearTimeout(zn.restT); zn.restT = 0; zn.run = false; zn.since = 0;
  zenClear();
  peeksDrop();
  for (const v of views.values()) v.el.querySelector(".zn-badge")?.remove();
  requestAnimationFrame(() => { for (const v of views.values()) fit(v); });
}
/** A panel whose size is the ring's to say, not its box's: `fit` leaves it
 *  alone, or it would be resized once going out and once coming in, and one
 *  passed by in a run of turns for nothing. */
const zenHolds = v => zn.on && v.size && (zn.run || !v.el.parentElement?.classList.contains("dk-grid"));
/** The daemon has not been told the last turn yet, so its word on which panel
 *  is in the middle is older than the window's (`sync`). */
const zenPending = () => !!zn.restT;

/** The middle's box, in the host's own pixels, and what each side has of it. */
function zenBox() {
  const g = ctx.docEl.querySelector(".dk-grid"), h = zn.host.getBoundingClientRect(), r = g.getBoundingClientRect();
  const W = g.offsetWidth, H = g.offsetHeight, x = r.left - h.left, y = r.top - h.top;
  return { W, H, x, y, w: h.width, h: h.height, seen: Math.min(W * ZEN.scale, Math.max(0, x - ZEN.gap)) };
}
const zenPose = (b, side) => `translate3d(${side * (b.W * (.5 + ZEN.scale / 2) + ZEN.gap)}px, 0, 0) scale(${ZEN.scale})`;

/** The middle put in the grid, and nothing else in it moved: the panel gliding
 *  out stays where it is in the page, over the same place, so it keeps its
 *  layout and its pixels. Taken out and put back it was laid out and drawn
 *  whole a second time, at the press. */
function zenMount(grid, v) {
  for (const el of [...grid.children]) if (el !== v.el && el !== zn.out?.el && !el.matches(".dk-div, .dk-view")) el.remove();
  if (v.el.parentElement !== grid) { grid.prepend(v.el); v.behind = true; }
}

/** Called last in `layout`: the ground, the two sides, and the foot. */
function zenSides(d) {
  if (!zn.on || !zn.host) return;
  const ring = zenRing(d), mid = views.get(focused), b = zenBox();
  for (const side of [-1, 1]) zenSide(side, zenNext(ring, mid, side), b);
  zenGround(b);
  zenBadge(mid);
  zenFoot(ring, mid);
}

/** One side: its strip made, moved to another panel, or taken away. */
function zenSide(side, v, b) {
  let s = zn.sides.get(side);
  if (s && (!v || s.v !== v || b.seen < 24)) { stripDrop(s); zn.sides.delete(side); s = null; }
  if (!v || b.seen < 24) return;
  if (!s) { s = stripMake(side, v); zn.sides.set(side, s); zn.host.append(s.el); }
  const h = b.H * ZEN.scale, w = Math.ceil(b.seen) + 12;
  Object.assign(s.el.style, { width: w + "px", height: h + "px", top: b.y + (b.H - h) / 2 + "px", left: (side < 0 ? b.x - ZEN.gap - w : b.x + b.W + ZEN.gap) + "px" });
  s.box = b; s.w = w;
  stripHead(s);
  // The strip of the panel still gliding out is not seen until it lands.
  if (zn.out === v) { s.late = true; s.el.style.visibility = "hidden"; } else stripDraw(s, true);
}

// ---------- a strip ----------

function stripMake(side, v) {
  const el = Object.assign(document.createElement("button"), { type: "button", className: `zn-side ${side < 0 ? "l" : "r"}` });
  el.dataset.zn = v.id;
  el.innerHTML = `<span class="pn-head"><span class="pn-slot"></span><span class="pn-cmd"></span><span class="zn-badge"></span><span class="pn-state"></span></span><canvas class="zn-cv" width="0" height="0"></canvas>`;
  const cv = el.querySelector("canvas");
  // The fields `drawRow` reads of a view, so a strip is drawn by the one
  // function that draws panels: the cells are the panel's own, never a copy.
  const s = { side, v, el, cv, g: cv.getContext("2d"), body: el, pal: null, k: 1, cells: null, rows: 0, cols: 0, a: 0, b: 0, t: 0 };
  v.strip = s;
  return s;
}
function stripDrop(s) {
  cancelAnimationFrame(s.t);
  if (s.v.strip === s) s.v.strip = null;
  s.cv.width = s.cv.height = 0;
  s.el.remove();
}
/** What a panel's head says: its slot, its name, what it is doing. */
const zenHead = v => [String(v.pane.slot), short(v), stateWord(v, v.far || v.guest ? 0 : asksOf(v.id))];
function stripHead(s) {
  const put = (c, t) => { const e = s.el.querySelector(c); if (e.textContent !== t) e.textContent = t; };
  const [slot, name, state] = zenHead(s.v), badge = zenBadgeOf(s.v.desk);
  put(".pn-slot", slot); put(".pn-cmd", name); put(".pn-state", state); put(".zn-badge", badge);
  s.el.classList.toggle("ask", zenAsks(s.v));
  s.el.setAttribute("aria-label", `Turn to ${name}${badge ? `, ${badge}` : ""}`);
}
/** Only the columns the window shows, at the size they are shown at. */
function stripDraw(s, size) {
  const v = s.v, b = s.box;
  if (!v.rows || !b) return;
  const z = ZEN.scale, k = (window.devicePixelRatio || 1) * z;
  if (size || s.cols !== v.cols || s.rows !== v.rows || s.k !== k) {
    const n = Math.ceil(b.seen / z / cellW) + 1;
    s.k = k; s.cols = v.cols; s.rows = v.rows; s.pal = null;
    // On the left the window shows the panel's right end, from the column
    // its own width puts there. One still narrower than the middle -- another
    // desk's, sized for its grid -- stands against the side's inner edge, or
    // its text would all be out of the window. A few columns are the
    // scrollbar's room, and no reason to move it.
    const short = s.side < 0 ? Math.floor((b.W - 14) / cellW) - v.cols : 0, by = short > 3 ? short * cellW : 0;
    s.a = s.side < 0 ? Math.max(0, Math.floor((b.W - by - b.seen / z - 7) / cellW)) : 0;
    s.b = Math.min(v.cols, s.a + n);
    if (s.b <= s.a) { s.cv.width = s.cv.height = 0; return; }
    // No taller than its box: a panel not yet told the middle's size may hold more.
    const w = Math.round((s.b - s.a) * cellW * k), h = Math.round(Math.min(v.rows * LINE_PX, b.H) * k);
    if (s.cv.width !== w) s.cv.width = w;
    if (s.cv.height !== h) s.cv.height = h;
    const x = (7 + by + s.a * cellW) * z;
    Object.assign(s.cv.style, { width: (s.b - s.a) * cellW * z + "px", height: h / k * z + "px", left: (s.side < 0 ? s.w - b.W * z + x : x) + "px" });
  }
  if (s.b <= s.a) return;
  s.cells = v.cells;
  born = bornOf(v);
  s.g.setTransform(1, 0, 0, 1, 0, 0);
  s.g.clearRect(0, 0, s.cv.width, s.cv.height);
  s.g.setTransform(1, 0, 0, 1, -Math.round(s.a * cellW * k), 0);
  for (let y = 0; y < s.rows; y++) drawRow(s, y, s.a, s.b);
}
/** A frame, or a new state, for a panel that stands at a side: drawn with the
 *  page's next frame, and never while something glides. */
function zenTouch(v) {
  const s = v.strip;
  if (!s || s.t) return;
  s.t = requestAnimationFrame(() => { s.t = 0; if (v.strip !== s) return; stripHead(s); if (zn.out) s.late = true; else stripDraw(s); });
}
/** The theme changed: the strips again, in its colours. */
function zenLook() { for (const s of zn.sides.values()) stripDraw(s, true); }

// ---------- the turn ----------

/** Turned by one, for ⌃⌥[ and ⌃⌥]. */
function zenTurn(by) {
  const d = current(), v = d && zn.on && views.get(focused);
  if (!v) return false;
  const ring = zenRing(d), n = ring.length, to = ring[(ring.indexOf(v) + by + n) % n];
  if (to && to !== v) zenGo(v, to, n === 2 ? (ring.indexOf(to) ? 1 : -1) : by);
  return true;
}
/** Turned to a panel, the short way round. */
function zenTo(id) {
  const d = current(), v = d && zn.on && views.get(focused);
  if (!v) return false;
  const ring = zenRing(d), n = ring.length, to = ring.find(x => x.id === id);
  if (!to) return false;
  if (to === v) { v.body.focus({ preventScroll: true }); return true; }
  const k = (ring.indexOf(to) - ring.indexOf(v) + n) % n;
  zenGo(v, to, n === 2 ? (ring.indexOf(to) ? 1 : -1) : k <= n / 2 ? 1 : -1);
  return true;
}

function zenGo(from, to, side) {
  const still = calm(), again = zn.run;
  // Pressed again mid-glide: the panel in the middle leaves from where the
  // picture has it, not from where it was going.
  const cs = getComputedStyle(from.el), at = { transform: cs.transform === "none" ? "translate3d(0, 0, 0) scale(1)" : cs.transform, opacity: cs.opacity };
  zenLand();
  if (to.far) to = peekUp(to);
  if (!still) { from.gliding = true; zn.out = from; }
  drawerOn = null; full = true; focused = to.id;
  zenRest();
  if (!to.guest) {
    // The tab it is in is the tab shown; the one left has no middle any more.
    const d = current();
    if (d.grp && to.pane.grp !== d.grp) {
      d.full_slot = 0;
      ctx.api(`/api/desks/${d.id}/layout`, layoutBody(d, { full: 0 })).catch(() => {});
      shownBy.set(d.id, to.pane.grp);
    }
    const now = current();
    now.full_slot = to.pane.slot;
    layoutBody(now);
    // A step Back undoes; a run of turns folds into one (38-places.js).
    placeNext = true;
  }
  layout();
  to.body.focus({ preventScroll: true });
  // The first turn asks for what it brought in at once; a run of them asks
  // when it stops, not for each panel it passes.
  if (!again) peeksAsk();
  if (still) { if (from.guest) peekDown(from); return; }
  const b = zenBox(), o = { duration: ZEN.ms, easing: ZEN.ease };
  from.el.classList.add("zn-out"); from.el.classList.toggle("l", side > 0);
  const fresh = zn.sides.get(side);
  from.anim = from.el.animate([at, { transform: zenPose(b, -side), opacity: ZEN.dim }], { ...o, fill: "forwards" });
  to.anim = to.el.animate([{ transform: zenPose(b, side), opacity: ZEN.dim }, { transform: "translate3d(0, 0, 0) scale(1)", opacity: 1 }], o);
  if (fresh) fresh.el.animate([{ transform: `translate3d(${side * b.seen}px, 0, 0)`, opacity: 0 }, { transform: "translate3d(0, 0, 0)", opacity: ZEN.dim }], o);
  const mine = from.anim;
  mine.finished.then(() => { if (from.anim === mine) { zenLand(); peeksAsk(); } }, () => {});
}

/** The glide over, or cut short: what went out is a strip now, and its panel
 *  gives its canvas back. The strip shows before the panel goes. */
function zenLand() {
  const v = zn.out;
  if (!v) return;
  zn.out = null; v.gliding = false;
  for (const s of zn.sides.values()) { s.el.style.visibility = ""; if (s.late) { s.late = false; stripDraw(s, true); } }
  v.anim?.cancel(); v.anim = null;
  views.get(focused)?.anim?.cancel();
  v.el.classList.remove("zn-out", "l");
  if (v.id !== focused) { if (v.guest) peekDown(v); else if (v.el.parentElement?.classList.contains("dk-grid")) v.el.remove(); }
  const d = current();
  if (d && zn.on) { if (!away()) groupsMount(d); pace(); }
}

/** The run of turns over: the desk the middle is of is opened, when it is
 *  another one; the daemon is told where it stopped. */
function zenRest() {
  clearTimeout(zn.restT);
  zn.run = true;
  zn.restT = setTimeout(() => {
    zn.restT = 0;
    if (away()) { zenArrive(); return; }
    zn.run = false;
    if (!zn.on) return;
    saveFull();
    zenSettle();
  }, ZEN.ms + ZEN.rest);
}
/** The middle measured, and its two neighbours told its size while they stand
 *  at the sides, so the next turn brings one in already drawn at it. */
function zenSettle() {
  const mid = views.get(focused);
  if (!zn.on || !mid) return;
  fit(mid);
  if (zenReach() !== "desk") watchNow();
  if (!mid.size) return;
  const [c, r] = mid.size.split("x").map(Number);
  for (const s of zn.sides.values()) if (s.v.size !== mid.size) { s.v.size = mid.size; say({ t: "size", p: s.v.id, c, r }); }
}

/** Zen opened from the grid: the panel pops up out of its own tile. */
function zenEnter(v, was) {
  if (!zn.on || !v) return;
  zenRest(); zn.run = false;
  peeksAsk();
  if (!was || !was.width || calm()) return;
  const r = v.el.getBoundingClientRect(), o = { duration: ZEN.ms, easing: ZEN.ease };
  const x = was.left + was.width / 2 - r.left - r.width / 2, y = was.top + was.height / 2 - r.top - r.height / 2;
  v.anim = v.el.animate([{ transform: `translate3d(${x}px, ${y}px, 0) scale(${Math.min(was.width / r.width, was.height / r.height)})` }, { transform: "translate3d(0, 0, 0) scale(1)" }], o);
  for (const s of zn.sides.values()) s.el.animate([{ transform: `translate3d(${s.side * 80}px, 0, 0)`, opacity: 0 }, { transform: "translate3d(0, 0, 0)", opacity: ZEN.dim }], o);
  zn.host.querySelector(".zn-ground").animate([{ opacity: 0 }, { opacity: 1 }], o);
}
