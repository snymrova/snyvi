  // ---------- 2.1: Peep ----------
  /* ui/app/04c-peep.js: a part of app.js. The page's side of Peep
   * (ui/peep.js), fetched on the first one: a row or a ref on Today, ⌥ and a
   * click on a document or a desk anywhere, or On you opened off a desk
   * (corner.js hands its tray here, D1). */
  let peepMod = null, peepLoading = null;
  const peepUse = () => (peepLoading ||= chunk("peep")
    .then(m => (peepMod ||= m.init({ api: p => (capability ? deskApi(p) : fetch(p).then(r => r.json())), deskApi, rel, corner: cornerUse,
      showDoc: id => showDoc(id, true), showDesk: (id, push = true) => showDesk(id, push), showBrowse: (root, path) => showBrowse(String(root), path, true), sayErr,
      trayClosed: () => cornerMod?.trayShut?.() })))
    .catch(e => { peepLoading = null; throw e; }));
  /** Peep `ref`, opened from `from`: the chunk is fetched the first time. */
  const peep = (ref, from, o) => peepUse().then(m => m.open(ref, from, o), () => toast("Peep did not load"));
  const walkThrough = keys => peepUse().then(m => m.walk(keys), () => {});
  /** On you's tray, drawn by corner.js, shown in a Peep at the side off a
   *  desk; a desk's rail keeps its own. Null takes it down. */
  const peepTray = html => {
    if (html == null) { peepMod?.tray(null); return; }
    peepUse().then(m => m.tray(html), () => {});
  };
  // ⌥ and a click on a document or a desk: a Peep of it, the page left be.
  document.addEventListener("click", e => {
    if (!e.altKey || e.metaKey || e.ctrlKey || e.shiftKey || e.button) return;
    const a = e.target.closest("a[data-id], a[data-desk], .k-row[data-id]");
    if (!a) return;
    e.preventDefault(); e.stopPropagation();
    if (a.dataset.desk !== undefined) peep({ kind: "desk", v: +a.dataset.desk }, a);
    else peep({ kind: "doc", v: a.dataset.id }, a);
  }, true);
