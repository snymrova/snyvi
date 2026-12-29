/* The window's frame.
 *
 * In the native window the page is the frame: there is no title bar. The
 * header rows -- the sidebar's brand row, the rail's empty top, a desk's
 * header -- carry data-tauri-drag-region, which the window's own script
 * answers (a drag moves the window, a double-click maximises it), and this
 * draws the bar's three buttons at the window's top right corner, whatever
 * the panes are doing, and does what the bar's did; the document's head
 * (#chrome) drags too, and leaves them the corner. Shown only once the
 * window says the page may: a window older than this page refuses, and
 * keeps its own bar. Not on macOS, where the traffic lights stay the
 * system's, over the brand row, and the page only leaves them room.
 *
 * Fetched by app.js only where there is a window to ask -- a browser tab
 * never carries it. The same seam as desk.js, and bench/bytes.mjs prices it
 * on the deferred rows. `data-frame` on the root is what the stylesheet
 * below keys on, and nothing else sets it.
 */

const CSS = `
.win { position: fixed; top: 14px; right: 10px; z-index: var(--z-sticky); display: flex; gap: 2px; }
.win[hidden] { display: none; }
.wb { display: grid; place-items: center; width: 30px; height: 28px; border-radius: var(--r-sm); color: var(--fg-3); transition: background var(--t), color var(--t); }
.wb:hover { background: var(--rule); color: var(--fg); }
.wb-close:hover { background: #c0392b; color: #fff; }
.win .wb-restore, .win[data-max="1"] .wb-max { display: none; }
.win[data-max="1"] .wb-restore { display: block; }
:root[data-frame="page"] .rail-grip { display: block; position: absolute; top: 0; left: 0; right: 0; height: 60px; }
/* Room for the buttons where the rail is not there to hold them: in the
   document's head, and in a desk's header, when the rail is folded, has
   nothing in it, or is a sheet -- the desk's already leaves the rail
   button 30px, and the three want 102px more. A panel in full view hides
   the rail without folding it, so it asks for the same room. */
:root[data-frame="page"][data-rail="0"] #chrome, :root[data-frame="page"]:has(#rail.empty) #chrome { padding-right: 112px; }
:root[data-frame="page"][data-view="desk"]:is([data-rail="0"], [data-full]) .dk-head, :root[data-frame="page"][data-view="desk"]:has(#rail.empty) .dk-head { padding-right: 132px; }
:root[data-frame="mac"] .side-head { padding-left: 84px; }
/* Folded to its rail the sidebar is narrower than the traffic lights: its
   icons start under them, and the page's bar starts after them. */
:root[data-frame="mac"][data-side="0"] .side-head { padding: 40px 0 4px; }
:root[data-frame="mac"][data-side="0"] #chrome { padding-left: 36px; }
@media (max-width: 1100px) {
  :root[data-frame="page"] #chrome { padding-right: 112px; }
  :root[data-frame="page"][data-view="desk"] .dk-head { padding-right: 132px; }
}
`;

const svg = (d, cls) => `<svg${cls ? ` class="${cls}"` : ""} viewBox="0 0 12 12" width="12" height="12" fill="none" stroke="currentColor" stroke-width="1.2" stroke-linecap="round">${d}</svg>`;
const BUTTONS =
  `<button class="wb" data-win="min" data-tip="Minimise" aria-label="Minimise window">${svg('<path d="M1.5 6.5h9"/>')}</button>` +
  `<button class="wb" data-win="max" data-tip="Maximise" aria-label="Maximise window">${svg('<rect x="1.5" y="1.5" width="9" height="9" rx="1.2"/>', "wb-max")}${svg('<path d="M3.5 3.5V2.5a1 1 0 0 1 1-1h5a1 1 0 0 1 1 1v5a1 1 0 0 1-1 1H8.5"/><rect x="1.5" y="3.5" width="7" height="7" rx="1"/>', "wb-restore")}</button>` +
  `<button class="wb wb-close" data-win="close" data-tip="Close" aria-label="Close window">${svg('<path d="M2 2l8 8M10 2l-8 8"/>')}</button>`;

/* The desk's keys, in the help box. A desk exists only in the window, so
 * the keys for one are the window's to tell of, in the box the `?` opens
 * everywhere -- at the end of the second column. */
const HELP =
  `<section><h3>On a desk</h3>` +
  `<div class="hk"><span>Desk / reading view</span><span class="keys"><kbd>ctrl</kbd><kbd>\`</kbd></span></div>` +
  `<div class="hk"><span>Focus a panel by slot</span><span class="keys"><kbd>ctrl</kbd><kbd>alt</kbd><kbd>1</kbd><i>–</i><kbd>4</kbd></span></div>` +
  `<div class="hk"><span>The focused panel alone</span><span class="keys"><kbd>ctrl</kbd><kbd>alt</kbd><kbd>Z</kbd></span></div>` +
  `<div class="hk"><span>Next / previous panel</span><span class="keys"><kbd>ctrl</kbd><kbd>alt</kbd><kbd>]</kbd><i>/</i><kbd>[</kbd></span></div>` +
  `<div class="hk"><span>New panel</span><span class="keys"><kbd>ctrl</kbd><kbd>alt</kbd><kbd>N</kbd></span></div>` +
  `<div class="hk"><span>Close the panel (Undo in the rail)</span><span class="keys"><kbd>ctrl</kbd><kbd>alt</kbd><kbd>W</kbd></span></div>` +
  `<div class="hk"><span>Stop / start the panel</span><span class="keys"><kbd>ctrl</kbd><kbd>alt</kbd><kbd>R</kbd></span></div>` +
  `<div class="hk"><span>Move the panel</span><span class="keys"><kbd>ctrl</kbd><kbd>alt</kbd><kbd>shift</kbd><i>+</i>arrow</span></div>` +
  `<div class="hk"><span>Rename the panel</span><span class="keys"><kbd>F2</kbd></span></div>` +
  `<div class="hk"><span>Move a desk's row in the sidebar</span><span class="keys"><kbd>alt</kbd><kbd>↑</kbd><i>/</i><kbd>↓</kbd></span></div>` +
  `<div class="hk"><span>Copy / paste</span><span class="keys"><kbd>ctrl</kbd><kbd>shift</kbd><kbd>C</kbd><i>/</i><kbd>V</kbd></span></div>` +
  `<div class="hk"><span>Scroll the scrollback</span><span class="keys"><kbd>shift</kbd><i>+</i>wheel</span></div>` +
  `<p class="help-note">Every other key goes to the shell in the focused panel.</p></section>`;

/** `root` is the document element, `$` the page's querySelector. Asks the
 *  window first, and draws nothing until it answers yes. */
export function frame(root, $) {
  const tauri = window.__TAURI_INTERNALS__;
  if (!tauri) return;
  const win = (cmd, args) => tauri.invoke("plugin:window|" + cmd, args);
  return win("is_maximized").then(max => {
    const s = document.createElement("style");
    s.id = "frame-css";
    s.textContent = CSS;
    document.head.append(s);
    // The card's rows arrive with the about chunk the first time it opens
    // (ui/about.js), which says so on the card; the window's own rows go in
    // then, or now if a reader beat this chunk to it.
    const help = $("#help"), more = () => help.querySelector("#help-col-2")?.insertAdjacentHTML("beforeend", HELP);
    help.querySelector(".hk") ? more() : help.addEventListener("snyvi:help", more, { once: true });
    const mac = /^Mac/.test(navigator.platform);
    root.dataset.frame = mac ? "mac" : "page";
    if (mac) return;
    const el = document.createElement("div");
    el.className = "win"; el.id = "win";
    el.innerHTML = BUTTONS;
    document.body.append(el);
    const wb = w => el.querySelector(`[data-win=${w}]`), btn = wb("max");
    // Full screen is not maximised, and the desktop refuses a maximise
    // while it lasts, so the square there would do nothing. A diagram's fill
    // asks the engine for it, the desktop's own key gives it, and a page
    // reloaded under it forgets it ever asked -- the window only knows the
    // screen it fills. There the button is Restore, and leaves it.
    const whole = () => !!document.fullscreenElement || (innerWidth >= screen.width && innerHeight >= screen.height);
    const show = m => {
      const f = !m && whole(), tip = f ? "Leave full screen" : m ? "Restore" : "Maximise";
      el.dataset.max = m || f ? "1" : "0"; el.dataset.full = f ? "1" : "0";
      btn.dataset.tip = tip; btn.setAttribute("aria-label", f ? tip : tip + " window");
    };
    const refresh = () => win("is_maximized").then(show, () => {});
    show(max);
    wb("min").addEventListener("click", () => win("minimize"));
    btn.addEventListener("click", () => el.dataset.full !== "1" ? win("toggle_maximize").then(refresh)
      : document.fullscreenElement ? document.exitFullscreen().catch(() => {})
      : win("set_fullscreen", { value: false }).then(refresh, () => {}));
    wb("close").addEventListener("click", () => win("close"));
    window.addEventListener("resize", refresh);
  }, () => {});
}

/** The other windows (2.7). A window shows one organization, and the window
 *  program knows which one each has: this page says its own, hears the
 *  others', and asks for one by its number. A program from before 2.7 refuses
 *  the first word, and then `win.can` is never set and nothing offers a new
 *  window. */
export function windows({ state, orgNow, pickOrg, showDesk }) {
  const { invoke } = window.__TAURI_INTERNALS__, w = state.win, all = () => (state.desks && state.desks.orgs) || [];
  let said = "", own = 0;
  const hear = j => { w.others = j.others; w.lead = j.lead; };
  const tell = async o => {
    // The name is the title's, and with one organization there is nothing to
    // tell apart: the window stays "snyvi".
    const name = all().length > 1 ? o.name : "", key = `${o.id} ${name}`;
    if (key === said) return;
    said = key;
    const j = await invoke("showing", { org: o.id, name });
    w.can = true;
    hear(j);
    if (!j.taken) { own = o.id; return; }
    // Another window has it: this one's desk was moved there, or the
    // organization it was opened on is gone. It goes back to its own, or to
    // one no window shows; with neither, two windows show the same.
    const back = all().find(x => x.id === own && x.id !== o.id) || all().find(x => x.id !== o.id && !j.others.includes(x.id));
    if (back) { said = ""; pickOrg(back.id); }
  };
  w.say = o => { if (o) tell(o).catch(() => {}); };
  /** Organization `id`'s window, come forward on `desk`; with `make`, made
   *  when there is none. False when it is this window's own to show. */
  w.open = (id, make, desk = null) => invoke("org_window", { org: id, name: all().find(o => o.id === id)?.name || "", desk, make });
  addEventListener("snyvi-windows", e => hear(e.detail));
  addEventListener("snyvi-go", e => showDesk(e.detail, true));
  w.say(orgNow());
}
