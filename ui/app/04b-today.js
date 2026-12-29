  // ---------- 2.0: Today ----------
  /* ui/app/04b-today.js: a part of app.js. The page's side of Today
   * (ui/today.js), the screen the window opens on. What needs the reader is
   * every desk's; where they left off, and the Side, are the desks the left
   * side lists. */
  async function showHome(push = true) {
    if (push) leave();
    offDesk();
    state.view = "home"; state.doc = null; state.previous = null; state.comparing = null; state.browseRoot = null;
    document.title = "Today · snyvi";
    if (push) history.pushState({ home: true }, "", "/");
    renderTree(); markActive();
    const here = () => state.view === "home";
    try {
      tdMod = await chunk("today");
      if (!here()) return;
      tdOn = true;
      await tdMod.show({ host: docEl, side: tocEl, rail, here, scope: () => ((state.desks && state.desks.orgs) || []).length > 1 ? orgNow().desks : null, rel, plural, corner: cornerUse,
        api: p => (capability ? deskApi(p) : fetch(p).then(r => r.json())), post: capability ? (p, body) => deskApi(p, body) : null,
        toast, sayErr, openDesk: id => showDesk(id, true), peep, walk: walkThrough });
    }
    catch (e) { if (here()) docEl.innerHTML = `<div class="inbox-head">${noReach("home")}</div>`; return; }
    if (!here()) return;
    if (push) { swapIn(); main.scrollTo({ top: 0, behavior: "instant" }); }
    afterRender();
    if (tdOn) tdMod.redraw();   // the Side is Today's again, after the page's own
  }
  /** Called wherever the page marks where it is (02a-nav.js): Today lets go
   *  of the Stage and the Side once they show something else. */
  function tdLeft() { if (tdOn && state.view !== "home") { tdOn = false; tdMod.hide(); } }
