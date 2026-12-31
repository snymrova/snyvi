/* The Board view: sections an agent draws, in the desk's folder, that the
 * reader watches arrive (plan 6ff79c55a7, docs/BOARD.md; sections 1.62,
 * views audit e512285a2b).
 *
 * Not on the wire until a board is opened: ui/desk's views part imports this
 * on the first open, the way the desk itself is imported by app.js. The seam
 * is three calls wide -- `open` with everything it needs in one argument,
 * `changed` when a document event names this board, and `close` -- with
 * `name` and `refit` for the views part's chip and dock. The board's frames
 * and tokens are its own bar, top left over the canvas (03-list.js), not a
 * section of the desk's rail: a folded rail took them away.
 *
 * The reader's hands are select, pan and zoom. Nothing here edits a frame:
 * the agent draws, snyvi shows. Since 1.62 a board's sections are drawn in
 * ONE sandboxed document, `/board-frame` (ui/board-frame.js), each in a
 * shadow root and as tall as its content; only a section with a script (an
 * island) still gets a document of its own, the way an HTML document is
 * shown (ui/app/04-doc.js): sandboxed without allow-same-origin, loaded by
 * `src` from the document's own route. Never srcdoc: a srcdoc frame takes on
 * this page's CSP instead.
 *
 * The world is one element under a transform: pan is a translate, zoom a
 * scale about the cursor. Frames are placed in world pixels, at the size the
 * agent gave, so a frame 1200 wide is 1200 CSS pixels wide in its iframe,
 * whatever the zoom.
 */

const ZOOM_MIN = 0.05, ZOOM_MAX = 4;
/** The margin `fit` leaves round what it fits, in screen pixels. */
const FIT_PAD = 48;
let o = null;            // what `open` was handed
let wired = null;        // what ends this open's listeners on the host
/** The host's size, kept: measured when the board opens and when the host
 *  is resized, not each time it is needed. Measuring it with a board's
 *  boxes just added laid every one of them out there and then, twice in
 *  one open of a board (2.3). */
let hostBox = { w: 0, h: 0 };
let hostRO = null;
function hostMeasure() {
  if (!host) return;
  const r = host.getBoundingClientRect();
  hostBox = { w: r.width, h: r.height };
}
let host = null, world = null, bar = null, list = null;
let board = null;        // the last read: {id, name, hash, frames, tokens, focus}
let view = { x: 0, y: 0, k: 1 };
/** What the reader has selected, by frame id, in the order they picked. */
let picked = [];
let fitted = false;
/** The reader has panned or zoomed since the board opened: heights that
 *  arrive later no longer refit what they arranged. */
let touched = false;
/** Each section's height as the board's document measured it, by id. */
let measured = {};
/** An island's height when the agent gave none: its page cannot be measured. */
const ISLAND_H = 600;
/** A section not measured yet, so a fit before the heights has a box to fit. */
const UNMEASURED_H = 240;

/** The frames on the board, each as it is drawn: at an older version when
 *  the reader stepped it there (07-acts.js). */
const shown = () => (board ? board.frames.filter(f => !f.hidden).map(asShown) : []);
/** How tall `f` is drawn: the agent's height, else what was measured. */
const heightOf = f => f.h || (f.island ? ISLAND_H : measured[f.id] || UNMEASURED_H);

function applyView() {
  if (world) world.style.transform = `translate(${view.x}px, ${view.y}px) scale(${view.k})`;
  if (host) host.style.setProperty("--bd-k", String(view.k));
  viewKept();
  reachMoved();
  lodMoved();
}

/** Zoom by `by` about the point (cx, cy) on screen, so what is under the
 *  cursor stays under it. */
function zoomAt(by, cx, cy) {
  const k = Math.min(ZOOM_MAX, Math.max(ZOOM_MIN, view.k * by));
  const r = host.getBoundingClientRect();
  const px = cx - r.left, py = cy - r.top;
  view.x = px - (px - view.x) * (k / view.k);
  view.y = py - (py - view.y) * (k / view.k);
  view.k = k;
  applyView();
}

/** Fit `frames` (all shown ones when none) in the view. */
function fit(frames) {
  const fs = frames && frames.length ? frames : shown();
  if (!fs.length || !host) return;
  const x0 = Math.min(...fs.map(f => f.x)), y0 = Math.min(...fs.map(f => f.y));
  const x1 = Math.max(...fs.map(f => f.x + f.w)), y1 = Math.max(...fs.map(f => f.y + heightOf(f)));
  // Between the two bars (2.8): the top row's names stood under the board's.
  const r = { width: hostBox.w, height: Math.max(40, hostBox.h - READ_TOP - FOOT_PX) };
  const k = Math.min(ZOOM_MAX, Math.max(ZOOM_MIN,
    Math.min((r.width - 2 * FIT_PAD) / Math.max(1, x1 - x0), r.height / Math.max(1, y1 - y0))));
  view = { k, x: (r.width - (x1 - x0) * k) / 2 - x0 * k, y: READ_TOP + (r.height - (y1 - y0) * k) / 2 - y0 * k };
  applyView();
}

/** Pan by dragging the empty board, zoom with ctrl/cmd and the wheel (a
 *  trackpad's pinch arrives as that), pan with the wheel alone. A drag that
 *  moved is a pan, not a click: it does not clear the selection. */
function wire() {
  let drag = null;
  // The host is the views part's and outlives a board: opened again, it
  // would be listened to twice, and a wheel would pan and zoom twice over
  // (2.3; each board opened in a window made the next one faster to fly
  // past). What this open listens to ends when it closes.
  wired = new AbortController();
  const on = (type, fn, opts) => host.addEventListener(type, fn, { ...opts, signal: wired.signal });
  on("pointerdown", e => {
    if (e.button !== 0 || e.target.closest(".bd-bar, .bd-list, .bd-ctx")) return;
    // A press that shut a menu, on the empty board, only shut it (2.8).
    drag = { spent: !!menuRule?.shutting(), x: e.clientX, y: e.clientY, vx: view.x, vy: view.y, moved: false, on: e.target.closest(".bd-frame") };
    host.setPointerCapture(e.pointerId);
  });
  on("pointermove", e => {
    if (!drag) return;
    const dx = e.clientX - drag.x, dy = e.clientY - drag.y;
    if (!drag.moved && Math.hypot(dx, dy) < 4) return;
    drag.moved = true;
    touched = true;
    host.classList.add("bd-panning");
    view.x = drag.vx + dx; view.y = drag.vy + dy;
    applyView();
  });
  const end = e => {
    if (!drag) return;
    const d = drag; drag = null;
    host.classList.remove("bd-panning");
    if (d.moved || (d.spent && !d.on)) return;
    const add = e.shiftKey || e.metaKey || e.ctrlKey, id = d.on && d.on.dataset.id;
    pick(id, add);
    if (!add) pressed(id, e);
  };
  on("pointerup", end);
  on("pointercancel", () => { drag = null; host.classList.remove("bd-panning"); });
  on("wheel", e => {
    // Over a box that scrolls, the wheel is the box's; over the chips it
    // moves along them.
    if (e.target.closest(".bd-secbox, .bd-look, .bd-hidbox, .bd-ctx")) return;
    e.preventDefault();
    const chips = e.target.closest(".bd-chips");
    if (chips) { chips.scrollLeft += e.deltaX || e.deltaY; return; }
    touched = true;
    if (e.ctrlKey || e.metaKey) zoomAt(Math.exp(-e.deltaY / 300), e.clientX, e.clientY);
    else { view.x -= e.deltaX; view.y -= e.deltaY; applyView(); }
  }, { passive: false });
  on("keydown", e => {
    if (e.target.closest("input, textarea")) {
      // Esc in the bar's field puts the bar back.
      if (e.key === "Escape" && barMode) { barMode = ""; paintBar(); e.preventDefault(); e.stopPropagation(); }
      return;
    }
    const r = host.getBoundingClientRect(), cx = r.left + r.width / 2, cy = r.top + r.height / 2;
    if (e.key === "0") fit();
    else if (e.key === "f") fit(shown().filter(f => picked.includes(f.id)));
    else if (e.key === "+" || e.key === "=") { touched = true; zoomAt(1.25, cx, cy); }
    else if (e.key === "-") { touched = true; zoomAt(0.8, cx, cy); }
    // Esc drops the pick, and stops at the board (2.8): leaving is the
    // switch's. A box open over it has had its Esc already (ui/pop.js).
    else if (e.key === "Escape") { if (picked.length) pick(null, false); }
    else if (!reachKey(e)) return;
    e.preventDefault();
  });
  reachWire(on);
}
