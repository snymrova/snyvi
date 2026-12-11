/* What a folder, a document, a project and a desk can be asked to do, after
 * a click -- and the context menu, for every one of them.
 *
 * Every entry point here waits for a pointer: the right-click that opens the
 * folder menu, the desk glyph on a folder's row, the row that opens a folder,
 * the ✕ on a desk. None of it runs while the page is being painted, and a
 * reader who only ever reads documents never fetches a byte of it -- which is
 * the whole reason it is a file rather than a block in app.js. The sidebar
 * still *draws* its desks at first paint; `renderDesks` stays there. This is
 * only what happens when one is asked for.
 *
 * Nothing here holds page state of its own but the menu element and the two
 * flags that guard a dialog and a double click. Everything else arrives in
 * `ctx`, made once by app.js, so this file cannot drift into a second copy of
 * what the page already knows.
 */

/** The menu element. Made on the first right-click and kept after that: a
 *  reader who uses it once uses it again. */
let menu = null;
/** A folder dialog is the desktop's, and it is modal there: asking twice puts
 *  two of them on the screen and the second has no window to come back to. */
let picking = false;

/** The desktop's own folder dialog, which the daemon shows, and a desk made
 *  on the folder the reader chose -- or that folder's desk, when it has one.
 *  The page names no path. Only the window can ask -- the same gate the
 *  desks are behind -- so a tab is told where it can be done instead. Since
 *  1.56 (#214) it is only for a desk: a folder is read through its desk.
 *  `forDesk` is "welcome" from Welcome, which goes on to Got another one? */
export async function pick(ctx, forDesk = true) {
  const { capability, state, toast } = ctx;
  if (!capability) { toast("Desks open in the snyvi window", { sub: "a browser tab has none", face: null }); return; }
  if (picking) { alreadyOpen(ctx); return; }
  picking = true;
  // The daemon keeps the dialog open only while this request waits: a page
  // that goes says so at once, and the dialog goes with it.
  const ac = new AbortController(), gone = () => ac.abort();
  addEventListener("pagehide", gone);
  try {
    // The dialog's process is the daemon's, and Windows lets it come to the
    // front only if the window -- in front, since the reader just clicked
    // it -- passes that on (src/bin/app.rs). A tab, or a window older than
    // the command, says nothing, and the dialog opens where it would have.
    await window.__TAURI_INTERNALS__?.invoke("allow_foreground").catch(() => {});
    const r = await fetch("/api/browse/pick", { method: "POST", headers: { "x-snyvi-capability": capability }, signal: ac.signal });
    if (r.status === 204) return;   // closed without a choice, cancelled, or given up on
    // Asked for by another page, or by this one before a reload.
    if (r.status === 409) { alreadyOpen(ctx); return; }
    const j = await r.json().catch(() => ({}));
    if (!r.ok) { toast("Could not open a folder", { sub: new Error(j.error || `${r.status}`) }); return; }
    if (!state.browse.some(x => x.id === j.root.id)) state.browse = state.browse.concat(j.root);
    // One that has a desk already shows it, as a project's desk glyph does;
    // a second desk on it is its own menu's New desk here.
    const trim = p => p && p.replace(/(.)\/+$/, "$1");
    const had = state.desks && state.desks.desks.find(d => trim(d.root) === trim(j.root.path));
    if (had) ctx.show(had.id, true);
    else await make(ctx, { root: j.root.id, path: "" }, forDesk === "welcome" ? "welcome" : false);
  } catch (e) { if (!ac.signal.aborted) toast("Could not open a folder", { sub: e }); }
  finally { picking = false; removeEventListener("pagehide", gone); }
}

/* ---------- one order for the desks (plan 94e0a0f735, P8) ----------
 * Wherever desks are listed to go to -- the path's desk menu, Home's pill,
 * ⌘K's empty box -- in one order: the ones asking for you, then the ones
 * an agent is working on, then where you left off, newest first. Parked
 * desks (Home's shelf) fold into one row at the foot. The sidebar keeps its
 * own order: its layout is the reader's and does not move. */
const asks = p => p.status && (p.status.agent === "needs_you" || p.status.blocked);
/** Where a desk stands, as a word for its row, and its rank in the order. */
export function deskState(d, relShort) {
  const ps = d.panes || [];
  if (ps.some(asks)) return { rank: 0, word: "asks you" };
  if (ps.some(p => p.status && p.status.agent === "working")) return { rank: 1, word: "working" };
  const at = (d.left_off && d.left_off.at) || d.visited_at || 0;
  return { rank: 2, word: at && relShort ? relShort(at) : "", at };
}
export function deskOrder(ds, relShort) {
  const at = d => (d.left_off && d.left_off.at) || d.visited_at || 0;
  const live = ds.filter(d => !d.parked).map(d => ({ d, s: deskState(d, relShort) }))
    .sort((a, b) => a.s.rank - b.s.rank || at(b.d) - at(a.d)).map(x => x.d);
  return { live, parked: ds.filter(d => d.parked).sort((a, b) => at(b) - at(a)) };
}
/** The desk part's menu: this desk's views first, when there is a desk,
 *  then every desk in one order, the parked folded, and Another project…. */
function pathEntries(ctx, el) {
  const dk = el.closest(".dk-path") && ctx.desk, here = dk ? ctx.state.deskId : null;
  const vs = (dk && dk.pathViews && dk.pathViews()) || [];
  return { head: dk ? (ctx.state.desks.desks.find(x => x.id === here) || {}).name || "This desk" : "Desks", items: [
    ...(vs.length ? [{ section: "This desk" }, ...vs, RULE] : []),
    ...deskItems(ctx, here, vs.length ? vs.length + 2 : 0),
  ] };
}
/** For ⌘K's empty box (palette.js), through the page's `act`: the order
 *  and each desk's word, so the box and the menus never disagree. */
export function deskList(ctx) {
  const o = deskOrder(ctx.state.desks.desks, ctx.relShort);
  return { live: o.live.map(d => ({ d, word: deskState(d, ctx.relShort).word })), parked: o.parked.map(d => ({ d })) };
}
/** Whether the menu on screen has its parked desks unfolded. */
let parkedOpen = false;
function deskItems(ctx, here, off = 0) {
  const { live, parked } = deskOrder(ctx.state.desks.desks, ctx.relShort), open = parkedOpen;
  parkedOpen = false;
  const row = d => ({ label: d.name, on: d.id === here, hint: d.parked ? "parked" : deskState(d, ctx.relShort).word, run: () => ctx.show(d.id, true) });
  const items = [{ section: "Desks" }, ...live.map(row)];
  // Unfolded, the first parked desk takes the row's place, and the focus.
  const at = off + items.length;
  if (parked.length && !open) items.push({ label: `Parked · ${parked.length}`, hint: "▸", moves: 1, run: () => { parkedOpen = true; reopen(ctx, at); } });
  if (open) items.push(...parked.map(row));
  items.push(RULE, { label: "Another project…", about: "a folder, and a desk for it", run: () => anotherSheet(ctx) });
  return items;
}

/** Never a click that does nothing: the dialog asked for first may be behind
 *  this window, and the reader is told where -- and can close it from here. */
function alreadyOpen({ capability, toast }) {
  toast("A folder dialog is already open", { sub: "It may be behind this window · Alt+Tab to it", face: null,
    action: { label: "Cancel it", run: () => fetch("/api/browse/pick/cancel", { method: "POST", headers: { "x-snyvi-capability": capability } }).catch(() => {}) } });
}

/** A folder's path as one key: the trailing slash off, and a Windows path
 *  in one spelling, as 02-tree.js's `pathKey` has it. */
const pathKey = p => !p ? "" : /^(\\\\\?\\)?[A-Za-z]:[\\/]/.test(p)
  ? p.replace(/^\\\\\?\\/, "").replace(/\//g, "\\").replace(/(.)\\+$/, "$1").toLowerCase()
  : p.replace(/(.)\/+$/, "$1");

/** The desk closed last on folder `f`, not yet pruned, or null. Closing a
 *  desk keeps its documents on it, by its id: a new desk on the same folder
 *  is a new id and opens empty, which reads as the documents gone. So the
 *  way back to a folder is the desk that was there. A failed look is no
 *  desk: the reader asked for one, and gets a new one as before. */
async function closedDeskOn(ctx, f) {
  const { state, api } = ctx;
  const abs = f.project != null ? state.tree.find(p => p.id === f.project)?.root
    : !f.path ? state.browse.find(r => r.id === f.root)?.path : f.abs;
  const k = pathKey(abs);
  if (!k) return null;
  try {
    const j = await api("/api/removed");
    const rows = (j.items || []).filter(x => x.kind === "desk" && pathKey(x.from) === k);
    return rows.sort((a, b) => b.at - a.at)[0] || null;
  } catch { return null; }
}

/** A new desk on folder `f` -- a folder from the dialog or a folder's page, or a project by its
 *  id -- or with none on no folder: it starts in the home directory, which
 *  the daemon names. `welcome`: asked from Welcome, which goes on to Got
 *  another one? rather than to the desk. A folder whose desk was closed gets
 *  that desk back, its documents, notes and panels with it, and the toast
 *  offers the blank one; `fresh` is asking for the blank one outright, as
 *  New desk here does: a second desk on a folder is a workflow. */
export async function make(ctx, f, welcome, fresh) {
  const { toast, api } = ctx;
  // Where the desk lands once made: Another project…'s sheet says itself
  // (`welcome.done`); Welcome's goes on to its next page; the rest open it.
  const landed = id => typeof welcome === "object" && welcome ? welcome.done(id) : welcome && ctx.welcomed ? ctx.welcomed(id) : ctx.show(id, true);
  const shut = f && !fresh ? await closedDeskOn(ctx, f) : null;
  if (shut) {
    try {
      await api(shut.restore, {});
      await ctx.load();
      await landed(shut.desk);
      toast(`Reopened ${shut.title}`, { sub: "Its documents, notes and panels are back", action: { label: "New desk instead", run: async () => {
        try { await api(`/api/desks/${shut.desk}/delete`, {}); } catch (e) { toast("Could not close it again", { sub: e }); return; }
        await make(ctx, f, welcome, true);
      } } });
      return;
    } catch { /* gone in the meantime, pruned or reopened elsewhere: a new one */ }
  }
  try {
    const j = await api("/api/desks", !f ? {} : f.project != null ? { project: f.project, name: f.name } : { root: f.root, path: f.path });
    // A desk for a project opens on Claude, ready: the first panel holds
    // `claude` in its Start field, and the reader's Enter runs it -- nothing
    // starts in their name. Without Claude Code here, and on the home
    // folder's desk, it opens on a shell, started, as it always did.
    const claude = !!f && await hasClaude();
    try {
      const p = await api(`/api/desks/${j.desk.id}/panes`, claude ? { cmd: "claude", held: true } : {});
      if (!claude) await api(`/api/panes/${p.pane.id}/start`, { cmd: "" });
    } catch (e) { toast(claude ? "Could not open Claude's panel" : "Could not start the new desk's shell", { sub: e }); }
    // 1.77: a new desk is in the organization on screen. One made with
    // nothing on screen, or from the command line, is in Personal.
    const o = ctx.orgNow?.();
    if (o && !o.personal) await api(`/api/orgs/${o.id}/desks`, { desk: j.desk.id }).catch(e => toast(`Could not put it in ${o.name}`, { sub: e }));
    await ctx.load();
    // Made from Welcome: Got another one? first, the desk one click on.
    await landed(j.desk.id);
  } catch (e) { toast("Could not make a desk", { sub: e }); }
}

/** Whether `claude` can run here: on the daemon's PATH, or set up (which
 *  it would not be without it). */
async function hasClaude() {
  try {
    const a = await (await fetch("/api/agents")).json();
    return !!a.claude_on_path || a.rows.some(r => r.id === "claude" && r.state === "connected");
  } catch { return false; }
}

/** The desk glyph on a project's row: the project's desk when it has one,
 *  and a new one on its folder, named for it, when it does not. */
export async function projectDesk(ctx, pid) {
  const p = ctx.state.tree.find(x => x.id === pid);
  if (!p) return;
  const trim = s => s && s.replace(/(.)\/+$/, "$1");
  const d = ctx.state.desks && ctx.state.desks.desks.find(x => trim(x.root) === trim(p.root));
  if (d) ctx.show(d.id, true);
  else await make(ctx, { project: pid, name: p.name });
}

/** The ✕ on a desk's row. Closing a desk ends its panels' processes, and there
 *  is no undoing that, so the first click asks and the second closes, as Close
 *  desk does in the desk's own rail. */
export async function drop(ctx, b) {
  if (ctx.armed(b, { label: "Close desk?", sub: ends(ctx, +b.dataset.dropdesk) })) await dropDesk(ctx, +b.dataset.dropdesk);
}
/** What closing a desk ends, in the words the ask uses: "Ends 3 panels". */
function ends(ctx, id) {
  const n = ctx.state.desks?.desks.find(d => d.id === id)?.panes.length || 0;
  return n ? `Ends ${n} panel${n === 1 ? "" : "s"}` : "Nothing is running on it";
}

/** Turn a name in the tree into a field, in place. Enter and blur keep what was
 *  typed, Escape abandons it; the label goes back the moment either happens, so
 *  the tree is never left holding an input. */
/** Why a field is open again: under it, until the next key. */
function fieldErr(input, why) {
  const p = Object.assign(document.createElement("span"), { className: "field-err", textContent: why });
  p.setAttribute("role", "alert");
  input.after(p);
  input.addEventListener("input", () => p.remove(), { once: true });
  input.addEventListener("blur", () => p.remove(), { once: true });
}

/** A name typed and refused comes back in the field (`typed`), with why. */
export function rename(ctx, holder, what, id, typed, why) {
  const { toast } = ctx;
  const label = holder.querySelector(":scope > .nm");
  if (!label || holder.querySelector("input.ren-in")) return;
  const before = label.textContent, cls = label.className;
  const input = document.createElement("input");
  input.className = "ren-in";
  input.value = typed ?? before;
  input.spellcheck = false; input.autocomplete = "off";
  input.setAttribute("aria-label", `Name of this ${what}`);
  label.replaceWith(input);
  holder.classList.add("renaming");
  input.focus(); input.select();
  if (why) fieldErr(input, why);

  let settled = false;
  const finish = async keep => {
    if (settled) return;
    settled = true;
    const next = input.value.trim();
    const label = document.createElement("span");
    label.className = cls;
    label.textContent = before;
    input.replaceWith(label);
    holder.classList.remove("renaming");
    if (!keep || !next || next === before) return;
    label.textContent = next;   // stands in until the tree comes back
    try {
      // A desk is renamed behind the window's capability, as everything
      // about a desk is; a project or a workflow by anyone reading.
      if (what === "desk") { await ctx.api(`/api/desks/${id}/rename`, { name: next }); await ctx.load(); }
      else {
        const where = what === "project" ? "projects" : "workflows";
        const r = await fetch(`/api/${where}/${id}/rename`, {
          method: "POST",
          headers: { "content-type": "application/json" },
          body: JSON.stringify({ name: next }),
        });
        if (!r.ok) throw new Error(`HTTP ${r.status}`);
        await ctx.applyRename(what, id);
      }
    } catch (e) {
      label.textContent = before;
      if (holder.isConnected) rename(ctx, holder, what, id, next, `Could not rename · ${ctx.sayErr(e).why}`);
      else toast(`Could not rename ${before}`, { sub: e });
    }
  };
  // The app answers single keys, and Escape closes find and the palette.
  input.addEventListener("keydown", e => {
    if (e.key === "Enter") { e.preventDefault(); e.stopPropagation(); finish(true); }
    else if (e.key === "Escape") { e.preventDefault(); e.stopPropagation(); finish(false); }
    else e.stopPropagation();
  });
  input.addEventListener("blur", () => finish(true));
  // A click in the field must not open the document or fold the project.
  input.addEventListener("click", e => { e.preventDefault(); e.stopPropagation(); });
}

/** The place the reader is looking at, in the file manager -- Files,
 *  Finder, Explorer. Ids go over, never a path: the daemon resolves the
 *  folder itself. A desk's folder goes with the capability, behind the
 *  desk's gate. */
export async function reveal(ctx, body) {
  const { toast } = ctx;
  try {
    await (body.desk != null ? ctx.api("/api/reveal", body) : (async () => {
      const r = await fetch("/api/reveal", {
        method: "POST", headers: { "content-type": "application/json" }, body: JSON.stringify(body),
      });
      const j = await r.json().catch(() => ({}));
      if (!r.ok) throw new Error(j.error || `${r.status}`);
    })());
    // The file manager opening is the answer; only a refusal is said.
  } catch (e) { toast("Could not open the folder", { sub: e }); }
}

/** A document the page holds, wherever it is: on screen, waiting, or in a
 *  project whose rows are filled. The menu reads its title, pin and path. */
function docById(ctx, id) {
  const { state } = ctx;
  if (state.doc && state.doc.id === id) return state.doc;
  const q = state.queue.find(d => d.id === id);
  if (q) return q;
  for (const wfs of state.sub.values()) for (const w of wfs) for (const d of w.docs) if (d.id === id) return d;
  return null;
}

/** Pin or unpin any document, as `p` does the one on screen: app.js's
 *  `pin`, with where the item stood, since the menu has gone by the answer. */
async function pin(ctx, id, at) {
  const { state } = ctx;
  const d = (state.doc?.id === id && state.doc) || docById(ctx, id) || await fetch(`/api/docs/${id}`).then(r => r.json()).then(j => j.doc).catch(() => null);
  if (d) ctx.pin(d, at);
}

/** Off the inbox, as the row's ✕ does: through that ✕ when the row has one,
 *  so its ghost and Undo stand where the right-click was. */
function remove(ctx, id, el) {
  const x = el && el.querySelector("[data-deldoc]");
  if (x) x.click(); else ctx.deleteDoc(docById(ctx, id) || { id, title: ctx.knownDocs.get(id)?.title || "Document" });
}



/** A panel on a desk, started, and the desk shown: the desk's own +. */
async function newPanel(ctx, id) {
  try {
    const p = await ctx.api(`/api/desks/${id}/panes`, {});
    await ctx.api(`/api/panes/${p.pane.id}/start`, { cmd: "" });
    await ctx.load();
    ctx.show(id, true);
  } catch (e) { ctx.toast("Could not open a panel", { sub: e }); }
}

/** Close a desk and its panels, with Undo; the asking twice is the caller's. */
async function dropDesk(ctx, id) {
  const { state } = ctx;
  const name = state.desks?.desks.find(d => d.id === id)?.name || "the desk";
  try { await ctx.api(`/api/desks/${id}/delete`, {}); }
  catch (e) { ctx.toast("Could not close the desk", { sub: e }); return; }
  ctx.forget(id);
  await ctx.load();
  if (state.view === "desk" && state.deskId === id) ctx.show(null, true);
  // Closed, not deleted: its notes wait on it until prune.
  ctx.toast(`Closed ${name}`, { sub: "Its notes are kept", action: { label: "Undo", run: async () => {
    try { await ctx.api(`/api/desks/${id}/reopen`, {}); } catch (e) { ctx.toast("Could not reopen the desk", { sub: e }); return; }
    await ctx.load(); ctx.show(id, true);
  } } });
}

/** What a right-click can be asked about, one list per kind of thing, and
 *  the one menu that draws them. An entry is `{ label, key, danger, sure,
 *  run }`, with `about` for a line under the label on what it is; a
 *  `{ section }` names the entries after it, and `RULE` between two is a rule; anything falsy is an entry
 *  that does not apply here, and is left out. What an entry does is the same
 *  code its button already runs -- the row's ✕, the rail's Close, the desk
 *  glyph -- reached through `ctx`, so the menu cannot drift into a second
 *  copy of any of it. A thing that cannot be done here is left out, never
 *  greyed: a browser tab has no desks, and its menus say so
 *  by not offering them. Open or show comes first, then change it, then copy
 *  or reveal, and remove or close last, in the danger colour, below a rule.
 *  The desk's own surfaces -- a panel, a rail row, a note, a point -- are the
 *  desk module's to describe (`actions` in desk.js), since it holds their
 *  state; it is asked only when it is already loaded, which it is whenever
 *  one of them is on the page. */
const RULE = "rule";
/** Every document under a friend's own row, onto one desk: the row's ids,
 *  every session and every document, then peer.js's sheet. */
async function keepAll(ctx, pid, name) {
  let ids = [];
  try {
    const r = await fetch(`/api/projects/${pid}/tree?workflows=0&docs=0`);
    ids = (await r.json()).flatMap(w => w.docs.map(d => d.id));
  } catch { ctx.toast("Could not read the documents"); return; }
  if (!ids.length) return;
  ctx.peerCtx.peer().then(m => m.keepOn(ctx.peerCtx, ids, `everything from ${name.replace(/^From /, "")}`), () => ctx.toast("Could not open that"));
}
/** A friend's own row's menu: their page (1.49), Rename, Keep all, Remove.
 *  The row's name is theirs, "From " and all (`peer::from_name`). */
function friendRow(ctx, el, pid, p, capability) {
  return { head: p.name, items: [
    ctx.peerCtx && { label: `Open ${p.name.replace(/^From /, "")}'s page`, run: () => openFriend(ctx, p.name) },
    ctx.see.proj !== String(pid) && { label: "Show only this project", run: () => ctx.seeInbox({ proj: String(pid) }) },
    { label: "Rename…", moves: 1, run: () => rename(ctx, el, "project", pid) },
    capability && ctx.peerCtx && { label: "Keep all on a desk…", run: () => keepAll(ctx, pid, p.name) }, RULE,
    { label: "Hide from the Inbox", danger: true, run: () => ctx.putAway(pid) },
  ] };
}

/** A friend's page, from their row: the friend by the row's name. */
async function openFriend(ctx, row) {
  const name = row.replace(/^From /, "").toLowerCase();
  let j = null;
  try { j = await (await fetch("/api/peers")).json(); } catch {}
  const f = (j?.friends || []).find(x => !x.removed_at && x.name.toLowerCase() === name);
  if (f) ctx.peerCtx.friend(f.id); else ctx.toast("Could not find that friend");
}

/** How many friends there are to send to: what the page was told when it
 *  was served (`boot.friends`), then what each `peers` event says
 *  (`state.friends`), so the first menu after pairing already offers Send
 *  to a friend…. A reader who never pairs is never offered it. */
const booted = (() => { try { return +JSON.parse(document.getElementById("boot").textContent).friends || 0; } catch { return 0; } })();
const friendsOf = ctx => ctx.state.friends ?? booted;
/** The desk a widget's box belongs to, from its section: its desk when it
 *  is that desk's own (`data-wsrc` "own"), 0 when shared or global. */
const ownerOf = sec => sec?.dataset.wsrc === "own" ? +sec.dataset.wdesk : 0;
/** A widget's box, from its head (#111): a desk's own widget file can be
 *  shared with other desks (1.32); a shared one on a desk made this desk's
 *  own or taken off it; and any widget turned off -- which /sidebars turns
 *  on again (snyvi never deletes). */
function widgetItems(ctx, sec) {
  if (!sec) return [];
  const name = sec.dataset.w, desk = +sec.dataset.wdesk, owner = ownerOf(sec), file = sec.dataset.wsrc === "file";
  // A pushed box is switched off on its own desk alone (1.36): its switch
  // is kept under its desk, as a desk's own widget's is.
  const offKey = sec.dataset.wsrc === "push" ? desk : owner;
  const set = (body, what, then) => async () => {
    try { await ctx.api(`/api/widgets/${name}/prefs`, { owner, ...body }); then?.(); }
    catch (e) { ctx.toast(`Could not ${what}`, { sub: e }); }
  };
  return [
    owner && { label: "Share with other desks…", run: set({ share: true }, "share it", () => ctx.showSidebars(true)) },
    file && desk && { label: "Make it this desk's own", run: set({ keep_here: desk }, "make it this desk's") },
    file && desk && { label: "Not on this desk", run: set({ not_desk: desk }, "take it off this desk") },
    (file || owner) && { label: "Open its folder", run: () => reveal(ctx, { widget: name, owner }) },
    { label: "Turn off", run: set({ hidden: true, owner: offKey }, "turn it off") },
    RULE,
  ].filter(Boolean);
}
/** An agent's widget on a desk -- its own widget file, or a box a panel
 *  pushed -- can be removed, last and below a rule: its folder is kept in
 *  widgets/.removed/ and the box says Undo where it was. The reader's own
 *  widgets have Turn off alone. */
function removeItem(ctx, sec) {
  const name = sec?.dataset.w, desk = +sec?.dataset.wdesk;
  if (!desk || !ctx.desk?.seatOf?.(desk, name)?.agent) return [];
  return [RULE, { label: "Remove", danger: true, run: () => removeWidget(ctx, name, desk, ownerOf(sec)) }];
}
async function removeWidget(ctx, name, desk, owner) {
  ctx.desk.widgetGone(desk, name, owner);
  try { const j = await ctx.api(`/api/widgets/${name}/remove`, { desk, owner }); ctx.desk.widgetKept(name, j.from); }
  catch (e) { ctx.desk.widgetBack(name); ctx.toast(`Could not remove ${name}`, { sub: e }); }
}
/** The chime's switch (#190), as ui/corner.js reads it: `snyvi.chime`, or
 *  off for a reader whose mascot was quiet before it had a switch of its own.
 *  Turned on, the corner plays it once, so the reader knows the sound. */
const chimeOn = () => { try { const v = localStorage.getItem("snyvi.chime"); return v ? v === "1" : document.documentElement.dataset.mascot !== "quiet"; } catch { return true; } };
function chimeFlip(toast) {
  const on = !chimeOn();
  try { localStorage.setItem("snyvi.chime", on ? "1" : "0"); } catch {}
  dispatchEvent(new CustomEvent("snyvi:chime", { detail: on }));
  toast(on ? "Chime on" : "Chime off", { sub: on ? "two soft notes when something waits on you" : "what waits on you still rises, without a sound" });
}
function entries(ctx, el, byKey = false) {
  const { capability } = ctx, copyIt = (text, what) => ({ label: what, run: at => ctx.copied(text, at) });
  const files = body => ({ label: "Open in file manager", run: () => reveal(ctx, body) });
  // Back or forward, held or right-clicked: where this window has been.
  if (el.matches(".nv-b")) return { head: "Where you've been", items: ctx.navList() };
  // A section's head, on either side: where they are arranged.
  if (el.matches(".sec-head")) return { head: el.querySelector(".sec-nm")?.textContent || "Sidebars", items: [
    ...widgetItems(ctx, el.closest("section.wg")),
    { label: "Arrange sidebars…", moves: 1, run: () => ctx.showSidebars(true) },
    ...removeItem(ctx, el.closest("section.wg")),
  ] };
  // snyvi's own mark: the one setting that is about snyvi itself.
  if (el.matches(".brand-mark")) return { head: "snyvi", items: [
    { label: "Check for updates", run: at => ctx.checkUpdates(at) },
    { label: document.documentElement.dataset.mascot === "quiet" ? "Lively mascot" : "Quiet mascot", run: () => ctx.toggleQuiet() },
    { label: chimeOn() ? "Silence the chime" : "Chime when something waits on you", run: () => chimeFlip(ctx.toast) },
  ] };
  // A folder on a folder's page (#214).
  if (el.matches(".b-dir > details > summary")) {
    const f = ctx.folderOf(el);
    if (!f) return null;
    const here = ctx.state.desks ? ctx.state.desks.desks.filter(d => d.root === f.abs) : [];
    return { head: f.abs.split("/").pop() || f.abs, items: [
      capability && { label: "New desk here", run: () => make(ctx, f, false, true) },
      ...(capability ? here.map(d => ({ label: `Show desk ${d.name}`, moves: 1, run: () => ctx.show(d.id, true) })) : []),
      capability && RULE,
      files({ root: f.root, path: f.path }), copyIt(f.abs, "Copy path"),
    ] };
  }
  if (el.matches("a[data-browse]")) {
    const root = el.dataset.browse, path = el.dataset.path || "", r = ctx.state.browse.find(x => x.id === root), abs = r ? r.path + (path ? "/" + path : "") : "";
    return { head: path.split("/").pop() || abs, items: [
      { label: "Open", moves: 1, run: () => ctx.browse(root, path, true) }, RULE,
      files({ root, path }), abs && copyIt(abs, "Copy path"),
    ] };
  }
  if (el.matches("[data-ibf]")) return shows(ctx);
  if (el.matches("[data-only]")) return projectMenu(ctx, el, { capability, files, copyIt });
  if (el.matches("a[data-id]")) {
    const id = el.dataset.id, d = docById(ctx, id);
    // Under a friend's own row, the path is their file's name and no file
    // here: no Copy path, no file manager.
    const pid = +el.querySelector("[data-only]")?.dataset.only, theirs = !!ctx.state.tree.find(x => x.id === pid)?.friend || d?.origin === "peer";
    const path = d && (d.local_path || (!theirs && d.source_path));
    // On a friend's document the one friend there is sent it (D3).
    const friends = friendsOf(ctx) >= (theirs ? 2 : 1);
    return { head: d ? d.title : el.querySelector(".title")?.textContent || "Document", items: [
      { label: "Open", moves: 1, run: () => ctx.open(id) },
      { label: d && d.pinned ? "Unpin" : "Pin", key: "p", run: at => pin(ctx, id, at) },
      // A friend's document: onto a desk, then into that desk's folder.
      theirs && capability && ctx.peerCtx && (d?.desk
        ? { label: "Save into the folder", run: () => ctx.peerCtx.peer().then(m => m.save(ctx.peerCtx, id), () => ctx.toast("Could not save it")) }
        : { label: "Keep on a desk…", run: () => ctx.peerCtx.peer().then(m => m.keepOn(ctx.peerCtx, [id], d ? d.title : ""), () => ctx.toast("Could not open that")) }),
      // To a friend's snyvi (docs/PEER.md): offered once there is a friend.
      ctx.peerCtx && friends && { label: "Send to a friend…", run: () => ctx.peerCtx.peer().then(m => m.send(ctx.peerCtx, id, d ? d.title : ""), () => ctx.toast("Could not open Send to…")) }, RULE,
      path && copyIt(path, "Copy path"), copyIt(`${location.origin}/d/${id}`, "Copy link"),
      !theirs && files({ doc: id }), RULE,
      { label: "Remove", key: "Del", danger: true, run: () => remove(ctx, id, el) },
    ] };
  }
  // The path pill's desk part (ui/desk/36-path.js), and Home's own pill.
  if (el.matches('.dk-path [data-path="desk"], [data-path="home-desks"]')) return capability ? pathEntries(ctx, el) : null;
  // A desk's row in the sidebar, and the ⋯ at the end of the desk's own
  // head (with the keys and the public page since 1.70, head A): one menu, less Show on the desk that is already the page, with
  // what the head's desk can do besides -- start what is stopped, and full view.
  if (el.matches("a[data-desk], [data-desk-menu]")) {
    const here = el.matches("[data-desk-menu]"), dk = here && ctx.desk;
    const id = +(el.dataset.desk || el.dataset.deskMenu), d = ctx.state.desks && ctx.state.desks.desks.find(x => x.id === id);
    if (!d || !capability) return null;
    // 1.68: the views are the head's switcher again (plan d2db60758c), and
    // a board is made, renamed and removed in its list: ⋯ is the desk's own.
    // Which view is up still decides Full view.
    const vs = (dk && dk.viewsHere && dk.viewsHere()) || [];
    return { head: d.name, items: [
      !here && { label: "Show", run: () => ctx.show(id, true) },
      // On the desk shown, its own: in the tab on screen, which says why when
      // that tab is full (#217); a desk elsewhere, the tab it reopens on.
      (dk ? dk.newHere : d.panes.filter(p => p.slot <= ctx.state.desks.per_desk).length < ctx.state.desks.per_desk) && { label: "New panel", key: here ? ctx.keyHint("ctrl+alt+n") : "", run: () => dk ? dk.newHere() : newPanel(ctx, id) },
      dk && d.panes.some(p => !(p.status && p.status.running)) && { label: "Start all", run: () => dk.startAll() },
      dk && d.panes.length && (!vs.length || vs[0].on) && { label: dk.isFull() ? "Back to the grid" : "Full view", key: ctx.keyHint("ctrl+alt+z"), run: () => dk.zoomOn() },
      { label: "Rename…", key: here ? "" : "F2", moves: 1, run: () => dk ? dk.renameHere() : rename(ctx, el, "desk", id) },
      dk && { label: "Keys and account…", about: document.querySelector("#doc .dk-keys-b")?.dataset.tip || "what this desk's panels start with", run: () => dk.keysHere() }, dk && dk.viewHere && { label: "Public page…", about: "a page to show people what this is", run: () => dk.viewHere("page") },
      // 1.69: both sides away, and back as they were (ui/desk/34-rest.js).
      dk && dk.restHere && { label: document.documentElement.dataset.rest ? "Wake the desk" : "Rest the desk", key: ctx.keyHint("ctrl+alt+s"), about: "both sides away, the panels the window", run: () => dk.restHere() },
      // 1.69: Next up is not drawn until it has a goal or a note; this is
      // the goal's way in (ui/desk/31-line.js).
      dk && dk.goalHere && { label: dk.goalSet() ? "Change the goal…" : "Set a goal…", about: "one line: what this desk is for", run: () => dk.goalHere() },
      // 1.57: more panels on this desk, in its folder (#217): the head's + too.
      dk && dk.newTab && { label: "New tab", run: () => dk.newTab() },
      // 1.67: what a ✕ took from view here, after its six-second Undo.
      dk && dk.closedHere && { label: "Recently closed…", about: "panels, tabs and boards, to bring back", run: () => dk.closedHere() },
      // Focus follows the pointer left this menu for the foot strip (1.43):
      // it is the whole app's, and here it read as this desk's alone.
      RULE,
      // Where it is in the list; what cannot move it is not offered.
      ...(here ? [] : moves(ctx, id, byKey)),
      files({ desk: id }), copyIt(d.root, "Copy path"), (ctx.state.desks.orgs || []).length > 1 && { label: "Move to organization…", about: "it says what that hands over first", run: () => orgSheet(ctx, "move", d) }, RULE,
      // Not red: red reads as delete, and a closed desk comes back (1.56, audit B9).
      { label: "Close desk", sure: ends(ctx, id), run: () => dropDesk(ctx, id) },
    ] };
  }
  // `+ New desk`, wherever it is -- the Desks head, the empty Desks row, the
  // Desks page -- asks where before it makes anything: a desk is for a
  // project, and one in the home folder is the exception, so it is last.
  if (el.matches("[data-newdesk]:not(.b-new), [data-a=make]")) {
    if (!capability) return null;
    const places = recent(ctx), list = everyPlace ? places : places.slice(0, FEW);
    everyPlace = false;
    return { head: "New desk in…", items: [
      ...list.map(f => ({ label: f.name, hint: f.hint, moves: 1, run: () => make(ctx, f) })),
      // The rest, in the same menu where it stands: More draws it again
      // with all of them, and the first one it adds has the focus.
      list.length < places.length && { label: `More folders… (${places.length - FEW})`, moves: 1, run: () => { everyPlace = true; reopen(ctx, FEW); } },
      places.length && RULE,
      { label: "Another folder…", run: () => pick(ctx, true) },
      { label: "A shell in your home folder", moves: 1, run: () => make(ctx, null) },
    ] };
  }
  return ctx.desk && ctx.desk.actions ? ctx.desk.actions(el) : null;
}

/** The organization's name at the head of the left side (1.77): every
 *  organization with what waits in it, and the ways to make and name one. */
function orgEntries(ctx) {
  const os = ctx.state.desks?.orgs || [], now = ctx.orgNow();
  const open = o => ctx.state.desks.desks.filter(d => o.desks.includes(d.id)).length;
  return { head: "Organizations", items: [
    ...os.map(o => ({ label: o.name, hint: [`${open(o)} ${open(o) === 1 ? "desk" : "desks"}`, o.waiting ? `${o.waiting} yours` : ""].filter(Boolean).join(" · "), on: !!now && o.id === now.id, moves: 1, run: () => ctx.showOrg("today", o.id) })),
    RULE,
    { label: "New organization…", about: "a name above some of your desks", run: () => orgSheet(ctx, "new") },
    now && { label: now.personal ? "Name Personal…" : `Rename ${now.name}…`, about: now.personal ? "named, it keeps records its desks share" : "", run: () => orgSheet(ctx, "name", now) },
    // Only an empty one goes, closed desks counted: the daemon says why not.
    now && !now.personal && !now.desks.length && { label: `Remove ${now.name}`, sure: "Its records stay on disk, in its folder.", run: async () => {
      try { await ctx.api(`/api/orgs/${now.id}/remove`, {}); await ctx.load(); ctx.showOrg("today"); } catch (e) { ctx.toast("Could not remove it", { sub: e }); }
    } },
  ] };
}

/** How many places New desk in… lists before More folders…: a menu that fits
 *  under its button, and the projects of this week. */
const FEW = 6;
/** Set by More folders…, for the one menu it draws again. */
let everyPlace = false;
/** Where a new desk could go, the most recently active first -- a project by
 *  its newest document, a folder by when it was opened -- and, on a name two
 *  of them share, the folder each is in, so three `reel`s are three places. */
function recent(ctx) {
  const { tree, browse, desks } = ctx.state;
  const when = f => f.project != null ? tree.find(p => p.id === f.project)?.latest || 0 : browse.find(r => r.id === f.root)?.opened_at || 0;
  const out = ctx.places().map(f => ({ ...f, at: when(f) })).sort((a, b) => b.at - a.at);
  // Paths as `/`-separated, without a trailing one, Windows' too.
  const slash = p => (p || "").replace(/\\/g, "/").replace(/(.)\/+$/, "$1");
  const home = slash(desks && desks.home), seen = {};
  for (const f of out) seen[f.name] = (seen[f.name] || 0) + 1;
  for (const f of out) if (seen[f.name] > 1) {
    // The folder it is in, home-relative, its last two names at most.
    const up = slash(f.abs).split("/").slice(0, -1).join("/");
    const rel = home && up === home ? "~" : home && up.startsWith(home + "/") ? up.slice(home.length + 1) : up;
    f.hint = rel.split("/").slice(-2).join("/");
  }
  return out;
}

/** The desks in the reader's order: `ids`, top first, drawn at once and then
 *  sent. A no puts the list back as it was, and the row that moved says so. */
async function order(ctx, ids, moved, byKey) {
  const ds = ctx.state.desks;
  if (!ds) return;
  const was = ds.desks, by = new Map(was.map(d => [d.id, d]));
  if (ids.join() === was.map(d => d.id).join() || ids.some(id => !by.has(id))) return;
  ds.desks = ids.map(id => by.get(id));
  ctx.drawDesks();
  if (byKey) ctx.focusDesk(moved);
  try { await ctx.api("/api/desks/order", { ids }); }
  catch (e) { ds.desks = was; ctx.deskSaid(moved, "Couldn't move it", e); if (byKey) ctx.focusDesk(moved); }
}

/** Allow a widget file to run, from its seat: the window's capability,
 *  which a tab has not. Its next run, a moment later, fills the seat. */
export async function allowWidget(ctx, b) {
  b.disabled = true;
  try { await ctx.api(`/api/widgets/${b.dataset.wallow}/allow`, { owner: ownerOf(b.closest("section.wg")) }); b.textContent = "Allowed"; }
  catch (e) {
    b.disabled = false;
    // Said in the seat's own line, where the click was: a tab's missing
    // capability, or the daemon's reason (a folder gone, a bad file).
    const line = b.parentElement?.querySelector("span");
    const why = e?.status === 403 ? "Allow works in the snyvi window, not a tab" : `Not allowed: ${e?.message || e}`;
    if (line) { line.textContent = why; line.dataset.tip = why; } else ctx.toast(why);
  }
}
/** A seat's own buttons: Try again on one that stopped, Turn off here,
 *  Tell the agent on one that failed (#112), Undo on one just removed.
 *  Said in the seat, where the click was. */
export async function seatAct(ctx, b) {
  // A gallery's tile: its viewer, fetched on the first one.
  // Its ?v= is this chunk's own, so the two are of one build.
  if (b.dataset.gal) return (await import(`/assets/gallery.js${new URL(import.meta.url).search}`)).show(ctx, b);
  const name = b.dataset.wretry || b.dataset.wnot || b.dataset.wtell || b.dataset.wundo, desk = +b.dataset.wd, owner = ownerOf(b.closest("section.wg"));
  b.disabled = true;
  if (b.dataset.wundo) {
    try { await ctx.api(`/api/widgets/${name}/restore`, { desk, owner: +b.dataset.wown, from: b.dataset.wfrom || "" }); ctx.desk?.widgetBack?.(name, +b.dataset.wown !== 0); }
    catch (e) { b.disabled = false; ctx.toast(`Could not bring ${name} back`, { sub: e }); }
    return;
  }
  try {
    if (b.dataset.wtell) {
      const j = await ctx.api(`/api/widgets/${name}/tell`, { desk });
      b.textContent = j.told ? "Told · on its next prompt" : "No agent proposed it";
      return;
    }
    if (b.dataset.wretry) await ctx.api(`/api/widgets/${name}/retry`, { desk, owner });
    else await ctx.api(`/api/widgets/${name}/prefs`, { not_desk: desk, owner });
    b.textContent = b.dataset.wretry ? "Running…" : "Turned off";
  } catch (e) { b.disabled = false; b.textContent = "Could not · again"; b.dataset.tip = e?.message || ""; }
}
/** A cut body or line opened where it is, or closed again. */
export function seatOpen(ctx, x) {
  const o = x.classList.toggle("open"), b = x.lastElementChild;
  if (b?.matches(".wg-more")) { b.ariaExpanded = o; b.textContent = o ? "less" : "more"; }
}

/** Desk `id` one place up (-1) or down (1), or to the top ("top"): its menu
 *  and ⌥↑ ⌥↓ on its row. */
export function moveDesk(ctx, id, by, byKey = false) {
  const ids = (ctx.state.desks ? ctx.state.desks.desks : []).map(d => d.id), i = ids.indexOf(id);
  const to = by === "top" ? 0 : Math.max(0, Math.min(ids.length - 1, i + by));
  if (i < 0 || to === i) return;
  ids.splice(i, 1); ids.splice(to, 0, id);
  return order(ctx, ids, id, byKey);
}

/** A project's name, on a document's row in the Inbox or in its find box
 *  while the list shows it alone (#206): the project's own menu. */
function projectMenu(ctx, el, { capability, files, copyIt }) {
  const pid = +el.dataset.only, p = ctx.state.tree.find(x => x.id === pid);
  if (!p) return null;
  // A friend's own row is no folder: nothing to make a desk on, to copy or
  // to show in the file manager (docs/PEER.md).
  if (p.friend) return friendRow(ctx, el, pid, p, capability);
  const here = capability && p.root && ctx.state.desks ? ctx.state.desks.desks.filter(d => d.root === p.root) : [];
  return { head: p.name, items: [
    ctx.see.proj !== String(pid) && { label: "Show only this project", run: () => ctx.seeInbox({ proj: String(pid) }) },
    capability && p.root && { label: "New desk here", run: () => make(ctx, { project: pid, name: p.name }, false, true) },
    ...here.map(d => ({ label: `Show desk ${d.name}`, moves: 1, run: () => ctx.show(d.id, true) })),
    { label: "Rename…", moves: 1, run: () => rename(ctx, el, "project", pid) }, RULE,
    files({ project: pid }), p.root && copyIt(p.root, "Copy path"), RULE,
    { label: "Hide from the Inbox", danger: true, run: () => ctx.putAway(pid) },
  ] };
}

/** The Inbox's filter (#206): what waits or everything, and one project or
 *  every one -- newest first, with how many documents each holds -- the ones
 *  in use ticked. A hidden project is still here: picking it shows it. */
const shows = ctx => {
  const s = ctx.see, ps = ctx.state.tree.filter(p => p.docs), n = {};
  for (const p of ps) n[p.name] = (n[p.name] || 0) + 1;
  // Two projects of one name (a worktree, a folder in a folder) say where
  // each is, as New desk in… does: the last two folders of its path.
  const where = p => n[p.name] > 1 && p.root ? ` · ${p.root.replace(/\\/g, "/").split("/").filter(Boolean).slice(-2, -1)[0] || ""}` : "";
  return { head: "Show", items: [
    { label: "Waiting", hint: ctx.state.waiting ? String(ctx.state.waiting) : "", on: s.wait, run: () => ctx.seeInbox({ wait: true }) },
    { label: "Everything", on: !s.wait, run: () => ctx.seeInbox({ wait: false }) }, RULE,
    { label: "Every project", on: !s.proj, run: () => ctx.seeInbox({ proj: "" }) },
    ...ps.map(p => ({ label: p.name, hint: (ctx.away.has(String(p.id)) ? "hidden" : String(p.docs)) + where(p), on: s.proj === String(p.id), run: () => ctx.seeInbox({ proj: String(p.id) }) })),
  ] };
};

/** A desk row's menu entries for its place in the list: the reader's own
 *  order is the only one (#230 took the sort away, 1.60.1). */
function moves(ctx, id, byKey) {
  const ids = ctx.state.desks.desks.map(d => d.id), i = ids.indexOf(id), last = ids.length - 1;
  return [
    i > 1 && { label: "Move to top", run: () => moveDesk(ctx, id, "top", byKey) },
    i > 0 && { label: "Move up", key: ctx.keyHint("alt+↑"), run: () => moveDesk(ctx, id, -1, byKey) },
    i < last && { label: "Move down", key: ctx.keyHint("alt+↓"), run: () => moveDesk(ctx, id, 1, byKey) },
    ids.length > 1 && RULE,
  ];
}

/** A desk's row, dragged to another place. The rows stay where they are
 *  while it moves -- nothing shifts under the pointer -- and a line says
 *  where it will land; the list changes once, on the drop. Esc puts it back,
 *  and a press that never travelled is the click it was. */
export function dragDesk(ctx, a, e) {
  const rows = [...a.closest(".t-desks").querySelectorAll(".t-desk > a[data-desk]")];
  if (rows.length < 2 || e.button !== 0) return;
  const id = +a.dataset.desk, x0 = e.clientX, y0 = e.clientY;
  let line = null, at = -1;
  const move = ev => {
    if (!line) {
      if (Math.hypot(ev.clientX - x0, ev.clientY - y0) < 6) return;
      line = document.createElement("div");
      line.className = "t-drop";
      document.body.append(line);
      a.classList.add("dragging");
      document.documentElement.classList.add("desk-drag");
    }
    // The gap nearest the pointer: before the first row whose middle is below it.
    at = rows.findIndex(r => { const b = r.getBoundingClientRect(); return ev.clientY < b.top + b.height / 2; });
    if (at < 0) at = rows.length;
    const b = rows[Math.min(at, rows.length - 1)].getBoundingClientRect();
    line.style.cssText = `left:${b.left}px;width:${b.width}px;top:${(at < rows.length ? b.top : b.bottom) - 1}px`;
  };
  const end = go => {
    removeEventListener("pointermove", move);
    removeEventListener("pointerup", up);
    removeEventListener("pointercancel", off);
    removeEventListener("keydown", key, true);
    if (!line) return;
    line.remove();
    a.classList.remove("dragging");
    document.documentElement.classList.remove("desk-drag");
    // The click that ends a drag is not a click on the row.
    const eat = c => { c.preventDefault(); c.stopPropagation(); };
    addEventListener("click", eat, { capture: true, once: true });
    setTimeout(() => removeEventListener("click", eat, true), 0);
    if (!go) return;
    const ids = rows.map(r => +r.dataset.desk), from = ids.indexOf(id);
    ids.splice(from, 1);
    ids.splice(at > from ? at - 1 : at, 0, id);
    order(ctx, ids, id, false);
  };
  const up = () => end(true), off = () => end(false);
  const key = k => { if (k.key === "Escape" && line) { k.preventDefault(); k.stopPropagation(); end(false); } };
  addEventListener("pointermove", move);
  addEventListener("pointerup", up);
  addEventListener("pointercancel", off);
  addEventListener("keydown", key, true);
}

/** The menu for `el`, at a point -- the pointer's, or the element's corner
 *  when a key asked. Returns false when `el` has nothing to offer, so the
 *  caller can leave the browser's own menu alone. */
export function open(ctx, el, x, y, byKey = false) {
  // 1.77: the organization's name is its own list (`orgEntries`).
  const m = el.matches("[data-orgs]") ? ctx.capability && orgEntries(ctx) : entries(ctx, el, byKey);
  // Rules only between two entries: none leading, trailing or doubled.
  const items = m ? m.items.filter(Boolean).filter((e, i, a) => e !== RULE || (i > 0 && a[i - 1] !== RULE && a.slice(i + 1).some(x => x !== RULE))) : [];
  if (!items.some(e => e !== RULE)) return false;
  if (!menu) install(ctx);
  shown = items;
  // Where the focus goes back to when the menu goes: what had it, for a
  // key; for a pointer, the row that was right-clicked (or the nearest
  // thing in it that takes focus), so a keyboard picks up where it was.
  opener = byKey ? document.activeElement : el.closest("a[href], button, summary, [tabindex]") || el;
  if (asked && asked.el !== el) expanded(asked.el, false);
  asked = { el, x, y, byKey, opener };
  // A button that opens this menu says so while it is open: its tip then
  // stays away instead of lying over the menu's head (views audit V7).
  expanded(el, true);
  menu.style.maxHeight = "";
  menu.innerHTML = `<div class="ctx-head">${ctx.esc(m.head)}</div>` + items.map((e, i) => e === RULE ? `<hr role="separator">`
    // A few entries of one kind under a name: what they are, said once.
    : e.section ? `<div class="ctx-sec" role="presentation">${ctx.esc(e.section)}</div>`
    // `on`, where there is one: a choice of several, the one in use ticked.
    : `<button type="button" role="${e.on == null ? "menuitem" : `menuitemradio" aria-checked="${e.on}`}" data-i="${i}"${e.danger ? ' class="danger"' : ""}><span>${ctx.esc(e.label)}</span>${e.hint ? `<small>${ctx.esc(e.hint)}</small>` : ""}${e.key || e.on ? `<kbd>${ctx.esc(e.on ? "✓" : e.key)}</kbd>` : ""}${e.about ? `<i class="ctx-about">${ctx.esc(e.about)}</i>` : ""}</button>`).join("");
  menu.hidden = false;
  // Below the point when it fits, above it when it does not, and scrolled
  // when the window is shorter than the menu.
  const w = menu.offsetWidth, h = menu.offsetHeight;
  menu.style.left = Math.max(4, Math.min(x, innerWidth - w - 8)) + "px";
  menu.style.top = (y + h <= innerHeight - 8 ? y : Math.max(4, y - h)) + "px";
  menu.querySelector("button").focus({ preventScroll: true });
  return true;
}

/** `aria-expanded` on the opener, when it is a button that has a popup. */
function expanded(el, on) {
  const b = el && el.closest && el.closest("[aria-haspopup]");
  if (b) b.setAttribute("aria-expanded", String(on));
}

/** The entries the menu on screen was drawn from, and the element that had
 *  the focus when a key opened it -- where Escape puts the focus back. */
let shown = [], opener = null;
/** What the menu on screen was opened for, and where: `reopen`'s to draw again. */
let asked = null;

/** The menu on screen drawn again for what it was opened on, longer, without
 *  moving: its top stays where it was and what does not fit below scrolls
 *  in it. The focus goes to entry `at`, the first one it gained. */
function reopen(ctx, at) {
  const was = asked, top = menu.style.top;
  if (!was || !open(ctx, was.el, was.x, was.y, was.byKey)) return;
  opener = was.opener; asked.opener = was.opener;
  menu.style.top = top;
  menu.style.maxHeight = `${innerHeight - 8 - parseFloat(top)}px`;
  const b = menu.querySelector(`[data-i="${at}"]`);
  if (b) { b.focus({ preventScroll: true }); b.scrollIntoView({ block: "nearest" }); }
}

const close = (back = false) => {
  if (!menu || menu.hidden) return;
  menu.hidden = true; shown = [];
  if (asked) expanded(asked.el, false);
  if (back && opener && opener.isConnected) opener.focus({ preventScroll: true });
  opener = null;
};

/** The element and its listeners, once. The `contextmenu` that brings us here
 *  stays in app.js -- something has to be listening before this file is
 *  fetched -- and everything that acts on an open menu is hung here. */
/** The menu's look, with the menu: a page that never right-clicks never
 *  pays for it (bench/bytes.mjs). Theme tokens only, so every theme has it. */
const CSS = `
/* The folded sidebar's popover: it only ever opens through pop() below. */
#pop { position: fixed; left: 50px; top: 8px; z-index: var(--z-pop); width: var(--side-w); max-height: calc(100vh - 16px); overflow: auto; overscroll-behavior: contain;
  padding: 2px 8px 8px; background: var(--bg-raise); border: 1px solid var(--rule); border-radius: var(--r-sm); box-shadow: var(--shadow);
  animation: sheet-l var(--dur-quick) var(--ease-out); }
#pop > :first-child .sec-head { margin-top: 4px; }
/* Lately is read, not navigated: it opens wider than the sections, as On
   you's tray does once it is opened, so a title is one line more often than
   two; and shorter than the window, so the page shows above it and its end
   is a row or a fold, never a row the window's edge cut through. */
#pop:has(> #lately-nav) { width: 360px; max-height: min(70vh, 560px, calc(100vh - var(--foot-h) - 20px)); padding: 0 0 6px; }
@media (max-width: 760px) { #pop { inset: 0 auto 0 44px; top: 0 !important; width: min(88vw, var(--side-w)); max-height: none; border-radius: 0; border-width: 0 1px 0 0; } #pop:has(> #lately-nav) { width: min(88vw, 360px); max-height: none; } }
#ctx { position: fixed; z-index: var(--z-pop); min-width: 200px; max-width: 320px; max-height: calc(100vh - 16px); overflow-y: auto; padding: 4px; background: var(--bg-raise); border: 1px solid var(--rule); border-radius: var(--r-sm); box-shadow: var(--shadow); font-size: var(--fs-ui); transform-origin: 0 0; animation: ctx-in var(--dur-instant) ease-out; }
@keyframes ctx-in { from { opacity: 0; transform: scale(.97); } }
@media (prefers-reduced-motion: reduce) { #ctx { animation: none; } }
/* What the menu acts on, named at its top: a right-click in a busy grid
   says which panel it meant. */
#ctx .ctx-head { padding: 4px 10px 5px; font-size: var(--fs-small); color: var(--fg-3); white-space: nowrap; overflow: hidden; text-overflow: ellipsis; border-bottom: 1px solid var(--rule); margin-bottom: 4px; }
#ctx button { display: flex; align-items: baseline; gap: 16px; width: 100%; text-align: left; padding: 5px 10px; border-radius: var(--r-sm); color: var(--fg-2); }
#ctx button > span { flex: 1; min-width: 0; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
/* Where a place is, when its name alone does not say: dim, and the first
   to give way when the row is narrow. */
#ctx button small { flex: 0 1 auto; min-width: 0; max-width: 50%; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; font-size: var(--fs-small); color: var(--fg-3); }
#ctx button kbd { flex: none; min-width: 0; color: var(--fg-3); background: none; border: 0; padding: 0; }
#ctx button:hover { background: var(--rule); }
#ctx button:focus { background: var(--accent-bg); color: var(--accent); outline: none; }
#ctx button.danger { color: var(--danger); }
#ctx button.danger:hover, #ctx button.danger:focus, #ctx button[data-armed] { background: color-mix(in srgb, var(--danger) 12%, transparent); color: var(--danger); }
#ctx .ctx-sec { padding: 4px 10px 2px; font-size: var(--fs-small); font-weight: 600; color: var(--fg-3); }
/* The line on what an entry is: its own row under the label, the key kept on the first. */
#ctx button:has(.ctx-about) { flex-wrap: wrap; row-gap: 1px; }
#ctx button .ctx-about { order: 2; flex: 1 0 100%; font-style: normal; font-size: var(--fs-small); color: var(--fg-3); white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
#ctx button:focus .ctx-about { color: inherit; opacity: .75; }
#ctx hr { border: 0; border-top: 1px solid var(--rule); margin: 4px 2px; }
/* Another project…'s sheet: over the page, which keeps running under it. */
#another { position: fixed; inset: 0; z-index: var(--z-dialog); display: grid; place-items: start center; padding-top: 12vh; background: var(--scrim); }
#another .an-box { width: min(92vw, 480px); box-sizing: border-box; padding: 20px 22px 18px; background: var(--bg-raise); border: 1px solid var(--rule); border-radius: var(--r-md, var(--r-sm)); box-shadow: var(--shadow); outline: none;
  animation: ctx-in var(--dur-quick) var(--ease-out); }
#another h2 { margin: 0 0 16px; font-size: var(--fs-h3); }
#another .an-row { margin: 0 0 16px; }
#another .an-l { display: block; margin: 0 0 6px; font-size: var(--fs-ui); font-weight: 600; }
#another .an-l i { font-style: normal; font-weight: 400; color: var(--fg-3); }
#another .an-where { display: flex; align-items: center; flex-wrap: wrap; gap: 8px 12px; min-height: 32px; }
#another .an-path { font-family: var(--mono); font-size: var(--fs-small); font-weight: 500; }
#another .an-had, #another .an-under { font-size: var(--fs-small); color: var(--fg-3); }
#another input { width: 100%; box-sizing: border-box; font: inherit; color: var(--fg); background: var(--bg); border: 1px solid var(--rule-2); border-radius: var(--r-sm); padding: 7px 10px; }
#another input[type="checkbox"] { width: auto; flex: none; margin: 0; padding: 0; accent-color: var(--accent); }
#another .an-where input { width: auto; flex: 1 1 180px; }
#another .an-fine { margin: 8px 0 14px; font-size: var(--fs-small); color: var(--fg-3); }
#another .an-err { margin: 0 0 12px; font-size: var(--fs-small); color: var(--danger); }
#another .an-go { display: flex; justify-content: flex-end; align-items: center; gap: 14px; }
@media (prefers-reduced-motion: reduce) { #another .an-box { animation: none; } }
`;

/** The look goes in with whichever comes first, a menu or a popover: the
 *  rail's popover is styled here too, and a reader who folds the sidebar
 *  may never have right-clicked. */
let styled = false;
function sheet() {
  if (styled) return;
  styled = true;
  const st = document.createElement("style");
  st.textContent = CSS;
  document.head.append(st);
}

function install(ctx) {
  sheet();
  menu = document.createElement("div");
  menu.id = "ctx"; menu.hidden = true; menu.setAttribute("role", "menu");
  document.body.append(menu);
  menu.addEventListener("click", e => {
    const b = e.target.closest("[data-i]"), it = b && shown[+b.dataset.i];
    if (!it) return;
    // Ending a process asks twice, in its own place: the entry says what the
    // next click does, and goes back after three seconds.
    if (it.sure && !ctx.armed(b, { label: `${it.label}?`, sub: it.sure, text: b.firstElementChild })) return;
    // Where the item stood, taken before the menu goes: an answer that has
    // no control left to stand beside stands there (`pin`).
    const at = b.getBoundingClientRect();
    // The focus goes back where the menu came from, unless the entry moves
    // it itself -- renaming, opening, going to a desk (`moves`).
    close(!it.moves);
    Promise.resolve().then(() => it.run(at)).catch(err => ctx.toast(`Could not ${it.label.replace(/…$/, "").replace(/^./, c => c.toLowerCase())}`, { sub: err, at }));
  });
  // The item under the pointer is the one with the focus: one row lit, and
  // Enter acts on it.
  menu.addEventListener("pointermove", e => { const b = e.target.closest("button"); if (b && b !== document.activeElement) b.focus({ preventScroll: true }); });
  menu.addEventListener("keydown", e => {
    const bs = [...menu.querySelectorAll("button")], at = bs.indexOf(document.activeElement);
    const go = i => bs[(i + bs.length) % bs.length].focus();
    if (e.key === "ArrowDown") go(at + 1);
    else if (e.key === "ArrowUp") go(at - 1);
    else if (e.key === "Home") go(0);
    else if (e.key === "End") go(-1);
    else if (e.key === "Escape") close(true);
    else if (e.key === "Tab") close(true);
    else if (e.key.length === 1 && /\S/.test(e.key)) {
      // The first letter jumps to the next entry that starts with it.
      const k = e.key.toLowerCase(), n = bs.length;
      for (let j = 1; j <= n; j++) { const b = bs[(at + j) % n]; if (b.textContent.trim().toLowerCase().startsWith(k)) { b.focus(); break; } }
    } else return;
    e.preventDefault(); e.stopPropagation();
  });
  document.addEventListener("pointerdown", e => { if (!menu.hidden && !menu.contains(e.target)) close(); }, true);
  addEventListener("blur", () => close());
  addEventListener("resize", () => close());
}

/* ---------- the rail's popovers ----------
 * With the sidebar folded to its rail, each icon opens its section in #pop,
 * beside the rail: the section's own element, moved in, and moved back to
 * its place when the popover closes. Every renderer writes by id, so what
 * arrives while it is open lands in the popover; #pop is inside #trees, so
 * the clicks the tree delegates still reach it. One at a time; Esc, a click
 * outside it, a link followed in it and `\` close it. app.js's until 1.7.2:
 * it is fetched on the first press of a rail icon, and a reader whose
 * sidebar is never folded never pays for it. */
const $ = s => document.querySelector(s), root = document.documentElement;
// Lately is no section of the tree: corner.js makes its element and keeps
// it, out of sight, in #trees between openings (`lately`), so it opens and
// closes as the sections do.
// The Inbox is its head, its find box and its list (#206): one popover.
const POPS = { inbox: ["#inbox-row", "#tree"], desks: ["#desk-nav"], widgets: ["#widgets-nav"], lately: ["#lately-nav"] };
/** #trees' order: the reader's (app.js `placeLeft` writes it), or index.html's. */
const home = () => ($("#trees").dataset.order || "#inbox-row #tree #desk-nav #widgets-nav").split(" ");
let popBtn = null, popWired = false;
/** Whether the last thing the reader did was a key, for the ring. */
let popKey = false;
addEventListener("keydown", () => { popKey = true; }, true);
addEventListener("pointerdown", () => { popKey = false; }, true);
export function pop(ctx, sec, btn) {
  sheet();
  const popEl = $("#pop");
  if (!popWired) wirePop(popEl);
  if (root.dataset.pop === sec) { unpop(); return; }
  unpop(false);
  root.dataset.pop = sec; popBtn = btn;
  btn.classList.add("on"); btn.setAttribute("aria-expanded", "true");
  popEl.setAttribute("aria-label", btn.getAttribute("aria-label"));
  popEl.append(...POPS[sec].map(id => $(id)));
  popEl.hidden = false;
  // Drawn while folded, the titles were cut to a column that was not there.
  if (sec === "inbox") ctx.drawTree();
  // Level with the icon, and moved only as far as it takes to stay on the
  // window, the way a toast answers a control in the rail.
  // A section opens beside the sidebar, not over its own rows. Lately, from
  // its button in the sidebar's foot, stands over that foot's corner as On
  // you's tray does over the rail's: 8 px in from the column's edge, growing
  // away from the window's edge over the panels.
  const side = root.dataset.side === "0" ? null : $("#side").getBoundingClientRect();
  const fromFoot = sec === "lately" && side && btn.closest?.(".side-foot");
  popEl.style.left = side ? Math.round(fromFoot ? side.left + 8 : side.right + 6) + "px" : "";
  // Lately's floor is the foot its button stands in: it ends 6 px above the
  // foot's rule, as On you's tray does above the rail's (audit 98b9d67a7d),
  // not down over the foot to the window's edge.
  const r = btn.getBoundingClientRect(), h = popEl.offsetHeight;
  const foot = sec === "lately" && $(".side-foot")?.getBoundingClientRect();
  const floor = foot && foot.height ? foot.top - 6 : innerHeight - 8;
  popEl.style.top = Math.round(Math.max(8, Math.min(r.top - 8, floor - h))) + "px";
  // Opened with the pointer, the focus goes in without a ring; the first
  // key brings it back (app.css .ring-quiet).
  popEl.classList.toggle("ring-quiet", !popKey);
  // Lately's head has buttons now, as On you's does; its first row is still
  // where the keys start, the newest thing that came.
  ((sec === "lately" && popEl.querySelector(".cn-list button.cn-t")) || popEl.querySelector("a[aria-current], a[href], button, summary, [tabindex]") || popEl).focus({ preventScroll: true });
}
/** Put the section back where it lives. `back` gives the focus to its icon. */
export function unpop(back = true) {
  const sec = root.dataset.pop, popEl = $("#pop"), treesEl = $("#trees");
  if (!sec) return false;
  delete root.dataset.pop;
  popEl.hidden = true;
  // Each back before the first section that follows it in #trees' order,
  // whatever else is still at home: the end is not its place.
  for (const id of POPS[sec]) {
    const order = home(), after = order.slice(order.indexOf(id) + 1).map(s => $(s)).find(el => el.parentElement === treesEl);
    treesEl.insertBefore($(id), after || popEl);
  }
  const b = popBtn; popBtn = null;
  b?.classList.remove("on"); b?.setAttribute("aria-expanded", "false");
  if (back && b?.isConnected) b.focus({ preventScroll: true });
  return true;
}
/* The contents as a sheet over a window under 1100 px (app.js
 * `toggleSheet`), fetched with this file on the first press, as the popover
 * is. It opens on the current section, which the hidden pane could not
 * scroll to, and closing it gives the focus back to what opened it. */
let sheetBack = null;
export function openSheet(ctx, which, opener) {
  if (root.dataset.sheet === which) return;
  sheetBack = opener;
  root.dataset.sheet = which;
  ctx.keepCurInView(true);
  const toc = $("#toc");
  (toc.querySelector("a.cur") || toc.querySelector("a") || $("#meta").querySelector("button, a") || $("#rail")).focus({ preventScroll: true });
}
export function closeSheet() {
  if (!root.dataset.sheet) return false;
  delete root.dataset.sheet;
  const back = sheetBack; sheetBack = null;
  if (back && back.isConnected && back !== document.body) back.focus({ preventScroll: true });
  return true;
}
function wirePop(popEl) {
  popWired = true;
  const railNav = $("#rail-nav");
  // The menu's keys: the arrows walk its rows, Home and End go to its ends,
  // a letter to the next row that starts with it. Tabbing out of it closes it.
  popEl.addEventListener("keydown", e => {
    popEl.classList.remove("ring-quiet");
    if (e.target.closest("input") || e.ctrlKey || e.metaKey || e.altKey) return;
    const bs = [...popEl.querySelectorAll("a[href], button, summary")].filter(x => x.offsetParent), at = bs.indexOf(document.activeElement), n = bs.length;
    const go = i => bs[(i + n) % n]?.focus();
    if (e.key === "ArrowDown") go(at + 1);
    else if (e.key === "ArrowUp") go(at - 1);
    else if (e.key === "Home") go(0);
    else if (e.key === "End") go(-1);
    // Letters and digits find a row; every other key -- \, Escape, ? --
    // is the page's, as it is outside the popover.
    else if (/^[a-z0-9]$/i.test(e.key)) {
      const k = e.key.toLowerCase();
      for (let j = 1; j <= n; j++) { const b = bs[(at + j) % n]; if (b.textContent.trim().toLowerCase().startsWith(k)) { b.focus(); break; } }
    } else return;
    e.preventDefault(); e.stopPropagation();
  });
  popEl.addEventListener("focusout", e => { const t = e.relatedTarget; if (t && !popEl.contains(t) && !t.closest("#ctx")) unpop(false); });
  // Following a link in it is being done with it; opening a row's fold is not.
  popEl.addEventListener("click", e => { if (e.target.closest("a[href]")) queueMicrotask(() => unpop()); });
  // The context menu is on <body>, but a row's menu is the popover's own: an
  // action there (Rename, Remove with its Undo) happens in the row, in here.
  document.addEventListener("pointerdown", e => { if (root.dataset.pop && !popEl.contains(e.target) && !railNav.contains(e.target) && !e.target.closest?.("#ctx, #btn-lately")) unpop(false); }, true);
}

/** Shut the menu from outside, which is what Escape does everywhere else on
 *  the page. A page that has never opened one has never fetched this file, so
 *  app.js asks only when it holds the module. */
export { close as shut };

/* ---------- Another project… (plan 94e0a0f735, P6, frame 3) ----------
 * Welcome's form, as a sheet over whatever is on screen: the folder (one
 * the reader chooses, or one snyvi makes under ~/Projects), the one
 * sentence the agent reads first, and Open its desk. The desk the reader
 * was on keeps running underneath, and Esc or Cancel leaves it as it was.
 * The folder comes only from the dialog or a name typed here: snyvi never
 * looks for one. A folder that has a desk already goes to that desk. */
let anOpen = null;
export function anotherSheet(ctx) {
  const { capability, toast, esc } = ctx;
  if (!capability) { toast("Desks open in the snyvi window", { sub: "a browser tab has none", face: null }); return; }
  if (anOpen) { anOpen.querySelector("input, button")?.focus(); return; }
  sheet();
  const back = document.activeElement;
  const box = Object.assign(document.createElement("div"), { id: "another" });
  box.innerHTML = `<form class="an-box" role="dialog" aria-modal="true" aria-labelledby="an-title" tabindex="-1" novalidate>` +
    `<h2 id="an-title">Another project</h2>` +
    `<div class="an-row"><span class="an-l">Its folder</span><div class="an-where" data-an-where><button type="button" class="w-btn" data-an="pick">Choose its folder…</button><button type="button" class="text" data-an="new">Start something new</button></div></div>` +
    `<label class="an-l" for="an-goal">What is it, in a sentence? <i>optional</i></label>` +
    `<input id="an-goal" name="goal" maxlength="120" autocomplete="off" placeholder="A site for the garden club, with the spring dates">` +
    `<p class="an-fine">Your agent reads this first. The desk you are on keeps running.</p>` +
    `<p class="an-err" role="alert" hidden></p>` +
    `<div class="an-go"><button type="button" class="text" data-an="cancel">Cancel</button><button type="submit" class="w-btn" disabled>Open its desk →</button></div></form>`;
  document.body.append(box);
  anOpen = box;
  const f = box.querySelector("form"), go = f.querySelector('[type="submit"]'), where = f.querySelector("[data-an-where]");
  // What the folder is: a root the dialog opened, or a name to make one.
  let root = null, had = null, name = null;
  const say = why => { const e = f.querySelector(".an-err"); e.textContent = why || ""; e.hidden = !why; };
  const ready = () => { go.disabled = !(root || (name != null && name.trim())); go.textContent = had ? `Go to ${had.name} →` : "Open its desk →"; };
  const shut = () => { box.remove(); anOpen = null; removeEventListener("keydown", onKey, true); document.removeEventListener("focusin", inside); back?.focus?.({ preventScroll: true }); };
  // Esc is the sheet's while it is up, before the desk's or the page's.
  const onKey = e => { if (e.key === "Escape" && anOpen) { e.preventDefault(); e.stopPropagation(); shut(); } };
  // A modal keeps the keyboard: Tab past either end comes back in.
  const inside = e => { if (anOpen && !box.contains(e.target)) f.querySelector("button, input")?.focus(); };
  addEventListener("keydown", onKey, true);
  document.addEventListener("focusin", inside);
  box.addEventListener("pointerdown", e => { if (e.target === box) shut(); });
  const trim = p => p && p.replace(/(.)\/+$/, "$1");
  const chose = r => {
    root = r; name = null;
    had = (ctx.state.desks?.desks || []).find(d => trim(d.root) === trim(r.path)) || null;
    where.innerHTML = `<b class="an-path">${esc(ctx.tilde ? ctx.tilde(r.path) : r.path)}</b>${had ? `<span class="an-had">has a desk already</span>` : ""}<button type="button" class="text" data-an="pick">Change…</button>`;
    ready(); (had ? go : f.querySelector("#an-goal")).focus();
  };
  f.addEventListener("click", async e => {
    const b = e.target.closest("[data-an]");
    if (!b) return;
    const a = b.dataset.an;
    say("");
    if (a === "cancel") return shut();
    if (a === "new") {
      root = had = null; name = "";
      where.innerHTML = `<input class="an-name" aria-label="What's it called?" placeholder="What's it called?" maxlength="80" spellcheck="false" autocomplete="off"><span class="an-under">in ~/Projects</span><button type="button" class="text" data-an="pick">Choose a folder instead…</button>`;
      const n = where.querySelector("input");
      n.addEventListener("input", () => { name = n.value; ready(); });
      n.focus(); ready();
      return;
    }
    if (a === "pick") {
      // The desktop's own dialog, as Choose its folder… opens everywhere.
      await window.__TAURI_INTERNALS__?.invoke("allow_foreground").catch(() => {});
      const r = await fetch("/api/browse/pick", { method: "POST", headers: { "x-snyvi-capability": capability } }).catch(() => null);
      if (!r || r.status === 204) return;
      if (r.status === 409) { alreadyOpen(ctx); return; }
      const j = await r.json().catch(() => ({}));
      if (!r.ok) { say(`Could not open a folder · ${j.error || r.status}`); return; }
      if (!ctx.state.browse.some(x => x.id === j.root.id)) ctx.state.browse = ctx.state.browse.concat(j.root);
      chose(j.root);
    }
  });
  f.addEventListener("submit", async e => {
    e.preventDefault();
    if (go.disabled) return;
    const goal = f.querySelector("#an-goal").value.trim();
    if (had) { shut(); ctx.show(had.id, true); return; }
    go.disabled = true;
    let r = root;
    if (!r) {
      try { r = (await ctx.api("/api/browse/new", { name: name.trim() })).root; }
      catch (err) { say(ctx.sayErr(err).why); go.disabled = false; return; }
    }
    await make(ctx, { root: r.id, path: "" }, { done: async id => {
      if (goal) try { await ctx.api(`/api/desks/${id}/line`, { goal }); } catch (err) { toast("Could not keep that sentence", { sub: err }); }
      shut();
      ctx.show(id, true);
    } });
    // A desk that could not be made said so in a toast; the sheet stays.
    if (anOpen) go.disabled = false;
  });
  f.querySelector('[data-an="pick"]').focus();
}

/* ---------- Organizations (1.77, plan d97a1140ca; frames you-0, in-settings) ----------
 * Three small sheets in Another project…'s clothes. `new`: a name and the
 * desks to put in it, every desk listed and none ticked: snyvi does not
 * guess which belong together. It is what the first start of 1.77 shows
 * once, and Later leaves everything in Personal. `name`: an organization's
 * name; naming Personal makes it one like any other. `move`: a desk into
 * another organization, saying what that hands over before it does. */
export function orgSheet(ctx, which, arg) {
  const { capability, toast, esc } = ctx;
  if (!capability || anOpen) return;
  sheet();
  const back = document.activeElement, st = ctx.state.desks || { desks: [], orgs: [] };
  const orgOf = id => st.orgs.find(o => o.desks.includes(id)), others = which === "move" ? st.orgs.filter(o => o !== orgOf(arg.id)) : [];
  const box = Object.assign(document.createElement("div"), { id: "another" });
  const name = v => `<label class="an-l" for="og-name">Its name</label><input id="og-name" name="name" maxlength="60" autocomplete="off" value="${esc(v)}" placeholder="OhMyDog, the studio, a client" style="width:100%;box-sizing:border-box;margin:0 0 14px">`;
  box.innerHTML = `<form class="an-box" role="dialog" aria-modal="true" aria-labelledby="an-title" tabindex="-1" novalidate>` + (
    which === "new" ? `<h2 id="an-title">New organization</h2>${name("")}<span class="an-l">Its desks <i>move any of them later, from a desk's menu</i></span><div style="max-height:38vh;overflow:auto;margin:0 0 6px">${st.desks.map(d => { const o = orgOf(d.id); return `<label style="display:flex;gap:8px;align-items:center;padding:3px 0"><input type="checkbox" name="desk" value="${d.id}"><span>${esc(d.name)}</span>${o && !o.personal ? `<small style="color:var(--fg-3)">now in ${esc(o.name)}</small>` : ""}</label>`; }).join("")}</div><p class="an-fine">An organization keeps what its desks share: people, knowledge, keys, and what agents may do. A desk's own files stay where they are.</p>`
    : which === "name" ? `<h2 id="an-title">${arg.personal ? "Name Personal" : "Rename"}</h2>${name(arg.personal ? "" : arg.name)}<p class="an-fine">${arg.personal ? "Named, it is an organization like any other: Work, People, Knowledge and Settings appear, and its agents read its records." : "Its folder and its records stay as they are."}</p>`
    : `<h2 id="an-title">Move ${esc(arg.name)}</h2><label class="an-l" for="og-to">Into</label><select id="og-to" name="to" style="width:100%;margin:0 0 14px">${others.map(o => `<option value="${o.id}">${esc(o.name)}</option>`).join("")}</select><p class="an-fine" data-og-says></p>`) +
    `<p class="an-err" role="alert" hidden></p><div class="an-go"><button type="button" class="text" data-an="cancel">${which === "new" ? "Later" : "Cancel"}</button><button type="submit" class="w-btn">${which === "new" ? "Make it" : which === "name" ? "Keep it" : "Move"}</button></div></form>`;
  document.body.append(box);
  anOpen = box;
  const f = box.querySelector("form"), go = f.querySelector('[type="submit"]');
  const say = why => { const e = f.querySelector(".an-err"); e.textContent = why || ""; e.hidden = !why; };
  const shut = () => { box.remove(); anOpen = null; removeEventListener("keydown", onKey, true); document.removeEventListener("focusin", inside); back?.focus?.({ preventScroll: true }); };
  const onKey = e => { if (e.key === "Escape" && anOpen) { e.preventDefault(); e.stopPropagation(); shut(); } };
  const inside = e => { if (anOpen && !box.contains(e.target)) f.querySelector("input, select, button")?.focus(); };
  addEventListener("keydown", onKey, true);
  document.addEventListener("focusin", inside);
  box.addEventListener("pointerdown", e => { if (e.target === box) shut(); });
  f.addEventListener("click", e => { if (e.target.closest('[data-an="cancel"]')) shut(); });
  // What a move hands over, said before the press (audit B6): the records
  // its agents will read, and the keys they can use, by name.
  const says = () => {
    const o = st.orgs.find(x => x.id === +f.elements.to.value), from = orgOf(arg.id);
    f.querySelector("[data-og-says]").textContent = !o ? "" : o.personal
      ? `Its agents stop reading ${from ? from.name : "the organization"}'s records and lose its keys. Its own files stay where they are.`
      : `Its agents will read ${o.name}'s records${o.keys.length ? ` and can use its ${o.keys.length === 1 ? "key" : `${o.keys.length} keys`} (${o.keys.join(", ")})` : ""}. Its own files stay where they are.`;
  };
  if (which === "move") { f.elements.to.addEventListener("change", says); says(); }
  f.addEventListener("submit", async e => {
    e.preventDefault();
    say(""); go.disabled = true;
    try {
      if (which === "move") { await ctx.api(`/api/orgs/${f.elements.to.value}/desks`, { desk: arg.id }); await ctx.load(); shut(); ctx.drawDesks(); return; }
      const n = f.elements.name.value.trim();
      if (!n) { say("Give it a name."); go.disabled = false; f.elements.name.focus(); return; }
      const j = which === "name" ? await ctx.api(`/api/orgs/${arg.id}`, { name: n })
        : await ctx.api("/api/orgs", { name: n, desks: [...f.querySelectorAll('[name="desk"]:checked')].map(c => +c.value) });
      await ctx.load(); shut();
      ctx.showOrg("today", j.org.id);
    } catch (err) { say(ctx.sayErr(err).why); go.disabled = false; }
  });
  f.querySelector("input, select").focus();
}
/** The ▾ from somewhere that is not its button: the list, under the button. */
export function orgList(ctx) {
  const b = document.querySelector("#desk-nav [data-orgs]");
  if (b) { const r = b.getBoundingClientRect(); open(ctx, b, r.left, r.bottom + 4, true); }
}
