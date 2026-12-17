/* ui/app/03-queue.js: a part of app.js. build.rs joins ui/app/*.js in name order inside
 * one function scope (src/strip.rs `source`); SNYVI_UI_DIR serves the same join. */
  // ---------- the queue ----------
  /* What arrived and has not been opened, newest first (1.33: an agent's
   * "it is waiting" is the top row, not the seventh behind "N more"). An arrival
   * joins it and an open leaves it, wherever the open came from: it is the
   * unread set with an order, not a second list to keep. It never takes the
   * page away from a reader. Before 0.14 an arrival opened itself whenever
   * the reader had gone 2.5 s without touching anything -- which is what
   * reading a paragraph looks like -- and with several agents sending, the
   * document changed under them many times an hour. Now it is Recent, lit,
   * in the sidebar, a bar above the document, and `n`. It was once a list
   * of its own there too, Waiting, under Recent: the same documents twice,
   * and the bar already says what arrived. */
  /** One GET, as JSON, or null: what every ask of the daemon below wants. */
  const getJson = async u => { try { return await (await fetch(u)).json(); } catch { return null; } };
  const QUEUE_HELD = 24;   // what a page opens with and keeps; the count is the daemon's, whatever is held
  /** Whether a row is on the queue: held here, or marked by the daemon on a
   *  row fetched with its project. */
  const waitingRow = d => queueIds.has(d.id) || !!d.unread;
  /** Rows fetched with their projects carry the daemon's mark; when a read
   *  happens here, the mark comes off here too, rather than a refetch. */
  function unmarkRows(ids) {
    for (const wfs of state.sub.values()) for (const w of wfs) for (const d of w.docs) if (d.unread && (!ids || ids.has(d.id))) d.unread = false;
  }
  /** Fewer held than are waiting, and room to hold more: ask for the newest
   *  again. A moment later, so a burst of twelve is one ask and not twelve. */
  let holdTimer = 0;
  function holdQueue() {
    if (state.queue.length >= QUEUE_HELD || state.waiting <= state.queue.length) return;
    clearTimeout(holdTimer);
    holdTimer = setTimeout(async () => {
      const q = await getJson(`/api/queue?limit=${QUEUE_HELD}`);
      if (Array.isArray(q)) { state.queue = q; renderTree(); markActive(); listAgain(); }
    }, 150);
  }

  /** How long a removed row's Undo takes to close once its offer is over. */
  const LEAVE_MS = 140;
  const plural = (n, one) => `${n} ${one}${n === 1 ? "" : "s"}`;

  /** Recent's count in the sidebar and the bar above the document, both
   *  from the same rows. The bar is not drawn on the inbox, which lists the
   *  queue itself, nor on a desk. */
  let qbGhost = null;   // Mark all read, answered by the bar itself: { n, undo, clock }
  let qbWas = 0, qbSettle = 0, waitedWas = 0;   // the bar's count last drawn, the face's way back to rest, and the count last seen
  // The bar's ✕ hides it, read nothing, until the next arrival.
  let arrivals = 0, qbShut = -1;
  let qbAt = null;   // the waiting document the bar shows, by id; null is the newest
  /* ‹ › page through what was waiting, opening each one: the bar sits over a
   * document, and a pager there that only turned its own label read as
   * broken. An open is a read, which takes the document off the queue, so
   * the pages are a snapshot taken at the first step -- the count stays the
   * place in that batch and ‹ goes back to one just read. An arrival joins
   * the end. The batch ends when the reader goes anywhere else, or on ✕. */
  let qbBatch = null;   // [{ id, title, project }] since the first step; null when not paging
  let qbGoing = null;   // the batch's document being opened, so the page left behind does not end it
  const qbRow = ({ id, title, project }) => ({ id, title, project });
  /** ‹ or › on the bar: the one before or after, round the ends, opened. */
  function qbStep(by) {
    const b = qbBatch || state.queue.map(qbRow), n = b.length;
    if (n < 2) return;
    qbBatch = b;
    const i = Math.max(0, b.findIndex(d => d.id === qbAt));
    const id = qbAt = qbGoing = b[(i + by + n) % n].id;
    renderQueue();
    showDoc(id, true).finally(() => { if (qbGoing === id) qbGoing = null; renderQueue(); });
  }
  // ← → on one of the bar's buttons step it as ‹ › do; the page's keys are not told.
  queueBar.addEventListener("keydown", e => {
    if (!/^Arrow(Left|Right)$/.test(e.key) || e.altKey || e.ctrlKey || e.metaKey || !queueBar.querySelector(".qb:not(.ghost)")) return;
    e.preventDefault(); e.stopPropagation();
    qbStep(e.key === "ArrowLeft" ? -1 : 1);
  });
  /** The quiet switch (docs/DESIGN.md §2.5): faces at rest, nothing moving. */
  const quiet = () => root.dataset.mascot === "quiet";
  /** The switch itself, from ⌘K and the mark's menu; boot.js puts it back. */
  function toggleQuiet() {
    const on = !quiet();
    on ? (root.dataset.mascot = "quiet") : delete root.dataset.mascot;
    store.set("snyvi.mascot", on ? "quiet" : "");
  }
  function renderQueue() {
    queueIds = new Set(state.queue.map(d => d.id));
    const n = state.waiting, head = state.queue[0];
    badge("#rail-inbox", n);
    // The last one waiting was read: the one moment snyvi shows love, on the
    // mark, for as long as a face's moment lasts (§2.2).
    if (!n && waitedWas && !quiet()) { root.dataset.cleared = "1"; setTimeout(() => delete root.dataset.cleared, 2400); }
    waitedWas = n;
    // Marked read from the bar: the bar says so and holds the Undo, in the
    // same card at the same place, until the drain runs out (DESIGN §4.4).
    // Not on a desk (1.32): there the bar lay over the desk's head -- its
    // folder, Left off and the window's drag grip -- with other desks'
    // documents in it, and said again what the rail's Docs says. A desk's
    // own arrivals are at the top of its rail's Documents, marked new; the
    // rest light Recent in the sidebar. Audit dc5adb4641. Nor on Home (1.32): it lay under
    // Home's own sticky note bar and said again what Arrived and the status
    // line say. Audit 67d008cb6f.
    const off = state.view === "inbox" || state.view === "desk" || state.view === "home";
    if (qbGhost && !off) {
      queueBar.hidden = false;
      if (!queueBar.querySelector(".qb.ghost")) queueBar.innerHTML = `<div class="qb ghost" role="status" style="--undo-left:${qbGhost.clock.left()}"><span class="qb-next">Marked ${qbGhost.n} read</span><button type="button" class="t-undo" data-q="undo">Undo<kbd>${esc(keyHint("mod+z"))}</kbd></button></div>`;
      qbWas = 0;
      return;
    }
    // A batch outlives the page only while that page is one of its own.
    if (qbBatch && !qbGoing && !(state.view === "doc" && qbBatch.some(d => d.id === state.doc?.id))) qbBatch = null;
    if (qbBatch) for (const d of state.queue) if (!qbBatch.some(x => x.id === d.id)) qbBatch.push(qbRow(d));
    const bar = (!!qbBatch || (n > 0 && !!head)) && !off && qbShut !== arrivals;
    queueBar.hidden = !bar;
    if (!bar) { queueBar.innerHTML = ""; qbWas = 0; qbBatch = null; return; }
    // The bar rises when it appears and stays put after: a count that changes
    // ticks in place. It used to be rebuilt on every render, which re-ran the
    // rise for one more arrival, and twelve arrivals rose twelve times.
    // ‹ › step through what this page holds (#100), by id: an arrival or a
    // read elsewhere leaves the one shown where it is, and if it goes, the
    // bar is back on the newest.
    // Paging, the figure is the place in the batch, which is also what ‹ ›
    // step through; it was the daemon's count while they stepped through the
    // rows held here, and past QUEUE_HELD the two parted.
    const rows = qbBatch || state.queue, total = qbBatch ? rows.length : n;
    let at = qbAt ? rows.findIndex(d => d.id === qbAt) : 0;
    if (at < 0) { at = 0; qbAt = null; }
    const cur = rows[at], one = rows.length < 2;
    const count = one ? `${n} waiting` : `${at + 1}/${total}`, next = `<b>${esc(cur.title)}</b> · ${esc(cur.project)}`;
    // The bar, not the Marked-read ghost that stood in its place: a ghost
    // found here was taken for the bar, lost its words to the next title and
    // threw on its missing count -- inside the Undo, before it could ask.
    const qb = queueBar.querySelector(".qb:not(.ghost)");
    // The bar is snyvi holding what came for the reader, so it is snyvi's
    // face at the front of it: the same head that answers a click, at the
    // top of the page. It arrives wide-eyed and settles into a smile.
    if (!qb) {
      queueBar.innerHTML = `<div class="qb${one ? " one" : ""}"><span class="qb-who"></span>` +
        `<button type="button" class="icon qb-step" data-q="prev" data-tip="Open the previous one" aria-label="Open the previous one waiting">${glyph("prev", 14)}</button><span class="qb-n">${count}</span>` +
        `<button type="button" class="icon qb-step" data-q="step" data-tip="Open the next one" aria-label="Open the next one waiting">${glyph("next", 14)}</button><span class="qb-next">${next}</span>` +
        `<button type="button" data-q="next" data-tip="Open this one" data-tip-sub="n opens the newest · letter keys: Ctrl B turns them on">Open<kbd class="lk">n</kbd></button><a href="/inbox?recent" class="qb-all" data-nav="inbox">Show all</a>` +
        `<button type="button" class="icon" data-q="clear" data-tip="Mark all read" aria-label="Mark all read">${glyph("checks", 14)}</button>` +
        `<button type="button" class="icon" data-q="shut" data-tip="Hide this bar" data-tip-sub="they stay lit in the Inbox" aria-label="Hide this bar">${glyph("x", 14)}</button></div>`;
      qbFeel("whoa");
      qbWas = total;
      return;
    }
    const num = qb.querySelector(".qb-n"), nx = qb.querySelector(".qb-next");
    qb.classList.toggle("one", one);
    if (nx.innerHTML !== next) nx.innerHTML = next;
    // A step changes the figure and is not news: it is written, not ticked.
    if (num.textContent !== count && total === qbWas) num.textContent = count;
    else if (num.textContent !== count) {
      num.textContent = count;
      // Restarted by replacing the node: a class taken off and put back in
      // one task runs nothing, and reading layout in between costs a reflow.
      const fresh = num.cloneNode(true);
      fresh.classList.add("tick");
      num.replaceWith(fresh);
      // One more is a surprise; one fewer is a read, which happens tens of
      // times a day and moves nothing (docs/DESIGN.md §7.2).
      if (total > qbWas) qbFeel("whoa");
    }
    qbWas = total;
  }
  /** The face on the bar: `feel` for the moment, then plain -- the face at
   *  rest holding the count is a smile, not a stare. The moment is a fresh
   *  node, so the same feeling twice running lands twice. */
  function qbFeel(feel) {
    const who = queueBar.querySelector(".qb-who");
    if (!who || quiet()) return;
    clearTimeout(qbSettle);
    const fresh = who.cloneNode(false);
    fresh.dataset.feel = feel;
    fresh.innerHTML = mascotHead(feel);
    who.replaceWith(fresh);
    qbSettle = setTimeout(() => {
      const w = queueBar.querySelector(".qb-who");
      if (w) { delete w.dataset.feel; w.innerHTML = mascotHead("rest"); }
    }, 2400);
  }

  /** The reader opened a document: off the queue here at once, and on the
   *  server so every other tab hears. */
  function markRead(id) {
    const held = queueIds.has(id);
    let marked = false;
    for (const wfs of state.sub.values()) for (const w of wfs) for (const d of w.docs) if (d.id === id && d.unread) marked = true;
    if (!held && !marked) return;
    if (held) { state.queue = state.queue.filter(d => d.id !== id); queueIds.delete(id); }
    unmarkRows(new Set([id]));
    state.waiting = Math.max(0, state.waiting - 1);
    renderTree(); markActive();   // now, so the row is drawn closing rather than found gone
    fetch(`/api/docs/${id}/read`, { method: "POST" }).catch(() => {});
  }

  /** `n`: the newest waiting document, the one an agent just said is there.
   *  Opening it takes it off, so the next `n` is the one before it; a reader
   *  drains the queue with one key. */
  function openNext() {
    const d = state.queue[0];
    if (!d) { toast("Nothing waiting", { sub: "every document that arrived has been opened" }); return; }
    showDoc(d.id, true);
  }

  /** Everything waiting, read without being opened: for the day an agent
   *  sent thirty and the reader wants the sidebar back. */
  async function clearQueue() {
    const n = state.waiting;
    if (!n) return;
    // Where the bar stood, before the redraw takes it: the Undo goes there.
    const at = rectOf(actedAt()), inBar = !queueBar.hidden && !!queueBar.querySelector(".qb:not(.ghost)");
    const r = await post("/api/queue/clear");
    const j = r?.ok && await r.json();
    if (!j) return toast("Could not mark them read", { retry: clearQueue });
    state.queue = []; state.waiting = 0; qbBatch = null;
    unmarkRows(null);
    renderTree(); markActive();
    listAgain();
    // The rows come back on the daemon's "restored", in every tab.
    let endGhost = () => {};
    const undo = async () => {
      unoffer(undo);
      endGhost();
      if (!(await post("/api/queue/unread", { ids: j.ids }))?.ok) toast("Could not bring them back", { retry: undo });
    };
    // From the bar, the bar answers; from the Inbox page, which has no bar,
    // the answer stands where the button was.
    if (inBar) {
      qbGhost?.clock.stop();
      const g = qbGhost = { n, undo, clock: undoClock("#queue-bar .qb.ghost", () => endGhost()) };
      endGhost = () => { if (qbGhost !== g) return; g.clock.stop(); qbGhost = null; unoffer(undo); renderQueue(); };
      offer(undo, endGhost);
      renderQueue();
      return;
    }
    offer(undo, null);
    toast(`Marked ${n} read`, { action: { label: "Undo", run: undo }, at });
  }

  /** Rows leaving the queue, told by the server: this tab's own opens come
   *  back this way too, and are already gone. */
  function dropFromQueue(ids, waiting) {
    const gone = new Set(ids);
    const known = state.queue.some(d => gone.has(d.id)) || (waiting != null && waiting !== state.waiting);
    state.queue = state.queue.filter(d => !gone.has(d.id));
    unmarkRows(gone);
    if (waiting != null) state.waiting = waiting;
    if (!known) return;
    renderTree(); markActive();
    listAgain();
    holdQueue();
  }

  document.addEventListener("click", e => {
    const rt = e.target.closest("[data-retry]");
    if (rt) {
      e.preventDefault(); e.stopPropagation();
      const w = rt.dataset.retry;
      if (w === "dir") browseMod?.fill(browseCtx(), rt.closest(".b-tree")); else if (w === "inbox") listAgain(); else if (w === "home") showHome(false); else if (w === "tree") refreshTree(); else if (w === "desks") loadDesks();
      return;
    }
    const b = e.target.closest("[data-q]");
    if (!b) return;
    e.preventDefault();
    // Paging, the one the bar shows is already open: Open is `n` again, the newest unread.
    if (b.dataset.q === "next") { const id = qbBatch ? null : qbAt; qbAt = null; qbBatch = null; id ? showDoc(id, true) : (openNext(), renderQueue()); }
    else if (b.dataset.q === "prev" || b.dataset.q === "step") qbStep(b.dataset.q === "prev" ? -1 : 1);
    else if (b.dataset.q === "clear") clearQueue();
    else if (b.dataset.q === "undo") qbGhost?.undo();
    else if (b.dataset.q === "shut") { qbShut = arrivals; qbBatch = null; renderQueue(); }
  });

  /* ---------- the Nav and the library ----------
   * Until 2.0 the sidebar held a list of documents here, with a find box and
   * a filter over it: a second list of what the Inbox lists. The list of
   * documents is one screen now (ui/library.js), and the Nav only says how
   * many wait. What is left here is what the page holds of the library:
   * the projects, and the sessions of the ones a document was opened in,
   * which `[` and `]` step through. `renderTree` keeps its name: it is the
   * call that says "the library moved, draw what shows it". */
  function renderTree() {
    // One more draw, for bench/ui.mjs to count; nothing when it is not watching.
    window.__perf && window.__perf.renders++;
    renderQueue();
    renderDesks();
  }

  /** What one project holds, fetched the first time it is expanded and kept
   *  until the library moves under it. */
  async function fillProject(pid, force) {
    pid = String(pid);
    if (filling.has(pid) || (!force && (state.sub.has(pid) || tried.has(pid)))) return;
    filling.add(pid);
    tried.add(pid);
    // The workflow on screen comes back whole in the same answer, so an arrival
    // cannot re-cap the session a reader is stepping through.
    const q = new URLSearchParams();
    if (liftedCaps.has(pid)) { q.set("workflows", "0"); q.set("docs", "0"); }
    if (state.doc && String(state.doc.project_id) === pid) q.set("whole", state.doc.workflow_id);
    const wfs = await getJson(`/api/projects/${pid}/tree${q.size ? `?${q}` : ""}`);
    if (Array.isArray(wfs)) state.sub.set(pid, wfs);
    filling.delete(pid);
    // A session a reader had opened out in full, refetched capped: put it back.
    await Promise.all((state.sub.get(pid) || [])
      .filter(w => liftedWorkflows.has(w.id) && w.docs.length < w.total)
      .map(w => fillWorkflow(w.id, pid)));
    renderTree();
    markActive();
  }

  /** One session, whole, dropped into the subtree it belongs to. What "N older"
   *  asks for, and what puts a lifted cap back after a refetch. */
  async function fillWorkflow(wid, pid) {
    const w = await getJson(`/api/workflows/${wid}/tree`);
    if (!w || !Array.isArray(w.docs)) return;
    const wfs = state.sub.get(String(pid));
    if (!wfs) return;
    const at = wfs.findIndex(x => x.id === wid);
    if (at >= 0) wfs[at] = w; else wfs.unshift(w);
    state.sub.set(String(pid), wfs);
  }

  /** The workflow a reader is in is held whole, because `[` and `]` step through
   *  its documents and a cap would stop them somewhere arbitrary. The server
   *  sends it with the page it is opened from; a navigation inside the tab asks
   *  for it here. */
  async function ensureWorkflow(doc) {
    if (!doc) return;
    const pid = String(doc.project_id);
    if (!state.sub.has(pid)) await fillProject(pid);
    const wfs = state.sub.get(pid);
    if (!wfs) return;
    const at = wfs.findIndex(w => w.id === doc.workflow_id);
    if (at >= 0 && wfs[at].docs.length >= wfs[at].total) return;
    // A document opened out of a search can be in a session older than the few
    // a project shows. `fillWorkflow` puts it at the top: the reader is in it.
    await fillWorkflow(doc.workflow_id, pid);
    renderTree();
    markActive();
  }

  /** A save in place carries the one project that moved: its row as
   *  /api/tree has it, and its sessions as /api/projects/{id}/tree has them
   *  under the default caps. Put in here, so a save fetches nothing (audit
   *  finding 4: a file saved every few seconds pulled the tree and the
   *  project back down every few seconds). Only for a save in place, which
   *  adds and takes away no row: a session this tab holds whole and the
   *  event capped keeps the rows past the cap as they were. False, and the
   *  fetch it was, for a daemon that sends no rows or a cap the reader
   *  lifted. An arrival still fetches: it moves rows between versions. */
  function patchTree(j) {
    const p = j.project, rows = j.rows;
    if (!p || !Array.isArray(rows)) return false;
    const pid = String(p.id), had = state.sub.get(pid);
    if (had && liftedCaps.has(pid)) return false;
    state.tree = state.tree.filter(x => String(x.id) !== pid).concat(p)
      .sort((a, b) => (b.latest || 0) - (a.latest || 0) || b.id - a.id);
    treeOff = false;
    if (!had) return true;
    const whole = w => liftedWorkflows.has(w.id) || state.doc?.workflow_id === w.id;
    const next = rows.map(r => {
      const w = had.find(x => x.id === r.id);
      if (!w || !whole(w) || r.docs.length >= r.total) return r;
      const ids = new Set(r.docs.map(d => d.id));
      return { ...r, docs: r.docs.concat(w.docs.filter(d => !ids.has(d.id))) };
    });
    for (const w of had) if (whole(w) && !next.some(x => x.id === w.id)) next.unshift(w);
    state.sub.set(pid, next);
    return true;
  }

  /** The library moved: refetch the project rows, the list, and the
   *  projects this tab has already filled -- the one the list may be showing
   *  and the one the open document is in. `only` narrows those to one
   *  project, which is what an arrival needs — nothing else in the library
   *  moved.  */
  async function refreshTree(only) {
    const j = await getJson("/api/tree");
    treeOff = !Array.isArray(j);
    if (!treeOff) state.tree = j;
    const pids = only != null ? [String(only)] : [...state.sub.keys()];
    await Promise.all(pids.filter(pid => state.sub.has(pid)).map(pid => fillProject(pid, true)));
    renderTree();
    markActive();
  }

  treesEl.addEventListener("click", async e => {
    const fold = e.target.closest("[data-fold]");
    if (fold) { e.preventDefault(); toggleFold(fold.dataset.fold); return; }
    // The organization's name (1.77): its list, under it (menu.js).
    const og = e.target.closest("[data-orgs]");
    if (og) { const r = og.getBoundingClientRect(); menuFor(og, r.left, r.bottom + 4, og.matches(":focus-visible")); return; }
    const nd = e.target.closest("[data-newdesk]");
    if (nd) {
      // Inside a <summary> too: a click on the + is not a click on the folder.
      e.preventDefault(); e.stopPropagation();
      // In a folder's row, a desk on that folder; in the Desks head, the
      // question of where -- a menu even with no project known yet, since
      // the home folder's shell is an answer too, and a dialog that opened
      // straight from a click could open behind the window and be lost.
      const f = folderOf(nd);
      if (f) act("make", f); else askWhere(nd, e.detail === 0);
      return;
    }
    const df = e.target.closest("[data-deskdir]");
    if (df) { e.preventDefault(); e.stopPropagation(); deskDir(+df.dataset.deskdir); return; }
    const dd = e.target.closest("[data-dropdesk]");
    if (dd) {
      // Inside the desk's link: a click on the ✕ is not a click on the desk.
      e.preventDefault(); e.stopPropagation();
      act("drop", dd);
      return;
    }
    const r = e.target.closest("[data-rename]");
    if (r) {
      // Inside a <summary>, the default action is toggling the project open.
      e.preventDefault(); e.stopPropagation();
      startRename(r.parentElement, r.dataset.rename, +r.dataset.id);
    }
  });

  /** Turn a name in the tree into a field, in place (menu.js, `rename`). */
  const startRename = (holder, what, id) => act("rename", holder, what, id);
  /** Fold a rename into everything showing it: the tree, and the open document,
   *  whose header and rail name its project and workflow too. */
  async function applyRename(what, id) {
    state.cache.clear();
    await refreshTree();
    const shown = state.doc && (what === "project" ? state.doc.project_id === id : state.doc.workflow_id === id);
    if (shown) await refreshDoc(state.doc.id);
  }

  /** What j and k step through: the rows of the list the reader last had on
   *  the Stage (ui/library.js keeps them), so "next" is the next one they
   *  saw there. A document that is not among them steps through its
   *  project's, as the page holds them. */
  const order = () => {
    const ids = libMod?.ids() || [];
    if (!state.doc || ids.includes(state.doc.id)) return ids;
    const wfs = state.sub.get(String(state.doc.project_id));
    return wfs ? wfs.flatMap(w => w.docs.map(d => d.id)) : ids;
  };
  /** What `[` and `]` step through: the versions of the document on screen,
   *  newest first -- the same list the rail's Versions box shows, held whole
   *  whatever the sidebar's caps are.
   *
   *  The sidebar holds one row per document now, so a workflow's rows are
   *  other documents rather than other snapshots of this one; the keys that
   *  say "the one before this" have to ask the file, not the workflow. A
   *  document with no file behind it has no versions, and falls back to the
   *  workflow it arrived in, which is what these keys have always walked. */
  const siblings = () => {
    if (!state.doc) return [];
    const v = state.versions || [];
    if (v.length > 1 && v.includes(state.doc.id)) return v;
    for (const w of state.sub.get(String(state.doc.project_id)) || []) {
      if (w.id === state.doc.workflow_id) return w.docs.map(d => d.id);
    }
    return [];
  };
