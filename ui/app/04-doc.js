/* ui/app/04-doc.js: a part of app.js. build.rs joins ui/app/*.js in name order inside
 * one function scope (src/strip.rs `source`); SNYVI_UI_DIR serves the same join. */
  // ---------- preview ----------
  /** Remember the choice per file, and start a PDF in the viewer since its source is bytes.
   *  A page an agent sent (`d:`) opens as the page, since that is what it was
   *  made to be seen as; one browsed in Folders (`b:`) opens as its source,
   *  since there the reader is reading code. Either is one click from the other. */
  function setPreview(kind, url, key) {
    if (state.previewKey !== key) { state.previewKey = key; state.previewOn = kind === "pdf" || (kind === "html" && key.startsWith("d:")); }
    state.preview = kind || null;
    state.previewUrl = url || null;
    if (!state.preview) state.previewOn = false;
  }

  /** Swap the rendered body for the page itself.
   *
   *  An HTML page is sandboxed WITHOUT allow-same-origin on purpose: that pair gives
   *  it an opaque origin, so its scripts run — the preview is faithful — but cannot
   *  read snyvi's DOM, storage or API responses. Adding allow-same-origin here would
   *  hand every HTML file in a browsed folder the run of the library.
   *
   *  A PDF gets no sandbox attribute, because the browser's own viewer refuses to run
   *  inside one and shows a broken page instead. That is safe for a different reason:
   *  the bytes are served as application/pdf with nosniff, so they can only ever reach
   *  the PDF viewer, never be parsed as a page in our origin.
   *
   *  The referrer policy as a property: the same attribute, set the way
   *  the frame's own source is, and fewer bytes in first paint for the
   *  line after it. The title stays an attribute, a name for a screen reader.
   *
   *  A page shown as itself can fill the screen (#199): ui/fill.js brings
   *  the button into the bar, its key and its look, fetched here the first
   *  time and a cached module every time after. */
  function applyPreview() {
    const art = docEl.querySelector("article");
    if (!art || !state.previewOn || !state.previewUrl) return;
    const wrap = document.createElement("article");
    wrap.className = "preview";
    const frame = document.createElement("iframe");
    if (state.preview !== "pdf") frame.setAttribute("sandbox", "allow-scripts");
    frame.referrerPolicy = "no-referrer";
    frame.setAttribute("title", "Preview");
    frame.src = state.previewUrl;
    wrap.append(frame);
    art.replaceWith(wrap);
    chunk("fill");
  }

  function togglePreview() {
    if (!state.preview) return;
    state.previewOn = !state.previewOn;
    if (state.doc) showDoc(state.doc.id, false);
    else if (browsing()) showBrowse(state.browseRoot.id, state.browsePath, false);
  }

  // ---------- documents ----------
  /** The body was replaced by a navigation: let it arrive. Restarted from the
   *  beginning each time, since the class is already there after the first. */
  /*  Played through the page's own animation API rather than by taking a
   *  class off and putting it back, which needs `offsetWidth` read in between:
   *  that read laid the whole new document out before the click could paint --
   *  220 ms of a 300 ms open on a long plan. */
  let swapAnim = null;
  const still = matchMedia("(prefers-reduced-motion: reduce)");
  /** A page coming in: opening documents is done a hundred times a day, so
   *  it is an 80 ms fade and no movement, and nothing at all when a key did
   *  it -- the keyboard's result is simply there (docs/DESIGN.md §7.2). */
  function swapIn() {
    swapAnim?.cancel();
    const byKey = keyAt > (press?.t ?? -1e9);
    swapAnim = still.matches || byKey ? null : docEl.animate([{ opacity: 0 }, { opacity: 1 }], { duration: 80, easing: "ease-out" });
  }

  /* The cache is bounded in bytes rather than in entries, the way mmd.js
   * bounds its diagrams: forty entries was forty documents of any size, and a
   * tab left open all day over long files is the tab this project promises
   * stays small. Summed at each fetch rather than kept, since a dozen places
   * drop an entry; the oldest go first, and never the one just fetched.
 * Two million characters of rendered html (memory audit 2026-12-13: eight
 * was up to 16 MB of strings, filled by a pointer resting on rows; a
 * document fetched again is a request to this machine). */
  async function fetchDoc(id) {
    if (state.cache.has(id)) return state.cache.get(id);
    const r = await fetch(`/api/docs/${id}`);
    if (!r.ok) throw new Error(`HTTP ${r.status}`);
    const j = await r.json();
    state.cache.set(id, j);
    let n = 0;
    for (const v of state.cache.values()) n += v.html?.length || 0;
    for (const [k, v] of state.cache) {
      if (n <= 2 << 20 || k === id) break;
      state.cache.delete(k);
      n -= v.html?.length || 0;
    }
    return j;
  }

  /** What the sidebar already knows about a document, kept by id so a click can
   *  draw its head before the document itself is here. Every row that names a
   *  document records it, which is every path an open comes from except a link
   *  typed in cold -- and that one has nothing to draw from anyway. */
  const knownDocs = new Map();
  function noteKnown(d) {
    if (d?.id && !knownDocs.has(d.id)) knownDocs.set(d.id, { title: d.title, kind: d.kind, received_at: d.received_at });
    return d;
  }

  /** The click's answer, on screen in the same frame as the click.
   *
   *  An open used to put nothing at all on the page until the whole document
   *  had been fetched and parsed -- 1.5 MB of HTML for a 6,000-line file --
   *  so the gesture a reader makes most had no answer for as long as that
   *  took, and a long file read as a frozen window. The head is real: the
   *  title comes from the row that was clicked, and the document's own head
   *  replaces it with the same words. Under it are bars where the text will
   *  be, and they are invisible for the first fifth of a second (`--sk-wait`
   *  in app.css): an open that lands at once never shows a skeleton at all,
   *  and one that does not says so before a reader can wonder. */
  function pending(id, fromHistory) {
    const k = knownDocs.get(id);
    docEl.innerHTML =
      `<header class="doc-head">${k ? `<h1 class="doc-title">${esc(k.title)}</h1>` : `<h1 class="doc-title sk"><span class="sk-bar" style="width:52%"></span></h1>`}` +
      `<p class="doc-sub sk"><span class="sk-bar" style="width:${k ? "34%" : "44%"}"></span></p></header>` +
      `<article class="prose sk-body" aria-busy="true">` +
      SK_WIDTHS.map(w => w ? `<span class="sk-bar" style="width:${w}%"></span>` : `<span class="sk-gap"></span>`).join("") +
      `</article>`;
    if (k) document.title = k.title;
    // The row answers too, rather than waiting for the document to arrive and
    // `afterRender` to mark it: this is four attribute writes and no redraw.
    markPending(id);
    if (!fromHistory) main.scrollTo({ top: 0, behavior: "instant" });
  }
  /* Lines of a paragraph, ragged, so the shape says "text is coming" rather
   * than "a table is coming". The last is short, as a paragraph's last line is. */
  const SK_WIDTHS = [96, 91, 97, 88, 94, 42, 0, 93, 96, 89, 95, 37];
  /** The clicked row, marked before anything is fetched. `markActive` reads
   *  `state.doc`, which is still the document being left, so this one takes an
   *  id and does the same four writes. */
  function markPending(id) {
    if (state.deskBehind != null) { markActive(); return; }   // the desk keeps its mark
    for (const a of treesEl.querySelectorAll("a.active")) { a.classList.remove("active"); a.removeAttribute("aria-current"); }
  }

  /** Which open the page is showing. A reader who clicks a second row while the
   *  first is still coming gets the second: the first's answer, whenever it
   *  arrives, is dropped rather than painted over what they asked for next. */
  let opening = 0;

  /** `over`: keep the desk behind the document. True from the desk's own
   *  list; false from the sidebar, the queue or a search, which leave the
   *  desk for the library as they always did; left out, a redraw of the
   *  document already up -- a pin, a preview, the way out of a comparison
   *  -- stays wherever it is. A redraw never pushes history and a click
   *  always does, so that is what tells them apart: the same document
   *  clicked in the sidebar is a move to the library, not a redraw. */
  async function showDoc(id, push = true, fromHistory = false, over) {
    if (over === undefined) over = !push && state.deskBehind != null && !!state.doc && state.doc.id === id;
    const back = push ? cameFrom() : null;
    const turn = ++opening;
    let j = state.cache.get(id), waited = false;
    if (!j) {
      // Only an open that has to wait draws a shell; a document already in hand
      // goes straight up, whole, with no flicker of a skeleton in between.
      waited = true;
      if (push) leave();
      behindDesk(id, over);
      state.view = "doc"; state.opening = id; state.comparing = null;
      pending(id, fromHistory);
      if (push) { history.pushState({ id, over: state.deskBehind, back }, "", `/d/${id}`); push = false; }
      overBar();
      try { j = await fetchDoc(id); } catch (e) { if (turn === opening) { state.opening = null; toast("Could not open document", { sub: e }); } return; }
      if (turn !== opening) return;
      state.opening = null;
      // The reader left while it came -- the list, Today, a desk: the late
      // answer is not put over the page they went to (2.0, found by
      // bench/open.mjs, which leaves a document for the list at once).
      if (state.view !== "doc") return;
    }
    if (push) leave();
    behindDesk(id, over);
    state.view = "doc"; state.doc = j.doc; state.previous = j.previous; state.comparing = null; state.folder = j.folder; setHistory(j.history);
    // Off the queue once the document is on screen: taking it off redraws the
    // sidebar, and the reader is waiting for the page, not the row.
    afterPaint(() => markRead(id));
    setPreview(j.preview, j.preview_url, `d:${id}`);
    docEl.innerHTML = j.html;
    // The document rising into place is the answer to a click; when a shell
    // answered that click already, the text simply fills the bars in and a
    // second fade would be the page saying the same thing twice.
    if (!waited) swapIn();
    applyPreview();
    if (j.doc.kind === "diff" && state.split) { await applySplit(); }
    document.title = j.doc.title;
    overBar();
    if (push) history.pushState({ id, over: state.deskBehind, back }, "", `/d/${id}`);
    const was = !fromHistory && !location.hash && places()[placeKey(j.doc)];
    if (fromHistory && kept("id", id)) placeAt(history.state.place);
    else if (was && !was.end && was.i >= 0) placeAt(was);
    else main.scrollTo({ top: 0, behavior: "instant" });
    afterRender();
  }

  /** Where the reader is, written into the page's history entry so that Back
   *  (or Forward) opens it there rather than at the top -- the way a save
   *  already keeps the place. A block and an offset into it, not a pixel
   *  count, since the page may be laid out afresh by then. Written as they
   *  leave, and a moment after each scroll for the departures the page never
   *  sees: the browser's own Back and Forward. */
  function leave() {
    const reading = (state.view === "doc" && state.doc && !state.comparing) || (browsing() && state.browsePath);
    if (!reading) return;
    const place = placeOf();
    history.replaceState({ ...(history.state || {}), place }, "", location.pathname + location.hash);
    if (state.view === "doc") keepPlace(state.doc, place);
    // A file read from disk keeps its place the same way (#214), by its
    // real path, so every way to it lands there and not only Back.
    else keepPlace({ id: `b:${state.browseRoot.path}/${state.browsePath}` }, place);
  }
  /* Where each document was left, kept past this page: every way of opening
   * one -- the tree, the queue, n, Home, Ctrl K, a restart -- goes back
   * there, not only Back. By its file, so a new version keeps the place while
   * that block is still there; the newest 200, in this viewer's storage,
   * since a reading position is theirs. Read to the end, it opens at the top. */
  const placeKey = d => d.source_path ? `${d.project_id}:${d.source_path}` : d.id;
  const places = () => { try { return JSON.parse(localStorage.getItem("snyvi.place") || "{}"); } catch { return {}; } };
  function keepPlace(d, p) {
    const m = places(), end = main.scrollTop + main.clientHeight >= main.scrollHeight - 40;
    m[placeKey(d)] = end || p.top < 40 ? { at: Date.now(), end: true } : { ...p, at: Date.now() };
    const ks = Object.keys(m);
    if (ks.length > 200) ks.sort((a, b) => m[a].at - m[b].at).slice(0, ks.length - 200).forEach(k => delete m[k]);
    try { localStorage.setItem("snyvi.place", JSON.stringify(m)); } catch {}
  }
  let leaveTimer = 0;
  main.addEventListener("scroll", () => { clearTimeout(leaveTimer); leaveTimer = setTimeout(leave, 400); }, { passive: true });
  // The head's foot is ruled only while there is text under it (app.css, #chrome).
  main.addEventListener("scroll", () => main.classList.toggle("scrolled", main.scrollTop > 0), { passive: true });

  /** Whether the entry history landed on is the page asked for, with a place
   *  in it. Only a move through history asks: a re-render of the same page --
   *  a preview toggled, a split view -- starts at the top as it always did. */
  const kept = (key, value) => !!(history.state && history.state[key] === value && history.state.place);

  /* A folder's page, and a file read from disk, are ui/browse.js's:
   * fetched the first time one is opened, since most readers read what their
   * agents sent. Since 1.56 a folder is read through its desk (#214): the
   * desk head's folder button, a path Ctrl-clicked in a panel. */
  let browseMod = null, browseLoading = null;
  const browseUse = () => (browseLoading ||= chunk("browse").then(m => (browseMod = m), e => { browseLoading = null; throw e; }));
  const browseCtx = () => ({ state, docEl, metaEl, main, esc, rel, fmtSize, toast, leave, offDesk, behindDesk, overBar, setPreview, swapIn, applyPreview, afterRender, afterRefresh,
    placeAt, placeOf, kept, cameFrom, jumpToHash, lineHash, browsing, previewButton, rawUrl, places, icon, chev, docIco, skRows, noReach, markActive, getJson, tilde });
  /** `o`: `over`, the desk it is read over, `pane` the panel it came from,
   *  `root` the root when the page has it before the `browse` event. */
  function showBrowse(rootId, path, push = true, fromHistory = false, o = {}) {
    return browseUse().then(m => m.show(browseCtx(), rootId, path, push, fromHistory, o), e => toast("Could not open the folder", { sub: e }));
  }

  /* Ctrl-click on a path, in the reader and in a desk's panels, is
   * ui/paths.js: fetched the first time Ctrl is held in a window that holds
   * the capability, and never in a tab, which cannot ask. */
  let pathsLoading = null;
  const pathsUse = () => (pathsLoading ||= chunk("paths").then(m => m.init({ api: deskApi, state, docEl, toast,
    browse: (r, p, o) => showBrowse(r, p, true, false, o),
    landLine: n => { history.replaceState(history.state, "", `${location.pathname}#L${n}`); jumpToHash(); } }), e => { pathsLoading = null; throw e; }));
  addEventListener("keydown", e => { if (e.key === "Control" && capability && !pathsLoading) pathsUse().catch(() => {}); });

  /** The Inbox: the list of documents (04a-library.js), opened on what
   *  waits. As Recent (`/inbox?recent`) it opens on everything. Asked for
   *  again in place, the list on screen reads its rows again. */
  async function showInbox(push = true, recent = push ? false : !!state.recent) {
    if (!push && libOn === "inbox" && state.view === "inbox") return libMod.refresh();
    if (push) leave();
    offDesk();
    state.recent = recent;
    state.view = "inbox"; state.doc = null; state.previous = null; state.browseRoot = null;
    const items = boot.inbox;
    boot.inbox = null; boot.agents = null;
    document.title = "snyvi";
    if (push) history.pushState({ inbox: true }, "", recent ? "/inbox?recent" : "/inbox");
    // Nothing to read, and no desk yet: the page at `/` is Welcome -- which
    // project first. The Inbox asked for by name -- a click, or `/inbox`
    // drawn again by a refresh -- is the list's own empty state, as is a
    // window that has desks and no documents yet.
    if (items && !items.length && !push && location.pathname === "/") {
      if (capability && !state.desks) await loadDesks();
      if (!capability || !(state.desks && state.desks.desks.length)) {
        const w = await welcomePage();
        if (state.view !== "inbox") return;
        if (w) { docEl.innerHTML = w; afterRender(); return; }
      }
    }
    await listOn("inbox", push);
  }

  /** A friend's snyvi (docs/PEER.md): pairing, Send to…, a line, an agent's
   *  offer. All of it is peer.js, fetched on the first of those and never on
   *  a read; first paint has no room to spare, so only the wiring is here.
   *  No promise kept: the module map already holds a loaded one, and a
   *  failed fetch is simply tried again on the next click. */
  const peerUse = () => chunk("peer");
  // Saved into a folder: Copy path has a file here to give now (#99).
  const savedHere = (id, path) => { state.cache.delete(id); if (state.doc && state.doc.id === id) { state.doc.local_path = path; renderMeta(); } };
  const peerCtx = { esc, rel, dates, sayErr, toast, state, refreshDoc, saved: savedHere, peer: peerUse, home: () => showHome(true),
    showDoc: id => showDoc(id, true), rise: card => corner(m => m.rise(card)), openDesk: id => id && showDesk(id, true), friend: id => showFriend(id, true) };

  // ---------- connect an agent ----------
  /* The page the empty library is, and the page `?` reaches once it is not:
   * one row per agent, saying what its own config file has of snyvi, what
   * fixes it, the line for its instructions file, and when it last sent
   * something. It is not a tour: it appears to exactly the person who
   * needs it, and the first document to arrive replaces it. The page, the
   * first ten minutes and Welcome are drawn by ui/about.js, and since 1.25
   * their wiring lives there too (`pages`): what a reader with documents to
   * read never opens, first paint never carries. Each of the three names
   * below is what it was, returning once the chunk has done it. */
  let panelLoading = null, pagesMod = null;
  const panelMod = () => (panelLoading ||= chunk("about"));
  const pagesCtx = () => ({ state, docEl, main, boot, capability, esc, rel, toast, sayErr, leave, offDesk, swapIn, afterRender, loadDesks, deskApi, mascotHead,
    places: () => (capability ? deskPlaces() : []), tilde,
    // Welcome's ways to a desk (about.js): one made goes to Got another
    // project? unless `welcome` is false (Start something new), and its Open
    // goes to the desk.
    make: (f, welcome = true) => act("make", f, welcome), go: id => showDesk(id, true) });
  const pages = () => pagesMod ? Promise.resolve(pagesMod) : panelMod().then(m => (pagesMod ||= m.pages(pagesCtx())), e => { panelLoading = null; toast("Could not open that page", { sub: e }); throw e; });
  const showConnect = (push = true) => pages().then(m => m.showConnect(push), () => {});
  const showStart = (push = true, at = location.hash) => pages().then(m => m.showStart(push, at), () => {});
  const showWelcome = (push = true) => pages().then(m => m.showWelcome(push), () => {});
  const welcomePage = () => pages().then(m => m.welcomePage(), () => "");
  const connectClaude = (b, done) => pages().then(m => m.connectClaude(b, done), () => {});
  const refreshAgents = () => pagesMod?.refreshAgents();
  /** /sidebars: the two sidebars arranged (ui/sidebars.js, a chunk:
   *  arranging happens once in a while). */
  let sidebarsLoading = null;
  async function showSidebars(push = true) {
    if (push) leave();
    offDesk();
    state.view = "sidebars"; state.doc = null; state.previous = null; state.comparing = null; state.browseRoot = null;
    document.title = "Sidebars · snyvi";
    if (push) history.pushState({ sidebars: true }, "", "/sidebars");
    let m;
    try { m = await (sidebarsLoading ||= chunk("sidebars")); }
    catch (e) { sidebarsLoading = null; toast("Could not open that page", { sub: e }); return; }
    if (state.view !== "sidebars") return;
    await m.show({ docEl, esc, toast, secHead, setLayout, layout: () => layout, view: () => state.view });
    if (push) swapIn();
    main.scrollTo({ top: 0, behavior: "instant" });
    afterRender();
    if (push) docEl.querySelector("h1")?.focus({ preventScroll: true });
  }
  /** A friend's page, at `/friend/{id}` (1.49): everything between the
   *  reader and them, drawn by friend.js, a chunk, so first paint carries
   *  only this. Its stream ticks are `homeTick`'s. */
  let friendMod = null;
  async function showFriend(id, push = true) {
    if (push) leave();
    offDesk();
    state.view = "friend"; state.doc = null; state.previous = null; state.comparing = null; state.browseRoot = null;
    if (push) history.pushState({ friend: id }, "", `/friend/${id}`);
    renderTree(); markActive();
    try { friendMod = await chunk("friend"); }
    catch (e) { toast("Could not open that page", { sub: e }); return; }
    if (state.view !== "friend") return;
    await friendMod.show({ docEl, main, esc, rel, who: whoIco, sayErr, deskApi, peerCtx, view: () => state.view }, id, push);
    if (push) swapIn();
    main.scrollTo({ top: 0, behavior: "instant" });
    afterRender();
  }
  /** Something Home shows moved: read it again, soon. */
  const homeTick = e => { if (/^peer|^pairing/.test(e.type)) frMod?.refresh(); if (tdOn) tdMod.soon(); else if (state.view === "friend") friendMod?.refresh(); };

  // Welcome's question, and Connect wherever it is offered.
  docEl.addEventListener("click", async e => {
    const b = e.target.closest("[data-w]");
    if (!b || !docEl.contains(b)) return;
    const w = b.dataset.w;
    // Home's Another project? is the sheet (menu.js `anotherSheet`), over Home.
    if (w === "pick") b.dataset.another ? act("anotherSheet") : act("pick", b.closest(".welcome") ? "welcome" : true);
    else if (w === "place") { const f = pagesMod && pagesMod.place(+b.dataset.i); if (f) act("make", f, true); }
    else if (w.startsWith("w-")) pages().then(m => m.welcomeAct(b), () => {});
    else if (w === "connect") connectClaude(b);
    // A friend's buttons in a document's head: Send to…, Keep on a desk…, Save.
    else if (w === "send") peerUse().then(m => m.head(peerCtx, b), () => toast("Could not open that"));
    // Approve on a plan's head (1.47): ui/plan.js, on the first press.
    else if (w === "plan") chunk("plan").then(m => m.press(b, deskApi, state.cache));
    // A song or a video is a button until it is pressed, its player waiting
    // inert in the template beside it (render.rs `player`, #117 #120): the
    // press puts the player in the button's box, plays it and hands it the
    // keyboard. Made here, on the press, it sounds in half a second in the
    // Linux window, where one made with the page took 8.6 s.
    //
    // A song keeps the pill, which ui/player.js turns into its controls: the
    // engine's own clip its volume to the 54 px box (audit 3c6958c2a8). The
    // sound starts here, on the press, before that chunk is fetched. A chunk
    // that cannot be fetched is a daemon that has gone, and the song with it.
    else if (w === "play") {
      const t = b.nextElementSibling, m = t.content?.firstElementChild;
      if (m) {
        t.replaceWith(m);
        if (m.localName === "audio") m.controls = false; else b.remove();
        m.play().catch(() => {});
        chunk("player").then(p => p.pressed(docEl, b, m));
      }
    }
  });
  /** The count beside the brand mark: how many agents hold a stream on the
   *  daemon now, by the name each gave. Zero is drawn too, dim -- "no agent
   *  is connected" is the answer a reader asks it for most. */
  const liveEl = $("#live");
  function renderLive() {
    const names = Object.entries(state.online).sort((a, b) => b[1] - a[1] || a[0].localeCompare(b[0]));
    const n = names.reduce((t, [, k]) => t + k, 0);
    liveEl.textContent = String(n);
    liveEl.classList.toggle("on", n > 0);
    // A status tip: the count as its name, who they are as its sub-line.
    const tip = n ? `${plural(n, "agent")} connected` : "No agent connected", who = names.map(([k, c]) => c > 1 ? `${k} ×${c}` : k).join(", ");
    const rl = $("#rail-live");
    for (const el of [liveEl, rl]) { el.dataset.tip = tip; el.ariaLabel = tip; who ? (el.dataset.tipSub = who) : delete el.dataset.tipSub; }
    rl.classList.toggle("on", n > 0); badge("#rail-live", n, " q");
  }
  function setOnline(map) {
    state.online = map && typeof map === "object" ? map : {};
    renderLive();
    refreshAgents();
  }
  renderLive();

  /** The update pill beside it (#upd). What it says and what a click on it
   *  does are about.js's (`pill`), fetched only when there is something to
   *  say: an update, a restart under way, or one that landed in the last day.
   *  A page with nothing to say about updates never fetches it. */
  const updEl = $("#upd");
  /** Ctrl K, the mark's menu, Home and About: ask for the manifest now
   *  (about.js's `checkUpdates`). */
  const checkUpdates = at => panelMod().then(m => m.checkUpdates(at, { ...updCtx(), setUpd }), () => { panelLoading = null; });
  /** What the update surfaces need from the page: about.js's `pill` and `card`. */
  const updCtx = () => ({ capability, deskApi, toast, plural, esc, copied, version: boot.version, panel, peek: mascotPeek });
  /** The version at the sidebar's foot: About, on a click, and the one place
   *  an update waiting shows as a dot. */
  const verEl = $("#foot-ver");
  if (boot.version) { verEl.textContent = `v${boot.version}`; verEl.hidden = false; }
  verEl.addEventListener("click", () => panel("about"));
  /** A check that failed, in a few words: the foot's tip says it, and
   *  About says the rest (about.js `updWhy`, the same tests). The window
   *  sat a release behind with "failed to lookup address" in its health
   *  and nothing amber anywhere (1.56, audit A3). */
  const updOff = e => /HTTP 404/.test(e) ? "the release is not there yet" : /HTTP|dns|resolve|lookup|connect|timed? ?out|network/i.test(e) ? "no network" : e.split(/[:(]/)[0].trim();
  function setUpd(u) {
    u = u && typeof u === "object" ? u : null;
    const off = !!(u && u.error && !u.show && !u.restart && !u.restarting);
    verEl.classList.toggle("upd", !!(u && u.show));
    verEl.classList.toggle("off", off);
    verEl.dataset.tipSub = u && u.show ? "an update is waiting" : off ? `Couldn't check for updates · ${updOff(u.error)}` : "";
    if (!verEl.dataset.tipSub) delete verEl.dataset.tipSub;
    if ((u && (u.show || u.restart || u.restarting || Date.now() / 1e3 - (u.last_applied || 0) < 86400)) || !updEl.hidden)
      panelMod().then(m => m.pill(updEl, u, updCtx()), () => { panelLoading = null; });
  }

  /* A comparison of two versions, and a diff read split, are ui/diff.js's,
   * fetched the first time either is asked for, with the split's look. */
  let diffLoading = null;
  const diffUse = () => (diffLoading ||= chunk("diff").catch(e => { diffLoading = null; throw e; }));
  const diffCtx = () => ({ state, docEl, main, esc, fmt, toast, swapIn, buildToc, renderMeta, enhanceCode });
  const showCompare = (a, b) => diffUse().then(m => m.compare(diffCtx(), a, b), e => toast("Could not compare the versions", { sub: e }));
  /** Replace the inline diff body of a diff document with the side-by-side rendering. */
  const applySplit = () => diffUse().then(m => m.split(diffCtx()), () => {});

  async function toggleSplit() {
    state.split = !state.split;
    store.set("snyvi.split", state.split ? "1" : "0");
    if (state.comparing) { await showCompare(state.comparing.a, state.comparing.b); return; }
    if (state.doc && state.doc.kind === "diff") { state.cache.delete(state.doc.id); await showDoc(state.doc.id, false); }
    else toast("Split view", { sub: state.split ? "on, for diffs" : "off" });
  }

  /** How long any Undo stands, and answers to ⌘Z: one window for every kind
   *  (docs/DESIGN.md §4.4), long enough to see what went and take it back,
   *  short enough that the list is settled before the eye has moved on. The
   *  drain bar reads it as --undo-ms. */
  const UNDO_MS = 6000;
  root.style.setProperty("--undo-ms", UNDO_MS + "ms");

  /* The one offer. Every kind of removal -- a document, a folder, a
   * project, an aside, Mark all read, and a desk's notes and panels -- makes
   * its Undo the one standing here, and ⌘Z calls only this. A new offer
   * settles the last, whatever it was: two Undos on screen cannot both mean
   * the last thing that happened. `settle` is how an offer ends early. */
  let undoing = null, settling = null;
  function offer(undo, settle) {
    if (undoing && undoing !== undo) { const s = settling; undoing = settling = null; s?.(); }
    undoing = undo; settling = settle;
  }
  const unoffer = f => { if (undoing === f) undoing = settling = null; };

  /** Remove now, ask nothing, and offer the way back.
   *
   *  The question used to be a `window.confirm`, which the native window draws
   *  as the toolkit's own dialog in the toolkit's theme, over a page it has
   *  nothing to do with -- and which had to be answered before anything else
   *  could happen. The daemon keeps the document until `prune` runs, so the
   *  seconds below are a real offer and not a hopeful one. */
  async function deleteCurrent(byKey) {
    if (state.doc) deleteDoc(state.doc, null, byKey);
  }
  /** A removal a key made leaves the hand on its Undo, as an aside's does. */
  const toUndo = () => docEl.querySelector(".lb-ghost button")?.focus({ preventScroll: true });

  /** The clock on an Undo, the same in both motion modes. It stops while a
   *  pointer or a focus rests on the offer (the element `sel` finds, wherever
   *  a redraw has put it) -- a reader deciding is not a reader who has gone --
   *  and while `hold` is set, which is an Undo being asked or refused. The
   *  drain bar only draws what it says, through --undo-left, so the two
   *  cannot disagree; under reduced motion the bar is still and still shows
   *  what is left. `left()` is that fraction, for a row drawn again. */
  function undoClock(sel, done, ms = UNDO_MS) {
    let at = performance.now(), rest = ms;
    const c = { hold: false, left: () => Math.max(0, rest / ms), stop: () => clearInterval(t), again() { rest = ms; } };
    const t = setInterval(() => {
      const now = performance.now(), els = [...document.querySelectorAll(sel)];
      if (!c.hold && !els.some(el => el.matches(":hover, :focus-within"))) rest -= now - at;
      at = now;
      for (const el of els) el.style.setProperty("--undo-left", c.left());
      if (rest <= 0) { c.stop(); done(); }
    }, 100);
    return c;
  }
  /** The offer is over: the row closes where it stood, as a read one does. */
  function ghostSettle(g) {
    if (gone !== g || g.closing) return;
    g.clock.stop();
    unoffer(g.undo);
    g.closing = Date.now();
    renderTree(); markActive();
    setTimeout(() => { if (gone === g) { gone = null; renderTree(); markActive(); } }, LEAVE_MS + 20);
  }
  async function refetchQueue() {
    try {
      const q = await (await fetch(`/api/queue?limit=${QUEUE_HELD}`)).json();
      if (Array.isArray(q)) { state.queue = q; state.waiting = Math.max(state.waiting, q.length); }
    } catch {}
  }

  /** The same, for any document: the one on screen, or a row's ✕ in the
   *  sidebar, which leaves the reader where they are unless that was it.
   *  The row turns into its ghost under the click, from what the page
   *  already holds, and the daemon is told after. */
  async function deleteDoc(d, from = null, byKey = false, lib = libOn && state.view === libOn ? libMod.placeOf(d.id) : null) {
    const here = !!state.doc && state.doc.id === d.id;
    // Only the newest offer stands: two rows both saying Undo cannot both mean
    // the last thing that happened.
    if (gone) { gone.clock.stop(); unoffer(gone.undo); gone = null; }
    const g = { id: d.id, d, here, waiting: waitingRow(d), drawn: false, made: Date.now(), lib: lib && lib.at >= 0 ? lib : null };
    // Its row is the list's ghost, or, with none on screen, the toast that offers it.
    g.clock = undoClock("#doc .lb-ghost, #toasts .toast:has(.act)", () => ghostSettle(g));
    g.undo = () => undoGone(g);
    state.queue = state.queue.filter(x => x.id !== d.id);
    state.waiting = Math.max(0, state.waiting - (g.waiting ? 1 : 0));
    for (const wfs of state.sub.values()) for (const w of wfs) {
      const n = w.docs.length;
      w.docs = w.docs.filter(x => x.id !== d.id);
      if (w.docs.length < n) w.total = Math.max(0, w.total - 1);
    }
    gone = g;
    offer(g.undo, () => ghostSettle(g));
    renderTree(); markActive();
    if (byKey) toUndo();
    const turn = opening;
    try {
      // Kept, so an Undo pressed before the answer asks after it, not past it.
      const r = await (g.req = fetch(`/api/docs/${d.id}/delete`, { method: "POST" }));
      if (!r.ok) throw new Error(`${r.status}`);
      // A file sent seven times went with its seven versions: the ghost says so.
      g.versions = (await r.json().catch(() => ({}))).versions || 1;
      state.cache.delete(d.id);
      g.drawn = false;
      await refreshTree(d.project_id);
      // Off the page it was on -- unless the Undo came first, or the reader
      // opened something else while the daemon was answering.
      if (here && gone === g && !g.back && turn === opening) { await showInbox(true); if (byKey) toUndo(); }
      // No row to stand in -- the meta pane's button or Del, with the row not
      // drawn: the offer goes where the toast goes.
      if (gone === g && !g.back && !inView(g)) {
        await toast("Removed", { sub: d.title + (g.versions > 1 ? ` · ${g.versions} versions` : ""), action: { label: "Undo", run: g.undo } });
        g.clock.again();
        if (byKey) $("#toasts .act")?.focus({ preventScroll: true });
      }
    } catch (e) {
      if (gone === g) { g.clock.stop(); gone = null; unoffer(g.undo); }
      if (g.waiting) await refetchQueue();
      await refreshTree(d.project_id);
      toast("Could not remove it", { sub: e });
    }
  }

  /** Take the removal back. The ghost holds the place until the row is back
   *  in it -- the renderers stop drawing it as soon as the document is in
   *  their list again -- so the list never closes up and opens again. */
  async function undoGone(g) {
    if (gone !== g || g.closing || g.back) return;
    g.clock.hold = true;
    g.back = true; g.err = "";
    unoffer(g.undo);
    renderTree(); markActive();
    await g.req?.catch(() => {});
    const r = await post(`/api/docs/${g.id}/undelete`);
    if (!r?.ok) {
      // The offer stands: the ghost says what happened, in its own row, and
      // its button (or ⌘Z) asks again. Only a newer offer takes it away.
      if (gone !== g) return;
      g.back = false;
      g.dead = r?.status === 410;
      g.err = g.dead ? "Could not undo · prune has deleted it" : "Could not bring it back";
      // A refusal holds the clock; pruned, there is nothing to hold it for.
      if (g.dead) { g.clock.hold = false; g.clock.again(); }
      else offer(g.undo, () => ghostSettle(g));
      renderTree(); markActive();
      // No row to say it in: the toast the offer was made in says it instead.
      if (!inView(g)) toast(g.err, { sub: g.d.title, retry: !g.dead && g.undo });
      return;
    }
    try {
      if (g.waiting) await refetchQueue();
      await refreshTree(g.d.project_id);
      // The "restored" event puts the row back in every other tab.
      if (g.here) showDoc(g.id);
      // Here, before the ghost goes, so the row is back in its place first.
      else listAgain();
    } finally {
      g.clock.stop();
      if (gone === g) gone = null;
      renderTree(); markActive();
    }
  }

  /** What hangs off a new page. The rail and the reader's place are put right
   *  now; the sidebar, the code blocks' controls and the versions wait for the
   *  first paint, so a click shows the document before anything else is done
   *  about it. A page left before its turn came skips the rest. */
  /** The daemon's dates, in the one format the page writes them in: after
   *  a page is drawn, redrawn in place, or a head's button swapped in. */
  function dates() { for (const t of docEl.querySelectorAll("time[data-ts]")) t.textContent = fmt(+t.dataset.ts); }
  let rendered = 0;
  function afterRender() {
    const turn = ++rendered;
    dates();
    overBar();
    markActive();
    buildToc();
    renderMeta(false);
    turnLine();
    prepareMermaid();
    enhanceCode();
    find?.clear();
    applyLineHash(true);
    // Only what is beside the document waits: the sidebar and the versions.
    // Anything that touches the document itself -- the diagrams' places, the
    // code blocks' buttons -- is done above, before a landing measures it.
    afterPaint(() => {
      if (turn !== rendered) return;
      renderTree();
      markActive();
      if (state.deskBehind == null) ensureWorkflow(state.doc);
      renderHistory();
    });
  }

  /** The body was swapped under the reader: rebuild what hangs off it, keep the sidebar. */
  function afterRefresh() {
    dates();
    buildToc();
    renderMeta(false);
    enhanceCode();
    prepareMermaid();
    renderHistory();
    find?.refresh();
    applyLineHash(false);   // the scroll position is restored by the caller
  }
