/* /sidebars: arranging the desk's Side.
 *
 * 2.0: the Nav on the left is the same for everyone (Today, the Inbox,
 * the desks, the Library), so only the Side's sections are arranged here;
 * the layout's `left` is still saved as it was, and read by nothing.
 *
 * Fetched when the page opens (app.js `showSidebars`): arranging happens
 * once in a while, so first paint never pays for it. Two lists, the left's
 * and the right's, in the order the sidebars draw them; a row is dragged,
 * or moved with Alt+↑ ↓, and switched on or off. Your turn is not a
 * section any more: it waits in a desk's corner (ui/desk/10-onyou.js).
 * Every change is saved as it is made, and the real sidebar moves with it
 * (the `layout` event). The layout is the one the page was served with, or
 * the last `layout` event (app.js `layout`), so the page asks the daemon
 * for nothing. The widgets that were under the lists went in 1.79: a
 * figure kept in view is a number on the organization's dashboard.
 * Nothing on the lists is ever removed: off is a switch, and on again is the
 * same switch (snyvi never deletes). Drawn with the sidebars' own Section
 * and Rows (docs/DESIGN.md §8.4), so the page follows the system it sets. */

const STYLE = `
/* 40 px on top: the waiting bar lays over a page's first 40 px, and here the
   first row is Reset, which a click on the bar would miss. Always there, so
   the bar coming and going moves nothing. */
.sb { max-width: 880px; margin: 0 auto; padding: 40px 48px 64px; }
.sb-top { display: flex; align-items: center; gap: 12px; margin: 8px 0 20px; }
.sb-top h1 { flex: 1; margin: 0; font-size: var(--fs-h2, 20px); }
.sb-top p { margin: 0; }
.sb-say { color: var(--fg-3); font-size: var(--fs-small); }
.sb-box { max-width: 520px; }
@media (max-width: 760px) { .sb { padding: 8px 16px 48px; } }
.sb-box { border: 1px solid var(--rule); border-radius: var(--r-md); background: var(--bg-side); padding: 0 8px 8px; }
.sb-box > .sec-head:first-child { margin-top: var(--sp-2); }
.sb-list { list-style: none; margin: 0; padding: 0; }
.sb-row { display: flex; align-items: center; gap: 8px; height: var(--row-h); padding: 0 8px; border-radius: var(--r-sm); font-size: var(--fs-ui); font-weight: var(--fw-row); color: var(--fg); }
.sb-row:hover, .sb-row:focus-visible { background: var(--rule); }
.sb-row.drag { opacity: .4; }
.sb-row.over { box-shadow: inset 0 2px 0 var(--accent); }
.sb-row.off .sb-nm { color: var(--fg-3); }
.sb-grip { flex: none; width: 12px; color: var(--fg-3); cursor: grab; text-align: center; letter-spacing: -1px; }
.sb-nm { flex: none; }
.sb-what { flex: 1; min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; font-size: var(--fs-small); color: var(--fg-3); font-weight: 400; }
.sb-sw { flex: none; position: relative; width: 26px; height: 16px; border-radius: var(--r-pill); background: var(--rule-2); transition: background var(--t); }
.sb-sw::after { content: ""; position: absolute; top: 2px; left: 2px; width: 12px; height: 12px; border-radius: 50%; background: var(--bg-raise); box-shadow: var(--shadow); transition: transform var(--t); }
.sb-sw[aria-checked="true"] { background: var(--accent); }
.sb-sw[aria-checked="true"]::after { transform: translateX(10px); }
.sb-btn { padding: 2px 10px; border: 1px solid var(--rule-2); border-radius: var(--r-sm); font-size: var(--fs-small); color: var(--fg); }
.sb-btn:hover:not(:disabled) { border-color: var(--accent); }
`;

/** What each section is, in a few words: the page names them as the
 *  sidebars do, and says what each holds. */
const SECS = {
  inbox: ["Inbox", "projects, and what waits"],
  desks: ["Desks", "your desks"],
  panels: ["Panels", "this desk's panels"],
  points: ["Points", "passages a panel kept for you; drawn when one does"],
  docs: ["Documents", "what this desk's panels sent"],
  notes: ["Notes", "this desk's list, with what is next up"],
};
// The rail's order (1.68): panels, the documents they sent, the notes with
// what is next up, then what is empty until something arrives. Folders left the
// left side in 1.56 too (#214): a folder is read through its desk. The
// widgets' slot on each side went in 1.79 (src/layout.rs).
const DEFAULT = { left: ["inbox", "desks"], right: ["panels", "docs", "notes", "points"], hidden: [] };

let c = null, data = null, styled = false;

export async function show(ctx) {
  c = ctx;
  if (!styled) { const s = document.createElement("style"); s.textContent = STYLE; document.head.append(s); styled = true; }
  data = { layout: c.layout() };
  draw();
  c.docEl.onclick = click;
  c.docEl.onkeydown = keys;
  c.docEl.ondragstart = dragStart;
  c.docEl.ondragover = dragOver;
  c.docEl.ondrop = drop;
  c.docEl.ondragend = dragEnd;
  c.docEl.onchange = null;
}

/** The page again, from `data`, keeping the focus on the row it was on. */
function draw() {
  const { esc } = c, l = data.layout || DEFAULT;
  const at = document.activeElement?.closest?.("[data-sb]")?.dataset.sb;
  const row = (side, id) => {
    const [name, what] = SECS[id], on = !l.hidden.includes(id);
    return `<li class="sb-row${on ? "" : " off"}" data-sb="${side}:${id}" tabindex="0" draggable="true" aria-label="${esc(name)}">` +
      `<span class="sb-grip" aria-hidden="true">⠿</span><span class="sb-nm">${esc(name)}</span><span class="sb-what">${esc(what)}</span>` +
      `<button type="button" class="sb-sw" role="switch" aria-checked="${on}" data-sw="${side}:${id}" aria-label="${on ? "Shown" : "Hidden"}: ${esc(name)}"></button></li>`;
  };
  const box = (side, title, ids) => `<section class="sb-box">${c.secHead(`sb-${side}`, title, { fixed: true })}<ul class="sb-list" data-side="${side}">${ids.filter(id => SECS[id]).map(id => row(side, id)).join("")}</ul></section>`;
  c.docEl.innerHTML = `<div class="sb">` +
    `<div class="sb-top"><h1 tabindex="-1">Desk side</h1><button type="button" class="sb-btn" data-reset data-tip="Reset to default" data-tip-sub="Today's order, everything shown">Reset to default</button></div>` +
    `<p class="sb-say">What a desk shows beside its panels, in this order. Drag a row, or move it with Alt ↑ ↓; changes are saved as you make them.</p>` +
    `${box("right", "On a desk", l.right)}</div>`;
  const back = at && c.docEl.querySelector(`[data-sb="${CSS.escape(at)}"]`);
  if (back) back.focus({ preventScroll: true });
}

/** Save the layout, and draw what the daemon kept. */
async function save(l) {
  const was = data.layout;
  data.layout = l; draw();
  try {
    const r = await fetch("/api/layout", { method: "POST", headers: { "content-type": "application/json" }, body: JSON.stringify(l) });
    if (!r.ok) throw new Error(`HTTP ${r.status}`);
    data.layout = await r.json(); c.setLayout(data.layout); draw();
  } catch (e) {
    // Not kept: the page shows what the sidebars have, not what it hoped.
    data.layout = was; draw();
    c.toast("Could not save the sidebars", { sub: e });
  }
}

/** Move `id` on `side` to just before `before`, or to the end. */
function move(side, id, before) {
  const l = structuredClone(data.layout || DEFAULT), list = l[side].filter(x => x !== id);
  let at = before ? list.indexOf(before) : list.length;
  if (at < 0) at = list.length;
  list.splice(at, 0, id);
  l[side] = list;
  save(l);
}

function click(e) {
  if (c.view() !== "sidebars") return;
  const sw = e.target.closest("[data-sw]");
  if (sw) {
    const h = sw.dataset.sw.split(":")[1], l = structuredClone(data.layout || DEFAULT);
    l.hidden = l.hidden.includes(h) ? l.hidden.filter(x => x !== h) : [...l.hidden, h];
    return save(l);
  }
  // The left as the daemon has it: Reset is the Side's.
  if (e.target.closest("[data-reset]")) return save({ ...structuredClone(DEFAULT), left: (data.layout || DEFAULT).left });
}

/** Alt+↑ ↓ moves the row with the focus; a row is not a field, so the
 *  letter keys and the rest pass. */
function keys(e) {
  if (c.view() !== "sidebars") return;
  const row = e.target.closest?.(".sb-row[data-sb]");
  if (!row || !e.altKey || (e.key !== "ArrowUp" && e.key !== "ArrowDown")) return;
  e.preventDefault(); e.stopPropagation();
  const [side, id] = row.dataset.sb.split(":");
  const list = (data.layout || DEFAULT)[side], i = list.indexOf(id), j = i + (e.key === "ArrowUp" ? -1 : 1);
  if (j < 0 || j >= list.length) return;
  move(side, id, e.key === "ArrowUp" ? list[j] : list[j + 1]);
}

let dragging = null;
function dragStart(e) {
  if (c.view() !== "sidebars") return;
  const row = e.target.closest?.(".sb-row[draggable]");
  if (!row) return;
  dragging = row.dataset.sb;
  row.classList.add("drag");
  e.dataTransfer.effectAllowed = "move";
  e.dataTransfer.setData("text/plain", dragging);
}
function dragOver(e) {
  const row = e.target.closest?.(".sb-row[data-sb]");
  if (!dragging || !row || row.dataset.sb.split(":")[0] !== dragging.split(":")[0]) return;
  e.preventDefault();
  for (const o of c.docEl.querySelectorAll(".sb-row.over")) if (o !== row) o.classList.remove("over");
  row.classList.add("over");
}
function drop(e) {
  const row = e.target.closest?.(".sb-row[data-sb]");
  if (!dragging || !row) return;
  e.preventDefault();
  const [side, id] = dragging.split(":"), [s2, before] = row.dataset.sb.split(":");
  dragEnd();
  if (side === s2 && before !== id) move(side, id, before);
}
function dragEnd() {
  dragging = null;
  for (const o of c.docEl.querySelectorAll(".sb-row.drag, .sb-row.over")) o.classList.remove("drag", "over");
}
