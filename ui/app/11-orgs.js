/* ui/app/11-orgs.js: a part of app.js. build.rs joins ui/app/*.js in name order inside
 * one function scope (src/strip.rs `source`); SNYVI_UI_DIR serves the same join. */
  // ---------- organizations (1.77) ----------
  /* A desk is in an organization, and the left side lists one organization's
   * desks under its name. Since 2.6 (plan e7ba646c34) that is all it is: a
   * name, its desks, its keys and an About. The ▾ list and the small sheets
   * are menu.js; Keys and About are org.js; both fetched when asked for.
   *
   * Function declarations only: this part is joined after the boot, which
   * draws the desks before a `const` down here would exist. */

  /** The organization on the left side: the desk's when a desk is on screen,
   *  else the one last picked, else the first (Personal is last in the list). */
  function orgNow() {
    state.org ??= +store.get("snyvi.org");
    const os = (state.desks && state.desks.orgs) || [], d = state.view === "desk" ? state.deskId : state.deskBehind;
    const o = os.find(o => d != null ? o.desks.includes(d) : o.id === state.org) || os.find(o => o.id === state.org) || os[0];
    if (o && state.org !== o.id) { state.org = o.id; store.set("snyvi.org", o.id); }
    return o;
  }
  /** Another organization's desks on the left side. A desk on screen says
   *  which one that is, so picking one leads to Today. */
  function pickOrg(id) {
    state.org = id; store.set("snyvi.org", id);
    return showHome(state.view !== "home");
  }
