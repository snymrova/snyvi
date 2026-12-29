  // ---------- 2.0: the Nav's fixed rows, the Head, the Settings sheet ----------
  /* ui/app/02a-nav.js: a part of app.js (plan bc3cece875, "one shell").
   *
   * The Nav says where you can go and nothing else: Today, Documents, and the
   * desks (08-desks.js draws those). A count is the only thing a row carries
   * besides its name; the list a count stands for is one click away, on the
   * Stage, and nowhere else. 2.6 (plan e7ba646c34): On you was a row of its
   * own over what Today opens with, and the Inbox and All documents were two
   * rows onto one list. Ctrl+Alt+Y still opens On you over a desk.
   *
   * The Head says where you are: a name.
   *
   * Settings is one sheet. Its controls are the buttons that stood in a
   * column at the Nav's foot, ids and all, so what wires them (09-answers.js,
   * ui/look.js) is unchanged; the sheet gives each a name and says its value
   * beside it, where the column had only an icon and a tip. */
  ICONS.today = '<rect x="3.5" y="5" width="17" height="15.5" rx="2"/><path d="M3.5 10h17M8 3v4M16 3v4"/>';
  const n2Top = $("#nav-top"), n2Org = $("#nav-org"), hdEl = $("#hd");
  let n2Was = "", hdWas = null;   // null: a page with no title of its own puts the head away too
  // The document list's chunk and whether it is on the Stage (04a-library.js),
  // Today's (04b), and the corner's (05-notes.js): here, since renderNav reads
  // them and runs before the parts that fetch them.
  let libMod = null, libOn = "", tdMod = null, tdOn = false, frMod = null, cornerMod = null;
  function renderNav() {
    libLeft(); tdLeft();
    const o = orgNow(), v = state.view, name = o ? o.name : "snyvi";
    state.win.say?.(o);
    // What Today's list holds: corner.js counts it once it has read it, and
    // until then it is the daemon's own count, in the first paint.
    const oy = !capability ? 0 : cornerMod?.onyou() ? cornerMod.tdCount() : boot.on_you || 0;
    if (n2Org.firstElementChild.textContent !== name) n2Org.firstElementChild.textContent = name;
    n2Org.disabled = !capability || !o;
    const row = (view, href, key, ico, title, n) => `<a class="s-row" href="${href}" data-nav="${view}" data-key="${key}">${icon(ico)}<span class="title">${title}</span>${n ? `<span class="n${view === "home" ? " hot" : ""}">${n}</span>` : ""}</a>`;
    const top = row("home", "/", "h", "today", "Today", oy) + row("inbox", "/inbox", "i", "doc", "Documents", state.waiting);
    if (top !== n2Was) n2Top.innerHTML = n2Was = top;
    // Which row you are on is the row's state, not new rows, so a document
    // opened from Documents rebuilds nothing before its paint.
    for (const a of n2Top.children) {
      const on = a.dataset.nav === v;
      if (a.classList.contains("active") === on) continue;
      a.classList.toggle("active", on);
      if (on) a.setAttribute("aria-current", "page"); else a.removeAttribute("aria-current");
    }
    const title = v === "home" ? "Today" : v === "inbox" ? "Documents" : "";
    if (title !== hdWas) { hdWas = title; hdEl.hidden = !title; hdEl.firstElementChild.textContent = title; }
  }
  // The organization's name (1.77) is its list, under it (menu.js). In 2.0 it
  // sits in the Nav's head, outside #trees, so it listens for itself.
  n2Org.addEventListener("click", e => {
    const r = n2Org.getBoundingClientRect();
    menuFor(n2Org, r.left, r.bottom + 4, e.detail === 0);
  });

  const setEl = $("#settings");
  function paintSettings() {
    for (const s of setEl.querySelectorAll(".k-val")) {
      const b = $("#" + s.dataset.of), said = (b.dataset.tip || "").split(": ")[1];
      const t = said || (b.hasAttribute("aria-pressed") ? (b.getAttribute("aria-pressed") === "true" ? "On" : "Off") : "");
      if (s.textContent !== t) s.textContent = t;
    }
  }
  const setSeen = new MutationObserver(paintSettings);
  function openSettings() {
    if (setEl.open) return;
    useLook().then(paintSettings, () => {});
    paintSettings();
    setSeen.observe(setEl, { subtree: true, attributes: true, attributeFilter: ["data-tip", "aria-pressed"] });
    setEl.showModal();
    // Friends (2.0): the section is a chunk, fetched the first time the
    // sheet opens, and read each time it does (ui/friends.js).
    chunk("friends").then(m => { frMod = m; if (setEl.open) m.show({ host: $("#set-friends"), rel, desks: () => state.desks && state.desks.desks, deskApi, toast, sayErr,
      open: id => { setEl.close(); showFriend(id, true); },
      pair: () => { setEl.close(); peerCtx.peer().then(m => m.pair(peerCtx), () => toast("Could not open the pairing sheet")); } }); }, () => {});
  }
  setEl.addEventListener("close", () => { setSeen.disconnect(); frMod?.hide(); });
  $("#set-check").addEventListener("click", e => checkUpdates(e.currentTarget));
  setEl.addEventListener("click", e => {
    // The backdrop is the dialog's own box outside its content; and what
    // opens a page or another dialog leaves the sheet first, since a modal
    // sheet would sit over whatever it opened.
    if (e.target === setEl || e.target.closest("[data-close], [data-nav], #btn-help, #foot-ver")) setEl.close();
  });
  $("#btn-settings").addEventListener("click", openSettings);
  document.addEventListener("keydown", e => {
    if (e.key === "," && (e.metaKey || e.ctrlKey) && !e.altKey && !e.shiftKey) { e.preventDefault(); setEl.open ? setEl.close() : openSettings(); }
  });
