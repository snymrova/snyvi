  // ---------- 2.0: the list of documents ----------
  /* ui/app/04a-library.js: a part of app.js. The page's side of Documents
   * (ui/library.js): its route, and what the screen is handed. Until 2.6 the
   * Inbox and the Library were two rows onto it; it is one place now, which
   * opens on what waits, and on everything when nothing does. `/inbox` is
   * its address, `/library` still leads here. */
  /* Projects hidden from Documents (2.0; 1.x hid a project's row in the
   * sidebar). A view, per reader, kept as the folds are: the project keeps
   * every document, in search, at its own URL and in the list's project
   * filter, where choosing it shows it again. What changes is that its
   * documents leave the lists, until something new lands in it: an agent's
   * next document is never hidden by a choice made before it was written. */
  const away = saved("snyvi.away");
  function hideProject(pid, hide) {
    const k = String(pid);
    if (hide === away.has(k)) return;
    if (hide) away.add(k); else away.delete(k);
    save("snyvi.away", away);
    if (libOn && state.view === libOn) libMod.hidden(pid, hide);
  }
  /** Documents. As Recent (`/inbox?recent`) it opens on everything, whatever
   *  waits. Asked for again in place, the list on screen reads its rows again. */
  async function showInbox(push = true, recent = push ? false : !!state.recent) {
    if (!push && libOn && state.view === "inbox") return libMod.refresh();
    if (push) leave();
    offDesk();
    state.recent = recent;
    state.view = "inbox"; state.doc = null; state.previous = null; state.comparing = null; state.browseRoot = null;
    document.title = "Documents · snyvi";
    if (push) history.pushState({ inbox: true }, "", recent ? "/inbox?recent" : "/inbox");
    try { libMod = await chunk("library"); }
    catch (e) { toast("Could not open that page", { sub: e }); return; }
    if (state.view !== "inbox") return;
    docEl.replaceChildren();
    if (push) { swapIn(); main.scrollTo({ top: 0, behavior: "instant" }); }
    afterRender();
    libOn = "inbox";
    // A desk's "Documents" row comes here for that desk's only, with what its
    // rail was narrowed to: "7 html words" (read once).
    let desk = 0, type, q; try { [desk, type, ...q] = (sessionStorage.getItem("snyvi.inbox.desk") || "").split(" "); sessionStorage.removeItem("snyvi.inbox.desk"); } catch {}
    await libMod.show({ recent, desk: +desk, type, q: q?.join(" "), host: docEl, main, side: tocEl, rail, here: () => state.view === "inbox", waiting: waitingRow, rel, plural, size: fmtSize, file: act, fetchDoc, toast,
      // A project's folder and the reader's home, so two of one name are told apart.
      projects: () => state.tree.map(p => [p.id, p.name]), deskName: id => state.desks?.desks.find(d => d.id === id)?.name,
      root: id => state.tree.find(p => p.id === id)?.root || "", home: () => state.desks?.home || "",
      openDoc: id => showDoc(id, true), next: openNext, clear: clearQueue, start: () => showHelp(true), pin,
      renameProject: async (id, name) => {
        if (!(await post(`/api/projects/${id}/rename`, { name }))?.ok) return false;
        await applyRename("project", id);
        return true;
      },
      away: () => away, hide: hideProject, menu: (el, byKey) => { const r = el.getBoundingClientRect(); act("open", el, r.left, r.bottom + 4, byKey); },
      gone: () => gone, remove: (d, place, byKey) => deleteDoc(d, null, byKey, place),
      removed: async () => (capability ? await deskApi("/api/removed") : await (await fetch("/api/removed")).json()).items.filter(r => r.kind !== "note" && r.kind !== "panel"),
      restore: async r => {
        if (r.kind === "desk") { await deskApi(r.restore, {}); await loadDesks(); return true; }
        return !!(await post(r.restore, r.kind === "aside" || r.kind === "lately" ? { ids: [Number(r.id)] } : null))?.ok;
      } });
  }
  /** Called wherever the page marks where it is (02a-nav.js): the list lets
   *  go of its rows and its preview once the Stage shows something else, and
   *  while it is up it is drawn again, for an Undo offered, taken or over. */
  function libLeft() {
    if (!libOn) return;
    if (state.view !== libOn) { libOn = ""; libMod.hide(); } else libMod.again();
  }
  /** A document came, was read or was put away while the list is on the
   *  Stage: it is asked for again. */
  function listAgain() { if (libOn && state.view === libOn) libMod.refresh(); else if (state.view === "inbox") showInbox(false); }
