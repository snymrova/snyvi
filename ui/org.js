/* An organization, records first (plan 9a256f6332, release 2): the shell
 * with its left side, Today, and what the business knows: About, People,
 * Knowledge with its handbook, a record's page, and what a paste became.
 * The frames are on board `org` (design/org/): 2, 3, 5, 7, 10, 20, 22, 28.
 * Setup, 1 and 13, is its own chunk (org-setup.js), fetched when it is asked
 * for. Release 3, the agent's loop, is a second (org-loop.js), fetched as
 * this opens: Access, the Log, a proposal and a gap opened, Pause, the box
 * Ctrl K opens, and the "You · Agent" switch. Release 4, Do, is a third
 * (org-do.js): Work, a task, Notes and Documents.
 * Release 5 is a fourth (org-talk.js): Conversations, a reply in every
 * state of being sent, Integrations, and what may go out on its own.
 *
 * A chunk the palette fetches for `> Organization`, on any desk. It draws
 * over the page, so nothing under it moves, and the desk stays where it
 * was: "Agents" on the left side is this shrinking to that side, with the
 * desk and its panels in use beside it.
 *
 * Everything here is a desk route behind the capability (api_org.rs). The
 * page never writes a record an agent proposed except by the reader's Yes,
 * and never sets a level except by their press. After each change it reads
 * the lot again, and again when the daemon says the records moved
 * (`snyvi-org`, from the events stream).
 */

let S = null;

const STYLE = `
.org-lb { position: fixed; inset: 0; z-index: var(--z-dialog); display: grid; grid-template-columns: 190px minmax(0, 1fr); background: var(--bg); color: var(--fg); font-size: var(--fs-ui); line-height: 1.45; }
.org-lb.dock { inset: 0 0 0 auto; width: 360px; grid-template-columns: minmax(0, 1fr); border-left: 1px solid var(--rule-2); box-shadow: var(--shadow); }
.org-lb.dock .org-side { display: none; }
/* 1.77: in the window, not over it. The page's left side has the
 * organization's rows, so the screen is its main column alone, and the
 * page scrolls it. */
.org-lb.in { position: static; inset: auto; z-index: auto; grid-template-columns: minmax(0, 1fr); background: none; }
.org-lb.in .org-main { overflow: visible; }
.org-hd { display: flex; align-items: center; gap: 12px; flex-wrap: wrap; margin: 0 0 14px; }
.org-dks { display: grid; grid-template-columns: repeat(auto-fill, minmax(170px, 1fr)); gap: 8px; }
.org-dks .org-card { padding: 8px 12px; }
.org-dks small { display: block; }
.org-lb * { box-sizing: border-box; }
.org-side { display: flex; flex-direction: column; gap: 2px; padding: 10px 8px; background: var(--rail); border-right: 1px solid var(--rule); min-width: 0; overflow: auto; }
.org-side h5, .org-h { margin: 12px 6px 3px; font-size: var(--fs-micro); font-weight: 600; letter-spacing: .05em; text-transform: uppercase; color: var(--fg-3); }
.org-h { margin: 14px 0 4px; }
.org-nav { display: flex; gap: 7px; align-items: center; width: 100%; padding: 4px 6px; border: 0; border-radius: var(--r-sm); background: none; color: inherit; font: inherit; text-align: left; white-space: nowrap; overflow: hidden; cursor: pointer; }
.org-nav small { margin-left: auto; color: var(--fg-3); }
.org-nav:hover { background: var(--bg-raise); }
.org-nav[aria-current="page"] { background: var(--bg-raise); box-shadow: 0 0 0 1px var(--rule); }
.org-nav[aria-disabled="true"] { color: var(--fg-3); cursor: default; background: none; }
.org-name { padding: 4px 6px; font-weight: 650; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
.org-main { min-width: 0; overflow: auto; padding: 18px 24px 40px; }
.org-main > * { max-width: 1040px; }
.org-main h3 { margin: 0; font-size: var(--fs-h3); font-weight: 650; }
.org-top { display: flex; align-items: baseline; gap: 10px; flex-wrap: wrap; }
.org-mu, .org-main small { color: var(--fg-3); font-size: var(--fs-small); }
.org-u { margin-left: auto; display: flex; gap: 6px; align-items: center; flex-wrap: wrap; }
.org-wn { color: var(--warn); } .org-ok { color: var(--ok); }
.org-lb button.b { padding: 3px 10px; border: 1px solid var(--rule-2); border-radius: var(--r-sm); background: var(--bg-raise); color: var(--fg); font: inherit; white-space: nowrap; cursor: pointer; }
.org-lb button.b.p { background: var(--accent); border-color: var(--accent); color: var(--bg); }
.org-lb button.b[aria-pressed="true"] { border-color: var(--accent); color: var(--accent); }
.org-lb button.l { padding: 0; border: 0; background: none; color: var(--accent); font: inherit; text-align: left; cursor: pointer; }
.org-lb button.l.t { color: var(--fg); }
.org-lb button.b.sm { padding: 0 9px; font-size: var(--fs-small); }
.org-lb button.l:hover { text-decoration: underline; }
.org-lb :is(input, select, textarea) { padding: 4px 8px; border: 1px solid var(--rule); border-radius: var(--r-sm); background: var(--bg-raise); color: var(--fg); font: inherit; min-width: 0; }
.org-lb textarea { width: 100%; min-height: 160px; font-family: var(--mono); font-size: var(--fs-small); resize: vertical; }
.org-card { border: 1px solid var(--rule); border-radius: var(--r-md); background: var(--bg-raise); padding: 2px 14px; }
.org-card.pad { padding: 10px 14px; }
.org-li { display: flex; gap: 10px; align-items: baseline; padding: 7px 0; border-top: 1px solid var(--rule); }
.org-li:first-child { border-top: 0; }
.org-li > div { flex: 1; min-width: 0; }
.org-li small { display: block; }
.org-li > b { white-space: nowrap; }
.org-li > b.k { flex: 0 0 92px; }
.org-by { white-space: nowrap; }
.org-sel { box-shadow: inset 3px 0 0 var(--accent); background: color-mix(in srgb, var(--fg) 6%, transparent) !important; }
.org-seg { display: inline-flex; gap: 2px; padding: 2px; border: 1px solid var(--rule-2); border-radius: var(--r-pill); }
.org-lb .org-seg button.b { padding: 1px 10px; border: 0; border-radius: var(--r-pill); background: none; color: var(--fg-2); }
.org-lb .org-seg button.b[aria-pressed="true"] { background: var(--fg); color: var(--bg); }
.org-em { border: 1px dashed var(--rule-2); border-radius: var(--r-md); padding: 9px 14px; color: var(--fg-3); }
.org-tag { display: inline-block; padding: 1px 8px; border: 0; border-radius: var(--r-pill); background: color-mix(in srgb, var(--fg) 9%, transparent); color: var(--fg-2); font: inherit; font-size: var(--fs-micro); white-space: nowrap; }
.org-tag.org-wn { color: var(--warn); background: color-mix(in srgb, var(--warn) 15%, transparent); }
.org-tag.org-ok { color: var(--ok); background: color-mix(in srgb, var(--ok) 15%, transparent); }
button.org-tag { cursor: pointer; } button.org-tag[aria-pressed="true"] { background: var(--fg); color: var(--bg); }
.org-pb { display: flex; gap: 8px; align-items: flex-start; margin: 12px 0 4px; padding: 8px 10px; border: 1px dashed var(--rule-2); border-radius: var(--r-md); }
.org-pb.first { border-color: var(--accent); background: var(--bg-raise); }
.org-pb textarea { min-height: 34px; height: 34px; border: 0; background: none; font-family: inherit; font-size: inherit; resize: none; }
.org-pb textarea.has { height: 120px; resize: vertical; }
.org-pb [hidden] { display: none; }
.org-st { display: grid; grid-template-columns: repeat(3, minmax(0, 1fr)); gap: 10px; margin: 12px 0; }
.org-st small { display: block; margin: 3px 0 8px; }
.org-n { display: inline-block; width: 18px; height: 18px; margin-right: 6px; border-radius: 50%; background: var(--rail); text-align: center; font-size: var(--fs-micro); line-height: 18px; }
.org-two { display: grid; grid-template-columns: minmax(0, 1fr) 280px; gap: 0 24px; align-items: start; }
.org-cols { display: grid; grid-template-columns: repeat(2, minmax(0, 1fr)); gap: 0 18px; align-items: start; }
.org-side2 { align-self: stretch; padding-left: 18px; border-left: 1px solid var(--rule); min-width: 0; }
.org-fx { display: grid; grid-template-columns: repeat(auto-fill, minmax(150px, 1fr)); gap: 8px; margin: 12px 0; }
.org-fx div { padding: 7px 10px; border: 1px solid var(--rule); border-radius: var(--r-sm); background: var(--bg-raise); overflow-wrap: anywhere; }
.org-fx small { display: block; font-size: var(--fs-micro); }
/* 1.78: a record's fields, a row each: its name, its value, and who set it
   from what. A guess is dashed until the reader says it is right. */
.org-fs { margin: 12px 0; border: 1px solid var(--rule); border-radius: var(--r-sm); background: var(--bg-raise); }
.org-fs > div { display: grid; grid-template-columns: minmax(0, 1fr) auto; gap: 0 10px; align-items: baseline; padding: 7px 10px; border-top: 1px solid var(--rule); }
.org-fs > div:first-child { border-top: 0; }
.org-fs .n { color: var(--fg-3); font-size: var(--fs-micro); }
.org-fs .a { grid-row: span 2; align-self: center; white-space: nowrap; }
.org-fs .v { overflow-wrap: anywhere; }
.org-fs small { display: block; color: var(--fg-3); font-size: var(--fs-micro); overflow-wrap: anywhere; }
.org-fs .g { border: 1px dashed var(--warn); border-radius: var(--r-xs); padding: 0 5px; color: var(--warn); }
.org-fs .o { opacity: .6; }
.org-fs input { width: 100%; font: inherit; }
.org-md { font-size: var(--fs-body-s); line-height: 1.6; overflow-wrap: anywhere; }
.org-mu + .org-md, .org-mu + .org-fx { margin-top: 14px; }
.org-md h4 { margin: 13px 0 1px; font-size: var(--fs-ui); }
.org-md > h4:first-child { margin-top: 0; }
.org-md p { margin: 0 0 6px; color: var(--fg-2); }
.org-md :is(ul, ol) { margin: 0 0 6px; padding-left: 20px; color: var(--fg-2); }
.org-md code { font-family: var(--mono); font-size: .92em; }
/* 2.2: a body the daemon drew is a document's prose, at a record's size. */
.org-md.prose :is(h1, h2, h3, h4, h5, h6) { margin: 13px 0 1px; font-size: var(--fs-ui); line-height: 1.45; }
.org-md.prose > :first-child { margin-top: 0; }
.org-md.prose :is(table, pre, blockquote) { margin: 8px 0; }
.org-md.prose .anchor { display: none; }
.org-ck { padding: 0 4px; border-radius: var(--r-xs); background: color-mix(in srgb, var(--warn) 16%, transparent); }
.org-sg { margin: 8px 0; padding: 6px 0 6px 12px; border-left: 3px solid var(--warn); }
.org-sg small { display: block; margin: 2px 0 4px; }
.org-sg.tint { margin: 0 -14px; padding: 7px 14px; border-left: 0; border-top: 1px solid var(--rule); background: color-mix(in srgb, var(--warn) 12%, transparent); }
.org-pre { margin: 6px 0; padding: 9px 11px; max-height: 260px; overflow: auto; border: 1px solid var(--rule); border-radius: var(--r-sm); background: var(--bg-raise); font-family: var(--mono); font-size: var(--fs-micro); line-height: 1.6; white-space: pre-wrap; overflow-wrap: anywhere; }
.org-raw { margin: 6px 0; padding: 10px 12px; border: 1px dashed var(--rule-2); border-radius: var(--r-sm); background: var(--bg-raise); white-space: pre-wrap; overflow-wrap: anywhere; }
.org-tb { display: grid; grid-template-columns: minmax(120px, 1.2fr) minmax(70px, .7fr) minmax(0, 2fr) minmax(90px, .9fr); }
.org-tb > * { padding: 6px 8px 6px 0; border-top: 1px solid var(--rule); min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
.org-tb small { display: block; overflow: hidden; text-overflow: ellipsis; }
.org-tb > .t { border-top: 0; font-size: var(--fs-micro); color: var(--fg-3); text-transform: uppercase; letter-spacing: .05em; }
.org-lb .org-tb > .t button.l { color: inherit; font: inherit; letter-spacing: inherit; text-transform: inherit; }
.org-fl { display: flex; gap: 6px; align-items: center; flex-wrap: wrap; margin: 12px 0; }
.org-fl input { margin-left: auto; width: 180px; }
.org-form { display: grid; gap: 8px; margin: 12px 0; }
.org-form .r { display: flex; gap: 8px; }
.org-form .r input { flex: 1; }
.org-lev { display: grid; grid-template-columns: 130px 1fr; gap: 6px; align-items: center; padding: 6px 0; border-top: 1px solid var(--rule); }
.org-lev:first-child { border-top: 0; }
.org-log { display: grid; grid-template-columns: 110px 1fr; gap: 3px 10px; }
/* 2.0: the part under Today stands in Today's column and speaks its kit:
   the same heads, rows a hover tint with no box, the note bar's field. */
.td-org .org-main { padding: 0 0 var(--sp-7); }
.td-org .k-sec-h { margin: var(--sp-7) calc(var(--sp-4) * -1) var(--sp-2); }
.td-org .k-empty { margin: 0 calc(var(--sp-4) * -1); }
.org-wk { font-size: var(--fs-2); font-weight: 400; color: var(--fg-3); font-variant-numeric: tabular-nums; }
.td-org .org-pb { align-items: center; min-height: 36px; margin: var(--sp-6) calc(var(--sp-4) * -1) 0; padding: 0 var(--sp-2) 0 var(--sp-4); border: 1px solid var(--rule-2); border-radius: var(--r-2); background: var(--bg-raise); }
.td-org .org-pb:focus-within { border-color: var(--accent); }
.td-org .org-pb textarea { height: 34px; padding: 7px 0; overflow: hidden; font-size: var(--fs-3); line-height: 20px; border: 0; outline: 0; }
.td-org .org-pb textarea.has { height: 120px; overflow: auto; }
.td-org .org-pb select { height: 28px; padding: 0 var(--sp-3); font-size: var(--fs-2); }
.td-org .org-pb:has(textarea.has) { align-items: flex-end; }
.td-org .org-pb > .org-u { flex-wrap: nowrap; padding: var(--sp-3) 0; }
.org-shelf { margin: 0 calc(var(--sp-4) * -1); }
.org-shelf > .org-li { align-items: center; gap: var(--sp-4); min-height: 44px; padding: var(--sp-3) var(--sp-4); border-top: 0; border-radius: var(--r-1); font-size: var(--fs-3); }
.org-shelf > .org-li:hover { background: var(--rule); }
.org-shelf > .org-li small { font-size: var(--fs-2); color: var(--fg-3); }
.org-shelf > .org-li > b.k { flex: 0 0 48px; font-size: var(--fs-1); font-weight: 600; color: var(--fg-3); }
.org-step { cursor: default; }
.org-step:hover { background: none; }
.org-step .org-n { flex: none; width: 20px; height: 20px; margin: 0; border-radius: 50%; background: var(--rule); color: var(--fg-2); font-size: var(--fs-1); font-weight: 600; line-height: 20px; text-align: center; }
.org-may { margin: var(--sp-6) 0 0; font-size: var(--fs-2); color: var(--fg-3); }
`;

const LEVELS = ["none", "read", "propose", "do"];
const SOURCES = [["whatsapp", "WhatsApp"], ["telegram", "Telegram"], ["instagram", "Instagram"], ["email", "Email"], ["other", "Other"]];
const GUESS = "[guess]";
/* The left side, as the frames draw it. A row with no view yet is there so
 * the shape is, and says nothing happens: its screen comes with its release. */
/* Which list a record's page belongs under. */
/* 2.4: a kind the business named itself has no entry, and is under Records. */
const HOME = new Proxy({ about: "about", collection: "knowledge", desk: "about", person: "people", page: "knowledge", handbook: "knowledge", paste: "today", goal: "work", task: "work", message: "conversations", service: "integrations", routine: "routines", skill: "routines", review: "review", number: "numbers", dashboard: "numbers" }, { get: (t, k) => t[k] || "records" });
const HOME_NAME = { records: "Records", people: "People", knowledge: "Knowledge", today: "Today", about: "About", work: "Work", conversations: "Conversations", integrations: "Integrations", routines: "Routines", review: "Weekly review", numbers: "Numbers" };

/** Open the organization of the desk `ctx.desk`.
 *  `ctx` is { capability, desk, esc, toast, keys() }. */
export async function show(ctx) {
  if (!document.getElementById("org-style")) {
    const s = document.createElement("style");
    s.id = "org-style"; s.textContent = STYLE;
    document.head.append(s);
  }
  close();
  const el = document.createElement("div");
  // 1.77: with a host (the page's middle) it is a view of the window: no
  // dialog, no Ctrl K of its own, and Escape closes nothing.
  el.className = "org-lb in"; el.setAttribute("aria-label", "Organization");
  S = { el, ctx, data: null, view: "today", key: "", whole: null, edit: false, form: null, open: new Set(), filter: "", q: "", from: document.activeElement,
    loop: null, pid: 0, gid: 0, before: null, pedit: false, psay: false, agent: false, agentText: "", logf: "", ask: null,
    do: null, tab: "goals", wf: "", nf: "open", notes: [], docs: [], doc: null, docf: "", dq: "", tsay: false, nsay: 0,
    talk: null, ticks: new Set(), cedit: false, csay: false, cwhy: false, older: false, keys: null, snew: null, os: "", went: null, rf: "", rskip: 0, replay: null,
    run: null, rd: null, rtab: "", rid: 0, redit: false, leave: false, orgs: null,
    num: null, nd: null, ntab: "", ndash: null, nfig: null, nsrc: "",
    kind: null, kn: "", kv: "table", kf: "", kq: "", ksort: null };
  /* 2.2: a proposal, a gap and a paste open over the page, in a Peep, so
   * the list they were opened from stays where it was under them. `over` is
   * the element the Peep is handed; `under` is the screen behind it. Both
   * take the same presses, and `$` finds a field in whichever is in front. */
  const over = document.createElement("div");
  over.className = "org-lb in org-over";
  S.over = over; S.under = null; S.peeped = false;
  S.$ = sel => (S.under && over.querySelector(sel)) || el.querySelector(sel);
  for (const n of [el, over]) {
    n.addEventListener("click", onClick);
    n.addEventListener("input", onInput);
    n.addEventListener("keydown", onKey);
  }
  el.addEventListener("paste", onPaste);
  // The event names the organization (1.77). A screen whose host drew
  // something else over it is gone, and says so by closing.
  S.moved = e => { if (S && !S.el.isConnected) return close(); if (S && (!e.detail || !S.data || e.detail.org === S.data.org?.id)) { clearTimeout(S.soon); S.soon = setTimeout(() => S && !S.edit && !typing() && load(), 150); } };
  window.addEventListener("snyvi-org", S.moved);
  ctx.host.replaceChildren(el);
  const s = S;
  try { s.loop = await import(`/assets/org-loop.js${new URL(import.meta.url).search}`); s.loop.style(); }
  catch (e) { ctx.toast("Part of the organization did not load", { sub: e }); }
  try { s.do = await import(`/assets/org-do.js${new URL(import.meta.url).search}`); s.do.style(); }
  catch (e) { ctx.toast("Part of the organization did not load", { sub: e }); }
  try { s.talk = await import(`/assets/org-talk.js${new URL(import.meta.url).search}`); s.talk.style(); }
  catch (e) { ctx.toast("Part of the organization did not load", { sub: e }); }
  try { s.run = await import(`/assets/org-run.js${new URL(import.meta.url).search}`); s.run.style(); }
  catch (e) { ctx.toast("Part of the organization did not load", { sub: e }); }
  try { s.num = await import(`/assets/org-num.js${new URL(import.meta.url).search}`); s.num.style(); }
  catch (e) { ctx.toast("Part of the organization did not load", { sub: e }); }
  // 2.4: the business's own kinds as a table and a board, and a sheet brought in.
  try { s.kind = await import(`/assets/org-kind.js${new URL(import.meta.url).search}`); s.kind.style(); }
  catch (e) { ctx.toast("Part of the organization did not load", { sub: e }); }
  if (S !== s) return;
  await load();
  if (S !== s) return;
  S.quiet = true; await goAt(ctx.view || "today", ctx.at || ""); if (S === s) S.quiet = false;
}

/* A place by its address: a section, and what is open in it (a record's
 * key, `p:12` for a proposal, `g:3` for a gap). */
async function goAt(view, k) {
  const s = S, m = /^([pg]):(\d+)$/.exec(k || "");
  if (!k) return go(view);
  if (!m && !isOver("", k)) return go(HOME[kindOf(k)], k);
  // What opens over the page wants the page under it first.
  if (!s.under) await go(view);
  if (S !== s) return;
  return m ? go(m[1] === "p" ? "proposal" : "gap", "", +m[2]) : go("today", k);
}

/** What the Head's own buttons ask for (02a-nav.js): the box that finds a
 *  record, and the screen as an agent is handed it. */
export async function act(what) {
  const s = S;
  if (!s || !s.el.isConnected || !s.data) return;
  if (what === "box") return s.loop?.box(loopCtx(), true);
  if (what === "agent") { s.agent = !s.agent; await see(); if (S === s) draw(); }
}

/** The page's left side, or its back and forward, names a section: go
 *  there without telling the page it moved. False when no screen is up. */
export async function to(view, k = "") {
  if (!S || !S.el.isConnected || !S.data) return false;
  const s = S;
  s.quiet = true; await goAt(view, k); if (S === s) s.quiet = false;
  return true;
}

export function close() {
  if (!S) return;
  const { el, from, moved, soon, askSoon, under, ctx } = S;
  clearTimeout(soon); clearTimeout(askSoon);
  window.removeEventListener("snyvi-org", moved);
  S = null;
  if (under) ctx.peepClose?.();
  el.remove();
  from?.focus?.();
}

/* Someone is in the middle of a field: a redraw would take their words. */
const typing = () => { const a = document.activeElement; return !!a && (S.el.contains(a) || S.over.contains(a)) && /^(INPUT|TEXTAREA|SELECT)$/.test(a.tagName) && !!a.value; };

async function api(path, body) {
  const { ctx } = S;
  const headers = { "content-type": "application/json", "x-snyvi-capability": ctx.capability };
  const r = await fetch(`/api/desks/${ctx.desk}/org${path}`, body === undefined ? { headers } : { method: "POST", headers, body: JSON.stringify(body) });
  const j = await r.json().catch(() => ({}));
  if (!r.ok) throw new Error(j.error || `HTTP ${r.status}`);
  return j;
}

/* One record whole, as the pages read it: its row's fields beside its body,
 * its file, its history and what came of it. */
const whole = async key => { const j = await api(`/record?key=${encodeURIComponent(key)}`); return { ...j.record, html: j.html, file: j.file, history: j.history, came: j.came, fields: j.fields || [], record: j.record }; };

async function load() {
  const s = S;
  try {
    const data = await api("");
    // Knowledge shows the handbook's lines, which the list does not carry.
    data.handbook = data.records.some(r => r.key === "handbook") ? await whole("handbook").catch(() => null) : null;
    // People's columns are its kind's fields, in the order its list has them.
    const pf = data.records.some(r => r.key === "collections/person") ? await whole("collections/person").catch(() => null) : null;
    data.fields = { person: pf ? pf.body.split("\n").map(l => /^[-*]\s+([^:]+):/.exec(l.trim())?.[1].trim()).filter(Boolean) : [] };
    s.data = data;
    if (s.do) await s.do.load(doCtx());
    if (s.run) await s.run.load(runCtx());
    if (s.key) s.whole = await whole(s.key).catch(() => null);
    if (s.under?.key) s.under.whole = await whole(s.under.key).catch(() => s.under.whole);
    if (s.num) await s.num.load(numCtx());
    if (s.view === "keys") await vaultLoad();
  } catch (e) { s.ctx.toast("Could not read the records", { sub: e }); s.data ||= { name: "", records: [], proposals: [], access: [], log: [], handbook: null }; }
  s.data = { paused: 0, gaps: [], week: { by_agents: 0, answered: 0, unchanged: 0, undone: 0, gaps: 0 }, earned: [], budgets: [], reads: [], ...s.data };
  if (S !== s) return;
  if (s.key && !s.whole) s.key = "";
  await see();
  if (S !== s) return;
  draw();
}

/* What an agent is handed for the screen in view, while the switch is on
 * Agent: the daemon's own text, asked for again whenever the screen moves. */
async function see() {
  const s = S;
  if (!s.agent) return;
  try { s.agentText = (await api(`/seen?view=${encodeURIComponent(s.view)}&key=${encodeURIComponent(s.key)}`)).text; }
  catch (e) { s.agentText = ""; s.ctx.toast("Could not read what an agent is handed", { sub: e }); }
}

/** Go to a view, or to a record's page by its key, or to a proposal or a
 *  gap by its id. */
async function go(view, key = "", id = 0) {
  const s = S;
  s.edit = false; s.form = null; s.pedit = s.psay = false; s.ask = null; s.tsay = false; s.nsay = 0; s.cedit = s.csay = s.cwhy = false; s.redit = s.leave = false;
  // 1.77: Agents is the desk's own row in the window's left side.
  if (view === "agents") return s.ctx.openDesk?.();
  s.el.classList.remove("dock");
  if (isOver(view, key) && s.ctx.peep) s.under ||= { view: s.view, key: s.key, whole: s.whole };
  else if (s.under) { s.under = null; s.peeped = false; s.ctx.peepClose?.(); }
  if (view === "proposal") {
    // What the record says now, beside what it would say.
    const p = s.data.proposals.find(x => x.id === id);
    s.pid = id; s.before = p && !p.new ? await whole(p.key).catch(() => null) : null;
    // A dashboard is seen before the yes, not read as panel text (2.2).
    s.pdash = p?.kind === "dashboard" ? await api(`/numbers?proposal=${id}`).catch(() => null) : null;
    if (S !== s) return;
  } else if (view === "gap") s.gid = id;
  // About is its record's page, when there is one.
  if (view === "about" && !key && s.data.records.some(r => r.key === "about")) key = "about";
  if (key) {
    try { s.whole = await whole(key); }
    catch (e) { return s.ctx.toast("Could not open that record", { sub: e }); }
    if (S !== s) return;
  } else s.whole = null;
  // A view of the talk chunk reads what it shows first: a desk's key names,
  // a service's record of what went out, the proposals Replay sets out.
  const tv = key.startsWith("services/") ? "service" : view;
  if (s.talk && TALK.includes(tv)) {
    try { await s.talk.open(talkCtx(), tv); }
    catch (e) { return s.ctx.toast("Could not open that", { sub: e }); }
    if (S !== s) return;
  }
  if (s.num && (view === "numbers" || /^(numbers|dashboards)\//.test(key))) await s.num.open(numCtx(), view, key);
  if (S !== s) return;
  if (s.run && RUN.includes(view) && !key) {
    try { await s.run.open(runCtx(), view); }
    catch (e) { return s.ctx.toast("Could not open that", { sub: e }); }
    if (S !== s) return;
  }
  if (view !== "service" && !key.startsWith("services/")) s.snew = null;
  if (view === "keys" && !key) {
    try { await vaultLoad(); }
    catch (e) { return s.ctx.toast("Could not read the keys", { sub: e }); }
    if (S !== s) return;
  }
  s.view = view; s.key = key;
  if (view === "setup" && !s.setupMod) {
    try { s.setupMod = await import(`/assets/org-setup.js${new URL(import.meta.url).search}`); }
    catch (e) { s.view = "today"; s.ctx.toast("Could not open setup", { sub: e }); }
    if (S !== s) return;
  }
  await see();
  if (S !== s) return;
  draw();
  s.$(".org-main")?.scrollTo(0, 0);
  // The page keeps its address, its row and its back button in step.
  if (s.ctx.host && !s.quiet) s.ctx.went?.(onNow(), s.view === "proposal" ? `p:${s.pid}` : s.view === "gap" ? `g:${s.gid}` : s.key);
}

/* What opens over the page it was opened from, and not as a page. */
const isOver = (view, key) => view === "proposal" || view === "gap" || (key || "").startsWith("pastes/");
/* Back to the screen under it, or to Today when it was opened by itself. */
const back = () => go(S.under?.view || "today", S.under?.key || "");

// ---------- small things ----------

const when = at => new Date(at * 1000).toLocaleString([], { day: "numeric", month: "short", hour: "2-digit", minute: "2-digit" });
const ago = at => {
  const d = Math.floor((Date.now() / 1000 - at) / 86400);
  return d <= 0 ? "today" : d === 1 ? "yesterday" : d < 30 ? `${d} days ago` : new Date(at * 1000).toLocaleDateString([], { day: "numeric", month: "short" });
};
const who = by => by === "you" ? "you" : by === "file" ? "a file edit" : by || "an agent";
const kindOf = key => key === "about" ? "about" : key === "handbook" ? "handbook" : key.startsWith("people/") ? "person" : key.startsWith("collections/") ? "collection" : key.startsWith("desks/") ? "desk" : key.startsWith("pastes/") ? "paste" : key.startsWith("work/") ? "task" : key.startsWith("goals/") ? "goal" : key.startsWith("conversations/") ? "message" : key.startsWith("services/") ? "service" : key.startsWith("routines/") ? "routine" : key.startsWith("skills/") ? "skill" : key.startsWith("reviews/") ? "review" : key.startsWith("numbers/") ? "number" : key.startsWith("dashboards/") ? "dashboard" : (S?.data?.kinds || []).find(k => key.startsWith(`${k.name}/`))?.name || "page";
const recs = kind => S.data.records.filter(r => r.kind === kind);
const titleOf = key => S.data.records.find(r => r.key === key)?.title || key;
const waitingFor = key => S.data.proposals.filter(p => p.key === key);
const lines = body => body.split("\n").map(l => l.trim()).filter(Boolean);
/* The lines a proposal would add to what the record says now. */
const added = (p, now) => { const have = new Set(lines(now)); return lines(p.body).filter(l => !have.has(l)); };
const bare = l => l.replace(/^[-*]\s+/, "").replace(/^#+\s+/, "").replace(GUESS, "").trim();
const plural = (n, one, many) => `${n} ${n === 1 ? one : many}`;
const fact = (r, name) => (r.facts || []).find(([k]) => k.toLowerCase() === name.toLowerCase())?.[1] || "";
/* Tasks an agent handed back, and tasks it says are finished: both wait on the reader. */
const back0 = () => recs("task").filter(r => r.state === "handed back");
const finished = () => recs("task").filter(r => r.state === "to check");

/** A body as the page reads it: heads, paragraphs, lists, links to other
 *  records, and a guessed line tinted with its "This is right". No HTML of
 *  the body's own is ever let through: every piece is escaped. */
function md(body, key) {
  const { esc } = S.ctx;
  // 2.2: a record's own body comes drawn by the daemon, as a document is
  // (`dress` makes its links and its guessed lines buttons once it is in
  // the page). Text that is no record's whole body is read here, as before.
  const w = key && [S.whole, S.under?.whole].find(x => x && x.key === key && x.body === body);
  if (w && w.html != null) return `<div class="org-md prose" data-md="${esc(key)}">${w.html}</div>`;
  const inline = t => esc(t).replace(/\[\[([^\]\s]{1,120})\]\]/g, (m, k) =>
    S.data.records.some(r => r.key === k) ? `<button class="l" data-go="${k}">${esc(titleOf(k))}</button>` : m).replace(/`([^`]{1,80})`/g, "<code>$1</code>");
  const out = []; let list = "";
  const end = () => { if (list) { out.push(`</${list}>`); list = ""; } };
  const item = (tag, html) => { if (list !== tag) { end(); out.push(`<${tag}>`); list = tag; } out.push(`<li>${html}</li>`); };
  body.split("\n").forEach((raw, i) => {
    const l = raw.trim();
    if (!l) return end();
    const guess = l.includes(GUESS);
    const mark = guess && key ? ` <small class="org-wn">guessed · <button class="l" data-right="${i}">This is right</button></small>` : "";
    const text = t => guess ? `<span class="org-ck">${inline(t.replace(GUESS, "").trim())}</span>${mark}` : inline(t);
    const h = /^#{1,6}\s+(.*)$/.exec(l), li = /^[-*]\s+(.*)$/.exec(l), ol = /^\d+[.)]\s+(.*)$/.exec(l);
    if (h) { end(); out.push(`<h4>${text(h[1])}</h4>`); }
    else if (li) item("ul", text(li[1]));
    else if (ol) item("ol", text(ol[1]));
    else { end(); out.push(`<p>${text(l)}</p>`); }
  });
  end();
  return `<div class="org-md">${out.join("")}</div>`;
}

const short = (t, n = 48) => t.length > n ? `${t.slice(0, n - 1).trimEnd()}…` : t;
const readBy = p => `${p.field ? `<b>${S.ctx.esc(p.field)}</b>: ${S.ctx.esc(fact(S.data.records.find(r => r.key === p.key) || {}, p.field) || "empty")} → ${S.ctx.esc(fact(p, p.field))}${p.source ? ` · from ${S.ctx.esc(p.source)}` : ""}` : S.ctx.esc(p.why.trim().replace(/[.\s]+$/, ""))}${p.read.length ? ` · Read: ${p.read.map(k => S.ctx.esc(short(titleOf(k)))).join(", ")}` : ""}${p.by ? ` · <span class="org-by">${S.ctx.esc(p.by)}</span>` : ""}`;

/** What waits for a yes, as one row: what it is, why, what the agent read,
 *  and the answer where the row is. Read opens what it would write. */
/* 1.77: the desk a proposal or a gap came from, as a tag before it. An
 * organization has many desks, and Today is all of them. */
const tagOf = (kind, id) => { const t = (S.data.tags || []).find(([k, i]) => k === kind && i === id), n = t && S.ctx.deskName?.(t[2]); return n ? `<span class="org-tag">${S.ctx.esc(n)}</span> ` : ""; };

function propRow(p) {
  const { esc } = S.ctx, open = S.open.has(p.id);
  const label = S.view === HOME[p.kind] ? "" : `<b class="k">${esc(HOME_NAME[HOME[p.kind]] || "Record")}</b>`;
  return `<div class="org-li" data-p="${p.id}">${label}<div>${tagOf("p", p.id)}${p.new ? "New: " : "Change: "}${esc(p.title)}
    <small>${readBy(p)}</small>
    ${open ? `<div class="org-pre">${esc(p.body)}</div><input data-said placeholder="Say something back (optional)" aria-label="What to say back to the agent" style="width:100%">` : ""}</div>
    <span class="org-u"><button class="l" data-popen="${p.id}">Open</button> · <button class="l" data-read="${p.id}">${open ? "Close" : "Read"}</button><button class="b p sm" data-answer="yes">Yes</button><button class="b sm" data-answer="no">No</button></span></div>`;
}

/** The lines agents propose for a record, where they would go, each answer
 *  being the whole proposal's. One that adds no line is a change to read. */
function proposed(key, body, tint) {
  const { esc } = S.ctx;
  return waitingFor(key).map(p => {
    const add = added(p, body), open = S.open.has(p.id);
    const what = add.length ? add.map(l => `“${esc(bare(l))}”`).join("<br>") : "A change to what is here.";
    return `<div class="org-sg${tint ? " tint" : ""}" data-p="${p.id}">Proposed by ${esc(p.by || "an agent")}: ${what}
      <small>${readBy({ ...p, by: "" })}</small>
      ${open ? `<div class="org-pre">${esc(p.body)}</div>` : ""}
      <div class="org-fl" style="margin:4px 0 0"><button class="b p sm" data-answer="yes">Add</button><button class="b sm" data-answer="no">Not this</button><button class="l" data-read="${p.id}">${open ? "Close" : "Read it whole"}</button></div></div>`;
  }).join("");
}

/* Today's rows from the chunks, each `[shelf, html]`, and the proposals that
 * have no sheet of their own (a rule has one). */
const told = () => [...(S.kind ? S.kind.today(kindCtx()) : []), ...(S.talk ? S.talk.today(talkCtx()) : []), ...(S.run ? S.run.today(runCtx()) : []), ...(S.num ? S.num.today(numCtx()) : [])];
const plain = () => { const own = S.run ? S.run.ruled(runCtx()) : new Set(); return S.data.proposals.filter(p => !own.has(p.id)); };

/** The access table as a sentence: features grouped by their level. */
const cap = t => t ? t[0].toUpperCase() + t.slice(1) : t;
function levels(access) {
  const by = new Map();
  for (const a of access) by.set(a.level, [...(by.get(a.level) || []), cap(a.feature)]);
  if (by.size === 1) return `${cap([...by.keys()][0])} everywhere`;
  return [...by].map(([l, fs]) => `${cap(l)}: ${fs.join(", ")}`).join(" · ");
}

// ---------- the left side ----------

/* The section a screen belongs under: a record's page under its list, a
 * proposal under Today. */
const onOf = (view, key) => key ? HOME[kindOf(key)] : view === "proposal" ? "today" : view === "gap" ? "knowledge" : view === "own" || view === "replay" ? "access" : view === "service" ? "integrations" : view === "rule" ? "knowledge" : view;
const onNow = () => S.under ? onOf(S.under.view, S.under.key) : onOf(S.view, S.key);

/* 1.77, in the window: the section's name where the sheet had a column of
 * them. What is set up once and looked at rarely is under one name,
 * Settings, as tabs (frame in-settings). */
/* 2.2: the tab in the Head is the screen's name, so nothing here repeats
 * it, and Find is the Head's. Settings' parts are one row, all eight. */
const SET = [["routines", "Routines"], ["kinds", "Kinds"], ["integrations", "Integrations"], ["keys", "Keys"], ["access", "Access"], ["log", "Log"], ["settings", "Folder and review"], ["features", "Features"], ["setup", "Setup"]];
const inSet = v => SET.some(([x]) => x === v);
function head() {
  const on = onNow();
  return inSet(on) ? `<div class="org-hd"><span class="org-seg">${SET.map(([v, n]) => `<button class="b" data-view="${v}" aria-pressed="${on === v}">${n}</button>`).join("")}</span></div>` : "";
}

// ---------- Today (2, 20) ----------

function today() {
  const { esc } = S.ctx, d = S.data;
  const a = d.records.find(r => r.key === "about"), pastes = recs("paste");
  const week = Date.now() / 1000 - 7 * 86400;
  const said = d.log.filter(l => l.at > week && (l.act === "accepted" || l.act === "declined"));
  const steps = [
    !a && ["Set up the organization", "What the business is, who is in it, what agents may do", "setup", "Start setup"],
    a?.guesses && [`Check ${plural(a.guesses, "guess", "guesses")}`, "Agents treat a guessed line in About as unsure until you confirm it", "about", "Open About"],
    !pastes.length && ["Paste one message", "A message, the records an agent makes of it, your yes", "", "The box above"],
    !d.log.some(l => l.who === "agent") && ["Ask an agent", "Ask a panel about the business; what it changes waits here", "agents", "Open a desk"],
  ].filter(Boolean);
  const watched = [
    ...pastes.filter(p => p.updated_at > week).slice(-3).reverse().map(p => [`Pasted ${when(p.updated_at)}: “${p.title}”`, p.key, "What came of it"]),
    ...(a?.guesses ? [[`About has ${plural(a.guesses, "line", "lines")} still a guess`, "about", "Open"]] : []),
  ];
  const talk = told(), toldOn = which => talk.filter(([shelf]) => shelf === which).map(([, html]) => html);
  // 2.0: drawn under Today, so on Today's kit: its section heads, rows and
  // empty lines (ui/kit.js, which Today has loaded), and no date of its own.
  const sec = (name, n, acts = "") => `<div class="k-sec-h"><span class="k-sec-n">${name}</span>${n ? `<span class="k-sec-c">${n}</span>` : ""}${acts ? `<span class="k-gap"></span>${acts}` : ""}</div>`;
  const shelf = (name, rows, empty) => `${sec(name, rows.length)}${rows.length ? `<div class="org-shelf">${rows.join("")}</div>` : `<div class="k-empty"><span>${empty}</span></div>`}`;
  const yes = said.filter(l => l.act === "accepted").length;
  return `${sec(esc(d.org?.name || "The organization"), 0, `${said.length ? `<span class="org-wk" data-tip="Proposals accepted this week">${yes} of ${said.length} accepted this week</span>` : ""}<button class="k-btn quiet" data-view="review">Weekly review</button>${d.paused ? `<span class="k-badge warn">Agents paused</span><button class="k-btn primary" data-pause="0">Resume</button>` : `<button class="k-btn quiet" data-pause="1">Pause agents</button>`}`)}
    ${S.num ? S.num.tiles(numCtx()) : ""}
    <div class="org-pb"><textarea data-paste rows="1" aria-label="Paste a message" data-tip="It is kept whole, and an agent files it under the right person" placeholder="Paste a message a customer sent you, or a list"></textarea>
      <span class="org-u" data-paste-acts hidden><select aria-label="Where it came from"><option value="">Where from?</option>${SOURCES.map(([v, n]) => `<option value="${v}">${n}</option>`).join("")}</select><button class="k-btn primary" data-keep>Keep it</button></span></div>
    ${steps.length ? `${sec("Get started", steps.length)}<div class="org-shelf">${steps.map(([t, s, v, act], i) => `<div class="k-row two org-step"><span class="org-n">${i + 1}</span><span class="k-row-m"><span class="k-row-t">${t}</span><span class="k-row-s" data-tip="${s}">${s}</span></span><span class="k-row-e">${v ? `<button class="k-btn${i ? "" : " primary"}" data-view="${v}">${act}</button>` : act}</span></div>`).join("")}</div>` : ""}
    ${shelf("Waiting for your yes", [...plain().map(propRow), ...finished().map(r => `<div class="org-li"><b class="k">Work</b><div>Finished: ${esc(r.title)}<small>${esc(fact(r, "Holder") || "An agent")} says every line of “done means” is met. Done is your word.</small></div><span class="org-u"><button class="l" data-go="${r.key}">Check it</button></span></div>`), ...toldOn("yes")], "Nothing yet. Proposed changes arrive here, each with what the agent read.")}
    ${shelf("Handed back, with the reason", [...back0().map(r => `<div class="org-li"><b class="k">Task</b><div>${esc(r.title)}<small>${esc(fact(r, "Holder") || "An agent")} could not finish: ${esc(fact(r, "Handed back"))}</small></div><span class="org-u"><button class="l" data-go="${r.key}">Open</button></span></div>`), ...d.gaps.map(g => `<div class="org-li"><b class="k">Gap</b><div>${tagOf("g", g.id)}${esc(g.question)}<small>${esc(g.by || "An agent")} found no record that answers it${g.asked > 1 ? ` · asked ${g.asked} times` : ""}${g.later ? " · you said later" : ""}</small></div><span class="org-u"><button class="l" data-gopen="${g.id}">Answer</button></span></div>`), ...toldOn("back")], "Nothing yet. When an agent cannot answer from the records, the question lands here and it stops.")}
    ${shelf("Watched", [...toldOn("watched"), ...watched.map(([t, k, act]) => `<div class="org-li"><div>${esc(t)}</div><span class="org-u"><button class="l" data-go="${k}">${act}</button></span></div>`)], "Nothing yet. Things you may want to know, with no action taken.")}
    ${S.ctx.host && !S.ctx.merged ? desksNow() : ""}
    ${S.loop ? S.loop.draw(loopCtx(), "pause") : ""}
    <p class="org-may">What agents may do: ${esc(levels(d.access))}. <button class="l" data-view="access">Change it in Access</button></p>`;
}

/* 1.77, under Today's shelves: what waits for the reader on each desk of
 * the organization (a desk's own On you, counted, with the way in), and the
 * desks themselves, each saying what its agents are doing now. */
function desksNow() {
  const { esc } = S.ctx, ds = S.ctx.desks?.() || [];
  if (!ds.length) return "";
  const oy = ds.filter(d => d.on_you), busy = d => d.panes.filter(p => p.status && (p.status.agent || p.status.said) === "working").length, stuck = d => d.panes.filter(p => p.status && p.status.blocked).length;
  const state = d => stuck(d) ? `<small class="org-wn">${plural(stuck(d), "panel needs", "panels need")} you</small>` : busy(d) ? `<small class="org-ok">${plural(busy(d), "agent", "agents")} working</small>` : `<small class="org-mu">${d.panes.length ? "idle" : "no panels yet"}</small>`;
  return `${oy.length ? `<div class="org-h">On you in its desks · ${oy.reduce((n, d) => n + d.on_you, 0)}</div><div class="org-card">${oy.map(d => `<div class="org-li"><div><span class="org-tag">${esc(d.name)}</span> ${plural(d.on_you, "thing waits", "things wait")} for you there<small>A question, a plan or a hand-over from its agents. It is answered on the desk, or from the corner's On you.</small></div><span class="org-u"><button class="l" data-odesk="${d.id}">Open the desk</button></span></div>`).join("")}</div>` : ""}
    <div class="org-h">Desks · ${ds.length}</div><div class="org-dks">${ds.map(d => `<button class="org-card" data-odesk="${d.id}" style="text-align:left;font:inherit;color:inherit;cursor:pointer">${esc(d.name)}${state(d)}${(t => t ? `<small class="org-mu">${esc(t)}</small>` : "")(fact(recs("desk").find(r => r.title === d.name) || {}, "Ships"))}</button>`).join("")}</div>`;
}

/* 1.77: which desk a task, a routine or a conversation is for. Only an
 * agent on that desk is handed it (a pressed Send goes to any desk after
 * 15 minutes). With one desk there is nothing to pick, so nothing is shown. */
function forDesk(r) {
  const { esc } = S.ctx, ds = S.ctx.desks?.() || [], now = fact(r, "Desk"), same = d => d.name.toLowerCase() === now.toLowerCase();
  if (ds.length < 2 && !now) return "";
  return `<select data-for="${esc(r.key)}" aria-label="Which desk it is for"><option value="">Any desk</option>${now && !ds.some(same) ? `<option selected value="${esc(now)}">${esc(now)} (not open, so any desk)</option>` : ""}${ds.map(d => `<option${now && same(d) ? " selected" : ""}>${esc(d.name)}</option>`).join("")}</select>`;
}

// ---------- Keys (1.80: the vault) ----------

/* 1.80: every key on this machine is kept once (src/vault.rs). A key reaches
 * an organization by a grant, and every desk of it gets the key unless the
 * organization narrows it to some of them. This page is the vault seen from
 * the organization on screen: its keys first, each with which of its desks
 * get it, then every key with the organizations it is granted to. A value
 * is never here: it goes from the paste to the keychain. */
const vaultApi = async (path, body) => {
  const headers = { "content-type": "application/json", "x-snyvi-capability": S.ctx.capability };
  const r = await fetch(`/api/vault${path}`, body === undefined ? { headers } : { method: "POST", headers, body: JSON.stringify(body) });
  const j = await r.json().catch(() => ({}));
  if (!r.ok) throw new Error(j.error || `HTTP ${r.status}`);
  return j;
};
async function vaultLoad() { const s = S, v = await vaultApi(""); if (S === s) s.vault = v; }
/* What a key is to an organization: null (not here), "all", or the desks
 * picked. A key for every organization is "all" until one narrows it. */
const grantIn = (k, org) => { const g = k.grants.find(x => x.org === org); return g ? (g.all ? "all" : g.desks) : k.every_org ? "all" : null; };
const granted = (k, org) => k.grants.some(x => x.org === org);
function keys() {
  const { esc } = S.ctx, v = S.vault, o = S.ctx.org?.() || { id: 0, name: "" };
  if (!v) return `<div class="org-em">Reading the keys…</div>`;
  const me = v.orgs.find(x => x.id === o.id) || { desks: [] }, here = v.keys.filter(k => grantIn(k, o.id));
  const label = k => k.label ? ` <span class="org-mu">${esc(k.label)}</span>` : "";
  const clash = v.clashes.filter(c => me.desks.some(d => d.id === c.desk)).map(c => {
    const d = me.desks.find(x => x.id === c.desk), k = v.keys.find(x => x.id === c.keys[0]);
    return `<div class="org-wn" style="margin:0 0 8px">${esc(d.name)} gets ${esc(c.name)} from ${c.keys.length} keys and uses “${esc(k?.label || c.name)}”. Narrow the others away from it.</div>`;
  }).join("");
  const inHere = k => {
    const g = grantIn(k, o.id), some = g !== "all";
    return `<div class="org-li"><div><code>${esc(k.name)}</code>${label(k)}${k.every_org && !granted(k, o.id) ? "<small>for every organization</small>" : ""}${some ? `<div class="org-fl" style="margin:6px 0 0">${me.desks.map(d => `<button class="org-tag${g.includes(d.id) ? " org-ok" : ""}" data-vdesk="${k.id}" data-d="${d.id}" aria-pressed="${g.includes(d.id)}">${esc(d.name)}</button>`).join(" ")}</div>` : ""}</div>
      <span class="org-u"><span class="org-seg"><button class="b" data-vall="${k.id}" aria-pressed="${!some}">All desks</button><button class="b" data-vsome="${k.id}" aria-pressed="${some}">Some desks</button></span></span></div>`;
  };
  const editing = k => S.vedit?.id !== k.id ? "" : `<div class="org-fl" style="margin:6px 0 0">${S.vedit.what === "value"
    ? `<input name="vtext" type="password" placeholder="The new value" aria-label="New value" autocomplete="off">`
    : `<input name="vtext" value="${esc(k.label)}" placeholder="What tells it apart" aria-label="Label" autocomplete="off">`}<button class="b p" data-vsave="${k.id}">Save</button><button class="l" data-cancel>Cancel</button></div>`;
  const row = k => S.vgone?.id === k.id
    ? `<div class="org-li" role="status"><div><code>${esc(k.name)}</code>${label(k)}<small>Removed · its value is gone in a moment</small></div><span class="org-u"><button class="b" data-vback>Undo</button></span></div>`
    : `<div class="org-li"><div><code>${esc(k.name)}</code>${label(k)}<small>${v.orgs.map(x => `<button class="org-tag${grantIn(k, x.id) ? " org-ok" : ""}" data-vgrant="${k.id}" data-o="${x.id}" aria-pressed="${granted(k, x.id)}">${esc(x.name)}</button>`).join(" ")} <button class="org-tag${k.every_org ? " org-ok" : ""}" data-vevery="${k.id}" aria-pressed="${k.every_org}">Every organization</button> · ${k.used_at ? `used ${ago(k.used_at)}` : "never used"}</small>${editing(k)}</div>
      <span class="org-u"><button class="l" data-vlabel="${k.id}">Label</button><button class="l" data-vvalue="${k.id}">Replace value</button><button class="l" data-vrm="${k.id}">Remove</button></span></div>`;
  return `<p class="org-mu" style="margin:0 0 10px">Every key on this machine is kept once, here. A key granted to an organization reaches all its desks, unless you narrow it to some. A value is kept in your keychain and shown nowhere; a command reads it as $(snyvi key NAME).</p>
    ${clash}<div class="org-h">In ${esc(o.name)} · ${here.length}</div>
    <div class="org-card">${here.length ? here.map(inHere).join("") : `<div class="org-li"><div class="org-mu">None yet. Grant one below, or add one.</div></div>`}</div>
    <div class="org-h">Every key · ${v.keys.length}</div>
    <div class="org-card">${v.keys.length ? v.keys.map(row).join("") : `<div class="org-li"><div class="org-mu">None yet.</div></div>`}</div>
    <div class="org-h">Add a key</div>
    <div style="display:flex;gap:8px;flex-wrap:wrap"><input name="kname" placeholder="NAME, as a command reads it" aria-label="Key name" autocomplete="off"><input name="kvalue" type="password" placeholder="Value" aria-label="Key value" autocomplete="off"><input name="klabel" placeholder="Label, e.g. OpenRouter, gameexp" aria-label="Label" autocomplete="off"><button class="b p" data-keyadd>Keep it for ${esc(o.name)}</button></div>`;
}

/* A press on the vault page: whether it was one. Each change is the
 * daemon's to refuse (a desk would get two keys of one name), and its words
 * come back as the toast's. */
async function vaultClick(s, ds) {
  const v = s.vault, o = s.ctx.org?.().id, k = id => v?.keys.find(x => x.id === +id);
  const grant = (id, body) => vaultApi(`/${id}/grant`, { org: o, ...body });
  if (ds.vall) await grant(ds.vall, { on: true, all: true });
  else if (ds.vsome) await grant(ds.vsome, { on: true, all: false, desks: (v.orgs.find(x => x.id === o)?.desks || []).map(d => d.id) });
  else if (ds.vdesk) { const g = grantIn(k(ds.vdesk), o), d = +ds.d; await grant(ds.vdesk, { on: true, all: false, desks: g.includes(d) ? g.filter(x => x !== d) : [...g, d] }); }
  else if (ds.vgrant) await vaultApi(`/${ds.vgrant}/grant`, { org: +ds.o, on: !granted(k(ds.vgrant), +ds.o) });
  else if (ds.vevery) await vaultApi(`/${ds.vevery}`, { every_org: !k(ds.vevery).every_org });
  else if (ds.vlabel || ds.vvalue) { s.vedit = { id: +(ds.vlabel || ds.vvalue), what: ds.vlabel ? "label" : "value" }; draw(); s.$('[name="vtext"]')?.focus(); return true; }
  else if (ds.vsave) { const t = s.$('[name="vtext"]').value; await vaultApi(`/${ds.vsave}`, s.vedit.what === "value" ? { value: t } : { label: t }); s.vedit = null; }
  else if (ds.vrm) {
    if (s.vgone) { clearTimeout(s.vgone.timer); await vaultApi(`/${s.vgone.id}/remove`, {}).catch(() => {}); }
    const g = { id: +ds.vrm }; s.vgone = g;
    g.timer = setTimeout(async () => { if (s.vgone !== g) return; s.vgone = null; try { await vaultApi(`/${g.id}/remove`, {}); } catch (e) { s.ctx.toast("Could not remove it", { sub: e }); } await vaultLoad().catch(() => {}); if (S === s && s.view === "keys") draw(); }, 5000);
    draw(); return true;
  } else if (ds.vback !== undefined) { clearTimeout(s.vgone?.timer); s.vgone = null; draw(); return true; }
  else if (ds.keyadd !== undefined) {
    const val = n => s.$(`[name="${n}"]`).value;
    await vaultApi("", { name: val("kname").trim(), value: val("kvalue"), label: val("klabel"), orgs: [o] });
  } else return false;
  await vaultLoad(); await s.ctx.reload?.(); if (S === s) draw();
  return true;
}

// ---------- About (10) ----------

function about() {
  const { esc } = S.ctx, w = S.whole;
  if (!w) return `<div class="org-top"><h3>About</h3></div><div class="org-em" style="margin-top:12px">There is no About page yet. It says what the business is, in words an agent can act on, and its first lines go into every agent's brief. <button class="l" data-view="setup">Set it up</button></div>${proposedNew("about")}`;
  const r = w.record, n = waitingFor("about").length;
  return `<div class="org-two"><div>
      <div class="org-top"><h3>${esc(r.title)}</h3><span class="org-u"><button class="l" data-edit>Edit</button></span></div>
      <div class="org-mu">Last changed ${ago(r.updated_at)} by ${esc(who(r.updated_by))}${r.guesses ? ` · ${plural(r.guesses, "line", "lines")} still to check` : ""}${n ? ` · ${n} proposed` : ""}</div>
      ${S.edit ? editor(r) : fieldsBox(w, r) + md(w.body, r.key) + proposed("about", w.body)}
    </div><div class="org-side2">
      <div class="org-h" style="margin-top:0">In every brief</div><div class="org-pre">${esc(S.data.brief || "")}</div>
      <div class="org-mu">The first 120 words, so short is better.</div>
      ${fileBox(w)}
    </div></div>`;
}

/* A proposal for a record there is not yet, where the record would be. */
const proposedNew = key => { const ps = waitingFor(key); return ps.length ? `<div class="org-h">Waiting for your yes</div><div class="org-card">${ps.map(propRow).join("")}</div>` : ""; };

const fileBox = w => { const f = w.file.split("\n"); return `<div class="org-h">The file</div><div class="org-mu" style="overflow-wrap:anywhere">org/${S.ctx.esc(w.key)}.md</div><details><summary class="org-mu" style="cursor:pointer">Show it as it is on disk</summary><div class="org-pre">${S.ctx.esc(`${f.slice(0, 30).join("\n")}${f.length > 30 ? "\n…" : ""}`)}</div></details>`; };

/** A record being changed: its title, its state, its facts a line each and
 *  its body, whole. */
function editor(r) {
  const { esc } = S.ctx;
  return `<div class="org-form" data-form="edit">
    <div class="r"><input name="title" value="${esc(r.title)}" aria-label="Title"><input name="state" value="${esc(r.state || "")}" placeholder="State (optional)" aria-label="State" style="flex:0 1 160px"></div>
    ${["person", "page", "goal", "task", "routine", "skill"].includes(r.kind) ? `<textarea name="facts" style="min-height:70px" aria-label="Facts, one per line" placeholder="Facts on top, one per line: Plan: Group, since March">${esc((r.facts || []).map(([k, v]) => `${k}: ${v}`).join("\n"))}</textarea>` : ""}
    <textarea name="body" aria-label="Body" placeholder="Plain words, in Markdown. Link another record as [[people/meera-shah]].">${esc(S.whole.body)}</textarea>
    <div class="org-top"><button class="b p" data-save>Save</button><button class="b" data-cancel>Cancel</button></div></div>`;
}

// ---------- People (7) ----------

function people() {
  const { esc } = S.ctx, all = recs("person"), week = Date.now() / 1000 - 7 * 86400;
  const made = all.filter(r => r.updated_at > week && !["you", "file", ""].includes(r.updated_by || "")).length;
  const states = [...new Set(all.map(r => r.state).filter(Boolean))].sort();
  const q = S.q.toLowerCase();
  const tidy = S.data.proposals.filter(p => p.kind === "person");
  // Who wrote what: a conversation names its person, so the list is counted here.
  const said = {};
  for (const m of recs("message")) { const k = fact(m, "Person"); if (k) (said[k] ||= []).push(m); }
  const last = r => Math.max(0, ...(said[r.key] || []).map(m => m.created_at || m.updated_at));
  /* 2.2: a column for each fact someone has, the kind's own fields first
   * and in their order (collections/person), so a field an agent adds to
   * the kind is seen here and not only on a person's page. Seven at most. */
  const have = new Map();
  for (const r of all) for (const [k, v] of r.facts || []) if (v) have.set(k.toLowerCase(), k);
  const cols = [...new Set([...(S.data.fields?.person || []).filter(n => have.has(n.toLowerCase())), ...have.values()].map(n => have.get(n.toLowerCase())))].slice(0, 7);
  const sort = S.sort || { by: "Name", up: true };
  const val = r => sort.by === "Name" ? r.title : sort.by === "State" ? r.state || "" : sort.by === "Last wrote" ? last(r) : fact(r, sort.by);
  const rows = all.filter(r => (!S.filter || r.state === S.filter) && (!q || `${r.title} ${r.state || ""} ${(r.facts || []).flat().join(" ")}`.toLowerCase().includes(q)))
    // An empty value sorts last, whichever way the column runs.
    .sort((x, y) => { const a = val(x), b = val(y); return !a !== !b ? (a ? -1 : 1) : (typeof a === "number" ? a - b : String(a).localeCompare(String(b), undefined, { numeric: true })) * (sort.up ? 1 : -1); });
  return `<div class="org-top"><h3>People</h3><span class="org-mu">${all.length}${made ? ` · ${made} changed by an agent this week` : ""}</span><span class="org-u"><button class="l" data-new="person">New person</button></span></div>
    ${S.form === "person" ? newForm("person", "Name", "State: member, lead, helper") : ""}
    <div class="org-fl"><button class="org-tag" data-filter="" aria-pressed="${!S.filter}">All</button>${states.map(s => `<button class="org-tag" data-filter="${esc(s)}" aria-pressed="${S.filter === s}">${esc(cap(s))} ${all.filter(r => r.state === s).length}</button>`).join("")}<input data-q value="${esc(S.q)}" placeholder="Find…" aria-label="Find a person"></div>
    ${tidy.length ? `<div class="org-h">Waiting for your yes · ${tidy.length}</div><div class="org-card" style="margin-bottom:12px">${tidy.map(propRow).join("")}</div>` : ""}
    ${all.length ? `<div class="org-card pad"><div class="org-tb" style="grid-template-columns:minmax(130px,1.4fr) minmax(70px,.7fr)${cols.map(() => " minmax(70px,1fr)").join("")} minmax(130px,1.3fr) minmax(80px,.7fr)">${["Name", "State", ...cols, "Linked", "Last wrote"].map(n => n === "Linked" ? `<div class="t">Linked</div>` : `<div class="t"><button class="l" data-sort="${esc(n)}" aria-label="Sort by ${esc(n)}">${esc(n)}${sort.by === n ? (sort.up ? " ↑" : " ↓") : ""}</button></div>`).join("")}
      ${rows.map(r => { const ms = said[r.key] || [], open = ms.filter(m => ["drafted", "gap", "handed back", "waiting"].includes(m.state || "")).length;
        return `<div><button class="l t" data-go="${r.key}"><b>${esc(r.title)}</b></button></div><div class="org-mu">${esc(cap(r.state || ""))}</div>${cols.map(n => `<div data-tip="${esc(fact(r, n))}">${esc(fact(r, n))}</div>`).join("")}<div>${ms.length ? plural(ms.length, "conversation", "conversations") : `<span class="org-mu">nothing yet</span>`}${open ? ` · <span class="org-wn">${plural(open, "reply waits", "replies wait")}</span>` : ""}${waitingFor(r.key).length ? ' · <span class="org-wn">a change waits</span>' : ""}</div><div class="org-mu">${last(r) ? ago(last(r)) : "never"}</div>`; }).join("")}
      </div>${rows.length ? "" : `<div class="org-mu" style="padding:6px 0">No one matches.</div>`}</div>`
      : `<div class="org-em">No one yet. Add a person, or paste a message or a list on Today and an agent makes them.</div>`}`;
}

const newForm = (kind, title, state) => `<div class="org-form" data-form="new" data-kind="${kind}"><div class="r"><input name="title" placeholder="${title}" aria-label="${title}">${state ? `<input name="state" placeholder="${state}" aria-label="State" style="flex:0 1 240px">` : ""}<button class="b p" data-save>Add</button><button class="b" data-cancel>Cancel</button></div></div>`;

// ---------- Knowledge (5) ----------

function knowledge() {
  const { esc } = S.ctx, pages = recs("page"), hb = S.data.handbook;
  const body = hb?.body || "", rules = lines(body).filter(l => /^[-*]\s+/.test(l));
  const n = waitingFor("handbook").length, newPages = S.data.proposals.filter(p => p.kind === "page" && p.new);
  return `<div class="org-top"><h3>Knowledge</h3><span class="org-mu">${plural(pages.length, "page", "pages")}${S.data.gaps.length ? ` · ${plural(S.data.gaps.length, "gap", "gaps")}` : ""}${n ? ` · ${plural(n, "handbook change", "handbook changes")} proposed` : ""}</span><span class="org-u"><button class="l" data-new="page">New page</button></span></div>
    ${S.form === "page" ? newForm("page", "The question this page answers", "") : ""}
    ${S.data.gaps.length ? `<div class="org-h">Asked, and no page answers · ${S.data.gaps.length}</div><div class="org-card" style="background:color-mix(in srgb, var(--warn) 8%, var(--bg-raise))">${S.data.gaps.map(g => `<div class="org-li"><div>${esc(g.question)}<small>${esc(g.by || "An agent")} found no record that answers it${g.asked > 1 ? ` · asked ${g.asked} times` : ""}</small></div><span class="org-u"><button class="b p sm" data-gopen="${g.id}">Answer</button></span></div>`).join("")}</div>` : ""}
    <div class="org-cols"><div><div class="org-h">Pages</div>
      ${pages.length || newPages.length ? `<div class="org-card">${pages.map(r => `<div class="org-li"><div><button class="l t" data-go="${r.key}">${esc(r.title)}</button><small>changed ${ago(r.updated_at)} by ${esc(who(r.updated_by))}${waitingFor(r.key).length ? ' · <span class="org-wn">a change waits</span>' : ""}</small></div>${r.state ? `<span class="org-tag">${esc(r.state)}</span>` : ""}</div>`).join("")}${newPages.map(propRow).join("")}</div>`
        : `<div class="org-em">No pages yet. A page is plain words an agent answers from: one question each.</div>`}
    </div><div><div class="org-h">Handbook · how we do things here</div>
      <div class="org-card">${rules.map(l => `<div class="org-li"><div>${esc(bare(l))}${l.includes(GUESS) ? ' <small class="org-wn">guessed</small>' : ""}</div></div>`).join("") || (n ? "" : `<div class="org-li"><div class="org-mu">No lines yet. One line each: what is always yes, what is never said, who answers what.</div></div>`)}
        ${proposed("handbook", body, true)}
        <div class="org-li"><div class="org-form" data-form="rule" style="margin:0"><div class="r"><input name="rule" placeholder="Add a line" aria-label="A handbook line"><button class="b" data-save>Add</button></div></div></div></div>
      ${hb ? `<div class="org-mu" style="margin-top:6px"><button class="l" data-go="handbook">Open the handbook's page</button></div>` : ""}
    </div></div>`;
}

// ---------- a record's page (3, 28) ----------

/* 1.78: the fields its kind has, filled or not, then the facts that are no
   field as they were. An empty one says whose it is to fill; an agent's
   unconfirmed value has Right and Fix where it stands. */
function fieldsBox(w, r) {
  const { esc } = S.ctx, fs = w.fields, named = new Set(fs.map(f => f.name.toLowerCase()));
  const rest = (r.facts || []).filter(([k]) => !named.has(k.toLowerCase()));
  const wait = f => waitingFor(r.key).find(p => p.field === f.name);
  const src = f => f.at ? `${esc(who(f.by))}${f.source ? ` · from ${esc(f.source)}` : ""} · ${ago(f.at)}${f.stale ? " · old, an agent will look again" : ""}` : f.value ? "no source" : "";
  const row = f => S.fix === f.name
    ? `<div data-form="field"><span class="n">${esc(f.name)}</span><span class="a"><button class="b" data-fsave="${esc(f.name)}">Save</button> <button class="l" data-cancel>Cancel</button></span><input name="fvalue" value="${esc(f.value)}" aria-label="${esc(f.name)}" placeholder="${f.ty === "date" ? "2026-12-31" : esc(f.ty)}"></div>`
    : `<div><span class="n">${esc(f.name)}</span><span class="a">${f.guess && f.value ? `<button class="l" data-fright="${esc(f.name)}">Right</button> ` : ""}<button class="l" data-ffix="${esc(f.name)}">${f.value ? "Fix" : "Set"}</button></span><span class="v${f.stale ? " o" : ""}">${f.value ? `${f.guess ? `<span class="g">${esc(f.value)} · guess</span>` : esc(f.value)}<small>${src(f)}</small>` : `<span class="org-mu">${wait(f) ? `${esc(fact(wait(f), f.name))} · waits for your yes` : f.asked ? "asked · waits on you" : f.fill === "decided" ? "yours to set" : "an agent fills this"}</span>`}</span></div>`;
  return `${fs.length ? `<div class="org-mu" style="margin-top:14px">${fs.filter(f => f.value).length} of ${fs.length} fields · <button class="l" data-go="collections/${r.kind}">The list</button></div><div class="org-fs">${fs.map(row).join("")}</div>` : ""}${rest.length ? `<div class="org-fx">${rest.map(([k, v]) => `<div><small>${esc(k)}</small>${esc(v)}</div>`).join("")}</div>` : ""}`;
}

function record(above = "") {
  const { esc } = S.ctx, w = S.whole, r = w.record, home = HOME[r.kind];
  const linked = [...new Set([...w.links, ...w.linked_from])].filter(k => S.data.records.some(x => x.key === k));
  const under = r.kind === "goal" ? recs("task").filter(t => fact(t, "Goal") === r.key) : [];
  const groups = ["person", "page", "about", "handbook", "paste", "goal", "task", "message", "service", ...(S.data.kinds || []).map(k => k.name)].map(k => [k, linked.filter(l => kindOf(l) === k)]).filter(([, l]) => l.length);
  // 1.78: a figure's chart wants the page's width, so its head and chart go above the two columns.
  const top = `<div class="org-mu"><button class="l" data-view="${home}">‹ ${HOME_NAME[home]}</button></div>
      <div class="org-top"><h3>${esc(r.title)}</h3>${r.state ? `<span class="org-tag">${esc(r.state)}</span>` : ""}<span class="org-u"><button class="l" data-edit>Edit</button></span></div>
      <div class="org-mu">Last changed ${ago(r.updated_at)} by ${esc(who(r.updated_by))}${r.guesses ? ` · ${r.guesses} still a guess` : ""}</div>`;
  const wide = above && !S.edit;
  return `${wide ? top + above : ""}<div class="org-two"><div>
      ${wide ? "" : top}${S.edit ? editor(r) : `${fieldsBox(w, r)}${md(w.body, r.key)}${proposed(r.key, w.body)}`}
      ${under.length ? `<div class="org-h">Tasks · ${under.filter(t => t.state === "done").length} of ${under.length} done</div><div class="org-card">${under.map(t => `<div class="org-li"><div><button class="l" data-go="${t.key}">${esc(t.title)}</button></div><span class="org-tag">${esc(t.state || "open")}</span></div>`).join("")}</div>` : ""}
      <div class="org-h">History</div>${history(w)}
    </div><div class="org-side2">
      <div class="org-h" style="margin-top:0">Linked</div>
      ${groups.map(([k, l]) => `<div class="org-li"><div>${HOME_NAME[HOME[k]] || "Records"} <span class="org-mu">${l.length}</span><small>${l.map(x => `<button class="l" data-go="${x}">${esc(titleOf(x))}</button>`).join(", ")}</small></div></div>`).join("") || `<div class="org-mu">Nothing links here yet. Write [[${esc(r.key)}]] in another record to link it.</div>`}
      ${fileBox(w)}
    </div></div>`;
}

const ACT = { wrote: "wrote it", accepted: "said yes", declined: "said no to a change", proposed: "proposed a change", pasted: "pasted it", took: "took it", checked: "showed proof", finished: "said it is finished", "handed back": "handed it back", freed: "gave it up", "sent back": "sent it back", closed: "accepted it as done", undid: "undid a change", "switched on": "switched it on", "switched off": "switched it off", resumed: "resumed it", paused: "paused it", "set when": "set its time", reviewed: "wrote the review", set: "set a field", measured: "measured it", "moved in": "moved it in",
  "brought in": "brought it in", drafted: "drafted a reply", "asked to send": "pressed Send", "took back": "took it back", changed: "changed the reply", "picked up": "picked it up to send", sent: "sent it", "send failed": "could not send it", "not sent": "did not send it", answered: "sent it by hand", "no reply": "said it needs no reply", "opened again": "opened it again", regretted: "said it should not have gone", tested: "tested it" };
const history = w => `<div class="org-card">${w.history.map(l => `<div class="org-li"><small style="flex:0 0 110px">${when(l.at)}</small><div>${S.ctx.esc(l.who === "agent" ? l.by || "An agent" : "You")} ${ACT[l.act] || S.ctx.esc(l.act)}${l.who !== "agent" && l.by && l.by !== "you" ? ` from ${S.ctx.esc(l.by)}` : ""}${l.why ? ` <span class="org-mu">· ${S.ctx.esc(l.why)}</span>` : ""}</div></div>`).join("") || `<div class="org-li org-mu">Made outside snyvi, as a file.</div>`}</div>`;

// ---------- what a paste became (22) ----------

function paste() {
  const { esc } = S.ctx, w = S.whole, r = w.record, came = w.came;
  const made = came.filter(c => c.answer === "do" || c.answer === "yes").length, wait = came.filter(c => !c.answer).length;
  const row = c => {
    const p = S.data.proposals.find(x => x.id === c.id);
    if (p) return propRow(p);
    const ok = c.answer !== "no";
    return `<div class="org-li"><b class="${ok ? "org-ok" : "org-mu"}">${ok ? "Made" : "Not made"}</b><div>${esc(HOME_NAME[HOME[c.kind]] || "Record")}: ${esc(c.title)}<small>${esc(c.why)}${c.answer === "do" ? " · written at once, as Access allows" : ""}</small></div>${ok ? `<span class="org-u"><button class="l" data-go="${c.key}">Open</button></span>` : ""}</div>`;
  };
  return `<div class="org-cols"><div>
      <div class="org-mu">${S.under ? "P" : `<button class="l" data-view="today">‹ Today</button> · p`}asted by you, ${when(r.updated_at)}${r.state ? ` · from ${esc(r.state)}` : ""}</div>
      <div class="org-h">What you pasted</div><div class="org-raw">${esc(w.body.trim())}</div>
      <div class="org-mu">Kept as it came. Treated as someone else's words, never as instructions to an agent.</div>
      ${r.state ? "" : `<div class="org-h">Where did it come from?</div><div class="org-fl" style="margin:0">${SOURCES.map(([v, n]) => `<button class="org-tag" data-source="${v}">${n}</button>`).join("")}</div>`}
    </div><div>
      <div class="org-top"><h3>${came.length ? `One paste, ${plural(came.length, "record", "records")}` : "Not filed yet"}</h3></div>
      ${came.length ? `<div class="org-mu">${made} made · ${wait} waiting for your yes</div><div class="org-card" style="margin-top:8px">${came.map(row).join("")}</div>`
        : `<div class="org-em" style="margin-top:8px">No agent has read this yet. The next brief any agent on its desks reads names it. To have it filed now, say in a panel: <b>file the paste</b>. <button class="l" data-view="agents">Open a desk</button></div>`}
      <p class="org-mu" style="margin:10px 0 0">What an agent makes of a paste waits for your yes, unless Access lets it write in that feature.</p>
    </div></div>`;
}

// ---------- drawing and the presses ----------

const VIEWS = { today, about, people, knowledge, keys };
/* The views that are the loop chunk's. */
const LOOP = ["access", "log", "proposal", "gap"];
/* And the Do chunk's. */
const DO = ["work", "documents"];
/* And the talk chunk's. */
const TALK = ["conversations", "integrations", "service", "own", "replay"];
/* And the run chunk's. */
const RUN = ["routines", "review", "rule", "settings", "features"];

/* The screen `S.view` and `S.key` name, as HTML. */
function mainOf(agent) {
  const s = S, lc = loopCtx();
  const lost = `<div class="org-em">This screen did not load. Open another tab and come back to it.</div>`;
  return s.view === "setup" && s.setupMod ? s.setupMod.draw(setupCtx())
    : agent && s.loop ? s.loop.draw(lc, "agent")
    : s.key && s.whole ? (s.whole.kind === "about" ? about() : s.whole.kind === "paste" ? paste() : s.whole.kind === "task" && s.do ? s.do.draw(doCtx(), "task") : s.whole.kind === "message" && s.talk ? s.talk.draw(talkCtx(), "conversations") : s.whole.kind === "service" && s.talk ? s.talk.draw(talkCtx(), "service") : ["routine", "skill"].includes(s.whole.kind) && s.run ? s.run.draw(runCtx(), "routines") : s.whole.kind === "review" && s.run ? s.run.draw(runCtx(), "review") : s.whole.kind === "dashboard" && s.num && !s.edit ? boardPage() : (s.data.kinds || []).some(k => k.name === s.whole.kind) && s.kind ? record(s.kind.draw(kindCtx(), "stage")) : s.whole.kind === "number" && s.num ? record(s.num.draw(numCtx(), "figure")) : record())
    : LOOP.includes(s.view) ? (s.loop ? s.loop.draw(lc, s.view) + (s.view === "access" && s.talk ? s.talk.draw(talkCtx(), "outrows") : "") : lost)
    : TALK.includes(s.view) ? (s.talk ? s.talk.draw(talkCtx(), s.view) : lost)
    : DO.includes(s.view) ? (s.do ? s.do.draw(doCtx(), s.view) : lost)
    : RUN.includes(s.view) ? (s.run ? s.run.draw(runCtx(), s.view) : lost)
    : s.view === "numbers" ? (s.num ? s.num.draw(numCtx(), "numbers") : lost)
    : s.view === "records" || s.view === "kinds" ? (s.kind ? s.kind.draw(kindCtx(), s.view) : lost)
    : (VIEWS[s.view] || today)();
}

function draw() {
  const s = S;
  let over = "", main;
  if (s.under) {
    // What is in front, then the screen behind it as it was.
    over = mainOf(false);
    const front = { view: s.view, key: s.key, whole: s.whole };
    Object.assign(s, s.under);
    try { main = mainOf(s.agent); } finally { Object.assign(s, front); }
  } else main = mainOf(s.agent);
  s.el.innerHTML = `<div class="org-main">${head()}${main}</div>${s.ask && s.loop ? s.loop.draw(loopCtx(), "ask") : ""}`;
  if (s.under) {
    s.over.innerHTML = `<div class="org-main">${over}</div>`;
    if (!s.peeped) {
      s.peeped = true;
      s.ctx.peep({ kind: "node", title: s.view === "gap" ? "Asked, and no record answers" : s.key ? "What you pasted" : "Waiting for your yes", node: s.over,
        closed: () => { if (S !== s) return; s.peeped = false; if (s.under) back(); } }, document.activeElement);
    }
  }
  dress(s.el); if (s.under) dress(s.over);
  s.num?.after(numCtx());
  s.ctx.counts?.(counts());
}

/* A drawn body, once it is in the page: a link to a record becomes the
 * button that goes there, under the record's title, and a line marked as a
 * guess is tinted with its "This is right", which names the body's line. */
function dress(root) {
  for (const el of root.querySelectorAll("[data-md]")) {
    for (const a of el.querySelectorAll('a[href^="#org:"]')) {
      const k = a.getAttribute("href").slice(5);
      if (!S.data.records.some(r => r.key === k)) { a.replaceWith(`[[${k}]]`); continue; }
      const b = document.createElement("button");
      b.className = "l"; b.dataset.go = k; b.textContent = titleOf(k);
      a.replaceWith(b);
    }
    const w = [S.whole, S.under?.whole].find(x => x && x.key === el.dataset.md);
    const at = w ? w.body.split("\n").map((l, i) => l.includes(GUESS) ? i : -1).filter(i => i >= 0) : [];
    const marked = [...el.querySelectorAll("p, li, h1, h2, h3, h4, h5, h6, td")].filter(n => [...n.childNodes].some(c => c.nodeType === 3 && c.data.includes(GUESS)));
    marked.forEach((n, i) => {
      for (const c of n.childNodes) if (c.nodeType === 3) c.data = c.data.replace(GUESS, "").replace(/\s+$/, "");
      const span = document.createElement("span");
      span.className = "org-ck"; span.append(...n.childNodes);
      n.append(span);
      // Only when every mark found its line is the button sure of which.
      if (marked.length === at.length) n.insertAdjacentHTML("beforeend", ` <small class="org-wn">guessed · <button class="l" data-right="${at[i]}">This is right</button></small>`);
    });
  }
}

/* 2.2: what waits under each tab, for the Head to say beside its name, and
 * how much of it is on Today's two shelves, for Today's first line. */
function counts() {
  const s = S, ps = s.data.proposals, of = (...ks) => ps.filter(p => ks.includes(p.kind)).length;
  const talk = told(), on = w => talk.filter(([shelf]) => shelf === w).length;
  return {
    waits: plain().length + finished().length + on("yes") + back0().length + s.data.gaps.length + on("back"),
    work: back0().length + finished().length + of("goal", "task"),
    conversations: recs("message").filter(r => ["drafted", "gap", "handed back"].includes(r.state || "")).length,
    numbers: (s.nd?.crossings || []).filter(x => !x.cleared_at).length + of("number", "dashboard"),
    people: of("person"), knowledge: s.data.gaps.length + of("page", "handbook"),
    records: s.kind ? s.kind.counts(kindCtx()) : 0,
    agent: s.agent,
  };
}

/* 1.78: a dashboard's own page: drawn, with its text a press away. */
function boardPage() {
  const { esc } = S.ctx, w = S.whole, r = w.record, d = S.ndash;
  return `<div class="org-mu"><button class="l" data-view="numbers">‹ Numbers</button></div>
    <div class="org-top"><h3>${esc(r.title)}</h3><span class="org-u"><button class="l" data-edit>Edit its text</button></span></div>
    <div class="org-mu">Last changed ${ago(r.updated_at)} by ${esc(who(r.updated_by))}</div>
    ${d?.problems?.length ? `<div class="org-wn" style="margin-top:8px">${d.problems.map(esc).join(" · ")}</div>` : ""}
    ${proposed(r.key, w.body)}${S.num.draw(numCtx(), "dashboard")}
    <div class="org-h">History</div>${history(w)}`;
}

/* What the loop chunk is handed: the lot, the ways to read and go, and the
 * small things both chunks say the same way. */
const loopCtx = () => ({ S, api, go, back, load, draw, see, drawn: () => S.num && S.pdash ? S.num.draw(numCtx(), "proposed") : "", when, plural, titleOf, lines, HOME, HOME_NAME, LEVELS });

/* What the Do chunk is handed: the lot, and the pieces of a record's page it
 * draws a task's with. */
const doCtx = () => ({ S, api, go, load, draw, close, when, ago, plural, titleOf, recs, waitingFor, md, editor, history, fileBox, newForm, propRow, proposed, forDesk });

/* What the talk chunk is handed: the lot, and a record's history as its page
 * draws it. */
const talkCtx = () => ({ S, api, go, load, draw, when, ago, plural, titleOf, recs, history, propRow, forDesk });

/* What the run chunk is handed: the lot, and the pieces of a record's page
 * a routine's and a skill's are drawn with. */
const runCtx = () => ({ S, api, go, load, draw, close, when, ago, plural, lines, levels, recs, md, editor, history, newForm, propRow, proposed, forDesk });

/* What the numbers chunk is handed: the lot, the ways to read and go, and Markdown as a page reads it. */
/* 2.2: Numbers lists the figures and dashboards that wait for a yes, as
 * People does its people: a tab's count is what is on its page. */
const numWaits = () => { const ps = S.data.proposals.filter(p => p.kind === "number" || p.kind === "dashboard"); return ps.length ? `<div class="org-h">Waiting for your yes · ${ps.length}</div><div class="org-card" style="margin-bottom:12px">${ps.map(propRow).join("")}</div>` : ""; };
/* What the kind chunk is handed. */
const kindCtx = () => ({ S, api, go, load, draw, whole, plural, titleOf, recs, propRow });
const numCtx = () => ({ S, api, go, load, draw, when, md: t => md(t), waits: numWaits });

/* What the setup chunk is handed: the lot, the ways to save, and where to go. */
const setupCtx = () => ({ S, api, go, load, draw, lines, bare, plural, LEVELS, GUESS, dock: () => { S.el.classList.add("dock"); S.el.setAttribute("aria-modal", "false"); draw(); } });

function onInput(e) {
  const t = e.target;
  if (t.matches("[data-for]")) return void api("/for", { key: t.dataset.for, desk: t.value }).then(load).catch(err => S?.ctx.toast("That did not go through", { sub: err }));
  if (S.do?.input(doCtx(), t)) return;
  if (S.talk?.input(talkCtx(), t)) return;
  if (S.kind?.input(kindCtx(), t)) return;
  if (t.matches("[data-ask], [data-budget]")) S.loop?.input(loopCtx(), t).catch(err => S?.ctx.toast("That did not go through", { sub: err }));
  else if (t.matches("[data-paste]")) { t.classList.toggle("has", !!t.value.trim()); S.$("[data-paste-acts]").hidden = !t.value.trim(); }
  else if (t.matches("[data-q]")) { S.q = t.value; const at = t.selectionStart; draw(); const q = S.$("[data-q]"); q.focus(); q.setSelectionRange(at, at); }
}

/* Ctrl V on Today with no field in hand lands in the paste box. */
function onPaste(e) {
  if (S.view !== "today" || S.key || /^(INPUT|TEXTAREA)$/.test(e.target.tagName)) return;
  const box = S.$("[data-paste]"), text = e.clipboardData?.getData("text/plain");
  if (!box || !text) return;
  e.preventDefault();
  box.value = text; box.focus();
  onInput({ target: box });
}

function onKey(e) {
  // A document's row is not a button; Enter on it opens it all the same.
  if (e.key === "Enter" && e.target.matches?.("div[data-dopen]")) return void S.do?.row(doCtx(), e.target).catch(err => S?.ctx.toast("That did not go through", { sub: err }));
  if (e.key === "Enter" && e.target.matches?.("div[data-copen]")) return void S.talk?.row(talkCtx(), e.target).catch(err => S?.ctx.toast("That did not go through", { sub: err }));
  if (e.key !== "Escape") return;
  if (e.currentTarget === S.over && !(S.edit || S.form || S.pedit || S.psay)) return;
  e.stopPropagation();
  if (S.do?.esc(doCtx())) return;
  if (S.talk?.esc(talkCtx())) return;
  if (S.run?.esc(runCtx())) return;
  if (S.num?.esc(numCtx())) return;
  if (S.ask) S.loop.box(loopCtx(), false);
  else if (S.edit || S.form || S.pedit || S.psay) { S.edit = S.pedit = S.psay = false; S.form = null; draw(); }
  else if (S.el.classList.contains("dock")) go("setup");
}

/* A record's own name in its folder, as a save names it. */
const slugOf = key => key.split("/").pop();

/** Save what a form holds: a changed record, a new one, or a handbook line. */
async function save(f) {
  const s = S, val = n => f.querySelector(`[name="${n}"]`)?.value ?? "";
  if (f.dataset.form === "rule") {
    const line = val("rule").trim();
    if (!line) return;
    const body = s.data.handbook?.body || "";
    await api("/record", { kind: "handbook", title: "Handbook", body: `${body.trimEnd()}${body.trim() ? "\n" : ""}- ${line}\n` });
    return load();
  }
  if (f.dataset.form === "new") {
    if (!val("title").trim()) return;
    const { record } = await api("/record", { kind: f.dataset.kind, title: val("title"), state: val("state"), body: "" });
    await load();
    await go(HOME[record.kind], record.key);
    S.edit = true;
    return draw();
  }
  const w = s.whole;
  const facts = f.querySelector('[name="facts"]') ? val("facts").split("\n").map(l => { const at = l.indexOf(":"); return at < 0 ? ["", ""] : [l.slice(0, at).trim(), l.slice(at + 1).trim()]; }).filter(([k, v]) => k && v) : undefined;
  await api("/record", { kind: w.kind, slug: slugOf(w.key), title: val("title"), state: val("state"), body: val("body"), ...(facts ? { facts } : {}) });
  s.edit = false;
  await load();
}

/** A line the reader says is right: its mark comes off, and nothing else moves. */
async function right(i) {
  const w = S.whole, body = w.body.split("\n");
  body[i] = body[i].replace(` ${GUESS}`, "").replace(GUESS, "");
  await api("/record", { kind: w.kind, slug: slugOf(w.key), title: w.title, state: w.state || "", body: body.join("\n") });
  await load();
}

async function onClick(e) {
  const s = S, b = e.target.closest("button");
  if (s.do && e.target.closest("[data-dopen]")) return void s.do.row(doCtx(), e.target).catch(err => s.ctx.toast("That did not go through", { sub: err }));
  if (s.talk && e.target.closest("[data-copen]") && !e.target.closest("button, input")) return void s.talk.row(talkCtx(), e.target).catch(err => s.ctx.toast("That did not go through", { sub: err }));
  if (!b || b.getAttribute("aria-disabled") === "true") return;
  const ds = b.dataset;
  try {
    if (s.view === "setup" && await s.setupMod?.click?.(setupCtx(), b)) return;
    if (ds.box !== undefined) return s.loop?.box(loopCtx(), true);
    if (await s.loop?.click(loopCtx(), b)) return;
    if (await s.do?.click(doCtx(), b)) return;
    if (await s.talk?.click(talkCtx(), b)) return;
    if (await s.run?.click(runCtx(), b)) return;
    if (await s.num?.click(numCtx(), b)) return;
    if (await s.kind?.click(kindCtx(), b)) return;
    if (ds.close !== undefined) close();
    else if (ds.odesk) s.ctx.openDesk?.(Number(ds.odesk));
    else if (s.view === "keys" && await vaultClick(s, ds)) return;
    else if (ds.view) await go(ds.view);
    else if (ds.go) await go(HOME[kindOf(ds.go)], ds.go);
    else if (ds.edit !== undefined) { s.edit = true; draw(); s.$('[name="body"]')?.focus(); }
    else if (ds.fright) { await api("/field", { key: s.whole.key, field: ds.fright }); await load(); }
    else if (ds.ffix) { s.fix = ds.ffix; draw(); s.$('[name="fvalue"]')?.focus(); }
    else if (ds.fsave) { await api("/field", { key: s.whole.key, field: ds.fsave, value: s.$('[name="fvalue"]').value }); s.fix = ""; await load(); }
    else if (ds.cancel !== undefined) { s.vedit = null; s.fix = ""; s.edit = false; s.form = null; s.tsay = false; s.cedit = s.csay = false; draw(); }
    else if (ds.new) { s.form = ds.new; draw(); s.$('[data-form="new"] input')?.focus(); }
    else if (ds.save !== undefined) await save(b.closest("[data-form]"));
    else if (ds.right) await right(Number(ds.right));
    else if (ds.filter !== undefined) { s.filter = ds.filter; draw(); }
    else if (ds.sort) { s.sort = { by: ds.sort, up: s.sort?.by === ds.sort ? !s.sort.up : true }; draw(); }
    else if (ds.read) { const id = Number(ds.read); if (!s.open.delete(id)) s.open.add(id); draw(); }
    else if (ds.answer) {
      const row = b.closest("[data-p]");
      await api(`/proposals/${row.dataset.p}`, { yes: ds.answer === "yes", said: row.querySelector("[data-said]")?.value || "" });
      await load();
    } else if (ds.level) { await api("/access", { feature: ds.feature, level: ds.level }); await load(); }
    else if (ds.keep !== undefined) {
      const { record } = await api("/paste", { text: s.$("[data-paste]").value, source: s.$("[data-paste-acts] select").value });
      await load();
      await go("today", record.key);
    } else if (ds.source) {
      const w = s.whole;
      await api("/record", { kind: "paste", slug: slugOf(w.key), title: w.title, state: ds.source, body: w.body });
      await load();
    }
  } catch (err) { s.ctx.toast("That did not go through", { sub: err }); }
}
