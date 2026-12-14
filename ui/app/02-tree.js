/* ui/app/02-tree.js: a part of app.js. build.rs joins ui/app/*.js in name order inside
 * one function scope (src/strip.rs `source`); SNYVI_UI_DIR serves the same join. */
  // ---------- tree ----------
  /* Three of the tree's sets are the reader's rather than the library's --
   * which projects are open, which sections are folded, which projects have
   * been taken out of the list -- and each is a comma-separated line in this
   * reader's own storage. One pair of functions for all three: the dance is
   * easy to write slightly differently the fourth time, and a set that round
   * trips differently from its neighbours loses whatever was in it. */
  const saved = k => new Set((store.get(k) || "").split(",").filter(Boolean));
  const save = (k, set) => store.set(k, [...set].join(","));
  /** Caps a reader has lifted, by project and by workflow, so a refetch does not
   *  put the rest back out of reach while they are still reading it. */
  const liftedCaps = new Set();
  const liftedWorkflows = new Set();
  /** Fills in flight, so a project expanded twice in a second is fetched once,
   *  and fills already attempted, so a fetch that failed is not retried by the
   *  render it would trigger. Expanding the project by hand asks again. */
  const filling = new Set();
  const tried = new Set();

  // ---------- sections ----------
  /* Inbox and Desks are one kind of thing, so one hand draws their
   * heads: a chevron that folds the section, an icon, the name and a count.
   * What each holds hangs under it on one guide line at one indent. A fold is
   * a class on #trees rather than a redraw, so it survives every render and
   * costs none; it is remembered per reader. */
  const folded = saved("snyvi.fold");
  const isFolded = k => folded.has(k);
  /* The desk's rail kept its folds apart, one key a section, until its
   * sections became these (docs/DESIGN.md §8.4): carried over, and the old
   * keys taken out, so it happens once and leaves nothing behind. Resting,
   * which started folded, is gone (#109): its key and its place in the set
   * with it. */
  {
    const old = [["panels", "panels"], ["docs", "docs"], ["notes", "notes"]].filter(([, was]) => store.get(`snyvi.dk.fold-${was}`) != null);
    for (const [k, was] of old) {
      if (store.get(`snyvi.dk.fold-${was}`) === "1") folded.add(k);
      store.del(`snyvi.dk.fold-${was}`);
    }
    if (store.get("snyvi.dk.fold-threads-rest") != null) store.del("snyvi.dk.fold-threads-rest");
    const rest = folded.delete("rest");
    if (old.length || rest) save("snyvi.fold", folded);
  }
  /* A project the reader has taken out of the sidebar. Nothing is deleted --
   * snyvi deletes nothing on this path -- so the project keeps every document
   * it has, in All, in search and at its own URL; what changes is
   * that it stops taking a row here. It comes back the moment anything lands
   * in it, and the row under the tree brings them all back by hand. Per
   * reader, as the folds are: it is a view, not a fact about the library. */
  const away = saved("snyvi.away");
  const saveAway = () => save("snyvi.away", away);
  /* What the Inbox's list shows (#206, 03-queue.js): what waits or
   * everything, one project (by id) or every one, and what the find box
   * holds. The first two are the reader's and kept, as the folds are; the
   * words are not. */
  const see = { proj: store.get("snyvi.see") || "", wait: store.get("snyvi.seeWait") === "1", q: "" };
  // A project shown alone is fetched whole: the tree's caps (ten a session)
  // are for a project among others, and the list is its every document.
  if (see.proj) liftedCaps.add(see.proj);
  /** The cap the last draw used, so a resize that leaves it where it was
   *  draws nothing. */
  let capSeen = null;
  /** The one just put away, while the offer to undo it is still standing. It
   *  keeps the row's place in the tree so the offer is where the click was --
   *  a toast in the far corner asks the eye to leave the sidebar to find out
   *  what the sidebar just did. Cleared by the timer, by the undo, or by the
   *  next one put away, which is the moment the offer stops being about it. */
  let awayJust = null, awayClock = null, awayUndo = null;
  /** The document just removed, while its row still offers Undo: what it was,
   *  where its row stood (`where` "proj", and the place in that list),
   *  and the clock. Captured at the click, because the refetch that
   *  follows no longer has the row to say where it was. One at a time. */
  let gone = null;
  /** Whether the ghost can be seen: drawn, on the Inbox page or in a
   *  sidebar that is not folded. */
  const inView = g => g.drawn && (g.page && state.view === "inbox" || root.dataset.side !== "0");
  const LEFT_SECS = ["inbox", "desks"];
  const applyFolds = () => { for (const k of LEFT_SECS) treesEl.classList.toggle(`fold-${k}`, folded.has(k)); };
  applyFolds();
  /** Fold a section or open it, on either side: one set, one key a section,
   *  and every head that names it told. A section of the desk's rail is a
   *  class on its own box, there and in the set; one of the sidebar's is a
   *  class on #trees. `fold` left out turns it over. */
  function toggleFold(key, fold = !isFolded(key)) {
    if (fold === isFolded(key)) return;
    if (!folded.delete(key)) folded.add(key);
    save("snyvi.fold", folded);
    for (const b of document.querySelectorAll(`[data-fold="${key}"]`)) b.setAttribute("aria-expanded", !fold);
    for (const s of document.querySelectorAll(`.sec[data-sec="${key}"]`)) s.classList.toggle("folded", fold);
    gapsLeft();
    if (!LEFT_SECS.includes(key)) return;
    applyFolds();
    // A folded Desks leaves the Inbox room for more rows; the reader's
    // click is what moves the page, so the cap follows it at once.
    if (capSeen != null) { renderTree(); markActive(); }
  }
  /** Line icons, drawn at 16px on a 24px grid, stroked with the text. */
  const ICONS = {
    inbox: '<path d="M22 12h-6l-2 3h-4l-2-3H2"/><path d="M5.45 5.11 2 12v6a2 2 0 0 0 2 2h16a2 2 0 0 0 2-2v-6l-3.45-6.89A2 2 0 0 0 16.76 4H7.24a2 2 0 0 0-1.79 1.11z"/>',
    project: '<path d="M12 3 3 7.5l9 4.5 9-4.5z"/><path d="m3 12 9 4.5 9-4.5"/><path d="m3 16.5 9 4.5 9-4.5"/>',
    // A desk is panels, so it is drawn as four of them; the prompt is kept
    // for a real shell, and a desk no longer looks like one.
    desk: '<rect x="3.5" y="3.5" width="7.5" height="7.5" rx="1.8"/><rect x="13" y="3.5" width="7.5" height="7.5" rx="1.8"/><rect x="3.5" y="13" width="7.5" height="7.5" rx="1.8"/><rect x="13" y="13" width="7.5" height="7.5" rx="1.8"/>',
    folder: '<path d="M4 20h16a2 2 0 0 0 2-2V8a2 2 0 0 0-2-2h-7.93a2 2 0 0 1-1.66-.9l-.82-1.2A2 2 0 0 0 7.93 3H4a2 2 0 0 0-2 2v13c0 1.1.9 2 2 2z"/>',
    doc: '<path d="M14 2.5H6.5a2 2 0 0 0-2 2v15a2 2 0 0 0 2 2h11a2 2 0 0 0 2-2V8z"/><path d="M14 2.5V8h5.5M9 13h6M9 16.5h6"/>',
    // One glyph per concept (docs/DESIGN.md §8.3), drawn, never typed: a
    // text ✕ or ✎ is drawn by each OS in its own font, at its own weight.
    x: '<path d="M6 6l12 12M18 6 6 18"/>',
    pen: '<path d="M16.5 3.5a2.1 2.1 0 0 1 3 3L8 18l-4 1 1-4z"/>',
    checks: '<path d="m2.5 12.5 4.5 4.5L16 8M11.5 16l1 1L21.5 8"/>',
    // The desk's own (fill, unfill, plus, play, again) come with desk.js.
    plus: '<path d="M12 5v14M5 12h14"/>',
    // ⌄: put down, kept -- the drawer's Hide (#229), never ✕.
    down: '<path d="m6 9 6 6 6-6"/>',
    pin: '<path d="M9 3.5h6l-1 6 3.5 3.5h-11L10 9.5zM12 13v7.5"/>',
    // On you's hand (corner.js `hand`), on a desk's row (1.64, C6).
    hand: '<path d="M18 11V6a2 2 0 0 0-4 0M14 10V4a2 2 0 0 0-4 0v2m0 4.5V6a2 2 0 0 0-4 0v8m12-6a2 2 0 1 1 4 0v6a8 8 0 0 1-8 8h-2c-2.8 0-4.5-.86-6-2.34l-3.6-3.6a2 2 0 0 1 2.83-2.82L7 15"/>',
    clock: '<circle cx="12" cy="12" r="8.5"/><path d="M12 7.5V12l3 2"/>',
    aside: '<path d="M20.5 14.5a2 2 0 0 1-2 2H8.5l-5 4V5.5a2 2 0 0 1 2-2h13a2 2 0 0 1 2 2z"/>',
    more: '<circle cx="6" cy="12" r=".8"/><circle cx="12" cy="12" r=".8"/><circle cx="18" cy="12" r=".8"/>',
    prev: '<path d="m15 6-6 6 6 6"/>',
    next: '<path d="m9 6 6 6-6 6"/>',
    // The Inbox's filter and its find box (#206).
    funnel: '<path d="M3.5 5h17l-6.5 8v6l-4-2v-4z"/>',
    find: '<circle cx="11" cy="11" r="6.5"/><path d="m20.5 20.5-4.9-4.9"/>',
  };
  /** An icon at any size with the same 1.5 px line on screen: the drawings
   *  are on a 24 grid, so the stroke is scaled to the size asked for. */
  const icon = (k, px = 16, cls = "r-ico") => `<svg class="${cls}" viewBox="0 0 24 24" width="${px}" height="${px}" fill="none" stroke="currentColor" stroke-width="${+(36 / px).toFixed(2)}" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">${ICONS[k]}</svg>`;
  const glyph = (k, px = 12) => icon(k, px, "g-ico");
  /** A row that folds says so after its name, in the section heads' own
   *  chevron: every row reads icon, name, chevron (app.css, .s-chev). */
  const chev = `<span class="s-chev" aria-hidden="true"></span>`;
  /** Documents and files carry the document glyph, smaller and quieter
   *  than a row that holds things, so the left column is always an icon. */
  const docIco = () => icon("doc", 14);
  /** A friend, as the first letter of their name in a small circle, where a
   *  row's icon stands: their documents and their own row (audit 7c0fc42885:
   *  4 of a friend's 5 sat in the reader's project looking like their own).
   *  In a colour of their own (#123), the same wherever they show -- the
   *  sidebar, Waiting, Home, a desk's note, the document's head, where the
   *  daemon picks it the same way (assets.rs `friend_hue`) -- so a friend's
   *  reads as theirs at a glance; it was grey, and read as a page glyph. */
  const hueOf = s => [...s].reduce((h, c) => (h * 31 + c.codePointAt(0)) % 360, 7);
  const whoIco = (name, tip) => `<span class="r-who" style="--h:${hueOf(name || "")}"${tip ? ` data-tip="${esc(tip)}"` : ""} aria-hidden="true">${esc((name || "?").trim().charAt(0).toUpperCase() || "?")}</span>`;
  /** Rows on their way: two bars where the rows will be (docs/DESIGN.md
   *  §7.4), never a bare "…". They wait --sk-wait, so a fast answer shows none. */
  const skRows = `<li class="t-wait"><span class="sk-bar" style="width:62%"></span></li><li class="t-wait"><span class="sk-bar" style="width:44%"></span></li>`;
  /** A section's head (docs/DESIGN.md §8.4), the one both sidebars draw --
   *  desk.js has it as ctx.secHead. A quiet label that folds what is under
   *  it, its chevron shown on hover and while folded; then at the right, in
   *  this order, the actions and the count -- the count last, so it lines
   *  up under the rows' times and counts. The count stays while folded,
   *  so nothing waiting goes unseen; `tone` colours it (accent: something
   *  waits, warn: something is blocked). The actions show on hover and on
   *  focus, and always on an `empty` section, whose + is the way in.
   *  `fixed` is a section that never folds: no chevron, and not a button.
   *  `open` draws it open whatever the reader left it as (a panel's Undo
   *  is never out of reach). Tips are raw text; this escapes them. */
  function secHead(key, name, o = {}) {
    const open = !!o.open || !isFolded(key);
    const tip = (t, sub) => t ? ` data-tip="${esc(t)}"${sub ? ` data-tip-sub="${esc(sub)}"` : ""}` : "";
    const label = `<span class="sec-nm">${name}</span>`;
    const lead = o.fixed ? `<span class="sec-fold"${tip(o.tip, o.sub)}>${label}</span>`
      : `<button type="button" class="sec-fold" data-fold="${key}" aria-expanded="${open}"${tip(o.tip, o.sub)}>${label}${chev}</button>`;
    // The count's slot is there with no count in it, so one arriving moves
    // nothing beside it (the audit of 1.46.2 saw the Desks head's buttons
    // slide 19 px when a panel rang).
    const has = o.count != null && o.count !== "";
    const n = `<span class="sec-n${has && o.tone ? ` ${o.tone}` : ""}${has && o.foldOnly ? " fold-only" : ""}"${has ? tip(o.countTip) : ""}>${has ? o.count : ""}</span>`;
    // The count before the actions (#228): a head's last action stands in
    // the rows' last lane, over their ✕, and the count in the lane beside.
    // With the count last, the Desks head's + stood one count's width in.
    return `<div class="sec-head${o.empty ? " empty" : ""}" data-sec="${key}"${o.part ? ` data-part="${o.part}"` : ""}>${lead}${n}${o.acts ? `<span class="sec-acts">${o.acts}</span>` : ""}${o.end || ""}</div>`;
  }
  /** Whether a section is drawn folded: the reader's fold, unless `open`. */
  const secFolded = (key, open) => !open && isFolded(key);

  // ---------- the layout ----------
  /* Which sections each side has, in what order, and which are hidden
   * (src/layout.rs `Layout`): the reader's, arranged on /sidebars, one for
   * every page, and moved in place when it changes (the `layout` event).
   * The left's sections are these nodes -- the Inbox is three -- and its
   * rail icons; a hidden one is out of the page, and every renderer still
   * writes to it by id, so showing it again draws nothing. */
  // Folders left the sidebar in 1.56 (#214): a folder is read through its
  // desk. The global widgets' slot left it in 1.79, with the widgets.
  let layout = boot.layout || { left: ["inbox", "desks"], right: [], hidden: [] };
  const LEFT_NODES = { inbox: [inboxRowEl, treeEl], desks: [$("#desk-nav")] };
  const LEFT_ICONS = { inbox: ['[data-pop="inbox"]'], desks: ['[data-pop="desks"]'] };
  const offLeft = id => layout.hidden.includes(id);
  function placeLeft() {
    const pop = $("#pop"), nav = $("#rail-nav"), live = $("#rail-live");
    for (const id of layout.left) {
      // One in the rail's popover is put back by menu.js, in this order.
      for (const n of LEFT_NODES[id] || []) { if (n.parentElement === treesEl) treesEl.insertBefore(n, pop); n.classList.toggle("lay-off", offLeft(id)); }
      for (const sel of LEFT_ICONS[id] || []) { const b = nav.querySelector(sel); if (b) { nav.insertBefore(b, live); b.classList.toggle("lay-off", offLeft(id)); } }
    }
    treesEl.dataset.order = layout.left.flatMap(id => (LEFT_NODES[id] || []).map(n => `#${n.id}`)).join(" ");
    gapsLeft();
  }
  /** The room above each of the left's heads (app.css): 4 px for the first,
   *  2 after a folded section, 16 after an open one. The Inbox is three
   *  nodes, so it is said with a class on each section's first node rather
   *  than with a sibling selector. */
  function gapsLeft() {
    const shown = layout.left.filter(id => !offLeft(id) && LEFT_NODES[id]);
    shown.forEach((id, i) => {
      const n = LEFT_NODES[id][0];
      n.classList.toggle("sec-first", i === 0);
      n.classList.toggle("sec-after-fold", i > 0 && folded.has(shown[i - 1]));
    });
  }
  /** A new layout, from /sidebars here or in another window. */
  function setLayout(l) {
    if (!l || !Array.isArray(l.left)) return;
    layout = l;
    placeLeft();
    // The Inbox's room is what the sections under it leave.
    if (capSeen != null) { renderTree(); markActive(); }
  }

  /** A desk's Gallery tile, or its head: the viewer (ui/gallery.js), which
   *  menu.js fetches on the first one (`act`, 08-desks.js). */
  const openGallery = b => act("openGallery", b);

  /** Highlight whatever is on screen, without rebuilding either tree. */
  /** Told whenever the page may have moved (`markActive`): the focus beacon
   *  (05-notes.js) says which desk the page shows, for what an agent may
   *  open only while it is in view. A hook, so this part need not know it. */
  let onPlace = () => {};
  function markActive() {
    onPlace();
    for (const a of treesEl.querySelectorAll("a.active")) { a.classList.remove("active"); a.removeAttribute("aria-current"); }
    // Home has no row: the mark is its way, so on Home the mark is where the
    // reader is, as any current row is (audit 67d008cb6f).
    const brand = $(".side-head .brand"), home = state.view === "home";
    brand.classList.toggle("active", home);
    if (home) brand.setAttribute("aria-current", "page"); else brand.removeAttribute("aria-current");
    const on = state.view === "inbox" ? inboxRowEl.querySelector(".sec-all")
      : state.view === "desk" && state.deskId != null ? $("#desk-nav").querySelector(`a[data-desk="${state.deskId}"]`)
      // A document read over a desk is still the desk: the desk keeps the
      // mark, and the rail marks the document.
      : state.deskBehind != null ? $("#desk-nav").querySelector(`a[data-desk="${state.deskBehind}"]`)
        // The one being opened outranks the one being left: a redraw that lands
        // while a document is on its way must not put the mark back on the row
        // the reader has already moved off.
        : state.opening ? treeEl.querySelector(`a[data-id="${state.opening}"]`)
          : state.doc ? treeEl.querySelector(`a[data-id="${state.doc.id}"]`) : null;
    if (on) { on.classList.add("active"); on.setAttribute("aria-current", "page"); }
    // Brought into the sidebar's view only when it is out of it, and only as
    // far as it takes: moved by hand, since WebKitGTK may decline to scroll.
    const mark = on && treeEl.contains(on) ? on : null;
    if (mark && mark !== lastMark) {
      const port = treesEl.getBoundingClientRect(), box = mark.getBoundingClientRect();
      // The section's head stands over the top of the column (sticky), so a
      // row under it is not in view either.
      const top = port.top + (treeEl.contains(mark) ? inboxRowEl.offsetHeight : 26);
      if (box.height && (box.top < top || box.bottom > port.bottom)) treesEl.scrollTop += box.top < top ? box.top - top - 8 : box.bottom - port.bottom + 8;
    }
    lastMark = mark;
  }
  let lastMark = null;

  /** A folder's key, for comparing and never for showing. On Windows the
   *  daemon has spelled roots with `\\?\`, and a drive path is one place in
   *  either slash and any case; elsewhere only a trailing slash is not
   *  another place. */
  const pathKey = p => !p ? p : /^(\\\\\?\\)?[A-Za-z]:[\\/]/.test(p)
    ? p.replace(/^\\\\\?\\/, "").replace(/\//g, "\\").replace(/(.)\\+$/, "$1").toLowerCase()
    : p.replace(/(.)\/+$/, "$1");
  /** A folder as the reader spelled it, less the `\\?\` Windows' API put on it. */
  const shown = p => p && p.replace(/^\\\\\?\\/, "");
  /** A folder under the home folder, as `~` and the rest. */
  const tilde = p => {
    const home = state.desks && state.desks.home, h = pathKey(home), k = pathKey(p);
    if (!h || !k) return shown(p);
    if (k === h) return "~";
    // pathKey changes no length but the prefix's and the trailing slashes',
    // so the home folder's key is as long as its start in `shown(p)`.
    return k.startsWith(h + (/^[a-z]:/.test(h) ? "\\" : "/")) ? "~" + shown(p).slice(h.length) : shown(p);
  };
  /** One folder however it was spelled. */
  const sameRoot = (a, b) => !!a && !!b && pathKey(a) === pathKey(b);
  /** What a row says its document weighs, when the daemon said: the hover
   *  prefetch in 07-nav.js leaves a long one for the click. */
  const sizeOf = d => d.size ? ` data-size="${d.size}"` : "";
  /** A document's row in the Inbox's list (#206): its title on the first
   *  line, whole where it fits and cut in the middle where it does not, and
   *  under it its project and when it came. The project is a way in: a
   *  click shows that project alone, and its menu is the project's. */
  const docRow = d => {
    noteKnown(d);
    const t = mid(d.title, titleRoom), who = d.friend || (d.origin === "peer" ? d.sender : "");
    // Not "active": markActive puts that on, so the rows a reader moves between
    // draw the same and a move between two of them costs no redraw.
    const cls = waitingRow(d) ? "new" : "";
    // A friend's, in a project of the reader's or their own, wears the
    // friend where the page glyph stands, and says so in its tip.
    return `<li class="t-doc${washCls(d.id)}"${moment(d.id)}><a href="/d/${d.id}" class="${cls}" data-id="${d.id}"${sizeOf(d)}${cut(d, t)}>${who ? whoIco(who, `From ${who}`) : docIco()}<span class="t2"><span class="title">${lit(t)}</span>` +
      `<span class="sub"><span class="p" data-only="${d.project_id}" data-tip="Only ${esc(d.project || "")}"><span class="nm">${esc(d.project || "")}</span></span><span class="k">${relShort(d.received_at)}</span>${d.pinned ? `<span class="pin" data-tip="Pinned" data-tip-sub="kept by prune">${glyph("pin", 11)}</span>` : ""}</span></span>${removeBtn(d)}</a></li>`;
  };
  /** A title with what the find box holds marked in it. */
  const lit = t => {
    const q = see.q.trim(), i = q ? t.toLowerCase().indexOf(q.toLowerCase()) : -1;
    return i < 0 ? esc(t) : esc(t.slice(0, i)) + `<mark>${esc(t.slice(i, i + q.length))}</mark>` + esc(t.slice(i + q.length));
  };
  /** The ✕ on a document's row takes it out of the inbox. It is said as a
   *  removal because that is what it is: the daemon keeps the document, and
   *  the row stands where it was for UNDO_MS with the Undo in it. */
  function removeBtn(d) {
    return `<button type="button" class="row-x" data-deldoc="${d.id}" data-tip="Remove" data-key="del" data-tip-sub="nothing is deleted" aria-label="Remove ${esc(d.title)}">${glyph("x")}</button>`;
  }
  /** The row a removed document leaves behind, at its height and in its
   *  place, so nothing below it moves while the offer stands. The bar along
   *  its foot is the time left; resting on it stops the clock. `--t` starts
   *  both where the last draw left them, as `moment` does for a wash. */
  function ghostRow(h) {
    const g = gone;
    g.drawn = true;
    const t = Date.now() - (g.closing || g.made);
    // A refused Undo says so in the row and holds its clock: the button is
    // its Retry. Pruned, there is nothing to retry, and the row just closes.
    return `<li class="t-doc t-gone${g.closing ? " leaving" : ""}${g.back || g.err ? " back" : ""}" style="--t:-${t}ms${h ? `;height:${h}px` : ""}"><div class="t-ghost" role="status" style="--undo-left:${g.clock.left()}">${docIco()}<span class="title"${g.err ? ` data-tip="${esc(g.d.title)}"` : ""}>${esc(g.err || g.d.title)}</span>${g.err ? "" : `<span class="k">removed${g.versions > 1 ? ` · ${g.versions} versions` : ""}</span>`}${g.dead ? "" : `<button type="button" class="t-undo" data-undoc>${g.err ? "Retry" : "Undo"}</button>`}</div></li>`;
  }
  /** The same ghost on the Inbox page, where the row stood there (`g.page`,
   *  at that row's height), drawn again with the sidebar's so the two say
   *  the same, and gone with it. */
  function pageGhost() {
    const el = docEl.querySelector(".inbox > .t-gone");
    if (el) gone?.page && state.view === "inbox" ? el.outerHTML = ghostRow(gone.page.h) : el.remove();
  }
