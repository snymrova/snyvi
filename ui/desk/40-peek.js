/* ui/desk/40-peek.js: a part of desk.js, one module. build.rs joins ui/desk/*.js in name
 * order (src/strip.rs `source`); SNYVI_UI_DIR serves the same join. */
// ---------- a panel of a desk that is not open ----------

/* The page holds one desk: its panels are the views, and opening another
 * drops them all. Zen's ring may reach further (41-zen-foot.js `zenReach`),
 * so a panel of another desk is one of three things here:
 *
 *   a name    in the ring and nowhere near: an id and the desks list's word
 *   a peek    at a side: its cells, drawn as a strip. No scrollback, no text
 *             layer, no links; the daemon sends it a `glance` (src/server/ws.rs)
 *   a guest   in the middle while the reader is still turning: a real panel,
 *             typed into like any other, on a page whose desk is another one
 *
 * When the turning stops the guest's desk is opened under it, behind the
 * ground, and the guest is carried through `open` as it stands, so nothing
 * flashes and no key is lost. Passing a desk by opens nothing. */

/** Every panel of another desk the ring has named, by id. */
const far = new Map();
/** A panel of another desk stands in the ring while it runs, or asks. */
const peekable = p => p.id === focused || !!(p.status && (p.status.running || p.status.blocked || p.status.agent === "needs_you"));
function peekOf(p, desk) {
  let v = far.get(p.id);
  if (!v) far.set(p.id, v = { id: p.id, far: true, status: {}, cells: [], cols: 0, rows: 0, cur: [0, 0, 0], mode: [0, 0, 0, 0], size: "", strip: null });
  v.pane = p; v.desk = desk;
  // The list's word where the socket has none newer: a peek hears its own.
  if (p.status && !v.rows) v.status = p.status;
  return v;
}
/** The desk a panel is of; the one open, for a panel no one has said it of. */
const deskOf = v => (v.desk != null && v.desk !== deskId && ctx.desks.desks.find(x => x.id === v.desk)) || current();

/** The peeks the daemon is asked for a look at: those at a side now. */
const peekIds = () => (zn.on ? [...zn.sides.values()].filter(s => s.v.far).map(s => s.v.id) : []);
/** It has been told: a peek no longer looked at gives its cells back. Not
 *  before, or one passed twice would come back blank with the daemon thinking
 *  the page still had it. */
function peeksTold(ids) { for (const p of far.values()) if (p.rows && !ids.includes(p.id)) { p.cells = []; p.rows = p.cols = 0; } }
function peeksDrop() { if (!far.size) return; const had = [...far.values()].some(p => p.rows); far.clear(); if (had) watchNow(); }
/** Asked for now, when something in sight has nothing to show yet. */
function peeksAsk() {
  const g = away();
  if (g && !g.asked || [...zn.sides.values()].some(s => s.v.far && !s.v.rows)) watchNow();
}

/** A frame or a status for a panel that is no view: a peek's, or no one's. */
function peekHears(f) {
  const p = far.get(f.p);
  if (!p) return;
  if (f.t === "status") {
    const was = needsYou(p);
    p.status = f.s;
    if (needsYou(p) !== was && zn.on) zenFoot(zenRing(current()), views.get(focused));
  } else if (f.t !== "frame" || (!f.sz && !p.rows)) return;
  else {
    if (f.sz) { p.cols = f.sz[0]; p.rows = f.sz[1]; p.cells = blankGrid(p.cols, p.rows); p.size = `${p.cols}x${p.rows}`; }
    if (f.up) { const k = Math.min(f.up, p.rows); p.cells.splice(0, k); p.cells.push(...blankGrid(p.cols, k)); }
    if (f.r) cellsPut(p.cells, f.r);
    if (f.c) p.cur = f.c;
    if (f.m) p.mode = f.m;
  }
  zenTouch(p);
}

/** A real panel takes over what its peek held, so it is drawn at once. */
function peekInto(v) {
  const p = far.get(v.id);
  if (!p) return;
  far.delete(v.id);
  if (!p.rows) return;
  v.status = p.status;
  for (const k of ["cols", "rows", "cells", "cur", "mode"]) v[k] = p[k];
  v.size = p.size || `${p.cols}x${p.rows}`;
  gridFor(v);
  for (let y = 0; y < v.rows; y++) v.stale.add(y);
  v.behind = true;
  cursor(v);
}
/** A peek turned to: a real panel for the middle, a guest on this desk. It is
 *  running or asking, and never started by being passed (`resumed`). */
function peekUp(p) {
  const v = makeView(p.pane);
  v.guest = true; v.resumed = true; v.desk = p.desk; v.status = p.status;
  views.set(v.id, v);
  peekInto(v);
  header(v);
  return v;
}
/** And back: a guest passed by, or a panel of a desk just left, that still
 *  stands at a side keeps its cells and its strip and nothing else. */
function peekDown(v) {
  const p = peekOf(v.pane, v.desk);
  for (const k of ["status", "cols", "rows", "cells", "cur", "mode", "size"]) p[k] = v[k];
  if (v.strip) { p.strip = v.strip; p.strip.v = p; v.strip = null; }
  dropView(v);
}

/** The guest in the middle, while its desk is not the one open. */
const away = () => { const v = focused && views.get(focused); return v && v.guest ? v : null; };
/** `layout`, with a guest in the middle: only what Zen draws. The head, the
 *  tabs and the rail are the desk's, and it is about to be another. */
function awayLayout(d, grid) {
  const v = away();
  if (!v) return false;
  zenFrame(d, grid);
  zenMount(grid, v);
  catchUp(v);
  pace();
  zenSides(d);
  return true;
}
/** The guest's desk opened under it. The desk left has no middle any more. */
let arriving = null;
function zenArrive() {
  const v = away();
  if (!v) return Promise.resolve();
  return arriving ||= (async () => {
    clearTimeout(zn.restT); zn.restT = 0;
    zenLand();
    const was = current(), to = ctx.desks.desks.find(x => x.id === v.desk);
    const keep = (d, slot) => { d.full_slot = slot; ctx.api(`/api/desks/${d.id}/layout`, layoutBody(d, { full: slot })).catch(() => {}); };
    if (was) keep(was, 0);
    if (to) {
      if (v.pane.grp) shownBy.set(to.id, v.pane.grp);
      keep(inTab(to), v.pane.slot);
      await ctx.go(to.id, true, v.pane.slot, v.pane.grp || 0);
    }
    zn.run = false;
    // Its desk was closed meanwhile, or another window took it: this one's own again.
    if (away()) { dropView(away()); focused = null; full = false; const d = current(); if (d) sync(d); return; }
    zenSettle();
  })().finally(() => { arriving = null; });
}
/** For `open`: the panel carried into the desk it opens, or null. The panels
 *  of the desk left that stand at a side go on as peeks. */
function zenCarry(id) {
  const v = away();
  if (!v) return null;
  if (v.desk !== id) { dropView(v); focused = null; return null; }
  for (const s of zn.sides.values()) if (!s.v.far && s.v !== v) peekDown(s.v);
  v.guest = false;
  return v;
}
/** A chord for the desk, pressed while a guest is in the middle, is for the
 *  guest's desk: that is opened first, and then the key is heard. */
function awayKey(e) {
  if (!away() || !(e.ctrlKey && e.altKey) || e.metaKey || altGr(e) || (!e.shiftKey && /^(Bracket(Left|Right)|Enter)$/.test(e.code))) return false;
  e.preventDefault(); e.stopPropagation();
  zenArrive().then(() => keys(e));
  return true;
}
