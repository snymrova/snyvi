/* A board by the screen, not by its size (2.3, plan c825eb544a, audit
 * a8947eaa2d, docs/BOARD.md).
 *
 * Every section of a board was live HTML in the board's one document, on
 * screen or not, at any zoom: a window's memory grew with the board (+30 MB
 * for 19 sections, +283 MB for 30 photographs), a section drawn 50 pixels
 * wide cost what one read at full size did, and each first open drew them
 * all before any showed. Now a section is in one of four states, worked out
 * again whenever the reader pans or zooms, the board is read, or a picture
 * arrives (`lod`):
 *
 *   away   more than a quarter of a screen out of view: its box, and
 *          nothing in it.
 *   pic    a picture of it, an <img> in its sheet, at the smallest of the
 *          four sizes kept that covers it on screen (src/board_pic.rs).
 *   live   real HTML, in the board's document (02-frames.js) or, for a
 *          section with a script, its own: on screen at LIVE_K of its size
 *          or more, or picked. LIVE_MAX at most, nearest the middle first.
 *   box    it has no picture and no live place is free: a plain sheet under
 *          its label.
 *
 * A picture is made here, once for everything it is drawn from (its key, in
 * the board's read): a section with none takes a live place -- one on screen
 * at once, the rest when the board is quiet -- and when its height has
 * settled the board's document draws it at four sizes (`shot`) and they go
 * to the daemon. So the first open of a board draws its sections six at a
 * time, and every open after shows pictures. A section that loads from the
 * network, or runs a script, has no key: no picture can hold it. It is live
 * while a place is free and a box when none is.
 *
 * Nothing moves when a state changes. A section's box is the size its
 * picture's height or its last measure says, live or not. A picture stays
 * over a section going live until the document has drawn it, and is then
 * only hidden, not taken out, so it is there the moment the section is a
 * picture again: six hidden pictures at most, for no empty sheet between.
 */

/** The live sections at most, islands among them. */
const LIVE_MAX = 6;
/** The zoom from which a section on screen is live rather than a picture. */
const LIVE_K = 0.6;
/** No pan or zoom for this long is a quiet board: pictures of sections off
 *  screen are made then. */
const QUIET_MS = 400;
/** A section narrower than this on screen has no label: at that size the
 *  labels of a board seen whole lay over each other and said nothing, and
 *  were a layer each to draw. The bar's chips still name every section. */
const LABEL_PX = 72;
/** How far out of view a section still has its picture, as a share of the
 *  screen. A whole screen each way was nine screens of full-size pictures
 *  held when zoomed in. */
const NEAR = 0.25;
/** A section's height unmoved for this long is a section drawn. */
const SETTLE_MS = 250;

/** The frames drawn live now, by id. */
let live = new Set();
/** The keys whose picture the daemon holds whole. */
const pics = new Set();
/** The keys no picture came of, for as long as this window is open. */
const failed = new Set();
/** A live section the document has drawn, by id: {at, h}, when its height
 *  last moved and what to. */
const drawn = new Map();
/** The picture in a section's sheet, by id: {img, key, level, want, url, ok}. */
const shownPic = new Map();
/** The picture being made: {n, id, key, hash, at, t}. One at a time. */
let making = null;
let lodT = 0, quietT = 0, makeT = 0, makeN = 0, movedAt = 0;

const isLive = id => live.has(id);

/** The key of the picture of `f` as it is drawn; "" for one that has none,
 *  or is stepped back to an older version, which only the newest has. */
const picKey = f => (f.vAt ? "" : f.pic || "");

/** The states again, once a frame however many asked. */
function lodSoon() {
  if (lodT || !host) return;
  lodT = requestAnimationFrame(() => { lodT = 0; lod(); });
}

/** The reader panned or zoomed. */
function lodMoved() {
  movedAt = performance.now();
  lodSoon();
  clearTimeout(quietT);
  quietT = setTimeout(lodSoon, QUIET_MS + 20);
}

/** A board was read: which pictures there are, and from each the height of
 *  a section the agent gave none, so one never drawn here is its own size. */
function lodRead() {
  for (const f of board.frames) {
    if (!f.pic || !f.pic_h) continue;
    pics.add(f.pic);
    if (!f.h && !measured[f.id]) measured[f.id] = f.pic_h;
  }
}

/** The document said a section's height: it is drawn. */
function lodDrawn(id, h) {
  const d = drawn.get(id);
  if (!d || d.h !== h) drawn.set(id, { at: performance.now(), h });
}

/** A section left the board's document. */
function lodLeft(id) { drawn.delete(id); }

function lodClose() {
  cancelAnimationFrame(lodT);
  clearTimeout(quietT); clearTimeout(makeT); clearTimeout(picT);
  picT = 0; picAsk.clear();
  if (making) clearTimeout(making.t);
  for (const p of shownPic.values()) { p.img.remove(); if (p.url) URL.revokeObjectURL(p.url); }
  shownPic.clear(); drawn.clear(); pics.clear();
  live = new Set();
  making = null; lodT = 0; quietT = 0; makeT = 0; movedAt = 0;
}

/** Which size of a picture covers a section `w` wide at this zoom. */
function picLevel(w) {
  const px = w * view.k * (window.devicePixelRatio || 1);
  return w / 8 >= px ? 8 : w / 4 >= px ? 4 : w / 2 >= px ? 2 : 1;
}

/** The pictures asked for since the last fetch, by size: key -> [{ok, no}].
 *  A board seen whole wants hundreds at once; they go as a few requests,
 *  PACK keys each, not one apiece (src/board_pic.rs `pack`). */
const picAsk = new Map();
const PACK = 64;
let picT = 0;

/** The bytes of one picture, as a blob. An <img> cannot carry the
 *  capability, so they are fetched and shown from a blob. */
function picBytes(key, level) {
  return new Promise((ok, no) => {
    let by = picAsk.get(level);
    if (!by) picAsk.set(level, by = new Map());
    if (!by.has(key)) by.set(key, []);
    by.get(key).push({ ok, no });
    if (!picT) picT = setTimeout(picFetch, 0);
  });
}

function picFetch() {
  picT = 0;
  if (!o || !board) { picAsk.clear(); return; }
  for (const [level, by] of picAsk) {
    const keys = [...by.keys()];
    for (let i = 0; i < keys.length; i += PACK) {
      const some = keys.slice(i, i + PACK);
      const settle = (k, blob) => { for (const w of by.get(k)) blob ? w.ok(blob) : w.no(); };
      o.blob(`/api/desks/${o.desk}/board/${encodeURIComponent(board.id)}/pics/${level}?keys=${some.join(",")}`)
        .then(b => b.arrayBuffer())
        .then(buf => {
          const dv = new DataView(buf);
          let at = 0;
          for (const k of some) {
            const n = at + 4 <= buf.byteLength ? dv.getUint32(at) : 0;
            at += 4;
            settle(k, n && at + n <= buf.byteLength ? new Blob([buf.slice(at, at + n)], { type: "image/png" }) : null);
            at += n;
          }
        }, () => { for (const k of some) settle(k, null); });
    }
  }
  picAsk.clear();
}

/** The picture `key` in a section's sheet, at `level`. One already there
 *  stays until the other size has loaded. */
function picShow(id, sheet, key, level) {
  let p = shownPic.get(id);
  if (p && p.key === key && p.want === level) return;
  if (!p || p.key !== key) {
    picDrop(id);
    const img = new Image();
    img.className = "bd-pic";
    img.alt = "";
    img.draggable = false;
    img.decoding = "async";
    p = { img, key, level: 0, want: 0, url: "", ok: false };
    shownPic.set(id, p);
    sheet.append(img);
  }
  p.want = level;
  const at = o;
  picBytes(key, level).then(b => {
    if (at !== o || shownPic.get(id) !== p || p.want !== level) return;
    const url = URL.createObjectURL(b), old = p.url;
    p.img.onload = () => { p.ok = true; if (old) URL.revokeObjectURL(old); lodSoon(); };
    p.url = url; p.level = level;
    p.img.src = url;
  }, () => {
    // It went from the daemon's folder (the oldest do): made again.
    if (at !== o || shownPic.get(id) !== p || p.want !== level) return;
    pics.delete(key);
    picDrop(id);
    lodSoon();
  });
}

function picDrop(id) {
  const p = shownPic.get(id);
  if (!p) return;
  p.img.remove();
  if (p.url) URL.revokeObjectURL(p.url);
  shownPic.delete(id);
}

/** Every shown frame's state, from where it is on screen and how big. */
function lod() {
  if (!host || !board || !world || !o) return;
  const vw = hostBox.w, vh = hostBox.h, k = view.k;
  if (!vw || !vh) return;
  const quiet = performance.now() - movedAt >= QUIET_MS;
  const fs = shown().filter(f => f.doc);
  const near = new Set(), onScreen = new Set(), cand = [];
  for (const f of fs) {
    const x0 = f.x * k + view.x, y0 = f.y * k + view.y, x1 = x0 + f.w * k, y1 = y0 + heightOf(f) * k;
    const on = x1 > 0 && y1 > 0 && x0 < vw && y0 < vh;
    if (on) onScreen.add(f.id);
    if (x1 > -NEAR * vw && y1 > -NEAR * vh && x0 < (1 + NEAR) * vw && y0 < (1 + NEAR) * vh) near.add(f.id);
    const d = Math.hypot((x0 + x1) / 2 - vw / 2, (y0 + y1) / 2 - vh / 2);
    const key = picKey(f), has = !!key && pics.has(key);
    // Who is live, in this order: what the reader is reading; a section on
    // screen whose picture is still to be made, which gives its place up
    // once it is; one on screen that can have none; and, on a quiet board,
    // the pictures of what is off screen. A section that can have no
    // picture would otherwise keep a place another needs only for a moment.
    const todo = !!key && !has && !failed.has(key);
    if (on && (k >= LIVE_K || picked.includes(f.id))) cand.push({ id: f.id, c: 0, d });
    else if (on && todo) cand.push({ id: f.id, c: 1, d });
    else if (on && !has) cand.push({ id: f.id, c: 2, d });
    else if (quiet && todo) cand.push({ id: f.id, c: near.has(f.id) ? 3 : 4, d });
  }
  cand.sort((a, b) => a.c - b.c || a.d - b.d);
  const next = new Set(cand.slice(0, LIVE_MAX).map(c => c.id));
  const moved = next.size !== live.size || [...next].some(id => !live.has(id));
  live = next;
  const byId = new Map(fs.map(f => [f.id, f]));
  for (const el of world.querySelectorAll(":scope > .bd-frame")) {
    const f = byId.get(el.dataset.id);
    if (!f) continue;
    el.classList.toggle("bd-tiny", f.w * k < LABEL_PX);
    el.classList.toggle("bd-in", nameIn(f));
    if (f.island) { paintFrame(el, f); continue; }
    const sheet = el.querySelector(".bd-sheet"), key = picKey(f), on = live.has(f.id);
    // Its picture: in the sheet while the section is near, seen while it
    // is not live, and over a live one until the document has drawn it.
    const pic = !!key && pics.has(key) && near.has(f.id);
    if (pic) {
      // The size that covers it, for one seen. One only near, or hidden
      // under its live section, is a quarter at most: it is there to be
      // something at once, and a full-size picture is its decoded bytes.
      const hid = on && drawn.has(f.id), seen = onScreen.has(f.id) && !hid;
      if (!(hid && shownPic.get(f.id)?.key === key)) picShow(f.id, sheet, key, seen ? picLevel(f.w) : Math.max(4, picLevel(f.w)));
      shownPic.get(f.id).img.style.visibility = hid ? "hidden" : "";
    } else picDrop(f.id);
    sheet.classList.toggle("bd-box", !on && !pic);
  }
  // How many are live, where a bench can read it (bench/webkit.py --board).
  host.dataset.bdLive = String(live.size);
  if (moved) syncDoc();
  if (picAsk.size) { clearTimeout(picT); picFetch(); }
  makeSoon();
}

function makeSoon(ms) {
  if (makeT || making) return;
  makeT = setTimeout(() => { makeT = 0; make(); }, ms || 120);
}

/** Ask the board's document for the picture of one live section that has
 *  none and has stopped moving. */
function make() {
  if (making || !doc || !docReady || !board || !o) return;
  const now = performance.now();
  let wait = false;
  for (const f of liveSections()) {
    const key = picKey(f), d = drawn.get(f.id);
    if (!key || pics.has(key) || failed.has(key) || !d || sent.get(f.id) !== f.hash) continue;
    if (now - d.at < SETTLE_MS) { wait = true; continue; }
    const n = ++makeN;
    making = { n, id: f.id, key, hash: f.hash, at: o, board: board.id,
      t: setTimeout(() => { if (making && making.n === n) { failed.add(key); making = null; lodSoon(); } }, 4000) };
    tell({ t: "shot", id: f.id, n, levels: [8, 4, 2, 1] });
    return;
  }
  if (wait) makeSoon(SETTLE_MS);
}

/** The document's picture of a section, asked by `make`: kept at the
 *  daemon, smallest first, the full size last with the section's height --
 *  which is what says the picture is whole. One the section has moved on
 *  from is dropped and asked again; an engine that drew none is not asked
 *  twice. */
async function lodShot(m) {
  const mk = making;
  if (!mk || m.n !== mk.n) return;
  clearTimeout(mk.t);
  const done = () => { if (making === mk) making = null; lodSoon(); };
  if (!Array.isArray(m.pics) || m.pics.length !== 4 || !(m.h > 0)) { failed.add(mk.key); done(); return; }
  const f = mk.at === o && board && board.id === mk.board ? shown().find(x => x.id === mk.id) : null;
  if (!f || picKey(f) !== mk.key || sent.get(mk.id) !== mk.hash) { done(); return; }
  const path = l => `/api/desks/${mk.at.desk}/board/${encodeURIComponent(mk.board)}/pic/${mk.key}/${l}`;
  const png = l => new Blob([m.pics.find(p => p.level === l).buf], { type: "image/png" });
  try {
    for (const l of [8, 4, 2]) await mk.at.api(path(l), png(l), "image/png");
    await mk.at.api(`${path(1)}?h=${Math.min(4000, Math.round(m.h))}`, png(1), "image/png");
    if (mk.at === o) pics.add(mk.key);
  } catch { failed.add(mk.key); }
  done();
}
