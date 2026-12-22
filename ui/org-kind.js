/* 2.4 (plan 990dd29c46, parts 1 and 2): the kinds a business names itself,
 * and a sheet brought in. Board `primitives` drew the table, the board and a
 * kind's settings; board `business` drew the import.
 *
 * A chunk org.js fetches as it opens. Four screens:
 *   records  one kind as a table (a field a column, sorted and filtered) or
 *            as a board by stage, with the kinds across the top
 *   kinds    under Settings: each kind's fields and stages, and who moves
 *            a record into each stage
 *   stage    the row above a record of such a kind: where it is, and the
 *            stages it can go to
 *   batch    a sheet or a pack that waits: the match, a sample of ten,
 *            then the rest
 *
 * Nothing here defines a kind: an agent proposes its list of fields and the
 * reader says yes, or they edit the file. The reader moves a card by
 * pressing the stage it goes to; a drag would have nothing a keyboard can
 * do. A move of theirs is a write of theirs (`/record`), so it is logged
 * and can be undone like any other.
 */

const STYLE = `
.ok-tabs { display: flex; gap: 6px; flex-wrap: wrap; align-items: center; margin: 0 0 12px; }
.ok-tb { width: 100%; border-collapse: collapse; font-size: var(--fs-small); }
.ok-tb th { text-align: left; font-weight: 500; color: var(--fg-3); padding: 5px 8px; border-bottom: 1px solid var(--rule-2); white-space: nowrap; }
.ok-tb th button { padding: 0; border: 0; background: none; color: inherit; font: inherit; cursor: pointer; }
.ok-tb td { padding: 7px 8px; border-bottom: 1px solid var(--rule); vertical-align: top; overflow-wrap: anywhere; }
.ok-tb tr:hover td { background: var(--bg-raise); }
.ok-wrap { overflow-x: auto; border: 1px solid var(--rule); border-radius: var(--r-md); background: var(--bg); }
.ok-bd { display: grid; grid-auto-flow: column; grid-auto-columns: minmax(200px, 1fr); gap: 10px; overflow-x: auto; align-items: start; }
.ok-col { background: var(--rail); border: 1px solid var(--rule); border-radius: var(--r-md); padding: 8px; min-height: 120px; }
.ok-col h6 { margin: 0 0 8px; font-size: var(--fs-small); font-weight: 600; display: flex; gap: 6px; align-items: baseline; }
.ok-col h6 small { margin-left: auto; }
.ok-cd { background: var(--bg); border: 1px solid var(--rule); border-radius: var(--r-sm); padding: 7px 9px; margin: 0 0 6px; font-size: var(--fs-small); }
.ok-cd b { display: block; font-weight: 600; }
.ok-cd .mv { display: flex; gap: 4px; flex-wrap: wrap; margin-top: 6px; }
.ok-yours { color: var(--warn); }
.ok-st { display: flex; gap: 6px; flex-wrap: wrap; align-items: center; margin: 8px 0 0; }
.ok-def { display: grid; grid-template-columns: 150px 90px 1fr; gap: 4px 10px; font-size: var(--fs-small); padding: 8px 12px; }
.ok-def > i { font-style: normal; color: var(--fg-3); }
.ok-bt { border: 1px solid var(--rule-2); border-radius: var(--r-md); padding: 12px 14px; margin: 0 0 10px; background: var(--bg); }
.ok-bt h4 { margin: 0 0 2px; font-size: var(--fs-ui); font-weight: 650; }
.ok-steps { display: flex; gap: 14px; margin: 8px 0; font-size: var(--fs-small); color: var(--fg-3); }
.ok-steps b { color: var(--fg); font-weight: 600; }
.ok-match { columns: 2; font-size: var(--fs-small); margin: 6px 0; }
.ok-acts { display: flex; gap: 8px; align-items: center; flex-wrap: wrap; margin-top: 10px; }
`;

export function style() {
  if (document.getElementById("org-kind-style")) return;
  const s = document.createElement("style");
  s.id = "org-kind-style"; s.textContent = STYLE;
  document.head.append(s);
}

const kinds = c => c.S.data.kinds || [];
const kindNow = c => kinds(c).find(k => k.name === c.S.kn) || kinds(c)[0];
const fact = (r, name) => (r.facts || []).find(([k]) => k.toLowerCase() === name.toLowerCase())?.[1] || "";
const cap = t => t ? t[0].toUpperCase() + t.slice(1) : t;
/* A value as its type reads: a date short, money and numbers with their
 * thousands, a link by its record's title. */
function shown(c, f, v) {
  const { esc } = c.S.ctx;
  if (!v) return `<span class="org-mu">—</span>`;
  if (f.ty === "link" && c.S.data.records.some(r => r.key === v)) return `<button class="l" data-go="${esc(v)}">${esc(c.titleOf(v))}</button>`;
  if (f.ty === "url") return `<span class="org-mu">${esc(v.replace(/^https?:\/\//, ""))}</span>`;
  if ((f.ty === "money" || f.ty === "number") && isFinite(Number(v))) return esc(Number(v).toLocaleString());
  if (f.ty === "date" && /^\d{4}-\d\d-\d\d$/.test(v)) return esc(new Date(`${v}T12:00:00`).toLocaleDateString([], { day: "numeric", month: "short" }));
  return esc(v);
}
/* How two values of a field sort: numbers as numbers, the rest as text. */
const order = f => (a, b) => (f && (f.ty === "money" || f.ty === "number") ? Number(a) - Number(b) : 0) || String(a).localeCompare(String(b), undefined, { numeric: true });

/* The kinds across the top, each with its count, and Table | Board. */
function tabs(c, k) {
  const { esc } = c.S.ctx, s = c.S;
  return `<div class="ok-tabs">${kinds(c).map(x => `<button class="b" data-kn="${esc(x.name)}" aria-pressed="${x.name === k.name}">${esc(x.title)} <small>${x.count}</small></button>`).join("")}
    <span class="org-u"><span class="org-seg"><button class="b" data-kv="table" aria-pressed="${s.kv !== "board"}">Table</button><button class="b" data-kv="board" aria-pressed="${s.kv === "board"}"${k.stages.length ? "" : ` aria-disabled="true" data-tip="This kind has no stages"`}>Board</button></span></span></div>`;
}

const waits = (c, k) => c.S.data.proposals.filter(p => p.kind === k.name);

function table(c, k) {
  const { esc } = c.S.ctx, s = c.S, q = (s.kq || "").toLowerCase();
  const cols = k.fields.slice(0, 7), by = s.ksort?.by || "", up = s.ksort?.up !== false;
  const val = r => by === "title" ? r.title : by === "stage" ? String(k.stages.findIndex(x => x.name === r.state)) : fact(r, by);
  let rows = c.recs(k.name).filter(r => (!s.kf || r.state === s.kf) && (!q || `${r.title} ${r.state || ""} ${(r.facts || []).map(f => f[1]).join(" ")}`.toLowerCase().includes(q)));
  if (by) { const cmp = order(cols.find(f => f.name === by)); rows = rows.slice().sort((a, b) => (up ? 1 : -1) * cmp(val(a), val(b))); }
  const th = (name, key = name) => `<th><button data-ksort="${esc(key)}" aria-label="Sort by ${esc(name)}">${esc(name)}${by === key ? (up ? " ↑" : " ↓") : ""}</button></th>`;
  return `<div class="org-fl" style="margin:0 0 8px"><input data-kq value="${esc(s.kq || "")}" placeholder="Filter ${esc(k.title.toLowerCase())}" aria-label="Filter" style="margin:0;width:220px">
      ${k.stages.length ? `<button class="org-tag" data-kf="" aria-pressed="${!s.kf}">All</button>${k.stages.map(x => `<button class="org-tag" data-kf="${esc(x.name)}" aria-pressed="${s.kf === x.name}">${esc(x.name)}</button>`).join("")}` : ""}
      <span class="org-mu" style="margin-left:auto">${c.plural(rows.length, "record", "records")}</span></div>
    <div class="ok-wrap"><table class="ok-tb"><thead><tr>${th("Title", "title")}${k.stages.length ? th("Stage", "stage") : ""}${cols.map(f => th(f.name)).join("")}</tr></thead>
      <tbody>${rows.map(r => `<tr><td><button class="l" data-go="${esc(r.key)}"><b>${esc(r.title)}</b></button></td>${k.stages.length ? `<td>${esc(r.state || "—")}</td>` : ""}${cols.map(f => `<td>${shown(c, f, fact(r, f.name))}</td>`).join("")}</tr>`).join("")}</tbody></table>
      ${rows.length ? "" : `<div class="org-em">${c.recs(k.name).length ? "No record matches." : `No ${esc(k.title.toLowerCase())} yet. Ask an agent to bring in a sheet, or to add one as it comes.`}</div>`}</div>`;
}

/* The stages a card can go to from where it is: the one before and the one
 * after, so a row of buttons stays two wide. */
function moves(k, r) {
  const i = k.stages.findIndex(x => x.name === r.state);
  return [k.stages[i - 1], k.stages[i + 1]].filter(Boolean);
}

function board(c, k) {
  const { esc } = c.S.ctx, all = c.recs(k.name), lead = k.fields.filter(f => f.ty !== "url").slice(0, 2);
  const stray = all.filter(r => !k.stages.some(x => x.name === r.state));
  const col = (name, rows, yours) => `<div class="ok-col"><h6>${esc(name)}${yours ? ` <span class="ok-yours" data-tip="Only you move a record here; an agent's move waits for your yes">yours</span>` : ""}<small>${rows.length}</small></h6>
    ${rows.map(r => `<div class="ok-cd"><button class="l" data-go="${esc(r.key)}"><b>${esc(r.title)}</b></button>${lead.map(f => fact(r, f.name) ? `<div class="org-mu">${esc(f.name)}: ${shown(c, f, fact(r, f.name))}</div>` : "").join("")}
      <div class="mv">${moves(k, r).map(x => `<button class="b sm" data-kmove="${esc(r.key)}" data-to="${esc(x.name)}">→ ${esc(x.name)}</button>`).join("")}</div></div>`).join("")}</div>`;
  return `<div class="ok-bd">${stray.length ? col("No stage", stray, false) : ""}${k.stages.map(x => col(x.name, all.filter(r => r.state === x.name), x.yours)).join("")}</div>`;
}

function records(c) {
  const { esc } = c.S.ctx, k = kindNow(c);
  if (!k) return `<div class="org-em">Nothing here yet. This is where what your business keeps goes: orders, posts, stock, bookings. Tell an agent in a panel what you keep, in one sentence:
      <div class="org-pre" style="margin-top:8px">track orders: customer, what, for when, price, paid, and a stage from quoted to delivered</div>
      It proposes the kind; after your yes there is a table and a board here. A spreadsheet you already have comes in the same way: “bring in orders-2026.csv”.</div>`;
  const ps = waits(c, k);
  return `${tabs(c, k)}${k.about ? `<div class="org-mu" style="margin:-4px 0 10px">${esc(k.about)}</div>` : ""}
    ${ps.length ? `<div class="org-h">Waiting for your yes</div><div class="org-card">${ps.map(c.propRow).join("")}</div>` : ""}
    ${c.S.kv === "board" && k.stages.length ? board(c, k) : table(c, k)}
    <p class="org-may">Ask for a change in a panel: “add a Channel field to ${esc(k.name)}”, “${esc(k.name)} need my yes before ${esc(k.stages[1]?.name || "the next stage")}”. <button class="l" data-view="kinds">What ${esc(k.title.toLowerCase())} are</button></p>`;
}

/* Settings › Kinds: what each kind is, as its file says it. */
function kindsPage(c) {
  const { esc } = c.S.ctx, ks = kinds(c);
  if (!ks.length) return `<div class="org-em">No kinds of your own yet. People, Work, Knowledge and Conversations are built in; a kind is anything else the business keeps. An agent proposes one from a sentence, and it waits for your yes.</div>`;
  return ks.map(k => {
    const w = c.S.data.proposals.filter(p => p.key === `collections/${k.name}`);
    return `<div class="org-top" style="margin-top:14px"><h3>${esc(k.title)}</h3><span class="org-mu">collections/${esc(k.name)}.md · ${c.plural(k.count, "record", "records")}</span>
        <span class="org-u"><button class="l" data-kn="${esc(k.name)}" data-open="1">Open</button> · <button class="l" data-go="collections/${esc(k.name)}">Edit its file</button></span></div>
      ${k.about ? `<div class="org-mu">${esc(k.about)}</div>` : ""}
      ${w.length ? `<div class="org-card" style="margin-top:8px">${w.map(c.propRow).join("")}</div>` : ""}
      ${k.stages.length ? `<div class="org-h">Stages, and who moves a record into each</div><div class="org-card">${k.stages.map((x, i) => `<div class="org-li"><div>${i ? `${esc(k.stages[i - 1].name)} → ` : "Starts at "}<b>${esc(x.name)}</b></div><span class="org-u">${x.yours ? `<span class="ok-yours">You</span><small>an agent's move waits for your yes</small>` : `<span>Agent</span><small>moved on its own, and logged</small>`}</span></div>`).join("")}</div>` : `<div class="org-mu" style="margin-top:6px">No stages: its records are a list, not a flow.</div>`}
      <div class="org-h">Fields</div><div class="org-card ok-def"><i>Name</i><i>Type</i><i>Filled by</i>${k.fields.map(f => `<b>${esc(f.name)}</b><span>${esc(f.ty)}</span><span>${f.fill === "observed" ? "an agent, from what it read" : "your yes, a field at a time"}</span>`).join("")}</div>`;
  }).join("") + `<p class="org-may">A stage marked “you” holds an agent whatever its level in Access. Change one by editing the file (the line “- Confirmed: you”), or ask an agent: it proposes, you say yes.</p>`;
}

/* Above a record of one of these kinds: its stage, and where it can go. */
function stage(c) {
  const { esc } = c.S.ctx, r = c.S.whole, k = kinds(c).find(x => x.name === r.kind);
  if (!k || !k.stages.length) return "";
  return `<div class="ok-st"><span class="org-mu">Stage</span>${k.stages.map(x => `<button class="org-tag" data-kmove="${esc(r.key)}" data-to="${esc(x.name)}" aria-pressed="${x.name === r.state}">${esc(x.name)}${x.yours ? " ·" : ""}</button>`).join("")}</div>`;
}

/* One batch that waits: what it makes, the match, the sample, the rest. */
function batch(c, b) {
  const { esc } = c.S.ctx, k = kinds(c).find(x => x.name === b.kind);
  const items = b.total - b.unreadable - b.makes.length, left = b.total - b.unreadable - b.written;
  const cols = [...new Set(b.sample.flatMap(r => (r.facts || []).map(f => f[0])))].slice(0, 6);
  const step = (n, t, on) => `<span>${on ? `<b>${n} ${t}</b>` : `${n} ${t}`}</span>`;
  return `<div class="ok-bt" data-b="${b.id}"><h4>${esc(cap(b.title))}</h4><div class="org-mu">${esc(b.by || "An agent")} · ${esc(b.why)}</div>
    <div class="ok-steps">${step(1, "The match", !b.sampled)}${step(2, `A sample of ${Math.min(10, items)}`, !b.sampled)}${step(3, "The rest", b.sampled)}</div>
    ${b.makes.length ? `<div class="org-h">It makes</div><div class="org-card">${b.makes.map(r => `<div class="org-li"><b class="k">${esc(cap(r.kind === "collection" ? "kind" : r.kind))}</b><div>${esc(r.title)}${r.written ? ` <small class="org-ok">written</small>` : ""}<small><span class="org-pre" style="display:block;margin-top:4px">${esc(r.body)}</span></small></div></div>`).join("")}</div>` : ""}
    ${b.matched.length ? `<div class="org-h">Columns to fields</div><div class="ok-match">${b.matched.map(l => `<div>${esc(l)}</div>`).join("")}</div>` : ""}
    ${b.sample.length ? `<div class="org-h">${b.sampled ? "The sample, written" : "The first rows, as records"}</div><div class="ok-wrap"><table class="ok-tb"><thead><tr><th>Row</th><th>Title</th>${k?.stages.length || b.sample.some(r => r.state) ? "<th>Stage</th>" : ""}${cols.map(n => `<th>${esc(n)}</th>`).join("")}</tr></thead>
      <tbody>${b.sample.map(r => `<tr><td class="org-mu">${esc(r.row)}</td><td>${r.written ? `<button class="l" data-go="${esc(r.key)}"><b>${esc(r.title)}</b></button>` : `<b>${esc(r.title)}</b>`}${r.changes && !r.written ? ` <small class="org-wn">changes one that is there</small>` : ""}</td>${k?.stages.length || b.sample.some(x => x.state) ? `<td>${esc(r.state || "—")}</td>` : ""}${cols.map(n => `<td>${esc(fact(r, n)) || `<span class="org-mu">—</span>`}</td>`).join("")}</tr>`).join("")}</tbody></table></div>` : ""}
    ${b.unreadable ? `<div class="org-h">Could not be read · ${b.unreadable}</div><div class="org-card">${b.unread.map(r => `<div class="org-li"><b class="k">Row ${esc(r.row)}</b><div>${esc(r.title || "")}<small>${esc(r.unreadable)}</small></div></div>`).join("")}</div><div class="org-mu">These are not guessed. After your yes each is asked on Today, and you answer it once.</div>` : ""}
    <div class="ok-acts">${b.sampled
      ? `<button class="b p" data-bsay="rest">Yes, write the other ${left}</button><span class="org-mu">${b.written} written. Open one above to check it.</span>`
      : `<button class="b p" data-bsay="sample">${items > 10 ? "Yes, write the first 10" : `Yes, write ${c.plural(items + b.makes.length, "record", "records")}`}</button><span class="org-mu">${items > 10 ? `${items - 10} more wait for a second yes.` : ""}${b.changes ? ` ${b.changes} would change a record that is there.` : ""}</span>`}
      <span class="org-u"><input data-bsaid placeholder="Say something back (optional)" aria-label="What to say back to the agent" style="margin:0;width:220px"><button class="b" data-bsay="no">${b.sampled ? "No more" : "No"}</button></span></div>
    <div class="org-mu" style="margin-top:6px">One line in the Log, with one Undo for all of it.</div></div>`;
}

/** What Today shows of this chunk: each waiting batch, on the yes shelf. */
export const today = c => (c.S.data.batches || []).map(b => ["yes", batch(c, b)]);

/** How many of this chunk's things wait: for the Records tab. */
export const counts = c => (c.S.data.batches || []).length + c.S.data.proposals.filter(p => kinds(c).some(k => k.name === p.kind || p.key === `collections/${k.name}`)).length;

const VIEWS = { records, kinds: kindsPage, stage };
export const draw = (c, what) => VIEWS[what](c);

/** A typed filter redraws the table and keeps the caret where it was. */
export function input(c, el) {
  if (el.dataset.kq === undefined) return false;
  const at = el.selectionStart;
  c.S.kq = el.value; c.draw();
  const n = c.S.$("[data-kq]"); n?.focus(); n?.setSelectionRange(at, at);
  return true;
}

/** A press this chunk owns. True when it was one. */
export async function click(c, b) {
  const s = c.S, ds = b.dataset;
  if (ds.kn !== undefined) { s.kn = ds.kn; s.kf = ""; s.kq = ""; s.ksort = null; if (ds.open) await c.go("records"); else c.draw(); return true; }
  if (ds.kv) { s.kv = ds.kv; c.draw(); return true; }
  if (ds.kf !== undefined) { s.kf = ds.kf; c.draw(); return true; }
  if (ds.ksort) { s.ksort = { by: ds.ksort, up: s.ksort?.by === ds.ksort ? !s.ksort.up : true }; c.draw(); return true; }
  if (ds.kmove) {
    const r = s.data.records.find(x => x.key === ds.kmove);
    if (!r || r.state === ds.to) return true;
    // The reader's own move: the record whole, with its stage changed.
    const w = s.whole?.key === r.key ? s.whole : await c.whole(r.key);
    await c.api("/record", { kind: r.kind, slug: r.key.split("/").pop(), title: w.title, state: ds.to, body: w.body });
    await c.load();
    if (s.whole?.key === r.key) await c.go("records", r.key);
    return true;
  }
  if (ds.bsay) {
    const box = b.closest("[data-b]");
    const { done } = await c.api(`/batches/${box.dataset.b}`, { say: ds.bsay, said: box.querySelector("[data-bsaid]")?.value || "" });
    s.ctx.toast(done);
    await c.load();
    return true;
  }
  return false;
}
