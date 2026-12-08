/* Do, in an organization (plan 9a256f6332, release 4; frames 8, 23, 29, 38,
 * 40, 41 and 42 to 44 on board `org`): Work with its goals and tasks, a
 * task opened to what done means, the desk's notes as a tab inside Work,
 * Documents, and Agents: the desk with its panels, and an edge on the right
 * that notes and documents peek from.
 *
 * A chunk org.js fetches as it opens, like org-loop.js: `draw(c, what)`
 * gives a view's HTML, `click(c, button)` and `input(c, field)` take what
 * happened and say whether it was theirs. `c` is org.js's `doCtx`.
 *
 * Goals and tasks are records (`goals/`, `work/`), so they are read and
 * written by the organization's own routes. Notes and documents are the
 * desk's, as they were before there was an organization: this reads them by
 * the desk's routes and changes nothing about how they are kept. A note is
 * still ticked only by the reader.
 *
 * Agents is the one view that is not drawn over the page. The shell shrinks
 * to its left side, the desk under it is in use, and the desk's own right
 * rail folds to a thin edge (`enter`), put back as it was on the way out
 * (`leave`). What peeks from the edge lies over the panels, so no panel
 * moves or resizes while it comes and goes.
 */

const STYLE = `
.org-tabs { display: inline-flex; gap: 2px; padding: 2px; border: 1px solid var(--rule); border-radius: var(--r-pill); }
.org-tabs button { padding: 2px 12px; border: 0; border-radius: var(--r-pill); background: none; color: var(--fg-3); font: inherit; cursor: pointer; }
.org-tabs button[aria-pressed="true"] { background: var(--fg); color: var(--bg); }
.org-goal { margin: 10px 0; }
.org-goal > .org-top { padding: 8px 0 6px; }
.org-dm { color: var(--fg-3); font-size: var(--fs-small); }
.org-ln { display: grid; grid-template-columns: 22px minmax(0, 1fr); gap: 2px 6px; padding: 7px 0; border-top: 1px solid var(--rule); }
.org-ln:first-child { border-top: 0; }
.org-ln i { font-style: normal; font-weight: 650; }
.org-ln small { grid-column: 2; }
.org-nt { display: grid; grid-template-columns: 44px minmax(0, 1fr) auto; gap: 2px 10px; align-items: baseline; padding: 8px 0; border-top: 1px solid var(--rule); }
.org-nt:first-child { border-top: 0; }
.org-nt small { grid-column: 2 / 4; }
.org-nt.done > :nth-child(2) { color: var(--fg-3); text-decoration: line-through; }
.org-dl { display: grid; grid-template-columns: minmax(220px, 300px) minmax(0, 1fr); gap: 0 20px; align-items: start; }
.org-dl .org-li { cursor: pointer; }
.org-dl .org-li[aria-current="true"] { margin: 0 -14px; padding: 7px 14px; box-shadow: inset 3px 0 0 var(--accent); background: color-mix(in srgb, var(--fg) 6%, transparent); }
.org-doc { padding: 14px 18px; border: 1px solid var(--rule); border-radius: var(--r-md); background: var(--bg-raise); min-width: 0; overflow: auto; }
.org-doc .prose { font-size: var(--fs-body-s); }
.org-doc .doc-title { font-size: var(--fs-h3); }
.org-doc :is(.doc-gate, .doc-sub, .anchor) { display: none; }
.org-hb { margin: 10px 0; padding: 10px 14px; border: 1px solid var(--warn); border-radius: var(--r-md); background: color-mix(in srgb, var(--warn) 8%, var(--bg-raise)); }
.org-hb .org-fl { margin: 8px 0 0; }
.org-peek small, .org-peek .org-mu { color: var(--fg-3); font-size: var(--fs-small); }
.org-peek h3 { margin: 0; font-size: var(--fs-h3); font-weight: 650; }
.org-nt .org-fl { grid-column: 2 / 4; margin: 4px 0 0; gap: 6px 14px; }
:root[data-orgag] #rail > * { visibility: hidden; }
.org-lb.ag { inset: 0 auto 0 0; width: 190px; grid-template-columns: minmax(0, 1fr); }
.org-lb.ag > .org-main { display: none; }
.org-edge { position: fixed; top: 0; right: 0; bottom: 0; width: 38px; z-index: var(--z-dialog); display: flex; flex-direction: column; align-items: center; gap: 4px; padding: 44px 0 8px; background: var(--bg); border-left: 1px solid var(--rule); font-size: var(--fs-small); }
.org-edge button { width: 30px; padding: 8px 0; border: 0; border-radius: var(--r-sm); background: none; color: var(--fg-2); font: inherit; cursor: pointer; writing-mode: vertical-rl; white-space: nowrap; }
.org-edge button:hover, .org-edge button[aria-pressed="true"] { background: var(--bg-raise); box-shadow: 0 0 0 1px var(--rule); }
.org-edge b { color: var(--warn); font-weight: 600; }
.org-peek { position: fixed; top: 0; right: 38px; bottom: 0; width: min(380px, 60vw); z-index: var(--z-dialog); display: flex; flex-direction: column; padding: 12px 16px; background: var(--bg); border-left: 1px solid var(--rule-2); box-shadow: var(--shadow); overflow: auto; font-size: var(--fs-ui); line-height: 1.45; }
.org-peek.wide { width: min(680px, 62vw); }
.org-card2 { position: fixed; right: 50px; bottom: 16px; width: 300px; z-index: var(--z-dialog); padding: 10px 14px; border: 1px solid var(--rule-2); border-radius: var(--r-md); background: var(--bg-raise); box-shadow: var(--shadow); font-size: var(--fs-ui); }
`;

export function style() {
  if (document.getElementById("org-do-style")) return;
  const s = document.createElement("style");
  s.id = "org-do-style"; s.textContent = STYLE;
  document.head.append(s);
}

const DAY = 86400;
const fact = (r, name) => (r.facts || []).find(([k]) => k.toLowerCase() === name.toLowerCase())?.[1] || "";
const stateOf = r => r.state || "open";
const openTask = r => stateOf(r) !== "done";
const tasks = c => c.recs("task"), goals = c => c.recs("goal");

/** The desk's own routes, behind the capability as the page calls them. */
async function raw(c, path, body) {
  const headers = { "content-type": "application/json", "x-snyvi-capability": c.S.ctx.capability };
  const r = await fetch(path, body === undefined ? { headers } : { method: "POST", headers, body: JSON.stringify(body) });
  const j = await r.json().catch(() => ({}));
  if (!r.ok) throw new Error(j.error || `HTTP ${r.status}`);
  return j;
}

/** The desk's notes and documents, read beside the records. */
export async function load(c) {
  const s = c.S, id = s.ctx.desk;
  const [n, d] = await Promise.all([raw(c, `/api/desks/${id}/notes`).catch(() => null), raw(c, `/api/desks/${id}/docs`).catch(() => null)]);
  if (n) s.notes = n.notes || [];
  if (d) s.docs = d.docs || [];
  if (s.doc && !s.docs.some(x => x.id === s.doc.id)) s.doc = null;
}

/* A note the reader has to look at: an agent ticked it and it waits for
 * their word. */
const toCheck = x => x.done && !!x.done_by && !!x.recheck;
const openNote = x => !x.done || toCheck(x);

/** What the left side says beside Work, Documents and Agents. */
export function counts(c) {
  const s = c.S, t = tasks(c).filter(openTask).length, n = s.docs.filter(x => x.unread).length;
  return { work: t || s.notes.filter(openNote).length || "", documents: n ? `${n} new` : s.docs.length || "", agents: "" };
}

// ---------- the lines of a task ----------

/** A task's done-means lines, as `record::task` reads them: `- [ ] text`,
 *  `- [x] text :: proof`, `- [!] text :: why not`. */
function doneMeans(body) {
  return body.split("\n").map(l => /^\s*[-*] \[([ xX!])\] (.*)$/.exec(l)).filter(Boolean).map(m => {
    const at = m[2].indexOf(" :: ");
    return { mark: m[1] === " " ? "open" : m[1] === "!" ? "unmet" : "met", text: (at < 0 ? m[2] : m[2].slice(0, at)).trim(), proof: at < 0 ? "" : m[2].slice(at + 4).trim() };
  });
}

/** Who holds a task, as a chip. */
function holder(c, r) {
  const { esc } = c.S.ctx, h = fact(r, "Holder"), st = stateOf(r);
  if (st === "done") return `<span class="org-tag org-ok">done</span>`;
  if (st === "handed back") return `<span class="org-tag org-wn">handed back</span>`;
  if (st === "to check") return `<span class="org-tag org-wn">check it</span>`;
  if (!h) return `<span class="org-tag">free</span>`;
  const still = Math.floor((Date.now() / 1000 - r.updated_at) / DAY);
  return `<span class="org-tag">${h === "you" ? "you" : `${esc(h)} · working`}</span>${still >= 7 ? ` <small class="org-wn">${still} days still</small>` : ""}`;
}

// ---------- Work (8) ----------

const WF = [["", "All"], ["mine", "Mine"], ["agents", "Agents'"], ["free", "Free"]];
const passes = (r, f) => !f || (f === "mine" ? fact(r, "Holder") === "you" : f === "free" ? !fact(r, "Holder") : !!fact(r, "Holder") && fact(r, "Holder") !== "you");

function taskRow(c, r, body) {
  const { esc } = c.S.ctx;
  return `<div class="org-li"><div><button class="l t" data-go="${r.key}">${esc(r.title)}</button>${fact(r, "Due") ? ` <small style="display:inline">· due ${esc(fact(r, "Due"))}</small>` : ""}
    ${body ? `<small class="org-dm">Done means: ${esc(body)}</small>` : ""}${c.waitingFor(r.key).length ? '<small class="org-wn">a change waits</small>' : ""}</div><span class="org-u">${holder(c, r)}</span></div>`;
}

function work(c) {
  const s = c.S, { esc } = s.ctx, gs = goals(c), ts = tasks(c), open = ts.filter(openTask);
  const stale = open.filter(r => fact(r, "Holder") && Date.now() / 1000 - r.updated_at > 7 * DAY).length;
  const nopen = s.notes.filter(openNote).length;
  const head = `<div class="org-top"><h3>Work</h3><span class="org-tabs" role="group" aria-label="Goals or notes"><button data-tab="goals" aria-pressed="${s.tab !== "notes"}">Goals ${gs.length || ""}</button><button data-tab="notes" aria-pressed="${s.tab === "notes"}">Notes ${nopen || ""}</button></span>`;
  if (s.tab === "notes") return `${head}<span class="org-mu">${notesLine(c)}</span></div>${notes(c, false)}`;
  const mine = k => ts.filter(r => fact(r, "Goal") === k && (s.wf ? passes(r, s.wf) && openTask(r) : true));
  const first = k => { const m = (s.data.means || []).find(x => x[0] === k); return m && m[1] ? `${m[1]}${m[2] > 1 ? ` · and ${m[2] - 1} more` : ""}` : ""; };
  const group = (g, rows) => `<div class="org-goal org-card"><div class="org-top">${g ? `<button class="l t" data-go="${g.key}"><b>${esc(g.title)}</b></button>${g.state ? `<span class="org-tag">${esc(g.state)}</span>` : ""}<span class="org-mu">${rows.filter(r => !openTask(r)).length} of ${rows.length} done</span>` : `<b>No goal</b>`}</div>
    ${rows.map(r => taskRow(c, r, first(r.key))).join("") || `<div class="org-li"><div class="org-mu">No task${s.wf ? " matches" : " yet"}.</div></div>`}
    ${g ? s.data.proposals.filter(p => p.kind === "task" && p.new && (p.facts || []).some(([k, v]) => k === "Goal" && v === g.key)).map(c.propRow).join("") : ""}</div>`;
  const loose = mine("").concat(ts.filter(r => fact(r, "Goal") && !gs.some(g => g.key === fact(r, "Goal")) && (s.wf ? passes(r, s.wf) && openTask(r) : true)));
  const asked = s.data.proposals.filter(p => p.new && (p.kind === "goal" || (p.kind === "task" && !gs.some(g => (p.facts || []).some(([k, v]) => k === "Goal" && v === g.key)))));
  return `${head}<span class="org-mu">${c.plural(gs.length, "goal", "goals")} · ${c.plural(open.length, "open task", "open tasks")}${stale ? ` · <span class="org-wn">${stale} stale</span>` : ""}</span>
      <span class="org-u"><button class="l" data-new="goal">New goal</button> · <button class="l" data-tnew>New task</button></span></div>
    ${s.form === "goal" ? c.newForm("goal", "The goal, with its date if it has one", "State: building, ongoing") : ""}${s.form === "task" ? taskForm(c) : ""}
    <div class="org-fl">${WF.map(([v, n]) => `<button class="org-tag" data-wf="${v}" aria-pressed="${s.wf === v}">${n}</button>`).join("")}</div>
    ${asked.length ? `<div class="org-h">Proposed by an agent · ${asked.length}</div><div class="org-card">${asked.map(c.propRow).join("")}</div>` : ""}
    ${gs.map(g => group(g, mine(g.key))).join("")}${loose.length || !gs.length ? group(null, loose) : ""}
    ${gs.length || ts.length ? "" : `<p class="org-mu">A goal is what you want; a task is one small piece of it, with a line that says what done means. Add one, or ask an agent to break a goal into tasks: its list waits here for your yes.</p>`}`;
}

const taskForm = c => `<div class="org-form" data-form="task"><div class="r"><input name="title" placeholder="The task, in a line" aria-label="The task">
    <select name="goal" aria-label="Its goal" style="flex:0 1 220px"><option value="">No goal</option>${goals(c).map(g => `<option value="${g.key}">${c.S.ctx.esc(g.title)}</option>`).join("")}</select></div>
  <textarea name="means" style="min-height:70px;font-family:inherit" aria-label="Done means, one per line" placeholder="Done means, one per line: what someone can look at to see it is done"></textarea>
  <div class="org-top"><button class="b p" data-tsave>Add</button><button class="b" data-cancel>Cancel</button><span class="org-mu">Nobody holds a new task. An agent may take it, or you do.</span></div></div>`;

// ---------- Notes (41), and the same list peeked (43) ----------

const notesLine = c => { const n = c.S.notes; return [[n.filter(x => !x.done && !x.suggested_by).length, "open"], [n.filter(toCheck).length, "to check"], [n.filter(x => x.suggested_by).length, "suggested"]].filter(([k]) => k).map(([k, t]) => `${k} ${t}`).join(" · ") || "none open"; };

function noteRow(c, x, small) {
  const { esc } = c.S.ctx;
  const [tag, cls] = x.suggested_by ? ["Suggested", "org-wn"] : toCheck(x) ? ["Check it", "org-wn"] : x.done ? ["Done", "org-ok"]
    : x.stage === "working" ? ["Working", ""] : x.stage === "planned" ? ["Planned", ""] : x.stage === "read" ? ["Read", ""] : x.stage === "reopened" ? ["Not right yet", "org-wn"] : ["New", ""];
  const by = x.suggested_by ? `by ${esc(x.suggested_by)} · not a note until you keep it`
    : toCheck(x) ? `${esc(x.done_by)} says it is done${x.done_commit ? ` · ${esc(x.done_commit)}` : ""}`
    : x.stage ? `${esc(x.stage_by || "an agent")}${x.stage_panel ? ` in ${esc(x.stage_panel)}` : ""}${x.stage === "planned" ? x.ok_at ? " · you approved the plan" : " · the plan waits for your yes" : ""}` : x.done ? "" : "nobody holds it";
  const acts = x.suggested_by ? `<button class="b sm" data-nkeep="${x.id}">Keep</button><button class="l" data-ngone="${x.id}">Dismiss</button>`
    : toCheck(x) ? `<button class="b p sm" data-nworks="${x.id}">Tick</button><button class="b sm" data-nbroken="${x.id}">Not right</button>`
    : x.done ? "" : `${x.stage_doc ? `<button class="l" data-dopen="${esc(x.stage_doc)}">${small ? "Peek" : "Open"} the plan</button>` : ""}${small ? "" : `<button class="l" data-ntask="${x.id}">Task</button>`}<button class="l" data-ntick="${x.id}">Tick</button>`;
  return `<div class="org-nt${x.done && !toCheck(x) ? " done" : ""}"><span class="org-mu">${x.suggested_by ? "new" : `#${x.id}`}</span><div>${esc(x.text)}</div><span class="org-u"><span class="org-tag ${cls}">${tag}</span></span>
    ${by ? `<small>${by}</small>` : ""}${acts ? `<div class="org-fl">${acts}</div>` : ""}
    ${c.S.nsay === x.id ? `<small><span class="org-form" style="margin:4px 0 0"><span class="r"><input data-nsay placeholder="What is still wrong? The next agent reads it." aria-label="What is still wrong"><button class="b" data-nsend="${x.id}">Send back</button></span></span></small>` : ""}</div>`;
}

function notes(c, small) {
  const s = c.S, f = small ? "open" : s.nf || "open";
  const rows = s.notes.filter(x => f === "all" || (f === "done" ? x.done && !toCheck(x) : openNote(x))).sort((a, b) => toCheck(b) - toCheck(a));
  return `${small ? "" : `<div class="org-fl">${[["open", "Open"], ["done", "Done"], ["all", "All"]].map(([v, n]) => `<button class="org-tag" data-nf="${v}" aria-pressed="${f === v}">${n}</button>`).join("")}</div>`}
    <div class="org-form" data-form="note" style="margin:${small ? "10px" : "0"} 0 10px"><div class="r"><input name="note" placeholder="Write a note: what you want done, in your own words…" aria-label="A note"><button class="b" data-nadd>Add</button></div></div>
    ${rows.length ? `<div class="org-card">${rows.map(x => noteRow(c, x, small)).join("")}</div>` : `<div class="org-em">${f === "done" ? "Nothing ticked yet." : "No notes. A note is the quickest way to give work: an agent reads every one and acts on none until you give it one."}</div>`}
    ${small ? `<p class="org-mu" style="margin:10px 0 0"><button class="l" data-view="work" data-tabto="notes">All notes in Work</button></p>`
      : `<p class="org-mu" style="margin:12px 0 0">New → Read → Planned → Working → Check it → Done. Done is your tick: an agent moves a note as far as Check it. <b>Task</b> files a note as a task with a holder and a “done means”; the note stays linked.</p>`}`;
}

// ---------- a task, opened (23) ----------

const MARK = { met: ["✓", "org-ok"], unmet: ["!", "org-wn"], open: ["○", "org-mu"] };

function task(c) {
  const s = c.S, { esc } = s.ctx, w = s.whole, r = w.record, st = stateOf(r), ls = doneMeans(w.body);
  const g = fact(r, "Goal"), h = fact(r, "Holder"), made = w.history[w.history.length - 1];
  const rest = w.body.split("\n").filter(l => !/^\s*[-*] \[[ xX!]\] /.test(l) && !/^#+\s*done means\s*$/i.test(l.trim())).join("\n").trim();
  const note = fact(r, "Note");
  const acts = st === "done" ? `<button class="b" data-tact="back">Open it again</button>`
    : `${st === "handed back" || st === "to check" || fact(r, "You said") ? `<button class="b${st === "handed back" ? " p" : ""}" data-tact="back">Say what is wrong</button>` : ""}<button class="b${st === "to check" ? " p" : ""}" data-tact="accept">Accept as done</button>${h === "you" ? "" : `<button class="b" data-tact="take">Take it over</button>`}${h ? `<button class="b" data-tact="free">Give it up</button>` : ""}`;
  return `<div class="org-two"><div>
      <div class="org-mu"><button class="l" data-view="work">‹ Work</button>${g ? ` · Goal: <button class="l" data-go="${esc(g)}">${esc(c.titleOf(g))}</button>` : ""}</div>
      <div class="org-top"><h3>${esc(r.title)}</h3><span class="org-tag${st === "handed back" || st === "to check" ? " org-wn" : st === "done" ? " org-ok" : ""}">${esc(st === "to check" ? "check it" : st)}</span><span class="org-u"><button class="l" data-edit>Edit</button></span></div>
      <div class="org-mu">${h ? `held by ${h === "you" ? "you" : esc(h)} since ${c.ago(r.updated_at)}` : "nobody holds it"}${made ? ` · made by ${esc(made.who === "agent" ? made.by || "an agent" : "you")}` : ""}</div>
      ${s.edit ? c.editor(r) : `
      <div class="org-h">Done means</div>
      ${ls.length ? `<div class="org-card">${ls.map(l => `<div class="org-ln"><i class="${MARK[l.mark][1]}">${MARK[l.mark][0]}</i><div>${esc(l.text)}</div>${l.proof ? `<small>${l.mark === "unmet" ? "not met" : "proof"}: ${esc(l.proof)}</small>` : ""}</div>`).join("")}</div>`
        : `<div class="org-em">No line says what done means. Edit the task and add one a line, as “- [ ] six lessons named”, so whoever holds it knows when to stop.</div>`}
      ${fact(r, "Handed back") && st === "handed back" ? `<div class="org-hb"><b>Handed back.</b> ${esc(fact(r, "Handed back"))}${s.tsay ? "" : `<div class="org-fl">${acts}</div>`}</div>` : fact(r, "Handed back") ? `<div class="org-sg"><b>Handed back.</b> ${esc(fact(r, "Handed back"))}</div>` : ""}
      ${fact(r, "You said") ? `<div class="org-sg"><b>You said.</b> ${esc(fact(r, "You said"))}</div>` : ""}
      ${s.tsay ? `<div class="org-form"><div class="r"><input data-tsay placeholder="What is still wrong, or what it should know" aria-label="What is still wrong"><button class="b p" data-tact="send">Send it back</button><button class="b" data-cancel>Cancel</button></div></div>` : st === "handed back" && fact(r, "Handed back") ? "" : `<div class="org-fl">${acts}</div>`}
      <div class="org-mu">You can accept a task with a line unmet. The Log then says you did, and which line.</div>
      ${rest ? c.md(rest, "") : ""}${c.proposed(r.key, w.body)}`}
      <div class="org-h">History</div>${c.history(w)}
    </div><div class="org-side2">
      <div class="org-h" style="margin-top:0">Facts</div>
      <div class="org-li"><div><small>Holder</small>${h ? esc(h === "you" ? "You" : h) : "Nobody"}</div></div>
      ${g ? `<div class="org-li"><div><small>Goal</small><button class="l" data-go="${esc(g)}">${esc(c.titleOf(g))}</button></div></div>` : ""}
      ${(r.facts || []).filter(([k]) => !["holder", "panel", "goal", "handed back", "you said", "note"].includes(k.toLowerCase())).map(([k, v]) => `<div class="org-li"><div><small>${esc(k)}</small>${esc(v)}</div></div>`).join("")}
      ${note ? `<div class="org-li"><div><small>Came from</small>Note #${esc(note)}</div></div>` : ""}
      ${w.links.length ? `<div class="org-li"><div><small>Linked</small>${w.links.filter(k => s.data.records.some(x => x.key === k)).map(k => `<button class="l" data-go="${k}">${esc(c.titleOf(k))}</button>`).join(", ")}</div></div>` : ""}
      ${c.fileBox(w)}
    </div></div>`;
}

// ---------- Documents (40), and one peeked (44) ----------

/* The open notes a document is the plan for, and whether any of them still
 * waits for the reader's yes. A plan may answer several notes; Approve is
 * for the plan, so for all of them. */
const planOf = (c, id) => c.S.notes.filter(n => n.stage_doc === id && !n.done);
const waits = ns => ns.some(n => n.stage === "planned" && !n.ok_at);
const hashes = ns => `${ns.length > 1 ? "notes" : "note"} ${ns.map(n => `#${n.id}`).join(", ")}`;

function docRows(c) {
  const s = c.S, { esc } = s.ctx, q = (s.dq || "").toLowerCase();
  const rows = s.docs.filter(x => (s.docf === "new" ? x.unread : s.docf === "yes" ? waits(planOf(c, x.id)) : true) && (!q || x.title.toLowerCase().includes(q)));
  return rows.map(x => { const ns = planOf(c, x.id); return `<div class="org-li" data-dopen="${x.id}" role="button" tabindex="0" aria-current="${s.doc?.id === x.id}"><div>${esc(x.title)}<small>${c.when(x.received_at)}${ns.length ? ` · answers ${hashes(ns)}` : ""}</small></div><span class="org-u">${waits(ns) ? '<span class="org-tag org-wn">your yes</span>' : x.unread ? '<span class="org-tag org-wn">new</span>' : ns.some(n => n.ok_at) ? '<span class="org-tag org-ok">approved</span>' : '<span class="org-tag">read</span>'}</span></div>`; }).join("");
}

function reader(c, small) {
  const s = c.S, { esc } = s.ctx, d = s.doc;
  if (!d) return `<div class="org-em">Pick a document to read it here. A document is what was said on a day, so it is never changed: a correction arrives as a new version.</div>`;
  const ns = planOf(c, d.id), planned = ns.filter(n => n.stage === "planned");
  return `<div class="org-mu">${c.when(d.doc.received_at)}${d.doc.sender ? ` · from ${esc(d.doc.sender)}` : ""}${ns.length ? ` · answers your ${hashes(ns)}` : ""}
      <span style="float:right"><button class="l" data-dfull="${d.id}">Open fully</button>${small ? ` · <button class="l" data-peek="">Close</button>` : ""}</span></div>
    ${planned.length ? `<div class="org-fl">${!waits(ns) ? `<span class="org-ok">You approved this plan.</span> <button class="l" data-dok="${d.id}" data-undo="1">Take it back</button>` : `<button class="b p" data-dok="${d.id}">Approve the plan</button><span class="org-mu">Approving tells its panel. To say what is wrong, say it in that panel.</span>`}</div>` : ""}
    <div class="org-doc">${d.html}</div>`;
}

function documents(c) {
  const s = c.S, { esc } = s.ctx, fresh = s.docs.filter(x => x.unread).length;
  const rows = docRows(c);
  return `<div class="org-top"><h3>Documents</h3><span class="org-mu">${s.docs.length}${fresh ? ` · ${fresh} new` : ""}</span></div>
    <div class="org-fl">${[["", "All"], ["yes", "Waiting for your yes"], ["new", "Not read yet"]].map(([v, n]) => `<button class="org-tag" data-docf="${v}" aria-pressed="${(s.docf || "") === v}">${n}</button>`).join("")}<input data-dq value="${esc(s.dq || "")}" placeholder="Find…" aria-label="Find a document"></div>
    <div class="org-dl"><div class="org-card">${rows || `<div class="org-li"><div class="org-mu">${s.docs.length ? "None match." : "Nothing yet. A plan, a review or a report an agent sends from this desk's panels lands here."}</div></div>`}</div><div>${reader(c, false)}</div></div>`;
}

// ---------- Agents (29, 38) and the peek (42 to 44) ----------

/** The edge, and whatever is peeking from it. Drawn after the left side
 *  while Agents is the view. */
function edge(c) {
  const s = c.S, { esc } = s.ctx;
  const nn = s.notes.filter(openNote).length, nc = s.notes.filter(toCheck).length, dn = s.docs.filter(x => x.unread).length;
  const card = s.card && !s.peek ? `<div class="org-card2" role="status"><small class="org-mu">A panel sent a document</small><div><b>${esc(s.card.title)}</b></div>
      <div class="org-fl" style="margin:6px 0 0"><button class="b p" data-dopen="${esc(s.card.id)}">Peek</button><button class="b" data-card>Later</button></div></div>` : "";
  const peek = s.peek === "notes" ? `<div class="org-peek"><div class="org-top"><h3>Notes</h3><span class="org-mu">${notesLine(c)}</span><span class="org-u"><button class="l" data-peek="">Close <small style="display:inline">Esc</small></button></span></div>${notes(c, true)}</div>`
    : s.peek === "docs" ? `<div class="org-peek${s.doc ? " wide" : ""}"><div class="org-top"><h3>${s.doc ? esc(s.doc.doc.title) : "Documents"}</h3>${s.doc ? `<span class="org-u"><button class="l" data-dback>‹ All documents</button></span>` : `<span class="org-u"><button class="l" data-peek="">Close <small style="display:inline">Esc</small></button></span>`}</div>
        ${s.doc ? reader(c, true) : `<div class="org-card" style="margin-top:10px">${docRows(c) || `<div class="org-li"><div class="org-mu">Nothing yet.</div></div>`}</div><p class="org-mu" style="margin:10px 0 0"><button class="l" data-view="documents">All documents</button></p>`}</div>` : "";
  return `<div class="org-edge" role="toolbar" aria-orientation="vertical" aria-label="Notes and documents">
      <button data-peek="notes" aria-pressed="${s.peek === "notes"}">Notes ${nn || ""}${nc ? ` · <b>${nc} to check</b>` : ""}</button>
      <button data-peek="docs" aria-pressed="${s.peek === "docs"}">Documents${dn ? ` · <b>${dn} new</b>` : ""}</button></div>${peek}${card}`;
}

const root = document.documentElement;

/** Into Agents: the shell is its left side, the desk under it is in use,
 *  and its rail folds to the edge. What was there is kept to put back. */
export function enter(c) {
  const s = c.S;
  if (s.ag) return;
  s.ag = { side: root.style.getPropertyValue("--side-c"), rail: root.style.getPropertyValue("--rail-w"), on: root.dataset.rail };
  root.style.setProperty("--side-c", "190px");
  root.style.setProperty("--rail-w", "38px");
  delete root.dataset.rail;
  root.dataset.orgag = "1";
  s.el.classList.add("ag"); s.el.setAttribute("aria-modal", "false");
  s.peek = ""; s.card = null;
  // A document one of this desk's panels sent rises as a card for a few
  // seconds, then folds into the edge's count.
  s.sent = async e => {
    const d = e.detail?.doc;
    if (c.S !== s || !d?.id) return;
    await load(c);
    if (c.S !== s || !s.ag) return;
    if (s.docs.some(x => x.id === d.id && x.unread)) { s.card = { id: d.id, title: d.title || "A document" }; clearTimeout(s.cardSoon); s.cardSoon = setTimeout(() => { if (c.S === s && s.card?.id === d.id) { s.card = null; c.draw(); } }, 8000); }
    c.draw();
  };
  window.addEventListener("snyvi-doc", s.sent);
  // A press on a panel puts the peek away; the panel gets the press.
  s.away = e => { if (c.S === s && s.peek && !s.el.contains(e.target)) { s.peek = ""; s.doc = null; c.draw(); } };
  window.addEventListener("pointerdown", s.away, true);
}

/** Out of Agents, or the organization closing: the page as it was. */
export function leave(s) {
  if (!s.ag) return;
  const put = (name, v) => v ? root.style.setProperty(name, v) : root.style.removeProperty(name);
  put("--side-c", s.ag.side); put("--rail-w", s.ag.rail);
  if (s.ag.on === undefined) delete root.dataset.rail; else root.dataset.rail = s.ag.on;
  delete root.dataset.orgag;
  s.ag = null;
  s.el.classList.remove("ag");
  window.removeEventListener("snyvi-doc", s.sent);
  window.removeEventListener("pointerdown", s.away, true);
  clearTimeout(s.cardSoon);
}

// ---------- drawing and the presses ----------

const VIEWS = { work, task, documents, edge };

export const draw = (c, what) => VIEWS[what](c);

async function openDoc(c, id) {
  const s = c.S, j = await raw(c, `/api/docs/${encodeURIComponent(id)}`);
  if (c.S !== s) return;
  s.doc = { id, doc: j.doc, html: j.html };
  s.card = null;
  if (j.doc.unread) { await raw(c, `/api/docs/${encodeURIComponent(id)}/read`, {}).catch(() => {}); const x = s.docs.find(y => y.id === id); if (x) x.unread = false; }
  if (s.el.classList.contains("ag")) s.peek = "docs"; else if (s.view !== "documents") return c.go("documents");
  c.draw();
}

export function input(c, t) {
  if (!t.matches("[data-dq]")) return false;
  c.S.dq = t.value; const at = t.selectionStart; c.draw();
  const q = c.S.el.querySelector("[data-dq]"); q.focus(); q.setSelectionRange(at, at);
  return true;
}

/** Esc, while something of this chunk's is open. Whether it was. */
export function esc(c) {
  const s = c.S;
  if (s.peek) { s.peek = ""; s.doc = null; c.draw(); return true; }
  if (s.tsay || s.nsay) { s.tsay = false; s.nsay = 0; c.draw(); return true; }
  return false;
}

export async function click(c, b) {
  const s = c.S, ds = b.dataset, desk = s.ctx.desk, el = s.el;
  const reload = async () => { await c.load(); };
  if (ds.tab) { s.tab = ds.tab; s.form = null; c.draw(); }
  else if (ds.tabto) { s.tab = ds.tabto; await c.go("work"); }
  else if (ds.wf !== undefined) { s.wf = ds.wf; c.draw(); }
  else if (ds.nf) { s.nf = ds.nf; c.draw(); }
  else if (ds.docf !== undefined) { s.docf = ds.docf; c.draw(); }
  else if (ds.tnew !== undefined) { s.form = "task"; c.draw(); el.querySelector('[data-form="task"] input')?.focus(); }
  else if (ds.tsave !== undefined) {
    const f = b.closest("[data-form]"), val = n => f.querySelector(`[name="${n}"]`).value;
    if (!val("title").trim()) return true;
    const body = val("means").split("\n").map(l => l.trim()).filter(Boolean).map(l => `- [ ] ${l}`).join("\n");
    await c.api("/record", { kind: "task", title: val("title"), state: "open", facts: val("goal") ? [["Goal", val("goal")]] : [], body: body ? `${body}\n` : "" });
    s.form = null; await reload();
  } else if (ds.tact) {
    const key = s.whole.key;
    if (ds.tact === "back") { s.tsay = true; c.draw(); el.querySelector("[data-tsay]")?.focus(); return true; }
    const say = ds.tact === "send" ? el.querySelector("[data-tsay]").value : "";
    await c.api("/task", { key, act: ds.tact === "send" ? "back" : ds.tact, say });
    // A task that came of a note takes the note with it when it is done.
    const note = Number(fact(s.whole.record, "Note"));
    if (ds.tact === "accept" && note && s.notes.some(x => x.id === note && !x.done)) await raw(c, `/api/desks/${desk}/notes/${note}`, { done: true }).catch(() => {});
    s.tsay = false; await reload();
  } else if (ds.nadd !== undefined) {
    const f = b.closest("[data-form]").querySelector("input");
    if (!f.value.trim()) return true;
    await raw(c, `/api/desks/${desk}/notes`, { text: f.value });
    await reload();
  } else if (ds.ntick) { await raw(c, `/api/desks/${desk}/notes/${ds.ntick}`, { done: true }); await reload(); }
  else if (ds.nworks) { await raw(c, `/api/desks/${desk}/notes/${ds.nworks}/check`, { works: true }); await reload(); }
  else if (ds.nbroken) { s.nsay = Number(ds.nbroken); c.draw(); el.querySelector("[data-nsay]")?.focus(); }
  else if (ds.nsend) { await raw(c, `/api/desks/${desk}/notes/${ds.nsend}/check`, { works: false, say: el.querySelector("[data-nsay]").value }); s.nsay = 0; await reload(); }
  else if (ds.nkeep) { await raw(c, `/api/desks/${desk}/notes/${ds.nkeep}/keep`, {}); await reload(); }
  else if (ds.ngone) { await raw(c, `/api/desks/${desk}/notes/${ds.ngone}/remove`, {}); await reload(); }
  else if (ds.ntask) {
    const x = s.notes.find(y => y.id === Number(ds.ntask));
    const { record } = await c.api("/record", { kind: "task", title: x.text, state: "open", facts: [["Note", String(x.id)]], body: "" });
    await reload();
    await c.go("work", record.key);
    c.S.edit = true; c.draw();
  } else if (ds.dok) { await raw(c, `/api/desks/${desk}/plans/${encodeURIComponent(ds.dok)}/approve`, { undo: ds.undo === "1" }); await reload(); }
  else if (ds.dfull) { const id = ds.dfull; c.close(); s.ctx.openDoc?.(id); }
  else if (ds.dback !== undefined) { s.doc = null; c.draw(); }
  else if (ds.peek !== undefined) {
    s.peek = s.peek === ds.peek ? "" : ds.peek;
    if (!s.peek || s.peek === "notes") s.doc = null;
    // One document waiting (for a yes, or not yet read) opens at once.
    const one = s.peek === "docs" && !s.doc ? s.docs.filter(x => x.unread || waits(planOf(c, x.id))) : [];
    if (one.length === 1) await openDoc(c, one[0].id); else c.draw();
  }
  else if (ds.card !== undefined) { s.card = null; c.draw(); }
  else return false;
  return true;
}

/** A document's row or its button, wherever it is drawn. */
export async function row(c, t) {
  const r = t.closest("[data-dopen]");
  if (!r) return false;
  await openDoc(c, r.dataset.dopen);
  return true;
}
