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
  function orgBlock(o) {
    if (!o) return ["", ""];
    const on = state.view === "org" ? state.orgView : "", a = (v, n, k, act = on === v) => `<a href="/org/${o.id}?v=${v}" data-org="${v}"class="s-row${act ? ' active" aria-current="page' : ""}">${n}${k ? `<span class="k">${k}</span>` : ""}</a>`;
    const row = (v, n, k) => `<li class="t-org">${a(v, n, k)}</li>`;
    return [`<ul class="t-orgs"><li class="t-org"><button type="button" class="s-row" data-orgs aria-haspopup="menu" data-tip="Organizations">${esc(o.name)} ▾</button></li>${row("today", "Today", o.waiting ? `${o.waiting} yours` : "")}${o.personal ? "" : row("work", "Work") + row("conversations", "Conversations") + row("numbers", "Numbers") + `<li class="t-org t-3">${a("people", "People")}${a("knowledge", "Knowledge")}${a("about", "About")}</li>`}</ul>`,
      o.personal ? "" : `<ul class="t-orgs"><li class="t-org">${a("routines", "Settings", "", !!on && !/^(today|work|conv|num|people|know|about)/.test(on))}</li></ul>`];
  }
  /** A section of the organization, in the middle of the window: a place
   *  like a document or a desk, with the right side folded (no desk is on
   *  screen). With no organization that has a desk yet, Home asks for one. */
  async function showOrg(v, push = true, id) {
    if (!state.desks) await loadDesks();
    if (id) state.org = id;
    const was = state.view === "org" && state.org;
    const o = orgNow(!!id), desk = o && o.desks.find(i => state.desks.desks.some(d => d.id === i));
    if (!desk || !capability) return showHome(push);
    if (push) leave();
    offDesk();
    state.view = "org"; state.orgView = v = v || "today"; state.doc = null; state.previous = null; state.comparing = null; state.browseRoot = null;
    document.title = `${o.name} · snyvi`;
    history[push ? "pushState" : "replaceState"]({ org: o.id, v }, "", `/org/${o.id}?v=${v}`);
    renderTree(); markActive(); renderDesks();
    try {
      const m = await chunk("org");
      if (state.view !== "org" || state.org !== o.id) return;
      if (was !== o.id || !await m.to(v)) {
        const mine = () => state.desks.orgs.find(x => x.id === o.id) || o;
        await m.show({ host: docEl, capability, desk, view: v, esc, toast, openDoc: d => showDoc(d, true), keys: () => mine().keys, other: () => act("orgList"),
          org: mine, desks: () => state.desks.desks.filter(d => mine().desks.includes(d.id)), deskName: i => (state.desks.desks.find(d => d.id === i) || {}).name,
          openDesk: i => showDesk(i || desk, true), reload: loadDesks, sheet: w => act("orgSheet", w, mine()),
          went: w => { if (state.view !== "org" || state.orgView === w) return; state.orgView = w; history.pushState({ org: o.id, v: w }, "", `/org/${o.id}?v=${w}`); renderDesks(); } });
      }
    } catch (e) { if (state.view === "org") docEl.innerHTML = `<div class="inbox-head"><h1>${esc(o.name)}</h1><p class="no-reach" role="alert">Could not open it: ${esc(sayErr(e).why)}</p></div>`; }
    if (state.view !== "org") return;
    if (push) { swapIn(); main.scrollTo({ top: 0, behavior: "instant" }); }
    afterRender();
    // The first start of 1.77, once: every desk is in Personal, and the
    // sheet offers a name for some of them (frame you-0). Later is fine.
    if (o.personal && state.desks.orgs.length < 2 && o.desks.length > 1 && !store.get("snyvi.org0")) { store.set("snyvi.org0", 1); act("orgSheet", "new"); }
  }
