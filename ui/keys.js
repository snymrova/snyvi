/* The key mode's pill: the one thing on the screen that says whether the
 * single letters are awake.
 *
 * A chunk, like find and the menu. The page keeps the gate itself -- whether
 * a `j` acts is a question it answers on every key, and ⌃B has to work the
 * first time -- but the pill, its timers and its look are only wanted once
 * a reader has pressed ⌃B, or pressed a letter and wondered why nothing
 * happened. Until then none of this is on the wire.
 *
 * The pill sits at the bottom centre, clear of the toasts in the corner, and
 * takes no clicks: a click is one of the things that puts the keys back to
 * sleep, and a pill that caught one would be a pill in the way.
 */

const IDLE = 10000, DIM = 8000, HINT = 1500, HINT_EVERY = 30000;

let pill = null, sleep = null, dimT = 0, offT = 0, hinted = 0;

/* `.keymode-sample` is the pill as the first-ten-minutes page shows it: the
 * same look, in the page's flow rather than fixed at the bottom. Only the
 * real pill is placed: `:is()` counts as its ID, so a class rule after it
 * could never have put the sample back in the flow. */
const CSS = `
#keymode { position: fixed; left: 50%; bottom: 20px; z-index: var(--z-toast); transform: translateX(-50%); }
:is(#keymode, .keymode-sample) { pointer-events: none;
  padding: 4px 11px; border-radius: var(--r-pill); font-size: var(--fs-small); color: var(--fg-2); background: var(--bg-raise);
  border: 1px solid var(--rule); box-shadow: var(--shadow); opacity: 0; transition: opacity var(--dur-move); }
.keymode-sample { display: inline-block; }
:is(#keymode, .keymode-sample).show { opacity: 1; transition-duration: var(--dur-quick); }
:is(#keymode, .keymode-sample).on::before { content: "●"; color: var(--accent); margin-right: 6px; }
#keymode.dim { opacity: .45; transition-duration: 2s; }
#keymode.hit { animation: key-hit var(--dur-move); }
@keyframes key-hit { 50% { border-color: var(--accent); } }
body.keys #main #chrome { box-shadow: 0 1px 0 var(--accent); }
`;

/** The pill and its sheet, made the first time either is wanted. It is a
 *  status region, so a screen reader hears "Keys on" and "Keys off" without
 *  the focus moving. */
/** The pill's look, once, for the pill and for the sample of it. */
export function sheet() {
  if (document.getElementById("keys-drawn")) return;
  const s = document.createElement("style");
  s.id = "keys-drawn";
  s.textContent = CSS;
  document.head.append(s);
}

function mount() {
  if (pill) return;
  sheet();
  pill = Object.assign(document.createElement("div"), { id: "keymode" });
  pill.setAttribute("role", "status");
  document.body.append(pill);
}

/** The ten quiet seconds, from now. Two seconds before the end the pill dims,
 *  so the keys going to sleep is something the reader saw coming. */
function idle() {
  clearTimeout(dimT); clearTimeout(offT);
  pill.classList.remove("dim");
  dimT = setTimeout(() => pill.classList.add("dim"), DIM);
  offT = setTimeout(() => sleep && sleep(), IDLE);
}

/* What puts the keys to sleep besides Esc and ⌃B, which the page hears
 * itself: a click anywhere, and the focus going somewhere a letter is typed
 * -- a field, or a panel. Listened for only while the keys are awake. */
const click = () => sleep && sleep();
const focus = e => {
  const t = e.target;
  if (/^(INPUT|TEXTAREA|SELECT)$/.test(t.tagName) || t.isContentEditable || t.closest?.(".pn-body")) click();
};

/** Awake. `done` is how this chunk puts them back to sleep -- the page owns
 *  the flag, so the page has to hear it. */
export function on(done) {
  mount();
  sleep = done;
  addEventListener("pointerdown", click, true);
  addEventListener("focusin", focus);
  pill.className = "show on";
  pill.textContent = "Keys on · Esc";
  idle();
}

/** Asleep again, however it happened. */
export function off() {
  if (!pill) return;
  clearTimeout(dimT); clearTimeout(offT);
  removeEventListener("pointerdown", click, true);
  removeEventListener("focusin", focus);
  sleep = null;
  pill.className = "";
  pill.textContent = "Keys off";
}

/** A key acted: one blink, so it is plain the key landed, and the quiet
 *  seconds start over. */
export function hit() {
  if (!pill || !sleep) return;
  pill.classList.remove("hit");
  void pill.offsetWidth;   // restart the animation on a second key in a row
  pill.classList.add("hit");
  idle();
}

/** A letter pressed asleep says why it did nothing -- once in a while, not
 *  on every key, because a reader typing into the wrong place does not need
 *  telling eleven times. */
export function hint() {
  mount();
  const now = Date.now();
  if (sleep || now - hinted < HINT_EVERY) return;
  hinted = now;
  pill.className = "show";
  pill.textContent = `${/Mac/.test(navigator.platform) ? "⌃B" : "Ctrl B"} for keys`;
  clearTimeout(offT);
  offT = setTimeout(() => { if (!sleep) pill.className = ""; }, HINT);
}

/* 2.0 (plan bc3cece875, "one key map"): every key the page answers, once.
 * The shortcuts card is drawn from it (ui/about.js), so the card says what
 * the keys do and cannot drift from them; a row's `do` is what each of its
 * letters does, handed the page's context (09-answers.js `keyCtx`), and a
 * `do` that answers false leaves the key alone. A row with no `do` is
 * answered elsewhere: the page's own keydown, or the diagram's.
 * A row: [group, keys, words, note, do]. `keys` are the alternatives the
 * card joins with a slash, each said in tokens: mod, ctrl and alt are this
 * machine's modifier, "+" joins, ":120" is typed text, scroll and drag are
 * gestures, and the rest are the keys as they read on the keyboard. */
const here = c => { const ids = c.order(); return [ids, c.state.doc ? ids.indexOf(c.state.doc.id) : -1]; };
const sibs = c => { const sib = c.siblings(); return [sib, c.state.doc ? sib.indexOf(c.state.doc.id) : -1]; };
const go = (c, id) => { if (id) c.showDoc(id, true); };
export const KEYMAP = [
  ["Everywhere", ["ctrl B"], "Letter keys on / off"],
  ["Everywhere", ["mod K"], "Search"],
  ["Everywhere", ["?"], "These shortcuts"],
  ["Everywhere", ["Esc"], "Close"],
  ["Move", ["j", "k"], "Next / previous document", "", {
    j: c => { const [ids, i] = here(c); go(c, i < 0 ? ids[0] : ids[i + 1]); },
    k: c => { const [ids, i] = here(c); if (i > 0) go(c, ids[i - 1]); } }],
  // The sidebar is newest-first, so older is one further down.
  ["Move", ["[", "]"], "Older / newer version", "", {
    "[": c => { const [sib, si] = sibs(c); go(c, sib[si + 1]); },
    "]": c => { const [sib, si] = sibs(c); if (si > 0) go(c, sib[si - 1]); } }],
  ["Move", ["n"], "The next document waiting", "", { n: c => { c.openNext(); } }],
  ["Move", ["h"], "Today", "", { h: c => { c.showHome(true); } }],
  ["Move", ["i"], "Documents", "", { i: c => { c.showInbox(true); } }],
  // A note, from Today's bar; anywhere else the key is not one of these.
  ["Move", ["a"], "A note, on Today", "", { a: c => c.noteBar() }],
  // 2.1: Needs you a row at a time (ui/peep.js); on Today only.
  ["Move", ["W"], "Walk what needs you, on Today", "", { W: c => c.walk() }],
  ["Move", ["alt ←", "→"], "Back / forward"],
  ["Move", ["mod K :120"], "Go to a line"],
  ["Read", ["mod F", "/"], "Find in document", "", { "/": c => { c.openFind(); } }],
  // A second `c` leaves the comparison: over a desk, the meta's Back button
  // is not drawn, and the key that opened it is the natural way out.
  ["Read", ["c"], "Compare with previous version", "", {
    c: c => { const { state } = c; if (state.comparing) { state.cache.delete(state.doc.id); c.showDoc(state.doc.id, false); } else c.showCompare(); } }],
  ["Read", ["s"], "Split / inline diff", "", { s: c => { c.toggleSplit(); } }],
  ["Read", ["v"], "Preview / source", "", { v: c => { c.togglePreview(); } }],
  ["Read", ["w"], "Maximise width", "", { w: c => { c.wide(); } }],
  ["Read", ["z"], "Wrap long lines", "", { z: c => { c.wrap(); } }],
  ["Read", ["o"], "Open source", "", {
    o: c => {
      const { state } = c;
      if (state.doc) window.open(`/api/docs/${state.doc.id}/raw`, "_blank");
      else if (c.browsing() && state.browsePath) window.open(c.rawUrl(state.browseRoot.id, state.browsePath), "_blank");
    } }],
  ["Read", ["y"], "Copy all", "", { y: c => { c.copyAll(); } }],
  // Download (#183): the bar's own button, which copy.js shows only on a
  // page that is a file to keep, and points at its bytes.
  ["Read", ["d"], "Download a picture, film or song", "", {
    d: () => { const b = document.querySelector("#chrome .over.dl:not([hidden]) .over-d"); if (!b) return false; b.click(); } }],
  // The diagram under the cursor, or the last one used: fit it, or fill the
  // screen with it. Both are no-ops on a page with no diagram on it.
  ["Diagram", ["f"], "Fill the screen", "a diagram, or an HTML page", { f: (c, e) => { c.mmd()?.key(e.key); } }],
  ["Diagram", ["0"], "Fit to window", "", { 0: (c, e) => { c.mmd()?.key(e.key); } }],
  ["Diagram", ["mod + scroll"], "Zoom"],
  ["Diagram", ["drag"], "Pan"],
  ["Layout", ["t"], "Contents", "", { t: c => { c.rail(); } }],
  ["Layout", ["\\"], "Sidebar", "", { "\\": c => { c.side(); } }],
  ["Keep", ["p"], "Pin", "kept by prune", { p: c => { c.togglePin(); } }],
  // Delete and not Backspace: a key a reader leans on while thinking is
  // not a key to lose a document to.
  ["Keep", ["Del"], "Remove", "", { Delete: c => { c.deleteCurrent(true); } }],
  ["Keep", ["mod Z"], "Undo"],
];
const ACT = Object.fromEntries(KEYMAP.flatMap(r => Object.entries(r[4] || {})));

/** A single letter, once ⌃B has woken them: what it does, through what the
 *  page hands over. False for a key that is not one of them, so the page
 *  leaves it alone. They were a switch in app.js, carried by every first
 *  paint for a reader who may never press ⌃B; since 1.7.1 they come with
 *  the pill, which ⌃B fetches before any letter can act. */
export function letter(e, c) {
  const { state } = c;
  if (c.browsing() && (e.key === "j" || e.key === "k")) {
    const links = [...c.docEl.querySelectorAll(".fp .b-file a")];
    const at = links.findIndex(a => a.dataset.path === state.browsePath);
    const next = links[at + (e.key === "j" ? 1 : -1)] || (at < 0 ? links[0] : null);
    if (next) c.showBrowse(next.dataset.browse, next.dataset.path, true);
    return true;
  }
  const act = ACT[e.key];
  return !!act && act(c, e) !== false;
}
