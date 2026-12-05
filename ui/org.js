/* An organization's records, as a plain list (src/record.rs, plan
 * 9a256f6332, release 1): what a desk keeps about the business, what agents
 * have proposed, how far they may go, and what happened.
 *
 * This is the list to check release 1 by, not one of the screens: those are
 * on board `org` and arrive with release 2. It is a chunk the palette
 * fetches for `> Organization records`, offered only where the daemon was
 * started with `SNYVI_ORG` (or `snyvi.org` is
 * set to 1 in this window's storage), and it draws over the page as a dialog,
 * so nothing under it moves.
 *
 * Everything it does is a desk route behind the capability (api_org.rs):
 * read the lot, read one record, save one, answer a proposal, set a row of
 * the access table. After each it reads the lot again; it does not listen.
 */

let open = null;

const STYLE = `
.org-lb { position: fixed; inset: 0; z-index: var(--z-dialog); display: grid; place-items: center; padding: 32px; background: var(--scrim); }
.org-box { display: flex; flex-direction: column; width: min(1040px, 100%); height: min(760px, 100%); border: 1px solid var(--rule-2); border-radius: var(--r-md); background: var(--bg); box-shadow: var(--shadow); font-size: var(--fs-ui); color: var(--fg); overflow: hidden; }
.org-head { display: flex; align-items: center; gap: 10px; padding: 10px 14px; border-bottom: 1px solid var(--rule); }
.org-head b { font-size: 15px; }
.org-head .sp { flex: 1; }
.org-cols { display: grid; grid-template-columns: 300px 1fr; min-height: 0; flex: 1; }
.org-list, .org-main { overflow: auto; padding: 10px 14px; min-width: 0; }
.org-list { border-right: 1px solid var(--rule); }
.org-box h4 { margin: 14px 0 4px; font-size: var(--fs-micro); font-weight: 600; letter-spacing: .05em; text-transform: uppercase; color: var(--fg-3); }
.org-box h4:first-child { margin-top: 0; }
.org-row { display: block; width: 100%; padding: 4px 6px; border: 0; border-radius: var(--r-xs); background: none; color: inherit; font: inherit; text-align: left; cursor: pointer; }
.org-row:hover, .org-row[aria-current="true"] { background: var(--bg-raise); }
.org-row small, .org-mu { color: var(--fg-3); font-size: var(--fs-small); }
.org-card { margin: 0 0 10px; padding: 10px 12px; border: 1px solid var(--rule); border-radius: var(--r-sm); background: var(--bg-raise); }
.org-card pre, .org-body { margin: 8px 0; padding: 8px 10px; max-height: 220px; overflow: auto; border: 1px solid var(--rule); border-radius: var(--r-xs); background: var(--bg); font-family: var(--mono); font-size: var(--fs-small); white-space: pre-wrap; overflow-wrap: anywhere; }
.org-acts { display: flex; gap: 6px; align-items: center; flex-wrap: wrap; }
.org-box button.b { padding: 3px 10px; border: 1px solid var(--rule-2); border-radius: var(--r-xs); background: var(--bg-raise); color: var(--fg); font: inherit; cursor: pointer; }
.org-box button.b.p, .org-box button.b[aria-pressed="true"] { border-color: var(--accent); color: var(--accent); }
.org-box :is(input, select, textarea) { padding: 3px 8px; border: 1px solid var(--rule); border-radius: var(--r-xs); background: var(--bg); color: var(--fg); font: inherit; min-width: 0; }
.org-box textarea { width: 100%; min-height: 150px; box-sizing: border-box; font-family: var(--mono); font-size: var(--fs-small); }
.org-form { display: grid; gap: 6px; }
.org-form .l { display: flex; gap: 6px; }
.org-form .l input { flex: 1; }
.org-lev { display: grid; grid-template-columns: 76px 1fr; gap: 6px; align-items: center; margin: 3px 0; }
.org-lev .org-acts { flex-wrap: nowrap; gap: 3px; }
.org-lev button.b { padding: 2px 6px; }
.org-log { display: grid; grid-template-columns: 76px 1fr; gap: 2px 8px; font-size: var(--fs-small); }
`;

const LEVELS = ["none", "read", "propose", "do"];
const KINDS = [["person", "Person"], ["page", "Knowledge page"], ["about", "About"]];
const GROUPS = [["about", "About"], ["person", "People"], ["page", "Knowledge"]];

/** Open the list for the desk `ctx.desk`. `ctx` is { capability, desk, esc, toast }. */
export async function show(ctx) {
  if (!document.getElementById("org-style")) {
    const s = document.createElement("style");
    s.id = "org-style"; s.textContent = STYLE;
    document.head.append(s);
  }
  close();
  const el = document.createElement("div");
  el.className = "org-lb"; el.setAttribute("role", "dialog"); el.setAttribute("aria-modal", "true"); el.setAttribute("aria-label", "Organization records");
  open = { el, ctx, data: null, key: "", whole: null, form: false, from: document.activeElement };
  el.addEventListener("click", onClick);
  el.addEventListener("keydown", e => { if (e.key === "Escape") { e.stopPropagation(); close(); } });
  document.body.append(el);
  await load();
  el.querySelector("button")?.focus();
}

export function close() {
  if (!open) return;
  const { el, from } = open;
  open = null;
  el.remove();
  from?.focus?.();
}

async function api(path, body) {
  const { ctx } = open;
  const headers = { "content-type": "application/json", "x-snyvi-capability": ctx.capability };
  const r = await fetch(`/api/desks/${ctx.desk}/org${path}`, body === undefined ? { headers } : { method: "POST", headers, body: JSON.stringify(body) });
  const j = await r.json().catch(() => ({}));
  if (!r.ok) throw new Error(j.error || `HTTP ${r.status}`);
  return j;
}

async function load() {
  const o = open;
  try { o.data = await api(""); }
  catch (e) { o.ctx.toast("Could not read the records", { sub: e }); o.data ||= { records: [], proposals: [], access: [], log: [] }; }
  if (open !== o) return;
  if (o.key && !o.data.records.some(r => r.key === o.key)) { o.key = ""; o.whole = null; }
  draw();
}

const when = at => new Date(at * 1000).toLocaleString([], { month: "short", day: "numeric", hour: "2-digit", minute: "2-digit" });

function draw() {
  const { el, ctx: { esc }, data, key, whole, form } = open;
  const rows = GROUPS.map(([kind, name]) => {
    const rs = data.records.filter(r => r.kind === kind);
    return `<h4>${name} · ${rs.length}</h4>` + (rs.map(r =>
      `<button class="org-row" data-key="${esc(r.key)}" aria-current="${r.key === key}">${esc(r.title)}${r.state ? ` <small>${esc(r.state)}</small>` : ""}<br><small>${esc(r.key)}</small></button>`).join("") || `<div class="org-mu">None yet.</div>`);
  }).join("");
  const levels = data.access.map(a =>
    `<div class="org-lev"><span>${esc(a.feature)}</span><span class="org-acts">${LEVELS.map(l =>
      `<button class="b" data-feature="${esc(a.feature)}" data-level="${l}" aria-pressed="${a.level === l}">${l}</button>`).join("")}</span></div>`).join("");
  const waiting = data.proposals.map(p =>
    `<div class="org-card" data-p="${p.id}"><b>${esc(p.title)}</b> <span class="org-mu">${p.new ? "new" : "change to"} ${esc(p.key)}${p.state ? ` · ${esc(p.state)}` : ""} · #${p.id}${p.by ? ` · by ${esc(p.by)}` : ""}</span>
      <div>Why: ${esc(p.why)}</div>${p.read.length ? `<div class="org-mu">It read: ${p.read.map(esc).join(", ")}</div>` : ""}
      <pre>${esc(p.body)}</pre>
      <div class="org-acts"><button class="b p" data-answer="yes">Yes, write it</button><button class="b" data-answer="no">No</button><input placeholder="Say something back (optional)" aria-label="What to say back to the agent" style="flex:1"></div></div>`).join("");
  const main = form ? `<h4>New record</h4><div class="org-form">
      <div class="l"><select aria-label="Kind">${KINDS.map(([k, n]) => `<option value="${k}">${n}</option>`).join("")}</select><input name="title" placeholder="Title" aria-label="Title"><input name="state" placeholder="State (optional)" aria-label="State" style="flex:0 1 150px"></div>
      <textarea placeholder="What is known, in Markdown. Link another record as [[people/meera-shah]]." aria-label="Body"></textarea>
      <div class="org-acts"><button class="b p" data-save="new">Save</button><button class="b" data-form="0">Cancel</button></div></div>`
    : whole ? `<h4>${esc(whole.kind)} · ${esc(whole.key)}</h4><div class="org-form">
      <div class="l"><input name="title" value="${esc(whole.title)}" aria-label="Title"><input name="state" value="${esc(whole.state || "")}" placeholder="State (optional)" aria-label="State" style="flex:0 1 150px"></div>
      <textarea aria-label="Body">${esc(whole.body)}</textarea>
      <div class="org-acts"><button class="b p" data-save="edit">Save</button><span class="org-mu">changed ${when(whole.updated_at)}${whole.updated_by ? ` by ${esc(whole.updated_by)}` : ""}${whole.linked_from.length ? ` · linked from ${whole.linked_from.map(esc).join(", ")}` : ""}</span></div></div>`
      : "";
  const log = data.log.map(l =>
    `<span class="org-mu">${when(l.at)}</span><span>${esc(l.who === "agent" ? l.by || "an agent" : l.who)} ${esc(l.act)} ${esc(l.key || l.title || "")}${l.who !== "agent" && l.by ? ` (from ${esc(l.by)})` : ""}${l.why ? ` <span class="org-mu">· ${esc(l.why)}</span>` : ""}</span>`).join("");
  el.innerHTML = `<div class="org-box">
    <div class="org-head"><b>Organization records</b><span class="org-mu">a plain list to check by · files in org/ in this desk's folder</span><span class="sp"></span><button class="b" data-form="1">New record</button><button class="b" data-reload>Read again</button><button class="b" data-close aria-label="Close">✕</button></div>
    <div class="org-cols"><div class="org-list">${rows}<h4>How far agents may go</h4>${levels}</div>
    <div class="org-main">${data.proposals.length ? `<h4>Waiting for your yes · ${data.proposals.length}</h4>${waiting}` : ""}${main}<h4>Log</h4><div class="org-log">${log || `<span class="org-mu">Nothing yet.</span>`}</div></div></div></div>`;
}

async function onClick(e) {
  const o = open, t = e.target, { ctx } = o;
  if (t === o.el || t.closest("[data-close]")) return close();
  const b = t.closest("button");
  if (!b) return;
  try {
    if (b.dataset.reload !== undefined) await load();
    else if (b.dataset.form) { o.form = b.dataset.form === "1"; draw(); }
    else if (b.dataset.key) {
      o.whole = (await api(`/record?key=${encodeURIComponent(b.dataset.key)}`)).record;
      o.key = b.dataset.key; o.form = false; draw();
    } else if (b.dataset.level) {
      await api("/access", { feature: b.dataset.feature, level: b.dataset.level });
      await load();
    } else if (b.dataset.answer) {
      const card = b.closest("[data-p]");
      await api(`/proposals/${card.dataset.p}`, { yes: b.dataset.answer === "yes", said: card.querySelector("input").value });
      await load();
    } else if (b.dataset.save) {
      const f = b.closest(".org-form"), edit = b.dataset.save === "edit";
      const body = { title: f.querySelector('[name="title"]').value, state: f.querySelector('[name="state"]').value, body: f.querySelector("textarea").value,
        kind: edit ? o.whole.kind : f.querySelector("select").value, slug: edit ? o.whole.key.split("/").pop() : "" };
      const { record } = await api("/record", body);
      o.form = false; o.key = record.key;
      o.whole = (await api(`/record?key=${encodeURIComponent(record.key)}`)).record;
      await load();
    }
  } catch (err) { ctx.toast("That did not go through", { sub: err }); }
}
