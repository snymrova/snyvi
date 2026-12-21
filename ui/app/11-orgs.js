/* ui/app/11-orgs.js: a part of app.js. build.rs joins ui/app/*.js in name order inside
 * one function scope (src/strip.rs `source`); SNYVI_UI_DIR serves the same join. */
  // ---------- organizations (1.77) ----------
  /* Desks are in an organization, and the left side is the organization on
   * screen: its name, its sections, its desks, Settings. Only the block and
   * the way into a section are here, inside first paint's budget (1.5 KB of
   * it, bench/bytes.mjs); the screen is org.js, and the ▾ list, the sheets
   * and Move to organization are menu.js, both fetched when asked for.
   *
   * Function declarations only: this part is joined after the boot, which
   * draws the desks before a `const` down here would exist. */

  /** The organization on screen: the desk's when a desk is, else the one
   *  last opened, else the first (Personal is last in the list). */
  function orgNow(asked) {
    state.org ??= +store.get("snyvi.org");
    const os = (state.desks && state.desks.orgs) || [], d = asked ? null : state.view === "desk" ? state.deskId : state.deskBehind;
    const o = os.find(o => d != null ? o.desks.includes(d) : o.id === state.org) || os.find(o => o.id === state.org) || os[0];
    if (o && state.org !== o.id) { state.org = o.id; store.set("snyvi.org", o.id); }
    return o;
  }
  /** Its rows, above the desks and under them. Personal, until it is given
   *  a name, is Today and its desks: it keeps no records to have sections of. */
  /* 2.0: an organization's sections are the Head's tabs (02a-nav.js), not
   * rows here. The Nav keeps what renderDesks drew around its list empty. */
  function orgBlock() { return ["", ""]; }
  /* 2.2: `k` is what is open inside the section: a record's key, `p:12` for
   * a proposal, `g:3` for a gap. It is in the address, so Back from a record
   * is its list and a reload keeps the record. */
  async function showOrg(v, push = true, id, k = "") {
    if (!state.desks) await loadDesks();
    if (id) state.org = id;
    const was = state.view === "org" && state.org;
    if (was !== (id || state.org)) state.orgN = null;
    const o = orgNow(!!id), desk = o && o.desks.find(i => state.desks.desks.some(d => d.id === i));
    if (!desk || !capability) return showHome(push);
    if (push) leave();
    offDesk();
    state.view = "org"; state.orgView = v = v || "today"; state.orgAt = k; state.doc = null; state.previous = null; state.comparing = null; state.browseRoot = null;
    document.title = `${o.name} · snyvi`;
    const url = (w, at) => `/org/${o.id}?v=${w}${at ? `&k=${encodeURIComponent(at)}` : ""}`;
    history[push ? "pushState" : "replaceState"]({ org: o.id, v, k }, "", url(v, k));
    renderTree(); markActive(); renderDesks();
    try {
      const m = await chunk("org");
      if (state.view !== "org" || state.org !== o.id) return;
      if (was !== o.id || !await m.to(v, k)) {
        const mine = () => state.desks.orgs.find(x => x.id === o.id) || o;
        // Today's two questions first, narrowed to this organization's
        // desks; its own shelves go in the slot under them.
        const slot = await todayOn(() => mine().desks);
        if (!slot) return;
        await m.show({ host: slot, merged: true, capability, desk, view: v, at: k, esc, peep, peepClose: () => peepMod?.close(false),
          counts: c => { state.orgN = c; state.orgAgent = c.agent; renderNav(); tdMod?.waits?.(c.waits); tdMod?.only(state.orgView === "today" && !c.agent); }, toast, openDoc: d => showDoc(d, true), keys: () => mine().keys, other: () => act("orgList"),
          org: mine, desks: () => state.desks.desks.filter(d => mine().desks.includes(d.id)), deskName: i => (state.desks.desks.find(d => d.id === i) || {}).name,
          openDesk: i => showDesk(i || desk, true), reload: loadDesks, sheet: w => act("orgSheet", w, mine()),
          went: (w, at = "") => { if (state.view !== "org" || (state.orgView === w && (state.orgAt || "") === at)) return; state.orgView = w; state.orgAt = at; tdMod.only(w === "today" && !state.orgAgent); history.pushState({ org: o.id, v: w, k: at }, "", url(w, at)); renderDesks(); } });
      }
      if (state.view === "org") tdMod.only(state.orgView === "today" && !state.orgAgent);
    } catch (e) { if (state.view === "org") docEl.innerHTML = `<div class="inbox-head"><h1>${esc(o.name)}</h1><p class="no-reach" role="alert">Could not open it: ${esc(sayErr(e).why)}</p></div>`; }
    if (state.view !== "org") return;
    if (push) { swapIn(); main.scrollTo({ top: 0, behavior: "instant" }); }
    afterRender();
    if (tdOn) tdMod.redraw();   // the Side is Today's again, after the page's own
    // The first start of 1.77, once: every desk is in Personal, and the
    // sheet offers a name for some of them (frame you-0). Later is fine.
    if (o.personal && state.desks.orgs.length < 2 && o.desks.length > 1 && !store.get("snyvi.org0")) { store.set("snyvi.org0", 1); act("orgSheet", "new"); }
  }
