  // ---------- 2.0: the Nav's fixed rows, the Head, the Settings sheet ----------
  /* ui/app/02a-nav.js: a part of app.js (plan bc3cece875, "one shell").
   *
   * The Nav says where you can go and nothing else: Today, On you, Inbox, the
   * desks (08-desks.js draws those), the Library. A count is the only thing a
   * row carries besides its name; the list a count stands for is one click
   * away, on the Stage, and nowhere else.
   *
   * The Head says where you are: a name, and that screen's views as tabs. An
   * organization's sections were rows in the Nav until 2.0; they are views of
   * one place, so they are tabs here.
   *
   * Settings is one sheet. Its controls are the buttons that stood in a
   * column at the Nav's foot, ids and all, so what wires them (09-answers.js,
   * ui/look.js) is unchanged; the sheet gives each a name and says its value
   * beside it, where the column had only an icon and a tip. */
  ICONS.today = '<rect x="3.5" y="5" width="17" height="15.5" rx="2"/><path d="M3.5 10h17M8 3v4M16 3v4"/>';
  ICONS.lib = '<path d="M4.5 4.5v15M9 4.5v15M13.5 6l5 13.5"/>';
  const n2Top = $("#nav-top"), n2Lib = $("#nav-lib"), n2Org = $("#nav-org"), hdEl = $("#hd");
  const ORG_VIEWS = [["today", "Today"], ["work", "Work"], ["conversations", "Conversations"], ["records", "Records"], ["numbers", "Numbers"], ["people", "People"], ["knowledge", "Knowledge"], ["routines", "Settings"]];
  /** Which tab an organization's view belongs under: a view with no tab of
   *  its own (Access, the Log, a routine) is part of its Settings. About is
   *  under none: the organization's name in the Head is its way in (2.2),
   *  and Documents are a part of Work. */
  const orgTab = v => v === "about" ? v : v === "documents" ? "work" : v === "review" ? "today" : (ORG_VIEWS.find(([k]) => k !== "routines" && String(v || "").startsWith(k.slice(0, 4))) || ORG_VIEWS[7])[0];
  let n2Was = "", libWas = "", hdWas = "";
  // The Library's chunk and whether it is on the Stage (04a-library.js): here, since renderNav reads them and runs first.
  let libMod = null, libOn = "", tdMod = null, tdOn = false, frMod = null;
  function renderNav() {
    libLeft(); tdLeft();
    const o = orgNow(), all = state.desks ? state.desks.desks : [];
    const mine = o ? all.filter(d => o.desks.includes(d.id)) : all;
    const oy = mine.reduce((n, d) => n + (d.on_you || 0), 0) + ((o && o.waiting) || 0), w = state.waiting || 0;
    const v = state.view, biz = !!o && !o.personal;
    const cur = on => on ? ' active" aria-current="page' : "";
    const n = (k, hot) => k ? `<span class="n${hot ? " hot" : ""}">${k}</span>` : "";
    const name = o ? o.name : "snyvi";
    if (n2Org.firstElementChild.textContent !== name) n2Org.firstElementChild.textContent = name;
    n2Org.disabled = !capability || !o;
    const onToday = v === "home" || (v === "org" && orgTab(state.orgView) === "today");
    const top = (biz ? `<a class="s-row${cur(onToday)}" href="/org/${o.id}?v=today" data-org="today">` : `<a class="s-row${cur(onToday)}" href="/" data-nav="home">`) +
      `${icon("today")}<span class="title">Today</span></a>` +
      `<button type="button" class="s-row" data-onyou data-key="ctrl+alt+y" data-tip="On you" data-tip-sub="${oy ? `${oy} waiting on you, a` : "A"}cross ${o && (state.desks.orgs || []).length > 1 ? `the desks in ${esc(o.name)}` : "every desk"}${state.view === "desk" ? " · this desk's own is in its head" : ""}">${icon("hand")}<span class="title">On you</span>${n(oy, 1)}</button>` +
      `<a class="s-row${cur(v === "inbox")}" href="/inbox" data-nav="inbox" data-key="i">${icon("inbox")}<span class="title">Inbox</span>${n(w)}</a>`;
    if (top !== n2Was) n2Top.innerHTML = n2Was = top;
    // Drawn once; leaving the Library or coming to it is the row's state, not
    // a new section, so a document opened from it rebuilds nothing before its paint.
    if (!libWas) n2Lib.innerHTML = libWas = secHead("library", "Library", { fixed: true }) +
      `<a class="s-row" href="/library" data-nav="library">${icon("lib")}<span class="title">All documents</span></a>`;
    const la = n2Lib.querySelector('[data-nav="library"]'), lon = v === "library";
    if (la && la.classList.contains("active") !== lon) { la.classList.toggle("active", lon); if (lon) la.setAttribute("aria-current", "page"); else la.removeAttribute("aria-current"); }
    const title = v === "home" ? "Today" : v === "library" ? "Library" : v === "inbox" ? "Inbox" : v === "org" && o ? (biz ? o.name : "Today") : "";
    // 2.2: a tab says how much waits under it (org.js counts, `orgN`), the
    // name opens About, and what is the whole organization's -- Find, and
    // the screen as an agent is handed it -- stands after the tabs.
    const on = v === "org" && biz, c = state.orgN || {};
    const tabs = on ? "<nav>" + ORG_VIEWS.map(([k, nm]) => `<a href="/org/${o.id}?v=${k}" data-org="${k}"${orgTab(state.orgView) === k ? ' aria-current="page"' : ""}>${nm}${n(c[k], 1)}</a>`).join("") +
      `</nav><button data-od="box" data-key="/">Find</button><button data-od="agent" aria-pressed="${!!state.orgAgent}" data-tip="As an agent sees it" data-tip-sub="what a panel is handed for this screen">Agent<u>'s view</u></button>` : "";
    const hd = title + "\n" + tabs;
    if (hd !== hdWas) {
      hdWas = hd; hdEl.hidden = !title;
      if (on) hdEl.firstElementChild.innerHTML = `<a href="/org/${o.id}?v=about" data-org="about">${esc(title)}</a>`;
      else hdEl.firstElementChild.textContent = title;
      hdEl.lastElementChild.innerHTML = tabs;
      // The tabs scroll where they do not fit (the right side open, a
      // narrow window): the one that is open is brought into sight.
      hdEl.querySelector("nav [aria-current]")?.scrollIntoView({ block: "nearest", inline: "nearest" });
    }
  }
  // The organization's name (1.77) is its list, under it (menu.js). In 2.0 it
  // sits in the Nav's head, outside #trees, so it listens for itself.
  n2Org.addEventListener("click", e => {
    const r = n2Org.getBoundingClientRect();
    menuFor(n2Org, r.left, r.bottom + 4, e.detail === 0);
  });
  hdEl.addEventListener("click", e => { const b = e.target.closest("[data-od]"); if (b) chunk("org").then(m => m.act(b.dataset.od)); });
  n2Top.addEventListener("click", e => {
    if (!e.target.closest("[data-onyou]")) return;
    // On a desk, On you is the desk's own (ui/desk/10-onyou.js), and it
    // listens for the same key the page does.
    if (state.view === "desk") document.dispatchEvent(new KeyboardEvent("keydown", { code: "KeyY", key: "y", ctrlKey: true, altKey: true, bubbles: true }));
    else corner(m => m.toggle());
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
    if (e.target === setEl || e.target.closest("[data-close], #btn-help, #foot-ver, #btn-game, #live")) setEl.close();
  });
  $("#btn-settings").addEventListener("click", openSettings);
  document.addEventListener("keydown", e => {
    if (e.key === "," && (e.metaKey || e.ctrlKey) && !e.altKey && !e.shiftKey) { e.preventDefault(); setEl.open ? setEl.close() : openSettings(); }
  });
