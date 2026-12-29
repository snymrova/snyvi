/* ui/library.js: Documents (plan bc3cece875, wireframe wf-inbox). The first
 * screen on the kit (ui/kit.js), and the one place every document is. Until
 * 2.6 the Inbox and the Library were two rows of the Nav onto it: it opens
 * on what waits when something does, on everything when nothing does, and
 * the tabs go between the two.
 *
 * A row in it is looked at before it is opened: the arrows (or j and k) move
 * down the list and the Side shows the document under them, so finding one is
 * a matter of moving, not of opening and going back. Enter opens it.
 *
 * It holds what it shows in one store and draws from that: the filter, the
 * tab and the row under the keys are three keys of it, and a change to one
 * redraws once. The list draws only the rows in view (kit `list`). */
/** The rows last on the Stage, by id: what j and k step through once one is open. */
let last = [], leaving = false;
/** Open a document from the list. What j and k step through is the list as
 *  it was at the click: the one opened leaves Waiting as it is read, and a
 *  redraw after would drop it from under them. */
const go = id => { leaving = true; cx.openDoc(id); };
export const ids = () => last;
let K = null, st = null, ls = null, cx = null, off = [], pvFor = "", pvEl = null, host = null;
const ROW = 44, MAX = 500;
const TABS = { all: "All", waiting: "Waiting", pinned: "Pinned", removed: "Removed" };

/** The rows of the tab that is open. Removed is its own list, read from the
 *  daemon; the rest are the documents, narrowed. A document just removed
 *  stands as its ghost where its row was, until its Undo is over. */
function shown(s) {
  const q = s.q.trim().toLowerCase();
  if (s.tab === "removed") return s.gone.filter(r => !q || r.title.toLowerCase().includes(q));
  const rows = s.items.filter(d => (s.tab === "all" || (s.tab === "waiting" ? cx.waiting(d) : d.pinned)) &&
    (s.project ? d.project_id === s.project : !cx.away().has(String(d.project_id))) && (!s.desk || d.desk?.id === s.desk) &&
    (!q || d.title.toLowerCase().includes(q) || (d.project || "").toLowerCase().includes(q)));
  // The ghost takes the row's place at once, from the click; once the list
  // is read again without it, it stands where the row stood until its Undo is over.
  const g = cx.gone();
  if (g && g.lib) {
    const k = rows.findIndex(d => d.id === g.id);
    if (k >= 0) rows[k] = { ...rows[k], ghost: g }; else rows.splice(Math.min(g.lib.at, rows.length), 0, { ...g.d, ghost: g });
  }
  return rows;
}

/** Two projects of one name (1.32): each says the folder it is in, home-
 *  relative, its last two names at most, as the new desk menu does (ui/menu.js). */
function told(list) {
  const n = {};
  for (const [, name] of list) n[name] = (n[name] || 0) + 1;
  const slash = p => (p || "").replace(/\\/g, "/").replace(/(.)\/+$/, "$1"), home = slash(cx.home?.());
  return list.map(([id, name]) => {
    if (n[name] < 2) return [id, name];
    const up = slash(cx.root?.(id)).split("/").slice(0, -1).join("/");
    const rel = home && up === home ? "~" : home && up.startsWith(home + "/") ? up.slice(home.length + 1) : up;
    return [id, rel ? `${name} · ${rel.split("/").slice(-2).join("/")}` : name];
  });
}

function head(s, rows) {
  const { html, tabs, field, button, nothing } = K;
  const nW = s.items.filter(cx.waiting).length, nP = s.items.filter(d => d.pinned).length, docs = s.tab !== "removed";
  const projects = told([...new Map(s.items.map(d => [d.project_id, d.project])).entries()]).sort((a, b) => a[1].localeCompare(b[1]));
  const desk = s.desk && (s.items.find(d => d.desk?.id === s.desk)?.desk.name || "this desk");
  const total = docs ? s.items.length : s.gone.length;
  const live = rows.filter(d => !d.ghost).length;
  // Hidden from Documents (04a-library.js `away`): said once in the bar, and
  // the way back is there, whichever tab is up.
  const hid = docs && !s.project ? projects.filter(([id]) => cx.away().has(String(id))) : [];
  return html`<div class="lb-bar">
      ${field({ value: s.q, placeholder: docs ? "Find by title or project" : "Find by title", key: "/", input: q => st.set({ q, at: 0 }) })}
      ${!docs ? nothing : s.ren != null ? html`<label class="k-field lb-ren"><input type="text" .value=${s.ren} aria-label="Name of this project" spellcheck="false" autocomplete="off"
          @keydown=${e => { e.stopPropagation(); if (e.key === "Enter") rename(e.target.value); else if (e.key === "Escape") st.set({ ren: null }); }} @blur=${() => st.set({ ren: null })}></label>`
        : html`<select class="lb-sel" aria-label="Project" @change=${e => st.set({ project: +e.target.value || 0, at: 0 })}>
        <option value="0" ?selected=${!s.project}>Every project</option>
        ${projects.map(([id, name]) => html`<option value=${id} ?selected=${s.project === id}>${name}${cx.away().has(String(id)) ? " · hidden" : ""}</option>`)}
      </select>${s.project ? html`<button type="button" class="k-btn quiet lb-more" data-only=${s.project} aria-label="This project" aria-haspopup="menu" data-tip="This project" data-tip-sub="Rename, hide from Documents, a desk on it"
        @click=${e => cx.menu(e.currentTarget, e.detail === 0)}>${K.icon("more", 14)}</button>` : nothing}`}
      ${hid.length ? html`<button type="button" class="lb-chip quiet${s.hidNew ? " lb-new" : ""}" data-away aria-haspopup="menu" data-tip="Hidden from Documents" data-tip-sub=${hid.map(p => p[1]).join(", ")}
        @click=${e => cx.menu(e.currentTarget, e.detail === 0)}>${K.icon("eye-off", 12)}${hid.length} hidden</button>` : nothing}
      ${docs && desk ? html`<button type="button" class="lb-chip" aria-label="Show every desk's" @click=${() => st.set({ desk: 0, at: 0 })}>From ${desk}${K.icon("x", 12)}</button>` : nothing}
      <span class="lb-n" role="status">${live !== total ? `${live} of ${total}` : docs ? cx.plural(total, "document") : `${total} removed`}${docs && total >= MAX ? ", the newest" : ""}</span>
      ${s.tab === "waiting" && nW ? html`${button("Open the newest", { key: "n", on: cx.next })}${button("Mark all read", { kind: "quiet", on: cx.clear })}` : nothing}
    </div>
    ${tabs([["all", TABS.all], ["waiting", TABS.waiting, nW], ["pinned", TABS.pinned, nP], ["removed", TABS.removed, s.gone.length]], s.tab, tab => st.set({ tab, at: 0 }))}`;
}

/** A project hidden or shown again (04a-library.js): one chosen in the
 *  filter goes back to every project, so the reader sees what Hide did, and
 *  the chip that says so comes in washed. */
export function hidden(pid, hide) {
  if (!st) return;
  st.set({ ...(hide && st.state.project === pid ? { project: 0, at: 0 } : {}), hidNew: hide });
}
/** The menu's Rename…: the field in the bar, on the project chosen. */
export function renaming() {
  if (!st?.state.project) return false;
  const p = st.state.items.find(d => d.project_id === st.state.project);
  st.set({ ren: p ? p.project : "" });
  return true;
}
/** The project the list is narrowed to takes a new name, where it is shown. */
async function rename(to) {
  const id = st.state.project, name = to.trim(), was = st.state.ren;
  st.set({ ren: null });
  if (!name || name === was) return;
  if (await cx.renameProject(id, name).catch(() => false)) load(); else cx.toast("Could not rename it", { sub: was });
}

const none = s => s.q.trim() ? `No title here has “${s.q.trim()}”` : s.tab === "waiting" ? "Nothing waiting. You have read it all."
  : s.tab === "pinned" ? "Nothing pinned. A pinned document is kept by prune." : s.tab === "removed" ? "Nothing removed."
  : s.project || s.desk ? "Nothing from here yet." : "What your agents write lands here, newest first.";

/** One row: a document, the ghost of one just removed, or a removed thing. */
function rowOf(d, i) {
  const { html, row, button } = K, on = i === st.state.at;
  if (d.ghost) {
    const g = d.ghost;
    return html`<div class="k-row two lb-ghost ${on ? "on" : ""}" role="option" aria-selected=${on ? "true" : "false"} tabindex=${on ? 0 : -1} data-k=${i} style="--undo-left:${g.clock.left()}">
      <i class="k-dot off"></i><span class="k-row-m"><span class="k-row-t">${g.err || d.title}</span><span class="k-row-s">${g.err ? d.title : `Removed${g.versions > 1 ? ` · ${g.versions} versions` : ""}`}</span></span>
      ${g.dead ? K.nothing : html`<span class="k-row-e">${button(g.back ? "Bringing it back…" : g.err ? "Retry" : "Undo", { disabled: !!g.back, on: e => { e.stopPropagation(); g.undo(); } })}</span>`}</div>`;
  }
  if (st.state.tab === "removed") return row({ title: d.title, sub: `${d.from || d.kind} · removed ${cx.rel(d.at)}${d.versions > 1 ? ` · ${d.versions} versions` : ""}`,
    end: button(d.back ? "Back" : d.busy ? "…" : "Undo", { disabled: !!(d.back || d.busy), on: e => { e.stopPropagation(); restore(d); } }), on, attrs: { k: i } });
  return row({ title: d.title, sub: `${d.project} · ${d.workflow_title || d.workflow} · ${cx.kindTag(d.kind)}`,
    end: html`${d.pinned ? K.icon("pin", 12) : K.nothing}${cx.rel(d.received_at)}`, mark: cx.waiting(d), on, attrs: { k: i, id: d.id } });
}

function draw() {
  if (!st) return;
  const s = st.state, rows = shown(s), { html, render, empty } = K;
  if (s.at >= rows.length) s.at = Math.max(0, rows.length - 1);
  render(html`${head(s, rows)}
    ${s.off ? empty("Could not reach snyvi", K.button("Retry", { on: load })) : !s.loaded ? empty("Loading…")
      : !rows.length ? empty(none(s), s.tab === "all" && !s.items.length && !s.q.trim() ? K.button("How snyvi works", { on: cx.start }) : undefined) : K.nothing}
    <div class="lb-list" @click=${click} @keydown=${keys} @dblclick=${e => open(e, true)}></div>`, host);
  ls ||= K.list(host.querySelector(".lb-list"), { scroller: cx.main, rowH: ROW, pad: 44, key: d => `${d.ghost ? "g" : ""}${d.kind || ""}${d.id}`, draw: rowOf });
  // The name's field takes the hand when it opens.
  const rn = host.querySelector(".lb-ren input");
  if (rn && document.activeElement !== rn) { rn.focus(); rn.select(); }
  ls.set(rows);
  wash();
  if (s.tab !== "removed" && !leaving) last = rows.filter(d => !d.ghost).map(d => d.id);
  preview(rows[s.at]);
}

const at = e => { const r = e.target.closest(".k-row"); return r ? +r.dataset.k : -1; };
const isDoc = d => d && !d.ghost && st.state.tab !== "removed";
function click(e) {
  const i = at(e);
  if (i < 0 || e.target.closest("button")) return;
  if (i === st.state.at) return open(e);   // the row already under the keys: a second click opens it
  st.set({ at: i });
}
function open(e, twice) {
  const d = shown(st.state)[twice ? at(e) : st.state.at];
  if (isDoc(d) && !e.target.closest?.("button")) go(d.id);
}
/** Take the document under the keys out of view. The page's own removal does
 *  it (the Nav's counts, ⌘Z, the daemon); the row it stood in holds the Undo. */
function remove(d, byKey) {
  if (!isDoc(d)) return;
  cx.remove(d, { at: shown(st.state).findIndex(x => x.id === d.id) }, byKey);
}
async function restore(r) {
  r.busy = true; ls.again();
  const ok = await cx.restore(r).catch(() => false);
  r.busy = false; r.back = ok;
  if (!st) return;
  ls.again();
  if (ok) load(); else cx.toast("Could not bring it back", { sub: r.title });
}
function keys(e) {
  if (e.target.closest("button") && (e.key === "Enter" || e.key === " ")) return;
  const rows = shown(st.state), n = rows.length, i = st.state.at;
  const to = e.key === "ArrowDown" || e.key === "j" ? i + 1 : e.key === "ArrowUp" || e.key === "k" ? i - 1
    : e.key === "Home" ? 0 : e.key === "End" ? n - 1 : e.key === "PageDown" ? i + 10 : e.key === "PageUp" ? i - 10 : null;
  if (e.metaKey || e.ctrlKey || e.altKey) return;
  if (e.key === "Enter") { e.preventDefault(); return open(e); }
  if (e.key === "Delete" || e.key === "Backspace") { e.preventDefault(); e.stopPropagation(); return remove(rows[i], true); }
  if (to == null) return;
  e.preventDefault(); e.stopPropagation();
  const next = Math.max(0, Math.min(n - 1, to));
  if (next === i) return;
  st.state.at = next;   // drawn here, not through the store: the row must exist before it can take focus
  ls.see(next); ls.again();
  host.querySelector(`.k-row[data-k="${next}"]`)?.focus({ preventScroll: true });
  preview(rows[next]);
}

/* The Side: the document under the keys. Fetched when the keys rest on it
 * (120 ms), so holding an arrow down fetches one document and not forty. */
let pvT = 0, pvDoc = "";
function preview(d) {
  const key = d ? `${d.ghost ? "g" : ""}${d.kind || ""}${d.id}${d.pinned ? "p" : ""}` : "";
  if (!pvEl || key === pvFor) return;
  pvFor = key;
  clearTimeout(pvT);
  const { html, render, button } = K;
  if (!d) { render(html`<p class="lb-pv-none">Nothing to show.</p>`, pvEl); return; }
  if (!isDoc(d)) { render(html`<div class="lb-pv-h"><b>${d.title}</b><span>Removed from view. Nothing is deleted: Undo brings it back.</span></div>`, pvEl); return; }
  render(html`<div class="lb-pv-h"><b>${d.title}</b><span>${d.project} · ${cx.rel(d.received_at)}${cx.waiting(d) ? " · waiting" : ""}</span>
    <div class="lb-pv-a">${button("Open", { kind: "primary", ico: "open", key: "enter", on: () => go(d.id) })}
      ${button(d.pinned ? "Unpin" : "Pin", { ico: "pin", on: async e => { await cx.pin(d, e.currentTarget); load(); } })}
      ${button("Remove", { kind: "quiet", ico: "x", on: () => remove(d, false) })}</div></div><div class="prose lb-pv-b" aria-busy="true"></div>`, pvEl);
  const body = pvEl.querySelector(".lb-pv-b"), id = pvDoc = d.id;
  body.textContent = "";
  pvT = setTimeout(async () => {
    let j = null;
    try { j = await cx.fetchDoc(id); } catch {}
    if (pvDoc !== id || !body.isConnected) return;
    body.removeAttribute("aria-busy");
    if (j && j.html) body.innerHTML = j.html; else body.textContent = j ? "Nothing to preview." : "Could not reach snyvi.";
  }, 120);
}

/* An arrival washes its row once (app.css's `land`, 700 ms). The rows are
   drawn again on every change, and the window of rows makes a row anew when
   it scrolls back in: the wash is the row's own animation, started at how
   far in it already is, so nothing under it restarts it. None under reduced
   motion: the waiting dot says it came. */
const LAND = 700, landed = new Map();
function landing(items, was) {
  const seen = new Set(was.map(d => d.id)), now = performance.now();
  for (const d of items) if (!seen.has(d.id) && !landed.has(d.id)) {
    landed.set(d.id, now);
    setTimeout(() => landed.delete(d.id), LAND);
  }
}
function wash() {
  if (!landed.size || matchMedia("(prefers-reduced-motion: reduce)").matches) return;
  const bg = getComputedStyle(host).getPropertyValue("--accent-bg").trim(), now = performance.now();
  for (const el of host.querySelectorAll(".k-row[data-id]")) {
    const t = landed.get(el.dataset.id);
    if (t == null || el.getAnimations().some(a => a.id === "land")) continue;
    const a = el.animate([{ backgroundColor: bg }, { backgroundColor: "transparent" }], { duration: LAND, easing: "ease-out" });
    a.id = "land"; a.currentTime = Math.min(LAND, now - t);
  }
}

async function load() {
  if (!st) return;
  st.set({ off: false });
  const [r, gone] = await Promise.all([fetch(`/api/inbox?limit=${MAX}`).catch(() => null), cx.removed().catch(() => null)]);
  const items = r?.ok ? await r.json().catch(() => null) : null;
  if (!st) return;
  if (!items) return st.set({ off: true, loaded: true });
  const s = st.state, keep = s.tab === "removed" ? null : shown(s)[s.at]?.id;
  // It starts on what waits when something does; one desk's, on all of them.
  const first = !s.loaded && !cx.recent && !s.desk && items.some(cx.waiting);
  if (s.loaded) landing(items, s.items);
  st.set({ items, gone: gone || s.gone, loaded: true, ...(first ? { tab: "waiting" } : {}) });
  if (keep) { const i = shown(s).findIndex(d => d.id === keep); if (i >= 0) st.set({ at: i }); }
}

/** Open it in `c.host`. `c.side` is the Side's list, where the preview goes;
 *  `c.recent` opens it on All, `c.desk` is one desk's documents only. */
export async function show(c) {
  hide();
  leaving = false;
  K ||= await import(`/assets/kit.js${new URL(import.meta.url).search}`);
  if (!c.here()) return;
  cx = c;
  host = document.createElement("div"); host.className = "lb";
  c.host.replaceChildren(host);
  st = K.createStore({ items: [], gone: [], loaded: false, off: false, q: "", tab: "all", project: 0, ren: null, hidNew: false, desk: c.desk || 0, at: 0 });
  off = [st.on(null, draw)];
  pvEl = document.createElement("div"); pvEl.className = "lb-pv";
  c.side.replaceChildren(pvEl); c.rail.classList.remove("empty");
  draw();
  await load();
}
/** A document came, was read or was put away: the list is asked for again. */
export function refresh() { if (st) load(); }
/** Something the rows show moved on the page's side (an Undo offered, taken
 *  or over): drawn again from what is held. */
export function again() { draw(); }
/** A document the list holds, for its row's menu (ui/menu.js). */
export const doc = id => st?.state.items.find(d => d.id === id) || null;
/** Where a removal's Undo stands: the row's place in the list on screen. */
export const placeOf = id => (st ? { at: shown(st.state).findIndex(d => d.id === id) } : null);
export function hide() {
  clearTimeout(pvT);
  for (const f of off) f();
  ls?.end();
  // By now the Stage may hold the next page: what was drawn here is dropped
  // with its own elements, never by reaching into the Stage.
  host?.remove(); pvEl?.remove();
  st = ls = cx = host = pvEl = null; off = []; pvFor = "";
}

const CSS = `
.lb { box-sizing: border-box; container-type: inline-size; max-width: 880px; margin: 0 auto; padding: 0 var(--sp-9); }
.lb-bar { display: flex; align-items: center; gap: var(--sp-4); padding: var(--sp-6) 0 var(--sp-4); }
.lb-bar > .k-field { flex: 0 1 320px; min-width: 96px; }
.lb-sel { height: 28px; min-width: 72px; max-width: 200px; padding: 0 var(--sp-4); border: 1px solid var(--rule-2); border-radius: var(--r-1); background: var(--bg-raise); color: var(--fg); font: inherit; font-size: var(--fs-3); }
.lb-chip { display: inline-flex; align-items: center; gap: var(--sp-3); height: 28px; padding: 0 var(--sp-4); border: 1px solid var(--accent); border-radius: var(--r-pill); background: var(--accent-bg); color: var(--accent); font: inherit; font-size: var(--fs-2); cursor: pointer; }
.lb-ren { width: 200px; }
.lb-more { width: 28px; height: 28px; padding: 0; justify-content: center; }
.lb-chip { flex: none; white-space: nowrap; }
.lb-chip.quiet { border-color: var(--rule-2); background: none; color: var(--fg-2); }
.lb-chip.quiet:is(:hover, :focus-visible) { color: var(--fg); border-color: var(--fg-3); }
/* The chip a Hide made: washed once, where the list is, as an arrival's row is. */
.lb-chip.lb-new { animation: lb-wash 900ms ease-out; }
@keyframes lb-wash { from { background: var(--accent-bg); border-color: var(--accent); color: var(--accent); } }
@media (prefers-reduced-motion: reduce) { .lb-chip.lb-new { animation: none; } }
.lb-n { margin-left: auto; font-size: var(--fs-2); color: var(--fg-3); white-space: nowrap; }
/* Beside an open Side the bar has no room for the count, which the tabs say
   too: read out, not drawn, and the find box takes what it had. */
@container (max-width: 700px) {
  .lb-n { position: absolute; width: 1px; height: 1px; overflow: hidden; clip-path: inset(50%); }
  .lb-bar > .k-field { flex: 1 1 96px; }
  .lb-sel { flex: 0 1 116px; }
  .lb-bar > .k-btn { flex: none; }
}
.lb-list { margin: var(--sp-2) calc(var(--sp-4) * -1) var(--sp-9); }
/* The ghost of a row just removed: the row's height, its Undo, and the time left under it. */
.lb-ghost { position: relative; color: var(--fg-3); cursor: default; }
.lb-ghost::after { content: ""; position: absolute; left: var(--sp-4); right: var(--sp-4); bottom: 1px; height: 2px; background: var(--accent); opacity: .6; transform-origin: left; transform: scaleX(var(--undo-left, 1)); }
.lb-list .k-row-e > .k-btn { height: 24px; padding: 0 var(--sp-4); font-size: var(--fs-2); }
.lb-pv-a { display: flex; flex-wrap: wrap; gap: var(--sp-3); margin-top: var(--sp-3); }
.lb-pv { padding: var(--sp-6) var(--sp-7); }
.lb-pv-h { display: flex; flex-direction: column; align-items: flex-start; gap: var(--sp-2); padding-bottom: var(--sp-6); border-bottom: 1px solid var(--rule); }
.lb-pv-h > b { font-size: var(--fs-4); font-weight: 600; line-height: 1.3; }
.lb-pv-h > span { font-size: var(--fs-2); color: var(--fg-3); }
.lb-pv-b { padding-top: var(--sp-6); overflow-wrap: anywhere; }
/* A document drawn small: the Side is a glance, so one size for its text
   whatever the reading face, and its own head is the preview's head above. */
.lb-pv-b > .doc-head { display: none; }
.lb-pv-b, .lb-pv-b :is(p, li, td, th, blockquote, h1, h2, h3, h4, a) { font-size: var(--fs-3); line-height: 1.5; }
.lb-pv-b :is(code, pre) { font-size: var(--fs-2); }
.lb-pv-b :is(h1, h2, h3, h4) { margin: var(--sp-6) 0 var(--sp-2); font-weight: 600; }
.lb-pv-b :is(p, ul, ol, pre, table, blockquote) { margin: 0 0 var(--sp-4); }
.lb-pv-b :is(pre, table, img, svg) { max-width: 100%; }
.lb-pv-b table { display: block; overflow-x: auto; overflow-wrap: normal; }
.lb-pv-b[aria-busy="true"] { min-height: 120px; }
.lb-pv-none { color: var(--fg-3); font-size: var(--fs-3); }
`;
{ const s = document.createElement("style"); s.textContent = CSS; document.head.append(s); }
