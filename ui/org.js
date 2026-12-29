/* ui/org.js: an organization's two sheets, Keys and About (2.6, plan
 * e7ba646c34). An organization is a name over some desks, the keys those
 * desks share, and a page that says what it is. The name, making one and
 * moving a desk are menu.js's small sheets; these two hold more than a
 * field, so they are here, fetched the first time either is asked for.
 *
 * Both are Sheets (app.css `.k-sheet`): a native dialog over whatever is on
 * screen, so nothing under it moves and Esc closes it. Everything here is
 * behind the capability; an agent reaches neither. */

let S = null;   // the sheet that is open: { el, ctx, id, name } and what it holds

const STYLE = `
.og-sheet { width: min(680px, calc(100vw - 32px)); max-height: min(720px, calc(100vh - 64px)); }
.og-b { padding: var(--sp-5) var(--sp-7) var(--sp-7); }
.og-b p { margin: 0 0 var(--sp-5); color: var(--fg-2); line-height: 1.5; }
.og-b h3 { margin: var(--sp-6) 0 var(--sp-2); font-size: var(--fs-1); font-weight: 600; color: var(--fg-3); }
.og-list { margin: 0; padding: 0; list-style: none; border-top: 1px solid var(--rule); }
.og-list > li { display: flex; gap: var(--sp-5); align-items: flex-start; padding: var(--sp-4) 0; border-bottom: 1px solid var(--rule); }
.og-list > li > div { flex: 1; min-width: 0; }
.og-list code { font-family: var(--mono); font-size: var(--fs-2); }
.og-sub { display: block; margin-top: 2px; font-size: var(--fs-2); color: var(--fg-3); }
.og-chips { display: flex; flex-wrap: wrap; gap: var(--sp-2); margin-top: var(--sp-3); }
.og-chip { padding: 1px var(--sp-4); border: 1px solid var(--rule-2); border-radius: var(--r-pill); background: none; color: var(--fg-3); font: inherit; font-size: var(--fs-2); cursor: pointer; }
.og-chip:hover { color: var(--fg); }
.og-chip[aria-pressed="true"] { border-color: var(--accent); background: var(--accent-bg); color: var(--fg); }
.og-end { flex: none; display: flex; gap: var(--sp-3); }
.og-l { padding: 0; border: 0; background: none; color: var(--accent); font: inherit; font-size: var(--fs-2); cursor: pointer; }
.og-l:hover { text-decoration: underline; }
.og-in { min-width: 0; height: 28px; padding: 0 var(--sp-4); border: 1px solid var(--rule-2); border-radius: var(--r-1); background: var(--bg); color: var(--fg); font: inherit; font-size: var(--fs-2); }
.og-form { display: flex; flex-wrap: wrap; gap: var(--sp-3); }
.og-form .og-in { flex: 1 1 150px; }
.og-warn { color: var(--warn) !important; }
.og-t { display: block; box-sizing: border-box; width: 100%; min-height: 300px; padding: var(--sp-5); border: 1px solid var(--rule-2); border-radius: var(--r-1); background: var(--bg); color: var(--fg); font-family: var(--mono); font-size: var(--fs-2); line-height: 1.6; resize: vertical; }
.og-go { display: flex; align-items: center; gap: var(--sp-4); min-height: 28px; margin-top: var(--sp-4); }
.og-go > span { flex: 1; min-width: 0; font-size: var(--fs-2); color: var(--fg-3); overflow-wrap: anywhere; }
.og-go > .og-warn { color: var(--warn); }
`;
const X = `<svg class="g-ico" viewBox="0 0 24 24" width="14" height="14" fill="none" stroke="currentColor" stroke-width="2.4" stroke-linecap="round" aria-hidden="true"><path d="M6 6l12 12M18 6 6 18"/></svg>`;

/** A sheet of ours, open and empty: `c` is the menus' context (08-desks.js
 *  `actsCtx`), `o` the organization it is about. */
function sheet(c, o, title, what) {
  if (!document.getElementById("og-css")) document.head.append(Object.assign(document.createElement("style"), { id: "og-css", textContent: STYLE }));
  S?.el.close();
  const el = Object.assign(document.createElement("dialog"), { className: "k-sheet og-sheet", tabIndex: -1 });
  el.setAttribute("aria-labelledby", "og-h");
  el.innerHTML = `<header class="k-sheet-h"><h2 id="og-h">${c.esc(title)}</h2><button type="button" class="icon" data-close aria-label="Close" data-key="esc">${X}</button></header><div class="k-sheet-b og-b">Loading…</div>`;
  document.body.append(el);
  const s = S = { el, ctx: c, id: o.id, name: o.name, what, body: el.querySelector(".og-b"), back: document.activeElement };
  // The page's own keys stay out of what is typed here.
  el.addEventListener("keydown", e => { if (e.key !== "Escape") e.stopPropagation(); });
  el.addEventListener("close", () => { s.left?.(); el.remove(); if (S === s) S = null; s.back?.focus?.({ preventScroll: true }); });
  el.addEventListener("click", e => { if (e.target === el || e.target.closest("[data-close]")) el.close(); });
  el.showModal();
  return s;
}

// ---------- Keys (1.80: the vault) ----------

/* Every key on this machine is kept once (src/vault.rs). It reaches an
 * organization by a grant, and every desk of it gets the key unless it is
 * narrowed to some of them. The sheet is the vault seen from one
 * organization: its keys first, each with which of its desks get it, then
 * every key with the organizations it is granted to. A value is never here:
 * it goes from the paste to the keychain. */
async function vault(s, path = "", body) {
  const headers = { "content-type": "application/json", "x-snyvi-capability": s.ctx.capability };
  const r = await fetch(`/api/vault${path}`, body === undefined ? { headers } : { method: "POST", headers, body: JSON.stringify(body) });
  const j = await r.json().catch(() => ({}));
  if (!r.ok) throw new Error(j.error || `HTTP ${r.status}`);
  return j;
}
/** What a key is to an organization: null (not here), "all", or the desks
 *  picked. A key for every organization is "all" until one narrows it. */
const grantIn = (k, org) => { const g = k.grants.find(x => x.org === org); return g ? (g.all ? "all" : g.desks) : k.every_org ? "all" : null; };
const granted = (k, org) => k.grants.some(x => x.org === org);

export async function keysSheet(c, o) {
  const s = sheet(c, o, `Keys · ${o.name}`, "keys");
  s.body.addEventListener("click", e => { const b = e.target.closest("button"); if (b) press(s, b); });
  s.body.addEventListener("submit", e => { e.preventDefault(); press(s, e.target.querySelector("[type=submit]")); });
  // One removed and not yet gone goes with the sheet, as its Undo does.
  s.left = () => { if (s.gone) { clearTimeout(s.gone.timer); vault(s, `/${s.gone.id}/remove`, {}).then(() => c.load(), () => {}); } };
  await read(s);
}
async function read(s) {
  try { s.v = await vault(s); }
  catch (e) { if (S === s) s.body.innerHTML = `<p class="og-warn" role="alert">Could not read the keys · ${s.ctx.esc(s.ctx.sayErr(e).why)}</p>`; return; }
  if (S === s) drawKeys(s);
}
function drawKeys(s) {
  const { esc, relShort } = s.ctx, v = s.v, me = v.orgs.find(x => x.id === s.id) || { desks: [] }, here = v.keys.filter(k => grantIn(k, s.id));
  const label = k => k.label ? ` <span class="og-sub" style="display:inline">${esc(k.label)}</span>` : "";
  const chip = (on, attrs, text) => `<button type="button" class="og-chip" aria-pressed="${on}" ${attrs}>${esc(text)}</button>`;
  const clash = v.clashes.filter(x => me.desks.some(d => d.id === x.desk)).map(x => {
    const d = me.desks.find(y => y.id === x.desk), k = v.keys.find(y => y.id === x.keys[0]);
    return `<p class="og-warn">${esc(d.name)} gets ${esc(x.name)} from ${x.keys.length} keys and uses “${esc(k?.label || x.name)}”. Narrow the others away from it.</p>`;
  }).join("");
  const inHere = k => {
    const g = grantIn(k, s.id), some = g !== "all";
    return `<li><div><code>${esc(k.name)}</code>${label(k)}${k.every_org && !granted(k, s.id) ? `<span class="og-sub">for every organization</span>` : ""}` +
      (some ? `<div class="og-chips" role="group" aria-label="Desks that get ${esc(k.name)}">${me.desks.map(d => chip(g.includes(d.id), `data-do="desk" data-k="${k.id}" data-d="${d.id}"`, d.name)).join("")}</div>` : "") +
      `</div><span class="og-end">${chip(!some, `data-do="all" data-k="${k.id}"`, "All desks")}${chip(some, `data-do="some" data-k="${k.id}"`, "Some desks")}</span></li>`;
  };
  const edit = k => s.edit?.id !== k.id ? "" : `<form class="og-form" style="margin-top:8px">${s.edit.what === "value"
    ? `<input class="og-in" name="text" type="password" placeholder="The new value" aria-label="New value" autocomplete="off">`
    : `<input class="og-in" name="text" value="${esc(k.label)}" placeholder="What tells it apart" aria-label="Label" autocomplete="off">`}<button type="submit" class="k-btn primary" data-do="save" data-k="${k.id}">Save</button><button type="button" class="k-btn quiet" data-do="cancel">Cancel</button></form>`;
  const row = k => s.gone?.id === k.id
    ? `<li role="status"><div><code>${esc(k.name)}</code>${label(k)}<span class="og-sub">Removed · its value is gone in a moment</span></div><button type="button" class="k-btn" data-do="back">Undo</button></li>`
    : `<li><div><code>${esc(k.name)}</code>${label(k)}<span class="og-sub">${k.used_at ? `used ${relShort(k.used_at)}` : "never used"}</span>` +
      `<div class="og-chips" role="group" aria-label="Organizations that get ${esc(k.name)}">${v.orgs.map(x => chip(granted(k, x.id), `data-do="grant" data-k="${k.id}" data-o="${x.id}"`, x.name)).join("")}${chip(k.every_org, `data-do="every" data-k="${k.id}"`, "Every organization")}</div>${edit(k)}</div>` +
      `<span class="og-end"><button type="button" class="og-l" data-do="label" data-k="${k.id}">Label</button><button type="button" class="og-l" data-do="value" data-k="${k.id}">Replace value</button><button type="button" class="og-l" data-do="rm" data-k="${k.id}">Remove</button></span></li>`;
  s.body.innerHTML = `<p>Every key on this machine is kept once. One granted to an organization reaches all its desks, unless you narrow it to some. The value stays in your keychain and is shown nowhere; a command reads it as $(snyvi key NAME).</p>${clash}` +
    (s.err ? `<p class="og-warn" role="alert">${esc(s.err)}</p>` : "") +
    `<h3>In ${esc(s.name)} · ${here.length}</h3><ul class="og-list">${here.map(inHere).join("") || `<li><div class="og-sub">None yet. Grant one below, or add one.</div></li>`}</ul>` +
    `<h3>Every key · ${v.keys.length}</h3><ul class="og-list">${v.keys.map(row).join("") || `<li><div class="og-sub">None yet.</div></li>`}</ul>` +
    `<h3>Add a key</h3><form class="og-form"><input class="og-in" name="kname" placeholder="NAME, as a command reads it" aria-label="Key name" autocomplete="off" spellcheck="false"><input class="og-in" name="kvalue" type="password" placeholder="Value" aria-label="Key value" autocomplete="off"><input class="og-in" name="klabel" placeholder="Label, optional" aria-label="Label" autocomplete="off"><button type="submit" class="k-btn primary" data-do="add">Keep it for ${esc(s.name)}</button></form>`;
  s.err = "";
}
/** A press in the sheet. Each change is the daemon's to refuse (a desk would
 *  get two keys of one name), and its words are said at the top. */
async function press(s, b) {
  const d = b?.dataset;
  if (!d?.do || !s.v || s.busy) return;
  const id = +d.k, k = s.v.keys.find(x => x.id === id), top = s.body.scrollTop, text = s.body.querySelector('[name="text"]')?.value;
  const grant = body => vault(s, `/${id}/grant`, { org: s.id, on: true, ...body });
  const again = () => { drawKeys(s); s.body.scrollTop = top; };
  if (d.do === "label" || d.do === "value") { s.edit = { id, what: d.do }; again(); s.body.querySelector('[name="text"]').focus(); return; }
  if (d.do === "cancel") { s.edit = null; again(); return; }
  if (d.do === "back") { clearTimeout(s.gone?.timer); s.gone = null; again(); return; }
  s.busy = true;
  try {
    if (d.do === "rm") {
      if (s.gone) { clearTimeout(s.gone.timer); await vault(s, `/${s.gone.id}/remove`, {}); }
      const g = s.gone = { id };
      g.timer = setTimeout(async () => {
        if (s.gone !== g) return;
        s.gone = null;
        try { await vault(s, `/${id}/remove`, {}); } catch (e) { s.err = `Could not remove it · ${s.ctx.sayErr(e).why}`; }
        s.ctx.load();
        if (S === s && !s.edit) read(s);
      }, 5000);
      again();
    } else {
      if (d.do === "all") await grant({ all: true });
      else if (d.do === "some") await grant({ all: false, desks: (s.v.orgs.find(x => x.id === s.id)?.desks || []).map(x => x.id) });
      else if (d.do === "desk") { const g = grantIn(k, s.id), n = +d.d; await grant({ all: false, desks: g.includes(n) ? g.filter(x => x !== n) : [...g, n] }); }
      else if (d.do === "grant") await vault(s, `/${id}/grant`, { org: +d.o, on: !granted(k, +d.o) });
      else if (d.do === "every") await vault(s, `/${id}`, { every_org: !k.every_org });
      else if (d.do === "save") { await vault(s, `/${id}`, s.edit.what === "value" ? { value: text } : { label: text }); s.edit = null; }
      else if (d.do === "add") {
        const val = n => s.body.querySelector(`[name="${n}"]`).value;
        await vault(s, "", { name: val("kname").trim(), value: val("kvalue"), label: val("klabel"), orgs: [s.id] });
      }
      s.v = await vault(s);
      s.ctx.load();
      if (S === s) again();
    }
  } catch (e) {
    // What was typed stays: the refusal is said over it, not in its place.
    if (S === s) { s.body.querySelector("[data-err]")?.remove(); b.closest("form, li")?.insertAdjacentHTML("afterend", `<p class="og-warn" role="alert" data-err>${s.ctx.esc(s.ctx.sayErr(e).why)}</p>`); }
  }
  s.busy = false;
}

// ---------- About ----------

/* What the organization is, in the reader's words: `about.md` in its folder,
 * a plain file. Its first lines go into the brief a new session on any of its
 * desks reads. Saved over what the sheet was shown, so a change made to the
 * file meanwhile is said and not written over. */
export async function aboutSheet(c, o) {
  const s = sheet(c, o, `About ${o.name}`, "about"), { esc } = c;
  let j;
  try { j = await c.api(`/api/orgs/${o.id}/about`); }
  catch (e) { if (S === s) s.body.innerHTML = `<p class="og-warn" role="alert">Could not read it · ${esc(c.sayErr(e).why)}</p>`; return; }
  if (S !== s) return;
  let was = j.text;
  s.body.innerHTML = `<p>What this is, who it is for, and what an agent should know before it starts. New sessions on its desks read the first lines.</p>` +
    `<textarea class="og-t" aria-label="About ${esc(o.name)}" placeholder="We walk and board dogs in Pune. Three people, forty regulars.\n\nPlain words, no jargon. Prices are in rupees.">${esc(was)}</textarea>` +
    `<div class="og-go"><span role="status">${esc(c.tilde(j.file))}</span><button type="button" class="k-btn primary" disabled>Save</button></div>`;
  const t = s.body.querySelector("textarea"), b = s.body.querySelector(".og-go button"), say = s.body.querySelector(".og-go > span");
  t.addEventListener("input", () => { b.disabled = t.value === was; });
  const save = async () => {
    if (b.disabled) return;
    b.disabled = true;
    const text = t.value;
    try { await c.api(`/api/orgs/${o.id}/about`, { text, was }); was = text; say.className = ""; say.textContent = "Saved. New sessions read it."; }
    catch (e) { say.className = "og-warn"; say.textContent = c.sayErr(e).why; }
    b.disabled = t.value === was;
  };
  b.addEventListener("click", save);
  t.addEventListener("keydown", e => { if (e.key === "Enter" && (e.ctrlKey || e.metaKey)) { e.preventDefault(); save(); } });
  t.focus();
}
