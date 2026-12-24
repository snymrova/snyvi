/* ui/app/10-boot.js: a part of app.js. build.rs joins ui/app/*.js in name order inside
 * one function scope (src/strip.rs `source`); SNYVI_UI_DIR serves the same join. */
  // ---------- boot ----------
  // A desktop notification's click asks for the corner's tray (`#onyou`,
  // events.rs `notify_waiting`); the views below put their own address back.
  const trayAsked = location.hash === "#onyou";
  if (state.view === "doc" && state.doc) {
    // Opened from a link -- an agent's, or the notification's -- so it is read.
    markRead(state.doc.id);
    // A page or a PDF opens as itself here too, not only from the sidebar.
    setPreview(boot.preview, boot.preview_url, "d:" + state.doc.id); applyPreview();
    document.title = state.doc.title; afterRender(); history.replaceState({ id: state.doc.id }, "", location.pathname + location.hash);
    // A link to a section: the browser's own fragment scroll aimed at a
    // placeholder, the same way a smooth scroll does. Land it properly.
    if (location.hash && !lineHash()) jumpToHash();
    // Opened afresh -- a restart, a link -- it goes back to where it was left.
    else if (!location.hash) { const was = places()[placeKey(state.doc)]; if (was && !was.end && was.i >= 0) placeAt(was); }
  }
  else if (state.view === "browse" && state.browseRoot) { showBrowse(state.browseRoot.id, state.browsePath, false); history.replaceState({ browse: state.browseRoot.id, path: state.browsePath }, "", location.pathname + location.hash); }
  else if (state.view === "connect") { showConnect(false); history.replaceState({ connect: true }, "", "/connect"); }
  else if (state.view === "library") { history.replaceState({ library: true }, "", "/library"); showLibrary(false); }
  else if (state.view === "sidebars") { history.replaceState({ sidebars: true }, "", "/sidebars"); showSidebars(false); }
  else if (state.view === "start") { history.replaceState({ start: true }, "", "/start" + location.hash); showStart(false); }
  else if (state.view === "welcome") { history.replaceState({ welcome: true }, "", "/welcome"); showWelcome(false); }
  else if (state.view === "desk") { history.replaceState({ desk: boot.desk }, "", location.pathname + (location.hash.startsWith("#view=") ? location.hash : "")); showDesk(boot.desk, false); }
  // snyvi opens on Today of the organization last in (1.77), unless a link
  // or a notification asked for something: `/` with nothing after it is
  // neither. With no desk yet, showOrg hands on to Today, which asks for
  // one. A reload of Today, or Back to it, is Today over every desk still:
  // its history entry says so, and a fresh open has none. A friend's code
  // (snyvi://pair/<code>, src/desktop.rs) comes as `/?pair=<code>`: Today,
  // with the pairing sheet over it, once.
  else if (state.view === "org") showOrg(new URLSearchParams(location.search).get("v"), false, boot.org, new URLSearchParams(location.search).get("k") || "");
  else if (state.view === "home" && capability && !location.hash && !location.search && !history.state?.home) { history.replaceState({ home: true }, "", "/"); showOrg("today", false); }
  else if (state.view === "home") {
    const code = new URLSearchParams(location.search).get("pair");
    history.replaceState({ home: true }, "", "/"); showHome(false);
    if (code) peerCtx.peer().then(m => m.pair(peerCtx, code), () => {});
  }
  else if (state.view === "friend") { history.replaceState({ friend: boot.friend }, "", location.pathname); showFriend(boot.friend, false); }
  else { const recent = location.pathname === "/inbox" && location.search === "?recent"; showInbox(false, recent); history.replaceState({ inbox: true }, "", location.pathname === "/" ? "/" : recent ? "/inbox?recent" : "/inbox"); }
  connect();
  loadDesks();
  // The corner, when the boot payload says it has something to show:
  // something waiting on the reader (a tab has no desks). Lately unseen is
  // the sidebar's dot now, which first paint draws (09-answers.js).
  if (trayAsked) corner(m => setTimeout(() => m.open(), 300));
  else if (capability && boot.on_you) corner(m => m.draw());
