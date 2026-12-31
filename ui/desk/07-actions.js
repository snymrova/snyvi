/* ui/desk/07-actions.js: a part of desk.js, one module. build.rs joins ui/desk/*.js in name
 * order (src/strip.rs `source`); SNYVI_UI_DIR serves the same join. */
// ---------- actions ----------

async function act(b, byKey) {
  const a = b.dataset.a, d = current(), v = views.get(b.dataset.p || focused);
  const e0 = rowErr;
  rowErr = null;
  if (a === "retry") { if (current()) rail(); return e0 && act({ dataset: e0.again }); }
  try {
    if (d && (firstAct(a) || tabAct(a, b) || changeAct(a, b, d) || await filedAct(a, b, d) || keysAct(a, b, d) || backAct(a, b, d) || await dueAct(a, b, d) || await gateAct(a, b, d) || await routineAct(a, b, d) || await decAct(a, b, d))) return;
    if (a === "make") ctx.make(b, byKey);
    else if (a === "swap") ctx.swap();
    else if (a === "new") {
      // Pressed while it cannot: it says why, as ⌃⌥N does.
      const why = noNew(d);
      if (why) return ctx.toast("New panel", why);
      const j = await ctx.api(`/api/desks/${d.id}/panes`, d.grp ? { grp: d.grp } : {});
      focused = j.pane.id;
      await ctx.refresh();
      // Asking for a pane is asking for a shell: it starts, and the Start bar
      // is for a pane whose process ended, not one just made.
      const nv = views.get(j.pane.id);
      if (nv) { await run(nv, ""); nv.body.focus(); }
    } else if (a === "stop" && v) await ctx.api(`/api/panes/${v.id}/stop`, {});
    else if (a === "start" && v) run(v, v.start.querySelector("input").value);
    else if (a === "all") { for (const x of views.values()) if (!x.status.running) await run(x, x.status.cmd || x.pane.cmd || ""); }
    else if (a === "close" && v) await closePanel(v, byKey);
    else if (a === "pane-back") await restorePanel(b.dataset.p);
    else if (a === "pane-rename" && v) renamePanel(v);
    else if (a === "drop") {
      // Closed, not deleted: its notes wait on it, and Undo brings it back
      // with the panels that closed with it, stopped.
      await ctx.api(`/api/desks/${d.id}/delete`, {}); await ctx.refresh(); ctx.go(null, true);
      ctx.toast(`Closed ${d.name}`, "Its documents and notes are kept", null, { label: "Undo", run: async () => { await ctx.api(`/api/desks/${d.id}/reopen`, {}); await ctx.refresh(); ctx.go(d.id, true); } });
    }
    else if (a === "rename") renameDesk(d);
    else if (a === "reveal") ctx.reveal({ desk: d.id });
    else if (a === "desk") ctx.go(deskId, true);
    else if (a === "copy") { await navigator.clipboard?.writeText(b.dataset.path); ctx.toast("Copied", b.dataset.path); }
    else if (a === "docs-inbox") docsInbox(d);
    else if (a === "notes-more" || a === "notes-done" || a === "notes-checks") { a === "notes-more" ? notesAll = !notesAll : a === "notes-done" ? notesDone = !notesDone : agedOpen = !agedOpen; rail(); }
    // Off this desk's list, and back: the row keeps its place with an Undo,
    // as a note's does, and the daemon is told after the rail has changed.
    else if (a === "doc-x") {
      const i = docList.findIndex(y => y.id === b.dataset.d), x = docList[i];
      if (x) {
        clearTimeout(docTimer);
        if (docGone) { const g = docGone.x; docList = docList.filter(y => y !== g); if (!docOff.some(y => y.id === g.id)) docOff = [g, ...docOff]; }
        docGone = { at: d.id, x, i: docList.indexOf(x) };
        docTimer = setTimeout(() => {
          if (docGone && docGone.x === x) { docGone = null; docList = docList.filter(y => y !== x); if (!docOff.some(y => y.id === x.id)) docOff = [x, ...docOff]; }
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
    } else if (a === "doc-offs") { offShown = !offShown; rail(); }
    else if (a === "reload") { if (b.dataset.w === "docs") { docsOff = null; docs(); } else { notesOff = null; getNotes(d.id, true); } }
    else if (a === "put" && v) put(v);
    else if (a === "again" && v) again(v);
    else if (a === "point-x" || a === "point-back") {
      const ps = points.get(b.dataset.p) || [], x = ps[+b.dataset.n];
      if (x) {
        // As a note does: the row holds the offer to bring it back, and only
        // the newest offer stands.
        clearTimeout(pointTimer);
        for (const [id, list] of points) points.set(id, list.filter(y => y === x || !y.gone));
        if (a === "point-x") {
          x.gone = true;
          pointTimer = setTimeout(() => {
            for (const [id, list] of points) { const k = list.filter(y => !y.gone); if (k.length) points.set(id, k); else points.delete(id); }
            if (current()) rail();
          }, BACK_MS);
        } else delete x.gone;
        rail();
        if (byKey && x.gone) ctx.tocEl.querySelector(`[data-a="point-back"][data-p="${b.dataset.p}"][data-n="${b.dataset.n}"]`)?.focus();
      }
    }
    // The list. Each of these draws first and tells the daemon after: on a
    // list, the thing that has to feel instant is the tick.
    else if (a === "note-new") {
      // From the head of a folded list: the list opens, and stays open.
      ctx.fold("notes", false);
      noteField = { kind: "new" }; noteDraft = ""; noteCaret = 0; rail();
    }
    else if (a === "note-edit") {
      const x = noteList.find(y => y.id === +b.dataset.n);
      if (x) { noteField = { kind: "edit", id: x.id }; noteDraft = x.text; noteCaret = x.text.length; rail(); }
    } else if (a === "note-tick") {
      const x = noteList.find(y => y.id === +b.dataset.n);
      if (x) {
        // The last open line, ticked: the mark says so once the daemon has it.
        const last = stillOpen(x) && !noteList.some(y => y !== x && stillOpen(y));
        x.done = !x.done; if (x.done) notesKept.add(x.id);
        rail();
        // The daemon owns the order -- a line just ticked goes to the end of
        // the done half -- so the list is read back rather than guessed at.
        if (await told(b.dataset, `n${x.id}`, `Could not ${x.done ? "tick" : "untick"} this`, () => { x.done = !x.done; },
          () => ctx.api(`/api/desks/${d.id}/notes/${x.id}`, { done: x.done }))) { if (last && ctx.done) ctx.done(); await getNotes(d.id, true); }
      }
    } else if (a === "note-img") openLightbox(+b.dataset.n, +b.dataset.i, b);
    else if (a === "img-x") dropImage(+b.dataset.n, +b.dataset.i);
    else if (a === "img-back") imgBack();
    else if (a === "pend-x") { pending = []; rail(); }
    else if (a === "note-sha" || a === "want-copy") copySha(b);
    // A line's number has no room for "copied": its tick says so instead.
    else if (a === "note-num") copySha(b, "✓");
    else if (a === "note-doc") ctx.read(b.dataset.d);
    else if (a === "note-ev" || a === "note-open") { if (webLinks(b.dataset.u || "").length) openLink(b.dataset.u); }
    else if (a === "note-keep" || a === "note-works" || a === "note-broken" || a === "checks-all") await noteAct(a, b, d);
    else if (a === "note-tell") await tellNote(d, b);
    else if (a === "left-edit") leftOffEdit(d);
    else if (a === "left-back") leftOffBack(d);
    else if (a === "note-x") {
      const x = noteList.find(y => y.id === +b.dataset.n);
      if (x) {
        // Only the newest offer stands: two rows both saying Undo cannot both
        // mean the last thing that happened.
        clearTimeout(backTimer);
        noteList = noteList.filter(y => y === x || !y.gone);
        cleared = null;
        x.gone = true;
        backTimer = setTimeout(() => {
          noteList = noteList.filter(y => !y.gone);
          if (current()) rail();
        }, BACK_MS);
        rail();
        // A removal a key made leaves the hand on its Undo.
        if (byKey) ctx.tocEl.querySelector(`[data-a="note-back"][data-n="${x.id}"]`)?.focus();
        await told(b.dataset, `n${x.id}`, "Could not take it off", () => { clearTimeout(backTimer); delete x.gone; },
          () => ctx.api(`/api/desks/${d.id}/notes/${x.id}/remove`, {}));
      }
    } else if (a === "note-back") {
      const x = noteList.find(y => y.id === +b.dataset.n);
      clearTimeout(backTimer);
      if (x) {
        delete x.gone;
        rail();
        if (await told(b.dataset, `n${x.id}`, "Could not bring it back", () => { x.gone = true; },
          () => ctx.api(`/api/desks/${d.id}/notes/${x.id}/restore`, {}))) await getNotes(d.id, true);
      }
    } else if (a === "note-clear") {
      const xs = noteList.filter(y => y.done && !y.gone);
      if (xs.length) {
        const was = noteList;
        clearTimeout(backTimer);
        noteList = noteList.filter(y => !y.done && !y.gone);
        cleared = { at: d.id, xs };
        backTimer = setTimeout(() => { cleared = null; if (current()) rail(); }, BACK_MS);
        rail();
        if (!(await told(b.dataset, "clear", "Could not remove the done notes", () => { clearTimeout(backTimer); cleared = null; noteList = was; },
          () => Promise.all(xs.map(x => ctx.api(`/api/desks/${d.id}/notes/${x.id}/remove`, {})))))) getNotes(d.id, true);
      }
    } else if (a === "note-unclear" && cleared) {
      const c = cleared, xs = c.xs;
      clearTimeout(backTimer);
      cleared = null;
      noteList = noteList.concat(xs);
      rail();
      if (await told(b.dataset, "clear", "Could not bring them back", () => { noteList = noteList.filter(y => !xs.includes(y)); cleared = c; },
        () => Promise.all(xs.map(x => ctx.api(`/api/desks/${d.id}/notes/${x.id}/restore`, {}))))) await getNotes(d.id, true);
    }
  } catch (e) { ctx.toast(`Could not ${VERB[a] || "do it"}`, e); }
}

/** A line's gate (1.56): a click on the text opens it under the row, and
 *  Approve there is the plan's own Approve (`/plans/{doc}/approve`); any
 *  other press closes it and goes on to what it was. */
async function gateAct(a, b, d) {
  // An approved line whose panel waits at its prompt: Start (#223).
  if (a === "note-go") { goAhead(d, b.dataset.d); return true; }
  if (a !== "note-gate" && a !== "note-ok") { gateOpen = 0; return false; }
  const x = noteList.find(y => y.id === +b.dataset.n);
  if (a === "note-gate") {
    gateOpen = gateOpen === x?.id ? 0 : x?.id || 0;
    rail();
    if (gateOpen) ctx.tocEl.querySelector(".dk-gate button")?.focus();
    return true;
  }
  gateOpen = 0;
  if (!x) return true;
  const undo = b.dataset.undo === "1", was = x.ok_at;
  x.ok_at = undo ? 0 : Date.now() / 1000;
  rail();
  let j = null;
  if (await told(b.dataset, `n${x.id}`, undo ? "Could not take it back" : "Could not approve it", () => { x.ok_at = was; },
    () => ctx.api(`/api/desks/${d.id}/plans/${encodeURIComponent(b.dataset.doc)}/approve`, { undo }).then(r => (j = r)))) {
    await getNotes(d.id, true);
    // The daemon typed the go-ahead (1.67); when it could not, the row says
    // why, and the line's Start types it once its panel is at its prompt.
    if (!undo && j && j.sent === "later" && x.stage_pane) notSent(x.stage_pane, slotOf(d, x.stage_pane), "It hears the approval at its next prompt, or on Start.", j.why);
  }
  return true;
}

/** A line's date (1.47): its chip opens a few times to move it to, and one
 *  of them tells the daemon, which reads the words (src/due.rs). Any other
 *  press closes the menu. False for what is not the date's. */
async function dueAct(a, b, d) {
  if (a !== "note-due" && a !== "note-due-set") { dueOpen = 0; return false; }
  const x = noteList.find(y => y.id === +b.dataset.n);
  if (a === "note-due") {
    dueOpen = dueOpen === x?.id ? 0 : x?.id || 0;
    if (dueOpen) menuOpen(`[data-a="note-due"][data-n="${x.id}"]`, ".dk-due-pop", () => { if (dueOpen === x.id) { dueOpen = 0; rail(); } });
    rail();
    if (dueOpen) ctx.tocEl.querySelector(".dk-due-pop button")?.focus();
    return true;
  }
  dueOpen = 0;
  if (!x) return true;
  const was = x.due_at;
  if (!b.dataset.w) x.due_at = 0;
  rail();
  if (await told(b.dataset, `n${x.id}`, "Could not move it", () => { x.due_at = was; },
    () => ctx.api(`/api/desks/${d.id}/notes/${x.id}`, { due: b.dataset.w }))) await getNotes(d.id, true);
  return true;
}

/* The date menu's and the due card's own field (1.48): Enter sets the time
 * typed, which the daemon reads as it reads every date (src/due.rs); a time
 * it does not read is said in the row. */
document.addEventListener("keydown", e => {
  const inp = e.target.closest?.(".dk-due-in, .tn-due-in");
  if (!inp || e.key !== "Enter" || !inp.value.trim()) return;
  e.preventDefault(); e.stopPropagation();
  const d = current();
  if (!d) return;
  if (inp.matches(".dk-due-in")) dueAct("note-due-set", { dataset: { n: inp.dataset.n, w: inp.value.trim() } }, d);
  else { const w = filed.turns.find(t => t.id === +inp.dataset.w); if (w) { dueMore.delete(w.id); dueAnswer(d, w, inp.value.trim()); } }
}, true);

/** What each of the rail's other buttons was asked to do, for its error. */
const VERB = { new: "open a new panel", stop: "stop the panel", start: "start the panel", all: "start the panels", drop: "close the desk",
  copy: "copy it", put: "put the points in", again: "resume it", "pane-rename": "rename the panel" };

/** The daemon, asked for what the rail already shows. A no puts back what
 *  was changed (`back`) and says so in the row that asked (`k`), with a
 *  Retry that does the same thing again (`again`, the button's data).
 *  True when the daemon said yes. */
/** A line's answers that are not its circle: Keep on an agent's
 *  suggestion; and on a line whose work is out (1.37), works -- ticked as
 *  the reader's, with the commit it landed with (desk::check_note) -- and
 *  not yet..., a field over the line for what is still wrong, which Enter
 *  sends to reopen it (06-rail.js `saveNote`). Out of `act`, which is long. */
async function noteAct(a, b, d) {
  if (a === "checks-all") return allWork(d, b);
  const x = noteList.find(y => y.id === +b.dataset.n);
  if (!x) return;
  if (a === "note-broken") { noteField = { kind: "broken", id: x.id }; noteDraft = ""; noteCaret = 0; rail(); return; }
  if (a === "note-works") {
    x.done = true; notesKept.add(x.id);
    rail();
    if (await told(b.dataset, `n${x.id}`, "Could not tick this", () => { x.done = false; },
      () => ctx.api(`/api/desks/${d.id}/notes/${x.id}/check`, { works: true }))) await getNotes(d.id, true);
    return;
  }
  // Keep all: the set the line came in, one agent's lines in one call.
  const all = b.dataset.all === "1";
  const set = all ? noteList.filter(y => y.suggested_by === x.suggested_by && y.created_at === x.created_at) : [x];
  const by = x.suggested_by;
  for (const y of set) y.suggested_by = "";
  rail();
  if (await told(b.dataset, `n${x.id}`, "Could not keep it", () => { for (const y of set) y.suggested_by = by; },
    () => ctx.api(`/api/desks/${d.id}/notes/${x.id}/keep${all ? "?all=1" : ""}`, {}))) await getNotes(d.id, true);
}

/** All work (#237): every line in the folded "shipped to check" row ticked
 *  as the reader's, each by the check a line's own ✓ works sends, so each
 *  keeps the commit it landed with. Only on this press; nothing ticks a
 *  line by itself. They go to the done fold, which says how many. */
async function allWork(d, b) {
  const xs = noteList.filter(agedCheck);
  if (!xs.length) return;
  for (const x of xs) x.done = true;
  rail();
  if (await told(b.dataset, "checks", "Could not tick them", () => { for (const x of xs) x.done = false; },
    () => Promise.all(xs.map(x => ctx.api(`/api/desks/${d.id}/notes/${x.id}/check`, { works: true }))))) await getNotes(d.id, true);
}

/** Tell Trapti ✓ on a friend's ticked line: said in the row at once, put
 *  back with the reason if the daemon says no. */
async function tellNote(d, b) {
  const x = noteList.find(y => y.id === +b.dataset.n);
  if (!x) return;
  x.told = true;
  rail();
  let r = null;
  if (await told(b.dataset, `n${x.id}`, `Could not tell ${x.sent_by}`, () => { x.told = false; },
    async () => (r = await ctx.api(`/api/desks/${d.id}/notes/${x.id}/tell`, {})))) {
    ctx.toast(r?.sent ? `Told ${x.sent_by}` : `Kept for ${x.sent_by}`, r?.sent ? x.text : r?.waits ? "their snyvi is older; it goes once they update" : "it goes when the relay can be reached");
  }
}

async function told(again, k, why, back, call) {
  try { await call(); return true; }
  catch (e) {
    back();
    rowErr = { k, why, raw: e.message, again: { ...again } };
    if (current()) rail();
    return false;
  }
}

/** Close a panel: its process stops, its row stays in the rail for BACK_MS
 *  with Undo, and the panels after it close up. Nothing asks first, since
 *  nothing is lost: the daemon keeps it until `prune`. */
async function closePanel(v, byKey) {
  const d = current();
  // The keyboard goes on to a neighbour, if it was in the one that closed:
  // it is not left on nothing, typing into nowhere.
  const ps = d.panes, i = ps.findIndex(p => p.id === v.id), next = (ps[i + 1] || ps[i - 1] || {}).id;
  const had = v.el.contains(document.activeElement);
  // "Closed · Undo" is said once it is true: until the daemon has it, the
  // panel's row says it is closing, and a no leaves it running.
  v.closing = true; rail();
  const ok = await told({ a: "close", p: v.id }, `p${v.id}`, `Could not close panel ${v.pane.slot}`, () => { v.closing = false; },
    () => ctx.api(`/api/panes/${v.id}/delete`, {}));
  if (!ok) return;
  clearTimeout(closedTimer);
  closedRow = { id: v.id, desk: d.id, name: `${v.pane.slot} ${short(v)}`, said: "" };
  closedTimer = setTimeout(() => { closedRow = null; if (current()) rail(); }, BACK_MS);
  await ctx.refresh();
  // A key's close leaves the hand on the Undo; a pointer's, on a neighbour.
  if (byKey) ctx.tocEl.querySelector("[data-a=pane-back]")?.focus();
  else if (next && (had || document.activeElement === document.body)) focusPane(next);
}

/** The head's ✕ asks first, in its own place: the first click turns it into
 *  "Close?", the second closes, and it goes back to a ✕ after three seconds
 *  untouched. The close is the rail's, so its Undo stands there as well. */
function closeAsked(v, b) {
  if (!b.dataset.armed) {
    b.dataset.armed = "1"; b.dataset.tip = "Click again to close";
    b.armT = setTimeout(() => { delete b.dataset.armed; b.dataset.tip = "Close panel"; }, 3000);
    return;
  }
  clearTimeout(b.armT);
  closePanel(v);
}

/** Undo a close. A desk that filled up in the meantime says so in the row,
 *  which keeps the rest of its time. */
async function restorePanel(id) {
  const c = closedRow;
  if (!c || c.id !== id) return;
  keepStopped.add(id);
  try { await ctx.api(`/api/panes/${id}/restore`, {}); }
  catch (e) {
    keepStopped.delete(id);
    if (/holds/.test(String(e))) c.said = "the desk filled up";
    else rowErr = { k: "closed", why: "Could not bring it back", raw: e.message, again: { a: "pane-back", p: id } };
    rail();
    return;
  }
  clearTimeout(closedTimer);
  closedRow = null;
  focused = id;
  await ctx.refresh();
}

/** Why a field is open again: under it, until the next key. */
function fieldErr(input, why) {
  if (input.nextElementSibling?.classList.contains("field-err")) input.nextElementSibling.remove();
  const p = Object.assign(document.createElement("span"), { className: "field-err", textContent: why });
  p.setAttribute("role", "alert");
  input.after(p);
  input.addEventListener("input", () => p.remove(), { once: true });
  input.addEventListener("blur", () => p.remove(), { once: true });
}

/** Name a panel, in its head, in place of the title its program sets. Empty
 *  gives the head back to the program. A name refused comes back in the
 *  field (`typed`), with why under it, as a note's does. */
function renamePanel(v, typed, why) {
  // A panel the grid has no room for is brought up first: its head is where the name goes.
  if (!v.el.isConnected && reading == null) focusPane(v.id);
  const nm = v.el.querySelector(".pn-cmd");
  if (!nm || !v.el.isConnected) return;
  const input = Object.assign(document.createElement("input"), { className: "ren-in", value: typed ?? (v.pane.name || ""), placeholder: short(v), spellcheck: false });
  input.setAttribute("aria-label", `Name of panel ${v.pane.slot}`);
  nm.replaceWith(input);
  input.focus(); input.select();
  if (why) fieldErr(input, why);
  let done = false;
  const finish = async keep => {
    if (done) return;
    done = true;
    const name = input.value.trim();
    input.replaceWith(nm);
    if (keep && name !== (v.pane.name || "")) {
      try { await ctx.api(`/api/panes/${v.id}/rename`, { name }); v.pane.name = name; await ctx.refresh(); }
      catch (e) { header(v); rail(); return renamePanel(v, name, `Could not rename · ${ctx.sayErr(e).why}`); }
    }
    header(v); rail();
    v.body.focus();
  };
  input.addEventListener("keydown", e => {
    e.stopPropagation();
    if (e.key === "Enter") finish(true); else if (e.key === "Escape") finish(false);
  });
  for (const t of ["click", "dblclick", "pointerdown"]) input.addEventListener(t, e => e.stopPropagation());
  input.addEventListener("blur", () => finish(true));
}

/** The desk's name, rewritten where it is: in the desk's head. The meta
 *  pane no longer says it twice. */
function renameDesk(d, typed, why) {
  const nm = ctx.docEl.querySelector(".dk-head .dk-pp-d");
  if (!nm) return;
  const input = Object.assign(document.createElement("input"), { className: "ren-in", value: typed ?? d.name, spellcheck: false });
  input.setAttribute("aria-label", "Name of this desk");
  nm.replaceWith(input);
  input.focus(); input.select();
  if (why) fieldErr(input, why);
  let done = false;
  const finish = async keep => {
    if (done) return;
    done = true;
    const name = input.value.trim();
    if (keep && name && name !== d.name) {
      try { await ctx.api(`/api/desks/${d.id}/rename`, { name }); await ctx.refresh(); }
      // Refused: the field stays as typed, says why, and Enter asks again.
      catch (e) { if (input.isConnected) { done = false; fieldErr(input, `Could not rename · ${ctx.sayErr(e).why}`); input.focus(); return; } return renameDesk(d, name, `Could not rename · ${ctx.sayErr(e).why}`); }
    }
    // The pill's desk part comes back whole, drawn as it always is.
    if (input.isConnected) { const box = input.parentElement; input.remove(); if (box) box.$html = null; const c = current(); if (c) pathSlot(c); }
    rail();
  };
  input.addEventListener("keydown", e => {
    e.stopPropagation();
    if (e.key === "Enter") finish(true); else if (e.key === "Escape") finish(false);
  });
  input.addEventListener("blur", () => finish(true));
}

function focusPane(id) {
  const v = views.get(id);
  // Another desk's, which only Zen's ring has (40-peek.js).
  if (!v) { zenTo(id); return; }
  // While a document is the page, a pane's row is the way back to the desk,
  // with that pane focused.
  if (reading != null) { ctx.go(deskId, true, v.pane.slot); return; }
  // In Zen a panel is turned to (39-zen.js).
  if (zenTo(id)) return;
  // One in the back is the drawer's: opened on it, it has the keys.
  toGroupOf(v);
  if (isBack(v.pane)) { drawer(id); return; }
  // A panel brought into sight -- a chip, Zen's next -- is a step
  // Back undoes (38-places.js).
  if (focused !== id && !ctx.docEl.querySelector(`.dk-grid > .pn[data-id="${id}"]`)) placeNext = true;
  focused = id;
  if (full) saveFull();
  layout();
  v.body.focus();
}

function click(e) {
  // The views switcher, the dock, a board's rail rows (25-views.js).
  if (viewClick(e)) return;
  // Another desk's ask in the head's line, put away (10-onyou.js).
  if (elseClick(e)) return;
  // The foot's links: a ✕, an Undo, the +N (17-links.js).
  if (linkClick(e)) return;
  // A section's head, folded or opened where it is: no draw.
  const fd = e.target.closest("[data-fold]");
  if (fd) { ctx.fold(fd.dataset.fold); return; }
  // The Gallery's tile, or its head's picture: the viewer (06-rail.js).
  const gl = e.target.closest("[data-gal]");
  if (gl) { ctx.gallery(gl); return; }
  // A tab's name, its ✕ and the row's + (23-groups.js).
  if (groupClick(e)) return;
  // A note's text, double-clicked, is rewritten where it is; the first click
  // has opened where it stands, which the field then takes the place of.
  const nn = e.detail === 2 && e.target.closest('.dk-note > .nm[data-a="note-gate"]');
  if (nn) { e.preventDefault(); act({ dataset: { a: "note-edit", n: nn.dataset.n } }); return; }
  const m = e.target.closest("[data-desk-menu], [data-plus]");
  if (m) { const r = m.getBoundingClientRect(); ctx.menu?.(m, r.left, r.bottom + 4, e.detail === 0); return; }
  if (backClick(e)) return;
  const f = e.target.closest("[data-focus]");
  if (f) { focusPane(f.dataset.focus); return; }
  const r = e.target.closest("a[data-read]");
  // The row of the document on the page is a toggle: a second click puts
  // the panes back, the way the first put the document up.
  if (r) { e.preventDefault(); if (r.dataset.read === reading) ctx.go(deskId, true); else ctx.read(r.dataset.read); return; }
  // The rail's Connect, where a desk waits on Claude Code (R2).
  const cn = e.target.closest('button[data-a="connect"]');
  if (cn) { connectFrom(cn); return; }
  const b = e.target.closest("[data-a]");
  // `detail` is 0 for a click a key made: what it opens is then a keyboard's.
  if (b && !b.disabled) act(b, !e.detail);
}

/** Zen, as the slot it shows, kept by the daemon for this desk. */
function saveFull() {
  const d = current(), v = views.get(focused);
  if (!d) return;
  d.full_slot = full && v ? v.pane.slot : 0;
  ctx.api(`/api/desks/${d.id}/layout`, layoutBody(d, { full: d.full_slot })).catch(() => {});
}

/** The focused pane in Zen, or the grid again. */
function zoom() {
  if (away()) { zenArrive().then(zoom); return; }
  const v = views.get(focused), was = v?.el.getBoundingClientRect();
  if (full && zn.on) zenLeft();
  full = !full;
  saveFull();
  layout();
  if (full) zenEnter(v, was);
  if (v) v.body.focus();
}

/** ⌃⌥1 to ⌃⌥4: a pane by its slot, from anywhere on the desk. ⌃⌥Z: the
 *  focused pane alone. ⌃⌥⇧ and an arrow: the focused pane moved. ⌃⌥N a new
 *  panel, ⌃⌥W the focused one closed (with Undo in the rail), ⌃⌥] and ⌃⌥[
 *  the next and the previous focused, ⌃⌥R the focused one stopped or started. */
/** AltGr, which Windows reports as Ctrl+Alt: a character on its way (`~` on
 *  a German keyboard, `ń` on a Polish one), never a panel chord. */
const altGr = e => !!e.getModifierState?.("AltGraph");

function keys(e) {
  // F2 on a panel's row in the rail names it, as F2 on a file does.
  if (e.key === "F2" && !e.ctrlKey && !e.altKey && !e.metaKey && reading == null) {
    const f = document.activeElement?.closest?.(".dk-focus"), v = f && views.get(f.dataset.focus);
    if (v) { e.preventDefault(); e.stopPropagation(); renamePanel(v); }
    return;
  }
  if (backEsc(e)) return;
  if (awayKey(e)) return;
  // Esc on a view, and ⌃⌥F for Folder (25-views.js).
  if (!altGr(e) && viewKey(e)) return;
  if (!(e.ctrlKey && e.altKey) || e.metaKey || altGr(e)) return;
  // ⌃⌥H: Home, from any desk (1.70, plan 94e0a0f735 D1). Not ⌃⌥↑, which
  // Intel's Windows driver turns the screen with and GNOME switches on.
  if (e.code === "KeyH" && !e.shiftKey) { e.preventDefault(); e.stopPropagation(); ctx.home?.(); return; }
  // ⌃⌥B the drawer; ⌃⌥⇧B the focused panel to the back, or forward.
  if (e.code === "KeyB") {
    if (reading != null) return;
    e.preventDefault(); e.stopPropagation();
    const v = views.get(focused);
    if (e.shiftKey) { if (v) sendBack(v, !isBack(v.pane)); } else backKey();
    return;
  }
  // ⌃⌥⇧[ ⌃⌥⇧]: the tab before or after (23-groups.js); ⌃⌥[ ⌃⌥] stay the panels.
  if (e.shiftKey && /^Bracket(Left|Right)$/.test(e.code)) {
    if (reading == null && groupStep(e.code === "BracketRight" ? 1 : -1)) { e.preventDefault(); e.stopPropagation(); }
    return;
  }
  if (e.shiftKey && NEXT[e.key]) {
    const d = current(), v = views.get(focused);
    if (reading != null || !d || !v) return;
    const to = !isBack(v.pane) && NEXT[e.key][v.pane.slot - 1];
    e.preventDefault(); e.stopPropagation();
    if (to && d.panes.some(p => p.slot === to)) moveTo(v, to);
    return;
  }
  if (e.code === "Enter" && !e.shiftKey) { if (reading != null) return; e.preventDefault(); e.stopPropagation(); nextAsk(); return; }
  if (e.code === "KeyZ") { if (reading != null) return; e.preventDefault(); e.stopPropagation(); zoom(); return; }
  if (/^(Key[NWR]|Bracket(Left|Right))$/.test(e.code)) {
    const d = current(), v = views.get(focused);
    if (reading != null || !d) return;
    e.preventDefault(); e.stopPropagation();
    if (e.code === "KeyN") { const why = noNew(d); if (why) ctx.toast("New panel", why); else act({ dataset: { a: "new" } }); }
    else if (!v) return;
    else if (e.code === "KeyW") closePanel(v, true).catch(err => ctx.toast("Could not close the panel", err));
    else if (e.code === "KeyR") { if (v.status.running) ctx.api(`/api/panes/${v.id}/stop`, {}).catch(() => {}); else run(v, v.status.cmd || v.pane.cmd || ""); }
    else if (!zenTurn(e.code === "BracketRight" ? 1 : -1)) {
      const ps = d.panes, i = ps.findIndex(p => p.id === focused);
      focusPane(ps[(i + (e.code === "BracketRight" ? 1 : ps.length - 1)) % ps.length].id);
    }
    return;
  }
  if (!/^Digit[1-4]$/.test(e.code)) return;
  const d = current(), p = d && d.panes.find(x => x.slot === +e.code[5]);
  if (!p) return;
  e.preventDefault(); e.stopPropagation();
  focusPane(p.id);
}

const onResize = () => { if (current()) layout(); };

// ---------- the seam ----------

/** The document the desk stepped aside for, or null while the desk is the
 *  page. A folder or a file read over the desk (#214) is `b:<root>:<path>`,
 *  which names no row on the rail. */
let reading = null;
/** The panel a page read over the desk was opened from when it is no
 *  document that panel sent: a path Ctrl-clicked in it (#214). Its ✕ goes
 *  back there, as a sent document's does (`sentFrom`). */
let readFrom = null;

function detach() {
  clearTimeout(retry);
  clearInterval(clock);
  if (!ctx) return;
  ctx.docEl.removeEventListener("click", click);
  ctx.docEl.removeEventListener("contextmenu", tabMenu);
  ctx.docEl.removeEventListener("keydown", tabMenu);
  ctx.tocEl.removeEventListener("click", click);
  ctx.tocEl.removeEventListener("dragover", dragOver);
  ctx.tocEl.removeEventListener("dragleave", dragLeave);
  ctx.tocEl.removeEventListener("drop", dropped);
  window.removeEventListener("snyvi-paste-image", windowPaste);
  ctx.metaEl.removeEventListener("click", click);
  closeLightbox();
  document.removeEventListener("keydown", keys, true);
  hoverDetach();
  document.removeEventListener("mouseup", pickUp);
  document.removeEventListener("keyup", pickKey);
  removeEventListener("scroll", hidePick, true);
  removeEventListener("resize", onResize);
  gridWatch?.disconnect(); gridWatch = null;
  hidePick();
}

/** The icons only a desk draws, added to the page's set when a desk opens
 *  (app.js ICONS): first paint does not carry them. */
const ICONS = {
  plus: '<path d="M12 5v14M5 12h14"/>',
  play: '<path d="M7 4.5v15l12-7.5z"/>',
  again: '<path d="M20 12a8 8 0 1 1-2.34-5.66L20 8.5"/><path d="M20 3.5v5h-5"/>',
  fill: '<path d="M4 9V4h5M20 9V4h-5M4 15v5h5M20 15v5h-5"/>',
  unfill: '<path d="M9 4v5H4M15 4v5h5M9 20v-5H4M15 20v-5h5"/>',
  // The dock's (25-views.js): beside, below, fold, another panel.
  dockside: '<rect x="3.5" y="4.5" width="17" height="15" rx="2"/><path d="M14.5 4.5v15"/>',
  dockbelow: '<rect x="3.5" y="4.5" width="17" height="15" rx="2"/><path d="M3.5 13.5h17"/>',
  up: '<path d="m6 15 6-6 6 6"/>',
  down: '<path d="m6 9 6 6 6-6"/>',
  swap: '<path d="M4 8.5h14l-3.5-3.5M20 15.5H6l3.5 3.5"/>',
  // The switcher's (33-switch.js): a landing page, a board of sections.
  page: '<rect x="3.5" y="3.5" width="17" height="17" rx="2"/><path d="M3.5 8.5h17M7.5 12.5h9M7.5 16h6"/>',
  board: '<rect x="3.5" y="4.5" width="17" height="15" rx="2"/><rect x="6.5" y="7.5" width="5" height="4" rx=".8"/><rect x="13.5" y="7.5" width="4" height="9" rx=".8"/><rect x="6.5" y="13.5" width="5" height="3" rx=".8"/>',
};

export function open(c) {
  // Back from a page read over this desk goes to the panel that sent it
  // (#187): a push that names no slot -- the ✕, ⌃`, the row's ← or its
  // second click. History's way back (alt+←) pushes nothing, and lands on
  // the panels as the reader left them.
  const from = !c.slot && c.push && c.id === deskId && sentFrom();
  // Back or Forward onto a step of this desk: the tab and the panel it kept
  // (38-places.js).
  const back = !from && !c.slot && placeBack(c);
  const slot = from ? from.pane.slot : back ? back.slot : c.slot, grp = from ? from.pane.grp : back ? back.grp : c.grp;
  const first = !ctx;
  // Back to the panels: the Folder view's dock is over (25-views.js).
  if (ctx) folderOff();
  // Turned into from Zen: its middle is carried in, not made again (40-peek.js).
  const came = ctx ? zenCarry(c.id) : null;
  detach();
  ctx = c;
  Object.assign(c.icons || {}, ICONS);
  style();
  if (first) measure();
  if (deskId !== c.id) {
    viewsReset();
    for (const v of [...views.values()]) if (v !== came) dropView(v);
    docList = []; docsAt = null; docsAll = false; claudeAsk = null; forgetDocs(); forgetNotes(); forgetGallery(); hidePoints();
    focused = null; full = false; keysClose(); drawerOn = null; backField = false;
  }
  deskId = c.id; reading = null; readFrom = null;
  fromBar();
  // Home's "last touched" and the desk it offers to pick up start here.
  if (c.id != null) c.api(`/api/desks/${c.id}/visit`, {}).catch(() => {});
  keepPoints(c.desks);
  tabNext(c.id);
  // A slot is a place in a tab: the tab it names first, when it names one.
  if (c.id != null && grp) shownBy.set(c.id, grp);
  const d = current();
  if (d && slot) toSlot(d, d.panes.find(x => x.slot === slot));
  draw();
  came?.body.focus({ preventScroll: true });
  // The view the address names, or the address the view (32-ways.js).
  addrOpened(c.push);
  ctx.docEl.addEventListener("click", click);
  ctx.docEl.addEventListener("contextmenu", tabMenu);
  ctx.docEl.addEventListener("keydown", tabMenu);
  ctx.tocEl.addEventListener("click", click);
  ctx.tocEl.addEventListener("dragover", dragOver);
  ctx.tocEl.addEventListener("dragleave", dragLeave);
  ctx.tocEl.addEventListener("drop", dropped);
  window.addEventListener("snyvi-paste-image", windowPaste);
  ctx.metaEl.addEventListener("click", click);
  document.addEventListener("keydown", keys, true);
  hoverAttach();
  // A passage selected in a document read over the desk can be kept as a
  // point for the panel that sent it (`picked`).
  document.addEventListener("mouseup", pickUp);
  document.addEventListener("keyup", pickKey);
  addEventListener("scroll", hidePick, true);
  addEventListener("resize", onResize);
  clock = setInterval(() => { if (current() && !document.hidden) rail(); }, 30000);
  if (d && docsAt !== d.id) docs();
  const v = views.get(drawerOn || focused);
  if (v) setTimeout(() => v.body.focus(), 0);
  firstSteps();
  carryOn();
}

/** The desk opened on a panel by its slot: one in the grid takes the focus,
 *  and Zen, if it was on, moves to it with the daemon told; one in the
 *  back opens its drawer over the grid as it is. */
function toSlot(d, p) {
  if (!p) return;
  if (isBack(p)) { drawerOn = p.id; return; }
  focused = p.id;
  if (!d.full_slot || d.full_slot === p.slot) return;
  d.full_slot = p.slot;
  ctx.api(`/api/desks/${d.id}/layout`, layoutBody(d, { full: p.slot })).catch(() => {});
}

/** The cell, measured in the font and size a pane is drawn in, and the
 *  drawn characters cut to it. Run once when the first desk opens, and again
 *  whenever Aa changes the size. */
function measure() {
  const [, px, line] = SIZES[sizeAt];
  LINE_PX = line;
  document.documentElement.style.setProperty("--pn-size", px + "px");
  document.documentElement.style.setProperty("--pn-line", line + "px");
  const probe = Object.assign(document.createElement("span"), { className: "pn-probe", textContent: "0".repeat(40) });
  document.body.append(probe);
  cellW = probe.getBoundingClientRect().width / 40 || cellW;
  probe.remove();
  // Measured in a stand-in if the pane's font is still on its way: measure
  // again once it is in, or every cell is the stand-in's width.
  if (document.fonts && document.fonts.status !== "loaded") document.fonts.ready.then(() => { if (ctx) remeasure(); });
  let g = document.getElementById("desk-drawn");
  if (!g) { g = document.createElement("style"); g.id = "desk-drawn"; document.head.append(g); }
  g.textContent = drawn(cellW, LINE_PX);
  for (const v of views.values()) if (v.rows) { sizeCanvas(v); drawAll(v); }
  // Cut in device pixels, so cut again when those change: a zoom, or the
  // window moved to a screen of another density.
  dprWatch?.abort(); dprWatch = new AbortController();
  matchMedia(`(resolution: ${window.devicePixelRatio || 1}dppx)`).addEventListener("change", measure, { once: true, signal: dprWatch.signal });
}
let dprWatch;

/** Measure again, and give every panel the columns and rows it now has. */
function remeasure() {
  measure();
  for (const v of views.values()) {
    if (v.rows) v.scr.style.height = v.rows * LINE_PX + "px";
    if (v.cur) cursor(v);
    fit(v);
  }
}

/** The terminal's text size: `step` of +1 or -1 moves it, 0 puts it back to
 *  Normal, and no step only reads it. Every panel is measured again and told
 *  its new columns and rows -- the same path a window resize takes, so the
 *  program redraws itself at the size it now has (resize-and-clear,
 *  docs/DESK.md). Returns the size's name and the next one up, for Aa. */
export function textSize(step) {
  if (step != null) {
    const to = step ? Math.max(0, Math.min(SIZES.length - 1, sizeAt + step)) : 1;
    if (to !== sizeAt) {
      sizeAt = to;
      try { localStorage.setItem("snyvi.term-size", SIZES[to][0]); } catch {}
      if (ctx) remeasure();
    }
  }
  return { name: SIZES[sizeAt][0], next: SIZES[(sizeAt + 1) % SIZES.length][0], at: sizeAt, of: SIZES.length };
}

/** The focused panel alone, or the grid again: what the width control means
 *  on a desk. How many panels there are, so it can say when one already fills
 *  it. */
/** The Claude accounts, the `/login` one first (`crate::accounts`). */
const accounts = () => [{ id: 0, label: "your login" }, ...(ctx.desks.accounts || [])];
/** Claude open in a running panel, with a conversation to go back to: a
 *  switch restarts it into that conversation. A shell is not restarted. */
const continuable = v => v.status.running && v.pane.resume && (v.status.agent_in || talked(v));

/** A switch, or, while Claude is answering -- which the daemon refuses, a
 *  restart mid-answer losing the answer -- the same switch the moment the
 *  answer is done. The reader asked for it once; a refusal they had to
 *  remember to ask again was a dead end (note #113). */
async function switchSoon(v, account, label, renewed = false) {
  try { await switchPanel(v, account, label, renewed); }
  catch (e) {
    if (!/answering/i.test(String(e))) throw e;
    // Said on the panel until it happens (`switchStrip`), by the account's
    // name as it is when it does: a toast said it once, cut short, and went.
    const p = v.pending = { account };
    const fail = e => ctx.toast(`Could not switch panel ${v.pane.slot}`, e);
    v.whenDone = () => switchPanel(v, account, labelOf(account), renewed).catch(fail);
    // And asked again now and then: a turn whose end the hook never said is
    // over once Claude has been quiet a while (`pane::is_answering`), and a
    // status that still says `working` would otherwise hold it for ever.
    const settle = () => { clearInterval(t); if (v.pending === p) { v.pending = null; v.whenDone = null; header(v); } };
    const t = setInterval(() => {
      if (v.pending !== p) return clearInterval(t);
      switchPanel(v, account, labelOf(account), renewed).then(settle, e => { if (!/answering/i.test(String(e))) { settle(); fail(e); } });
    }, SWITCH_RETRY_MS);
    header(v);
  }
}
const SWITCH_RETRY_MS = 15000;

/** An account's name by its id, null being the desk's own. */
function labelOf(account) {
  const id = account ?? current()?.account ?? 0;
  return (accounts().find(a => a.id === id) || accounts()[0]).label;
}

/** A running panel restarted as `account` (null: its desk's), back into its
 *  conversation; `renewed`, also as the account it is already on, whose
 *  new token only a start takes. The daemon keeps the choice and refuses
 *  while Claude is answering; the stop and the start are this page's, as a
 *  restart's resume is, since it holds the panel's size. */
async function switchPanel(v, account, label, renewed) {
  const cmd = v.status.cmd || v.pane.cmd || "";
  const j = await ctx.api(`/api/panes/${v.id}/account`, { account, switch: true, ...(renewed ? { renewed } : {}) });
  v.pane.account = account;
  if (!j.restart) return;
  // The head says what is happening for the stop and the start: a blank
  // screen under "● running" said nothing at all.
  v.switching = label; header(v);
  const done = () => { v.switching = null; header(v); };
  v.onStop = () => run(v, cmd, false, j.resume).finally(done);
  try { await ctx.api(`/api/panes/${v.id}/stop`, {}); } catch (e) { v.onStop = null; done(); throw e; }
  announce(`Panel ${v.pane.slot} continues as ${label}`);
}

/** What the context menu offers on this desk's surfaces (menu.js asks, with
 *  the element under the pointer or the focus): a panel, from its rail row,
 *  its head or its body; a document in the rail; a note; a point. Each entry
 *  runs what that surface's own control runs -- `act` with the same data a
 *  button carries -- so the two cannot disagree. "rule" is a rule. */
export function actions(el) {
  if (el.closest(".zn-reach")) return { head: "Zen goes round", items: zenShows() };
  const R = "rule", d = current();
  if (!d) return null;
  // A change's own row (22-change.js).
  const card = el.closest(".dk-change");
  if (card) return threadMenu(card);
  // The pill's tab and panel parts (36-path.js); the desk part is menu.js's.
  const pp = el.closest(".dk-path [data-path]");
  if (pp) return pathMenu(pp);
  const tab = el.closest(".dk-group[data-grp]");
  if (tab) return groupMenu(+tab.dataset.grp);
  // The head's +: a panel in the tab on screen, or a tab.
  if (el.closest("[data-plus]")) {
    const why = noNew(d);
    return { head: "New", items: [
      { label: "New panel", key: why ? "" : ctx.keyHint("ctrl+alt+n"), hint: why, run: () => why ? ctx.toast("New panel", why) : act({ dataset: { a: "new" } }) },
      { label: "New tab", about: "more panels, in this desk's folder", run: () => newGroup() },
    ] };
  }
  const lk = el.closest(".dk-lk-more, .dk-lk");
  if (lk) return linksMenu(lk);
  const pane = el.closest(".dk-pane, .pn-head, .pn-body");
  if (pane) {
    const id = pane.matches(".dk-pane") ? pane.querySelector("[data-focus]")?.dataset.focus : pane.closest(".pn")?.dataset.id;
    const v = id && views.get(id);
    if (!v) return null;
    const does = a => () => act({ dataset: { a, p: v.id } });
    const body = pane.matches(".pn-body"), sel = getSelection();
    const picked = body && !sel.isCollapsed && v.body.contains(sel.anchorNode);
    const s = v.status;
    return { head: `Panel ${v.pane.slot} · ${short(v)}`, items: [
      picked && { label: "Copy", key: ctx.keyHint("ctrl+shift+c"), run: () => copy(v, true) },
      body && s.running && { label: "Paste", key: ctx.keyHint("ctrl+shift+v"), run: () => pasteText(v) },
      body && R,
      body && { label: "Text size +", key: ctx.keyHint("ctrl+="), run: () => { textSize(1); if (ctx.sized) ctx.sized(); } },
      body && { label: "Text size −", key: ctx.keyHint("ctrl+-"), run: () => { textSize(-1); if (ctx.sized) ctx.sized(); } },
      body && { label: "Reset text size", key: ctx.keyHint("ctrl+0"), run: () => { textSize(0); if (ctx.sized) ctx.sized(); } },
      body && R,
      isBack(v.pane) ? drawerOn !== v.id && { label: "Open the drawer", key: ctx.keyHint("ctrl+alt+b"), run: () => drawer(v.id) }
        : v.id !== focused && { label: "Focus", key: ctx.keyHint(`ctrl+alt+${v.pane.slot}`), run: () => focusPane(v.id) },
      !isBack(v.pane) && { label: full && v.id === focused ? "Back to the grid" : "Zen", key: ctx.keyHint("ctrl+alt+z"), run: () => { if (!(full && v.id === focused)) { focused = v.id; if (full) { saveFull(); layout(); v.body.focus(); return; } } zoom(); } },
      ...(isBack(v.pane) ? [] : [1, 2, 3, 4].filter(n => n !== v.pane.slot).map(n => ({ label: `Move to position ${n}`, run: () => moveTo(v, n) }))),
      isBack(v.pane) ? { label: "Bring forward", key: ctx.keyHint("ctrl+alt+shift+b"), run: () => sendBack(v, false) }
        : { label: "Move to the back", key: ctx.keyHint("ctrl+alt+shift+b"), run: () => sendBack(v, true) },
      R,
      s.running ? { label: "Stop", run: does("stop") } : { label: "Start", run: () => run(v, v.start.querySelector("input").value) },
      !s.running && talked(v) && { label: "Resume conversation", run: () => run(v, "", false, true) },
      R,
      { label: "Copy folder path", run: () => { navigator.clipboard?.writeText(v.pane.cwd); ctx.toast("Copied", v.pane.cwd); } },
      { label: "Open in file manager", run: () => ctx.reveal({ desk: d.id }) },
      R,
      { label: "Rename…", key: ctx.keyHint("f2"), moves: 1, run: () => renamePanel(v) },
      ...threadItems(v),
      { label: "Close panel", key: ctx.keyHint("ctrl+alt+w"), danger: true, run: does("close") },
    ] };
  }
  const repo = el.closest("a.dk-repo");
  if (repo) {
    const url = repo.getAttribute("href"), rn = repoName(url);
    return { head: rn ? rn.path : url, items: [
      { label: `Open on ${rn ? rn.host : "the web"}`, run: () => openLink(url) },
      { label: "Copy repo URL", run: () => { navigator.clipboard?.writeText(url); ctx.toast("Copied", url); } },
    ] };
  }
  const doc = el.closest(".dk-doc");
  if (doc) {
    const id = doc.querySelector("a[data-read]")?.dataset.read, x = docList.find(y => y.id === id);
    if (!x) return null;
    return { head: x.title, items: [
      { label: "Open", moves: 1, run: () => ctx.read(x.id) },
      x.local_path && { label: "Copy path", run: () => { navigator.clipboard?.writeText(x.local_path); ctx.toast("Copied", x.local_path); } },
      // A /d/ link opens only in this snyvi; a friend is sent the page itself.
      ctx.peer && ctx.peer.state.friends > 0 && { label: "Send to a friend…", run: () => ctx.peer.peer().then(m => m.send(ctx.peer, x.id, x.title), () => ctx.toast("Could not open Send to…")) },
      { label: "Copy link", run: () => { const u = `${location.origin}/d/${x.id}`; navigator.clipboard?.writeText(u); ctx.toast("Copied", u); } }, R,
      { label: "Remove from this list", run: () => act({ dataset: { a: "doc-x", d: x.id } }) },
    ] };
  }
  const point = el.closest(".dk-point");
  if (point) {
    const b = point.querySelector("[data-a=\"point-x\"]");
    const v = b && views.get(b.dataset.p);
    if (!v) return null;
    return { head: `A point for panel ${v.pane.slot}`, items: [
      { label: `Type into panel ${v.pane.slot}`, run: () => act({ dataset: { a: "put", p: v.id } }) }, R,
      { label: "Let go", danger: true, run: () => act({ dataset: { a: "point-x", p: b.dataset.p, n: b.dataset.n } }) },
    ] };
  }
  const note = el.closest(".dk-note");
  const n = note && note.querySelector("[data-a=\"note-tick\"]")?.dataset.n, x = n && noteList.find(y => y.id === +n);
  if (x) {
    const does = a => () => act({ dataset: { a, n: String(x.id) } });
    return { head: x.text, items: [
      { label: "Edit", run: does("note-edit") },
      { label: x.done ? "Untick" : "Tick", run: does("note-tick") },
      { label: "Add a picture…", run: () => pickImages(x.id) },
      // A dated open line can go to a friend as a promise (1.48).
      ...(!x.done && x.due_at && !promisedTo.has(x.id) ? (friendsList || []).map(f => ({ label: `Promise to ${f.name}…`, run: () => promise(d, x, f) })) : []),
      // An undated open line of the reader's own can go to a friend as a line
      // (F20). A dated one goes as a promise, above: its text has the date
      // cut out, and a plain send would lose it.
      ...(!x.done && !x.sent_by && !x.due_at ? (friendsList || []).map(f => ({ label: `Send to ${f.name}`, run: () => sendLine(d, x, f) })) : []),
      // The line's first link, by its host, and the words themselves: the
      // text is a button that rewrites, so neither can be had from it.
      ...webLinks(x.text).slice(0, 1).map(l => ({ label: `Open ${l.host}`, run: () => openLink(l.url) })),
      { label: "Copy text", run: () => { navigator.clipboard?.writeText(x.text); ctx.toast("Copied", x.text); } },
      { label: `Copy #${x.id}`, run: () => copySha(note.querySelector(".dk-num"), "✓") },
      ...(x.done && x.done_doc ? [{ label: "Open what it sent", run: () => ctx.read(x.done_doc) }] : []),
      // Where a ticked line's work went is its tip, not marks on the row:
      // these are the hands for it (06-rail.js `doneWords`).
      ...(x.done && x.done_commit ? [{ label: `Copy commit ${x.done_commit.slice(0, 7)}`, run: () => navigator.clipboard?.writeText(x.done_commit) }] : []),
      ...(x.done && /^https?:\/\//.test(x.done_evidence) ? [{ label: `Open ${evSay(x.done_evidence)}`, run: () => openLink(x.done_evidence) }] : []), R,
      { label: "Remove from the list", danger: true, run: does("note-x") },
      ...(noteList.some(y => y.done && !y.gone) ? [{ label: "Remove done notes", run: does("note-clear") }] : []),
    ] };
  }
  return null;
}

/** Paste from the menu: the clipboard read as text, as ⌃⇧V would bring it.
 *  WebKit may refuse a read the page asks for itself; then the menu says
 *  which keys do it rather than doing nothing without a word. */
async function pasteText(v) {
  try {
    const t = await navigator.clipboard.readText();
    if (t) { v.typed = Date.now(); input(v, bracket(v, t)); }
    v.body.focus();
  } catch { ctx.toast("Paste with ⌃⇧V", "the window would not hand the clipboard to the menu"); }
}

export const zoomOn = () => { zoom(); return full; };
export const isFull = () => full;
export const startAll = () => act({ dataset: { a: "all" } });
export const renameHere = () => { const d = current(); if (d) renameDesk(d); };
export const keysHere = () => { const d = current(); if (d) keysSheet(d); };
/** 1.57: a new tab on folder `f` (from menu.js's New tab in…), or on the desk's own. */
export const newTab = () => newGroup();
/** The desk menu's New panel: ⌃⌥N's, in the tab on screen. */
export const newHere = () => act({ dataset: { a: "new" } });

export function update(desks) {
  if (!ctx) return;
  ctx.desks = desks;
  keepPoints(desks);
  const d = current();
  // Behind a document, the page is not the desk's to draw: the rail is.
  if (reading != null) { if (d) { sync(d); rail(); folderHead(); } else { ctx.tocEl.innerHTML = ctx.metaEl.innerHTML = ""; } return; }
  if (!d || !ctx.docEl.querySelector(".dk")) { draw(); return; }
  sync(d);
  rail();
}

/** The desk steps aside for a document: the page becomes the document's,
 *  and the rail stays the desk's, with the document's row marked. The panes
 *  keep their socket and their scrollback -- a frame lands on a pane that is
 *  simply not in the page -- so coming back is a redraw, not a reconnect. */
export function aside(docId, from = null) {
  if (!ctx || deskId == null) return;
  // A page opened from the one before it keeps the panel that one came from.
  if (from || reading == null) readFrom = from;
  // Out of the page with the panels: Zen is there again when they are.
  if (away()) { dropView(away()); focused = null; }
  zenOff(); zn.on = false;
  reading = docId;
  pace();
  delete ctx.root.dataset.full;
  hidePick();
  ctx.docEl.removeEventListener("click", click);
  if (current()) rail();
}

export function close() {
  if (!ctx) return;
  firstStop();
  zenOff(); zn.on = false; far.clear();
  say({ t: "watch", panes: [] });
  delete ctx.root.dataset.full; delete ctx.root.dataset.quiet;
  deskId = null; reading = null; readFrom = null;
  viewsReset();
  fromBar();
  for (const v of [...views.values()]) dropView(v);
  focused = null;
  docList = []; docsAt = null; docsAll = false;
  forgetDocs(); forgetNotes(); hidePoints();
  detach();
  cardsDrop();
  linksDrop();
  ctx.tocEl.innerHTML = ctx.metaEl.innerHTML = "";
}
