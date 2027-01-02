/* ui/desk/30-closed.js: a part of desk.js, one module. build.rs joins ui/desk/*.js in name
 * order (src/strip.rs `source`); SNYVI_UI_DIR serves the same join. */
// ---------- recently closed (1.67) ----------

/* A panel's ✕ leaves a row with Undo in the rail for six seconds. After
 * that the panel was still on disk -- nothing is deleted -- and nowhere on
 * the page: the only way back was not to have closed it. This is the list
 * (src/desk/closed.rs), from the desk's ⋯: each panel and tab closed here,
 * newest first, with Reopen. A panel comes back stopped, as the Undo
 * brings it; one that held a Claude session says it can resume. A board
 * removed from its list (1.68, 33-switch.js) is here too, after them, with
 * Bring back: reachable when every board is removed and the list is empty.
 *
 * A sheet under the ⋯, over the grid: it pushes nothing. Esc, a click
 * outside or the ⋯ again puts it away. */

let closedSheet = null;

function closedShut() {
  if (!closedSheet) return;
  closedSheet.remove();
  closedSheet = null;
  document.removeEventListener("keydown", closedKey, true);
  document.removeEventListener("pointerdown", closedOut, true);
}
function closedKey(e) {
  if (e.key !== "Escape") return;
  e.preventDefault(); e.stopPropagation();
  closedShut();
  ctx.docEl.querySelector(".dk-menu")?.focus();
}
function closedOut(e) { if (closedSheet && !closedSheet.contains(e.target)) closedShut(); }

/** How long ago, in the list's own words. */
function closedWhen(at) {
  const s = Date.now() / 1000 - at;
  if (s < 3600) return `${Math.max(1, Math.round(s / 60))} min ago`;
  if (s < 86400) return `${Math.round(s / 3600)} h ago`;
  const d = Math.round(s / 86400);
  return d === 1 ? "yesterday" : `${d} days ago`;
}

function closedRows(rows, boards = []) {
  const { esc, plural } = ctx;
  if (!rows.length && !boards.length) return `<p class="dk-cl-none">Nothing closed on this desk. A panel, a tab or a board you close is kept here, to bring back.</p>`;
  const bs = boards.map(b => `<li class="dk-cl-row"><span class="dk-cl-b"><b>${esc(b.name || b.id)}</b><span class="dk-cl-s">board · ${plural(b.frames || 0, "section")} · removed ${b.removed ? closedWhen(b.removed) : ""}</span></span>` +
    `<button type="button" class="dk-new" data-clb="${esc(b.id)}" aria-label="Bring back the board ${esc(b.name || b.id)}">Bring back</button></li>`).join("");
  return `<ul class="dk-cl-list">` + rows.map(r => {
    const what = r.kind === "tab" ? `tab with ${plural(r.panes || 0, "panel")}`
      : `panel${r.cmd ? ` · ${esc(r.cmd.length > 28 ? r.cmd.slice(0, 27) + "…" : r.cmd)}` : ""}`;
    const keeps = r.kind === "tab" ? "" : r.session ? " · its Claude session can resume" : "";
    const name = r.name || (r.kind === "tab" ? "A tab" : "A panel");
    return `<li class="dk-cl-row"><span class="dk-cl-b"><b>${esc(name)}</b><span class="dk-cl-s">${what} · closed ${closedWhen(r.closed_at)}${keeps}</span></span>` +
      `<button type="button" class="dk-new" data-cl="${esc(r.id)}" data-kind="${r.kind}" aria-label="Reopen ${esc(name)}">Reopen</button></li>`;
  }).join("") + bs + `</ul>`;
}

/** The sheet, open under the desk's ⋯ (or shut, when it was open). */
async function closedOpen(d) {
  // A desk drawn again took the sheet with it: that one is not open.
  const was = closedSheet && closedSheet.isConnected;
  closedShut();
  if (was) return;
  const host = ctx.docEl.querySelector(".dk");
  if (!host) return;
  const el = closedSheet = Object.assign(document.createElement("div"), { className: "dk-closed" });
  el.setAttribute("role", "dialog");
  el.setAttribute("aria-label", "Recently closed on this desk");
  el.innerHTML = `<div class="dk-cl-h">Recently closed</div><div class="dk-cl-body"><p class="dk-cl-none">Reading…</p></div><p class="dk-cl-said" role="status"></p>`;
  host.append(el);
  document.addEventListener("keydown", closedKey, true);
  document.addEventListener("pointerdown", closedOut, true);
  el.addEventListener("click", e => {
    const b = e.target.closest("[data-cl]");
    if (b) { closedBack(d, b); return; }
    const bb = e.target.closest("[data-clb]");
    if (bb) { bb.disabled = true; closedShut(); boardBack(d, bb.dataset.clb); }
  });
  await closedFill(d);
  el.querySelector("[data-cl], [data-clb]")?.focus();
}

async function closedFill(d) {
  const el = closedSheet;
  if (!el) return;
  let rows;
  try { rows = (await ctx.api(`/api/desks/${d.id}/closed`)).closed || []; }
  catch (e) { if (closedSheet === el) el.querySelector(".dk-cl-body").innerHTML = `<p class="dk-cl-none">Could not read what was closed: ${ctx.esc(ctx.sayErr(e).why)}</p>`; return; }
  const boards = (ctx.desks && ctx.desks.removed_boards && ctx.desks.removed_boards[d.id]) || [];
  if (closedSheet === el) el.querySelector(".dk-cl-body").innerHTML = closedRows(rows, boards);
}

/** Reopen: the panel stopped in the lowest free slot of the side it was
 *  on, the tab with the panels that closed with it. What cannot come back
 *  -- the desk filled up since -- is said in the sheet, and the row stays. */
async function closedBack(d, b) {
  const id = b.dataset.cl, tab = b.dataset.kind === "tab", el = closedSheet;
  const say = t => { const p = el?.querySelector(".dk-cl-said"); if (p) p.textContent = t; };
  b.disabled = true;
  if (!tab) keepStopped.add(id);
  try { await ctx.api(tab ? `/api/desks/${d.id}/groups/${id}/restore` : `/api/panes/${id}/restore`, {}); }
  catch (e) {
    if (!tab) keepStopped.delete(id);
    b.disabled = false;
    const why = ctx.sayErr(e);
    say(/holds/.test(`${why.why} ${why.raw || ""}`) ? "The desk is full: close or move a panel first." : `Could not reopen it: ${why.why}`);
    return;
  }
  if (closedRow && closedRow.id === id) { clearTimeout(closedTimer); closedRow = null; }
  say("Reopened");
  await ctx.refresh();
  if (!tab) focusPane(id);
  await closedFill(d);
}

/** For the ⋯ menu (menu.js). */
export const closedHere = () => { const d = current(); if (d) closedOpen(d); };

const CLOSED_CSS = `
/* ---------- recently closed ----------
 * Under the ⋯ at the head's end, over the grid; its body scrolls, the page
 * does not move. */
.dk-closed { position: absolute; top: 34px; right: 0; z-index: 5; width: min(440px, calc(100% - 16px)); max-height: 60%; display: flex; flex-direction: column; padding: 10px 12px; border: 1px solid var(--rule-2); border-radius: var(--r-sm); background: var(--bg-raise); box-shadow: var(--shadow); font-size: var(--fs-small); animation: dk-fade 120ms ease-out; }
.dk-cl-h { font-weight: 600; margin-bottom: 6px; }
.dk-cl-body { min-height: 0; overflow-y: auto; }
.dk-cl-list { list-style: none; margin: 0; padding: 0; }
.dk-cl-row { display: flex; align-items: center; gap: 10px; padding: 6px 0; border-top: 1px solid var(--rule); }
.dk-cl-row:first-child { border-top: 0; }
.dk-cl-b { flex: 1; min-width: 0; display: flex; flex-direction: column; }
.dk-cl-b b { font-weight: 600; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
.dk-cl-s { color: var(--fg-3); font-size: var(--fs-micro); }
.dk-cl-none { margin: 4px 0; color: var(--fg-3); }
.dk-cl-said { margin: 6px 0 0; min-height: 16px; color: var(--fg-3); font-size: var(--fs-micro); }
`;

/* ---------- the desk's documents, in Documents (1.67, #236) ---------- */

/** What the list's own buttons do (2.10.0): twelve more in place, back to
 *  six, the finder opened or shut, a type picked, and the way to Documents.
 *  A redraw takes the button from under the hand, so a key's press is given
 *  the same one again. */
function docsAct(a, b, d, byKey) {
  if (a === "docs-inbox") return docsInbox(d);
  if (a === "docs-more") docsN += DOCS_MORE;
  else if (a === "docs-less") docsN = DOCS_SHOWN;
  else if (a === "docs-type") { docsType = b.dataset.t; docsN = DOCS_SHOWN; }
  else if (docsOpen) { findShut(); docsN = DOCS_SHOWN; }
  else { docsOpen = true; findOn = true; if (secFolded("docs")) ctx.fold("docs", false); }
  rail();
  if (a !== "docs-find" || docsOpen) docs();
  const t = b.dataset.t, same = () => ctx.tocEl.querySelector(`[data-a="${a}"]${t == null ? "" : `[data-t="${t}"]`}`);
  if (byKey && !(a === "docs-find" && docsOpen)) (same() || ctx.tocEl.querySelector('[data-a="docs-inbox"]'))?.focus();
}

/** What a document's row does: its file shown, a copy of it kept, and off
 *  this desk's list and back: the row keeps its place with an Undo, as a
 *  note's does, and the daemon is told after the rail has changed. */
async function docAct(a, b, d, byKey) {
  if (a === "doc-show") ctx.file("reveal", { doc: b.dataset.d });
  else if (a === "doc-save") ctx.file("saveCopy", b.dataset.d);
  else if (a === "doc-x") {
    const x = docHeld(b.dataset.d), at = finding() && docsHit ? docsHit.docs : docList;
    if (x) {
      clearTimeout(docTimer);
      if (docGone) docDrop(docGone.x);
      docGone = { at: d.id, x, i: Math.max(0, at.indexOf(x)) };
      docTimer = setTimeout(() => {
        if (docGone && docGone.x === x) { docGone = null; docDrop(x); }
        if (current()) rail();
      }, BACK_MS);
      rail();
      if (byKey) ctx.tocEl.querySelector(`[data-a="doc-back"][data-d="${window.CSS.escape(x.id)}"]`)?.focus();
      await told(b.dataset, `d${x.id}`, "Could not remove it", () => { clearTimeout(docTimer); docGone = null; },
        () => ctx.api(`/api/desks/${d.id}/docs/${encodeURIComponent(x.id)}/remove`, {}));
    }
  } else if (a === "doc-back") {
    const id = b.dataset.d, g = docGone && docGone.x.id === id ? docGone : null;
    const x = g ? g.x : docOff.find(y => y.id === id);
    if (x) {
      if (g) { clearTimeout(docTimer); docGone = null; if (!docList.includes(x)) docList.splice(Math.min(g.i, docList.length), 0, x); }
      else { docOff = docOff.filter(y => y !== x); docList = [...docList, x].sort((p, q) => q.received_at - p.received_at); }
      rail();
      if (await told(b.dataset, `d${id}`, "Could not put it back", () => { docList = docList.filter(y => y !== x); if (g) docGone = g; else docOff = [x, ...docOff]; },
        () => ctx.api(`/api/desks/${d.id}/docs/${encodeURIComponent(id)}/restore`, {}))) docs();
    }
  }
}

/** A document off this desk's list for good: out of what is drawn, and the
 *  counts with it unless the daemon's own have said so already. */
function docDrop(x) {
  const is = y => y.id === x.id;
  if (docList.some(is)) docsSum.total--;
  docList = docList.filter(y => !is(y));
  if (docsHit?.docs.some(is)) { docsHit.total--; docsHit.docs = docsHit.docs.filter(y => !is(y)); }
  if (!docOff.some(y => y.id === x.id)) docOff = [x, ...docOff];
}

/** Documents, on this desk's chip and narrowed as the rail is: where the
 *  rail's list goes on. Both are said once, for that screen to read as it
 *  draws (04a-library.js), and the way there is the page's own link. */
function docsInbox(d) {
  try { sessionStorage.setItem("snyvi.inbox.desk", finding() ? `${d.id} ${docsType} ${docsFind.trim()}` : `${d.id}`); } catch {}
  const a = Object.assign(document.createElement("a"), { href: "/inbox", hidden: true });
  a.dataset.nav = "inbox";
  document.body.append(a);
  a.click();
  a.remove();
}
