/* One rule for every menu (2.8, plan e91e53a929, audit 697f32c877).
 *
 * A menu is opened by a button, and what shuts it was each menu's own: the
 * shared menu shut on the press of its own button and opened again on that
 * press's click, so ⋯ could not be closed by pressing ⋯; a note's date, a
 * routine's ⋯ and a thread's stayed open under a press anywhere else, and
 * Esc on one left the desk with it. Seven families, seven answers.
 *
 * The rule:
 *   its button      opens it, and pressed again shuts it.
 *   a press outside shuts it, and still does what it landed on.
 *   Esc             shuts it, gives the focus back to its button, and does
 *                   nothing else.
 *   another menu    shuts it: one at a time. One opened from inside it
 *                   leaves it be, and goes first.
 *
 * A menu keeps drawing itself. When it opens it says three things here
 * (`open`): its button, its box, and how to shut it. The listeners are these
 * and no others. The button and the box are asked for each time, never kept:
 * the desk's head and rail are drawn again by a panel's state or the clock,
 * and the element that was pressed is then not the one on the page.
 *
 * A press outside shuts in two steps. Shutting draws the page again, and a
 * button drawn again between the press and its click never hears the click:
 * the press would shut the menu and be lost. So the box goes out of sight on
 * the press, and the menu is shut once the click has been to where it was
 * going.
 *
 * Fetched with the first chunk that has a menu, never by first paint.
 */

/** What is open, the outermost first: {btn, box, shut, esc, from, was}. */
const stack = [];
/** What a press outside put out of sight, to be shut after its click. */
let going = [];

const boxOf = m => m.box() || null;
const btnOf = m => (m.btn && m.btn()) || null;
const within = (el, t) => !!el && t instanceof Node && el.contains(t);

/** A menu that opened, before or after it is drawn:
 *    btn   a function: its button, or null for one a right-click opened
 *    box   a function: the menu's element, or null once it is not on the page
 *    shut  a function: shut it; called once, and only while it is this one
 *    esc   a function: true when Esc was for something inside it (a field, a row's
 *          own choices), and the menu stays
 *    from  the element it was opened from, when it has no button
 *    back  what the focus goes to then, when that is not what has it now
 *  Whatever else is open is shut, but for the menus it was opened inside. */
export function open(m) {
  settle();
  sweep(m);
  const at = btnOf(m) || m.from || null;
  while (stack.length && !(at && within(boxOf(stack[stack.length - 1]), at))) end(stack.pop());
  // Where the focus goes when the button is not one that can take it: a row
  // on Today opens Later by a key, with its clock out of sight.
  m.was = document.activeElement;
  stack.push(m);
}

/** `el`, or once it is not on the page the element that is it now: the same
 *  data, or the same first class where it carries none. For a menu that is
 *  handed its button. */
export function same(el) {
  const data = [...el.attributes].filter(a => a.name.startsWith("data-") && !/^data-(tip|key)/.test(a.name));
  const sel = el.localName + (data.length ? data.map(a => `[${a.name}="${CSS.escape(a.value)}"]`).join("") : el.classList[0] ? `.${CSS.escape(el.classList[0])}` : "");
  return () => (el.isConnected ? el : sel === el.localName ? null : first(sel));
}
/** The first `sel` that is on screen, else the first there is: Today and a
 *  tray can both have drawn the same row. */
export const first = sel => { const all = [...document.querySelectorAll(sel)]; return all.find(e => e.getClientRects().length) || all[0] || null; };

/** Whether a press now under way shut a menu: the board asks, so a press on
 *  its empty canvas that shut one leaves the pick as it was. */
export const shutting = () => going.length > 0;

/** Whether a menu is open whose box holds `t`, or none is asked about: any. */
export const isOpen = t => { sweep(); return t ? stack.some(m => within(boxOf(m), t)) : stack.length > 0; };

/** Shut every one, as Esc on the page does. */
export function shutAll() { settle(); while (stack.length) end(stack.pop()); }

/** Those that shut themselves -- a choice made in them -- are not open. */
function sweep(but) {
  for (let i = stack.length - 1; i >= 0; i--) if (stack[i] !== but && !boxOf(stack[i])) stack.splice(i, 1);
}

function end(m, back = false) {
  const btn = btnOf(m);
  m.shut();
  if (!back) return;
  // The button as it is now: shutting may have drawn it again.
  const to = [btnOf(m), btn, m.back, m.was].find(e => e && e.isConnected && e.getClientRects().length);
  to?.focus({ preventScroll: true });
}

/** The second step of a press outside. */
function settle() {
  const gone = going;
  going = [];
  for (const { m, el } of gone) { if (el) el.style.visibility = ""; end(m); }
}

/** Every open menu the press at `t` is outside of, out of sight. Its own
 *  button is not outside: the click that follows shuts it. */
function outside(t, own) {
  sweep();
  while (stack.length) {
    const m = stack[stack.length - 1], el = boxOf(m);
    if (within(el, t) || (own && within(btnOf(m), t))) break;
    stack.pop();
    if (el) el.style.visibility = "hidden";
    going.push({ m, el });
  }
}

addEventListener("pointerdown", e => { settle(); outside(e.target, e.button === 0); }, true);
// Once the click has been where it was going, and before any press after it:
// on a busy page the next press came before a timer did, the menu was shut
// under it, and the button drawn again never heard its click. The timer is
// for a press with no click -- a drag, one the browser took -- or whose click
// was kept from here.
addEventListener("click", () => settle());
for (const n of ["pointerup", "pointercancel"]) addEventListener(n, () => { if (going.length) setTimeout(settle); }, true);

addEventListener("click", e => {
  sweep();
  const m = [...stack].reverse().find(m => within(btnOf(m), e.target));
  if (m) {
    // Its button again: shut, and the button's own click, which would open
    // it, is not heard.
    e.preventDefault(); e.stopImmediatePropagation();
    while (stack.length) { const x = stack.pop(); end(x, x === m); if (x === m) break; }
    return;
  }
  // A click no press came before: Enter or Space on something else.
  if (e.detail === 0 && stack.length) { outside(e.target, true); if (going.length) setTimeout(settle); }
}, true);

addEventListener("keydown", e => {
  if (e.key !== "Escape" || e.ctrlKey || e.altKey || e.metaKey || e.shiftKey || e.isComposing) return;
  sweep();
  const m = stack[stack.length - 1];
  if (!m) return;
  // A dialog or the palette came up over it: Esc is that one's.
  const over = document.activeElement?.closest?.("dialog[open], #pal, #another");
  if (over && !over.contains(boxOf(m))) return;
  e.preventDefault(); e.stopImmediatePropagation();
  if (m.esc && m.esc()) return;
  stack.pop();
  end(m, true);
}, true);

// A press inside a document's own frame reaches this page only as the window
// losing the focus to that frame.
addEventListener("blur", () => setTimeout(() => {
  const f = document.activeElement;
  if (f?.tagName === "IFRAME" && stack.length) { outside(f, false); settle(); }
}));
