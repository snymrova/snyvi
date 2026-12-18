  // ---------- 2.0: Today ----------
  /* ui/app/04b-today.js: a part of app.js. The page's side of Today
   * (ui/today.js), the screen the window opens on: Home's two questions and
   * an organization's Today, as one page. `/` with no organization to show
   * is Today over every desk; an organization's Today is the same screen
   * narrowed to its desks, with its own shelves in the slot under it
   * (11-orgs.js `showOrg`). */
  /** Today, drawn on the Stage. `scope` gives the desks it is narrowed to.
   *  Returns the slot under it, or null when the page moved on meanwhile. */
  async function todayOn(scope) {
    const here = () => state.view === "home" || state.view === "org";
    tdMod = await chunk("today");
    if (!here()) return null;
    tdOn = true;
    return tdMod.show({ host: docEl, side: tocEl, rail, here, scope: scope || (() => null), rel, plural, corner: cornerUse,
      api: p => (capability ? deskApi(p) : fetch(p).then(r => r.json())), post: capability ? (p, body) => deskApi(p, body) : null,
      toast, sayErr, openDesk: id => showDesk(id, true), peep, walk: walkThrough });
  }
  async function showToday(push = true) {
    if (push) leave();
    offDesk();
    state.view = "home"; state.doc = null; state.previous = null; state.comparing = null; state.browseRoot = null;
    document.title = "snyvi";
    if (push) history.pushState({ home: true }, "", "/");
    renderTree(); markActive();
    try { await todayOn(); }
    catch (e) { if (state.view === "home") docEl.innerHTML = `<div class="inbox-head">${noReach("home")}</div>`; return; }
    if (state.view !== "home") return;
    if (push) { swapIn(); main.scrollTo({ top: 0, behavior: "instant" }); }
    afterRender();
    if (tdOn) tdMod.redraw();   // the Side is Today's again, after the page's own
  }
  /** Home was the 1.x name for this page; every caller of it means Today. */
  function showHome(push = true) { return showToday(push); }
  /** Called wherever the page marks where it is (02a-nav.js): Today lets go
   *  of the Stage and the Side once they show something else. */
  function tdLeft() { if (tdOn && state.view !== "home" && state.view !== "org") { tdOn = false; tdMod.hide(); } }
