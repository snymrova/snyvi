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
    const os = (state.desks && state.desks.orgs) || [], d = state.view === "desk" ? state.deskId : state.deskBehind;
    const o = os.find(o => d != null ? o.desks.includes(d) : o.id === state.org) || os.find(o => o.id === state.org) || os[0];
    if (o && (state.org !== o.id || !state.kept)) keepOrg(o.id);
    return o;
  }
  /** Kept twice: for this window, which a reload must bring back as it was
   *  whatever another window shows, and for a page opened with neither. */
  function keepOrg(id) {
    state.org = id; state.kept = true;
    store.set("snyvi.org", id);
    try { sessionStorage.setItem("snyvi.org", id); } catch {}
  }
  /** Another organization's desks on the left side. A desk on screen says
   *  which one that is, so picking one leads to Today. */
  async function pickOrg(id) {
    if (await inOther(id)) return;
    keepOrg(id);
    return showHome(state.view !== "home");
  }
  /** Whether another window shows organization `id`: it comes forward, on
   *  `desk` when there is one, and this window stays as it is (2.7). */
  async function inOther(id, desk) {
    const w = state.win;
    return !!id && w.others.includes(id) && w.open(id, false, desk).catch(() => false);
  }
  /** The organization desk `id` is in. */
  function orgOf(id) { return ((state.desks && state.desks.orgs) || []).find(o => o.desks.includes(id)); }
  /** Whether what came from desk `id` is this window's to say, so two windows
   *  chime once: its own organization's is, another window's is not, and what
   *  no window shows is said by the one used last. */
  function toSay(id) {
    const w = state.win, o = orgOf(id);
    if (!w.others.length || (o && o.id === orgNow().id)) return true;
    return w.lead && !(o && w.others.includes(o.id));
  }
