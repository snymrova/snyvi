/* Routines, skills, rules, the weekly review, settings and the page of all
 * organizations (plan 9a256f6332, release 6; frames 14, 15, 18, 31, 39, 45
 * and 47 on board `org`).
 *
 * A chunk org.js fetches as it opens, like org-talk.js: `draw(c, what)`
 * gives a view's HTML, `click(c, button)` takes a press and says whether it
 * was its own, `load(c)` reads what these views show (`/org/run`). `c` is
 * org.js's `runCtx`.
 *
 * A routine and a skill are records: their steps are a file the reader and
 * an agent read alike. snyvi starts no agent. When a routine is due, the
 * brief of each panel on the desk says so, and the first agent to ask is
 * handed the steps. So a routine's page says since when it has been due,
 * and a run says who took it and what came of it. Only the reader's press
 * here switches one on.
 */

const STYLE = `
.org-rl { display: grid; grid-template-columns: minmax(0, 1fr) auto; gap: 0 10px; margin: 0 -8px; padding: 7px 8px; border-top: 1px solid var(--rule); cursor: pointer; text-align: left; width: calc(100% + 16px); background: none; border-left: 0; border-right: 0; border-bottom: 0; color: inherit; font: inherit; }
.org-rl:first-of-type { border-top: 0; }
.org-rl[aria-current="true"] { box-shadow: inset 3px 0 0 var(--accent); background: color-mix(in srgb, var(--fg) 6%, transparent); border-radius: var(--r-sm); }
.org-rl i { font-style: normal; font-size: var(--fs-micro); color: var(--fg-3); padding-top: 2px; }
.org-rl small { display: -webkit-box; -webkit-line-clamp: 2; -webkit-box-orient: vertical; overflow: hidden; color: var(--fg-3); }
.org-kv .org-md { font-size: inherit; line-height: 1.5; }
.org-kv .org-md :is(p, ul, ol) { color: var(--fg); }
.org-n3 { display: grid; grid-template-columns: repeat(3, minmax(0, 1fr)); gap: 12px; margin: 14px 0; color: var(--fg-3); }
.org-n3 b { color: var(--fg); }
.org-kv { display: grid; grid-template-columns: 110px minmax(0, 1fr); gap: 0 14px; }
.org-kv > * { padding: 8px 0; border-top: 1px solid var(--rule); min-width: 0; overflow-wrap: anywhere; }
.org-kv > :nth-child(-n+2) { border-top: 0; }
.org-kv > :nth-child(odd) { color: var(--fg-3); font-size: var(--fs-micro); text-transform: uppercase; letter-spacing: .05em; padding-top: 10px; }
.org-rn { display: flex; gap: 4px; flex-wrap: wrap; margin: 6px 0 0; }
.org-rn span { padding: 1px 7px; border-radius: var(--r-xs); background: var(--rail); font-size: var(--fs-micro); }
.org-rn .late { color: var(--warn); } .org-rn .no { background: color-mix(in srgb, var(--warn) 22%, transparent); }
.org-fg { display: grid; grid-template-columns: repeat(5, minmax(0, 1fr)); gap: 8px; margin: 12px 0; }
.org-fg > div { padding: 8px 10px; border: 1px solid var(--rule); border-radius: var(--r-md); }
.org-fg b { display: block; font-size: var(--fs-h3); }
.org-fx2 { display: grid; grid-template-columns: repeat(2, minmax(0, 1fr)); gap: 12px; margin: 12px 0; }
.org-fx2 > .org-em { align-self: start; }
.org-was { color: var(--fg-3); text-decoration: line-through; }
.org-rln { margin: 10px 0; padding: 10px 14px; border: 1px solid var(--accent); border-radius: var(--r-md); font-weight: 600; }
`;

export function style() {
  if (document.getElementById("org-run-style")) return;
  const s = document.createElement("style");
  s.id = "org-run-style"; s.textContent = STYLE;
  document.head.append(s);
}

const fact = (r, name) => (r.facts || []).find(([k]) => k.toLowerCase() === name.toLowerCase())?.[1] || "";
const routines = c => c.recs("routine"), skills = c => c.recs("skill");
const reviews = c => c.recs("review").sort((a, b) => b.key.localeCompare(a.key));
const rowOf = (c, key) => (c.S.rd?.routines || []).find(r => r.key === key) || { runs: [], due: 0, next_at: 0, valid: true, today: 0 };
const stateOf = r => r.state || "off";
const time = at => new Date(at * 1000).toLocaleTimeString([], { hour: "2-digit", minute: "2-digit" });
const sameDay = at => new Date(at * 1000).toDateString() === new Date().toDateString();
const at = (c, t) => sameDay(t) ? time(t) : c.when(t);
/* The proposals that are a rule's: they have their own sheet. */
export const ruled = c => new Set((c.S.rd?.rules || []).filter(r => r.state === "waiting").map(r => r.proposal));

/** The desk's own routes, behind the capability as the page calls them. */
async function raw(c, path, body) {
  const headers = { "content-type": "application/json", "x-snyvi-capability": c.S.ctx.capability };
  const r = await fetch(path, body === undefined ? { headers } : { method: "POST", headers, body: JSON.stringify(body) });
  const j = await r.json().catch(() => ({}));
  if (!r.ok) throw new Error(j.error || `HTTP ${r.status}`);
  return j;
}

/** What these views show, read with the rest. */
export async function load(c) {
  c.S.rd = await c.api("/run").catch(() => c.S.rd || null);
}

/** What the left side says beside Routines. */
export function counts(c) {
  const due = (c.S.rd?.routines || []).filter(r => r.due).length, on = routines(c).filter(r => stateOf(r) === "on").length;
  return { routines: due && !c.S.data.paused ? `${due} due` : on || "" };
}

/** Today's rows about routines, rules and the review: `[shelf, html]`. */
export function today(c) {
  const { esc } = c.S.ctx, rd = c.S.rd, rows = [], day = Date.now() / 1000 - 86400, week = Date.now() / 1000 - 7 * 86400;
  if (!rd) return rows;
  rd.rules.filter(r => r.state === "waiting").forEach(r => rows.push(["yes", `<div class="org-li"><b class="k">Rule</b><div>For the handbook: “${esc(r.line)}”<small>from ${r.from.length} replies you changed the same way · ${esc(r.by || "an agent")}</small></div><span class="org-u"><button class="l" data-rule="${r.id}">Open</button></span></div>`]));
  routines(c).forEach(r => {
    const x = rowOf(c, r.key), last = x.runs[0];
    const sc = (rd.scripts || {})[r.key];
    if (sc && last && ["failed", "held"].includes(last.state) && last.ended_at > day && !sc.back) rows.push(["watched", `<div class="org-li"><div>${esc(r.title)} ${last.state === "held" ? "is held" : "could not run"}<small>${esc(last.line)}</small></div><span class="org-u"><button class="l" data-go="${r.key}">Open</button></span></div>`]);
    else if (last && last.state === "failed" && last.ended_at > day) rows.push(["back", `<div class="org-li"><b class="k">Routine</b><div>${esc(r.title)} could not run<small>${esc(last.by || "An agent")}: ${esc(last.line)}</small></div><span class="org-u"><button class="l" data-go="${r.key}">Open</button></span></div>`]);
    else if (last && last.state === "done" && last.ended_at > day) rows.push(["watched", `<div class="org-li"><div>${esc(r.title)} ran ${at(c, last.started_at)}${last.late ? ", late" : ""}: ${esc(last.line)}</div><span class="org-u"><button class="l" data-go="${r.key}">Open</button></span></div>`]);
    if (x.due && !x.running && Date.now() / 1000 - x.due > 3600 && !c.S.data.paused) rows.push(["watched", `<div class="org-li"><div>${esc(r.title)} has been due since ${at(c, x.due)}<small>No agent has read its brief on this desk since. It runs once, late, when one does.</small></div><span class="org-u"><button class="l" data-view="agents">Open Agents</button></span></div>`]);
  });
  const rv = reviews(c)[0];
  if (rv && rv.updated_at > week) rows.push(["watched", `<div class="org-li"><div>The week's review is written: ${esc(rv.title)}</div><span class="org-u"><button class="l" data-go="${rv.key}">Read it</button></span></div>`]);
  return rows;
}

// ---------- Routines (39) and Skills (45) ----------

const WHENS = [["", "By hand"], ["every 30 min", "Every 30 min"], ["daily 08:00", "Every day"], ["weekdays 08:00", "Weekdays"], ["weekly fri 07:00", "Weekly"], ["monthly 1 08:00", "Monthly"], ["on message", "On a new message"]];

/** One line under a routine's name in the list. */
function said(c, r) {
  const x = rowOf(c, r.key), st = stateOf(r), last = x.runs[0];
  if (st === "off") return last ? `off · last ran ${at(c, last.started_at)}` : "never run";
  if (st === "paused") return `paused by ${fact(r, "Paused by") || "you"}`;
  if (c.S.data.paused && x.due) return "held · agents are paused";
  if (x.running) return "running now";
  if (x.due) return `due since ${at(c, x.due)} · ${fact(r, "Script") ? "snyvi runs it" : "waits for an agent"}`;
  const bits = [];
  if (last) bits.push(last.state === "done" ? `ran ${at(c, last.started_at)}` : last.state === "failed" ? "could not run" : last.state === "no report" ? "no report" : "");
  if (x.next_at) bits.push(`next ${at(c, x.next_at)}`);
  if (x.today > 1) bits.push(`${x.today} runs today`);
  return bits.filter(Boolean).join(" · ") || "on";
}

function tabs(c) {
  const s = c.S, n = routines(c).length, k = skills(c).length;
  return `<div class="org-top"><h3>Routines</h3><span class="org-fl" style="margin:0"><button class="org-tag" data-rtab="routines" aria-pressed="${s.rtab !== "skills"}">Routines ${n || ""}</button><button class="org-tag" data-rtab="skills" aria-pressed="${s.rtab === "skills"}">Skills ${k || ""}</button></span></div>`;
}

/* A record's body up to its "Done means", and the lines under it. */
function split(body) {
  const ls = body.split("\n"), i = ls.findIndex(l => /^##\s+done means/i.test(l.trim()));
  return i < 0 ? [body, []] : [ls.slice(0, i).join("\n"), ls.slice(i + 1).map(l => l.replace(/^[-*]\s+(\[.\]\s*)?/, "").trim()).filter(Boolean)];
}

function routineSheet(c, w) {
  const { esc } = c.S.ctx, r = w.record, x = rowOf(c, r.key), st = stateOf(r), [steps, means] = split(w.body);
  const wn = fact(r, "When"), ten = x.runs, kept = ten.filter(t => t.state === "done").length, late = ten.filter(t => t.late).length;
  const acts = st === "on" ? `<button class="b" data-ract="now"${x.due || x.running ? " disabled" : ""}>Run now</button><button class="b" data-ract="pause">Pause</button><button class="b" data-ract="off">Switch off</button>`
    : st === "paused" ? `<button class="b p" data-ract="resume">Resume</button><button class="b" data-ract="off">Switch off</button>`
    : `<button class="b p" data-ract="on">Switch on</button>`;
  if (c.S.edit) return `<div class="org-top"><h3>${esc(r.title)}</h3></div>${c.editor(r)}`;
  // 1.78: a routine that names a script is snyvi's to run, as the reader allowed the file.
  const sc = (c.S.rd?.scripts || {})[r.key];
  const script = sc ? `<div class="org-card pad" style="margin-bottom:12px"><div class="org-top" style="margin:0"><b>Script</b><code>${esc(sc.path)}</code><span class="org-u">${sc.missing ? `<span class="org-wn">no file there</span>` : sc.allowed ? `<span class="org-tag org-ok">allowed ${c.ago(sc.allowed_at)}</span><button class="l" data-rallow>Allow again</button>` : `<span class="org-tag org-wn">${sc.changed ? "changed since you allowed it" : "not allowed yet"}</span><button class="b p" data-rallow>Allow it as it is</button>`}</span></div>
      <small class="org-mu" style="display:block;margin:4px 0">snyvi runs this file at its time, with no agent: a cleared environment, only this organization's keys it names, its own folder for what it keeps, five minutes at most. A file that changes waits until you allow it again.${sc.back ? ` <b class="org-wn">It failed ${sc.fails} times in a row.</b>` : ""}</small>
      ${sc.head ? `<div class="org-pre">${esc(sc.head)}</div>` : ""}</div>` : "";
  return `<div class="org-top"><h3>${esc(r.title)}</h3><span class="org-tag${st === "on" ? " org-ok" : ""}">${esc(st)}</span><span class="org-u">${acts}</span></div>
    ${c.proposed(r.key, w.body)}${script}
    ${x.due && st === "on" && !sc ? `<div class="org-sg">${c.S.data.paused ? "<b>Held.</b> Agents are paused, so it waits." : x.running ? "<b>Running now.</b>" : `<b>Due since ${at(c, x.due)}.</b> The next agent on this desk that reads its brief runs it. To have it now, open Agents and say: <b>run what is due</b>. <button class="l" data-view="agents">Open Agents</button>`}</div>` : ""}
    <div class="org-card pad"><div class="org-kv">
      <div>When</div><div><div class="org-fl" style="margin:0">${WHENS.map(([v, n]) => `<button class="org-tag" data-wset="${v}" aria-pressed="${wn.trim().toLowerCase() === v}">${n}</button>`).join("")}</div>
        <div class="org-fl" style="margin:6px 0 0"><input name="when" value="${esc(wn)}" aria-label="When it is due" placeholder="by hand" style="margin:0;width:200px"><button class="b" data-wsave>Set</button><span class="org-mu">${x.valid ? (x.next_at && st === "on" ? `next ${c.when(x.next_at)}` : "") : `<span class="org-wn">not a time it knows</span>`}</span></div>
        ${x.valid ? "" : `<small class="org-mu" style="display:block">every 30 min · daily 08:00 · weekdays 08:00 · weekly fri 07:00 · monthly 1 08:00 · on message</small>`}</div>
      <div>If you are away</div><div>No agent on the desk at its time: it runs once when one next reads its brief, and says it ran late. Nothing queues. Agents paused: it waits and shows as held.</div>
      <div>Starts</div><div>${c.forDesk(r) ? `${c.forDesk(r)} ` : ""}The first agent ${fact(r, "Desk") ? "on that desk" : "on a desk of this organization"} to read its brief once it is due. snyvi starts no agent itself.</div>
      <div>Steps</div><div>${c.md(steps, "")}<small class="org-mu" style="display:block">org/${esc(r.key)}.md · the agent reads this file, the same words you see · <button class="l" data-edit>Edit</button></small></div>
      <div>How far</div><div>${esc(fact(r, "How far") || "As far as the access table lets any agent go.")} <button class="l" data-view="access">Access</button></div>
      <div>Done means</div><div>${means.length ? means.map(m => esc(m)).join("<br>") : `<span class="org-mu">Not said yet. Add a “## Done means” list to the steps.</span>`}</div>
      <div>Tells you</div><div>${esc(fact(r, "Tells") || "One line on Today under Watched, each run.")}</div>
    </div></div>
    <div class="org-h">${ten.length === 1 ? `Last run · ${ten[0].state === "done" ? "done" : esc(ten[0].state || "running")}${late ? ", late" : ""}` : ten.length ? `Last ${ten.length} runs · ${kept} done${late ? `, ${late} late` : ""}` : "Runs"}</div>
    ${ten.length ? `<div class="org-card">${ten.map(t => `<div class="org-li"><div>${t.state === "done" ? "✓" : t.state ? `<span class="org-wn">${esc(t.state)}</span>` : "running"} · ${c.when(t.started_at)}${t.late ? ' · <span class="org-wn">late</span>' : ""}<small>${esc(t.line || (t.state ? "" : "no word yet"))}${t.by ? ` · ${esc(t.by)}` : ""}</small></div></div>`).join("")}</div>` : `<div class="org-em">It has not run yet.</div>`}
    <p class="org-mu">An agent may propose a routine or a change to one, and may pause one. Only you switch one on or change how far it goes.</p>
    <div class="org-h">History</div>${c.history({ ...w, history: w.history.filter(l => !["ran", "could not run"].includes(l.act)) })}`;
}

function skillSheet(c, w) {
  const { esc } = c.S.ctx, r = w.record, st = stateOf(r), use = (c.S.rd?.uses || []).find(([k]) => k === r.key);
  const words = w.body.trim().split(/\s+/).filter(Boolean).length;
  if (c.S.edit) return `<div class="org-top"><h3>${esc(r.title)}</h3></div>${c.editor(r)}`;
  return `<div class="org-top"><h3>${esc(r.title)}</h3><span class="org-tag${st === "on" ? " org-ok" : ""}">${esc(st)}</span><span class="org-mu">${words} words</span><span class="org-u"><button class="b${st === "on" ? "" : " p"}" data-ract="${st === "on" ? "off" : "on"}">${st === "on" ? "Switch off" : "Switch on"}</button><button class="b" data-edit>Edit</button></span></div>
    ${c.proposed(r.key, w.body)}
    <div class="org-card pad"><div class="org-kv">
      <div>Loads when</div><div>${esc(fact(r, "Loads when") || "Not said yet: add a fact “Loads when”.")}<small class="org-mu" style="display:block">Until then an agent sees one line: the key and this sentence.</small></div>
      <div>Steps</div><div>${c.md(w.body, "")}<small class="org-mu" style="display:block">org/${esc(r.key)}.md · the agent reads this file, the same words you see</small></div>
      <div>Checks</div><div>${esc(fact(r, "Checks") || "None written.")}</div>
      ${fact(r, "Tools") ? `<div>Tools</div><div>${esc(fact(r, "Tools"))}</div>` : ""}
      <div>Record</div><div>${use ? `loaded ${c.plural(use[1], "time", "times")} · last ${c.ago(use[2])}` : "not loaded yet"}</div>
    </div></div>
    <p class="org-mu">An agent may propose a skill or a change to one; the change waits for your yes at any level. Only you switch a skill on.</p>
    <div class="org-h">History</div>${c.history(w)}`;
}

function runs(c) {
  const s = c.S, { esc } = s.ctx, w = ["routine", "skill"].includes(s.whole?.kind) ? s.whole : null;
  if (w) s.rtab = w.kind === "skill" ? "skills" : "routines";
  const sk = s.rtab === "skills";
  const list = sk ? skills(c) : routines(c), kind = sk ? "skill" : "routine";
  const waiting = s.data.proposals.filter(p => p.kind === kind);
  const rows = list.map(r => sk
    ? `<button class="org-rl" data-go="${r.key}" aria-current="${w?.key === r.key}"><span><b>${esc(r.title)}</b><small>${esc(fact(r, "Loads when") || "")}</small></span><i>${esc(stateOf(r))}</i></button>`
    : `<button class="org-rl" data-go="${r.key}" aria-current="${w?.key === r.key}"><span><b>${esc(r.title)}</b><small>${esc(said(c, r))}</small></span><i>${esc(stateOf(r) === "on" ? (fact(r, "When") || "by hand") : stateOf(r))}</i></button>`).join("");
  const empty = sk
    ? `<div class="org-em">No skill yet. A skill is one page of steps and checks an agent loads only when its job comes up. <button class="b p" data-starters="skill">Add the six starting skills</button></div>`
    : `<div class="org-em">No routine yet. A routine is a job with a time. <button class="b p" data-starters="routine">Add the four standing jobs</button> They arrive switched off: read the steps, then switch each one on.</div>`;
  const left = `<div>${tabs(c)}
      ${sk ? `<button class="org-rl" data-view="knowledge"><span><b>Your handbook</b><small>its first lines are in every brief</small></span><i>always</i></button>` : ""}
      ${rows || ""}${list.length ? "" : empty}
      ${waiting.length ? `<div class="org-h">Proposed by an agent · ${waiting.length}</div><div class="org-card">${waiting.map(c.propRow).join("")}</div>` : ""}
      ${s.form === kind ? c.newForm(kind, sk ? "What the job is" : "What it does", "") : `<p class="org-mu" style="margin-top:10px"><button class="l" data-new="${kind}">+ New ${kind}</button>, or ask an agent to write one. ${sk ? "" : "A routine never runs before you switch it on."}${list.length && list.length < (sk ? 6 : 4) ? ` <button class="l" data-starters="${kind}">Add the starting ones</button>` : ""}</p>`}
    </div>`;
  const right = w ? (sk ? skillSheet(c, w) : routineSheet(c, w))
    : `<div class="org-em" style="margin-top:34px">${sk ? "Pick a skill. An agent loads one only when its job comes up, so it costs nothing until then." : "Pick a routine. At its time, the next agent on this desk that reads its brief runs it and says here what came of it."}</div>`;
  return `<div class="org-cv">${left}<div>${right}</div></div>`;
}

// ---------- The weekly review (18) ----------

function review(c) {
  const s = c.S, { esc } = s.ctx, all = reviews(c), w = s.whole?.kind === "review" ? s.whole : null;
  const tiles = f => `<div class="org-fg"><div><b>${f.came}</b>messages came in</div><div><b>${f.unchanged} of ${f.sent}</b>replies sent as drafted</div><div><b>${f.gaps}</b>gaps raised, ${f.answered} answered</div><div><b>${f.back}</b>handed back to you</div><div><b>${f.wrote}</b>written by agents, ${f.undone} undone</div></div>`;
  if (!w) {
    const k = s.rd?.week;
    return `<div class="org-top"><h3>Weekly review</h3></div>
      <div class="org-em" style="margin-top:12px">No review yet. An agent writes one page from the Log, Work and Conversations: what was done, what went wrong, and what should change, as proposals you answer. The routine “Weekly review” does it on Fridays. <button class="l" data-view="routines">Open Routines</button></div>
      ${k ? `<div class="org-h">This week so far, counted by snyvi</div>${tiles(k)}` : ""}`;
  }
  const r = w.record, n = name => Number(fact(r, name)) || 0, i = all.findIndex(x => x.key === r.key);
  const f = { came: n("Came"), sent: n("Sent"), unchanged: n("Unchanged"), gaps: n("Gaps"), answered: n("Answered"), back: n("Handed back"), wrote: n("Wrote"), undone: n("Undone") };
  const day = t => new Date(t * 1000).toLocaleDateString([], { day: "numeric", month: "long" });
  const props = s.data.proposals.filter(p => p.read.includes(r.key) && !ruled(c).has(p.id));
  const rules = (s.rd?.rules || []).filter(x => x.state === "waiting");
  return `<div class="org-mu"><button class="l" data-view="today">‹ Today</button> · Weekly review${all[i + 1] ? ` · <button class="l" data-go="${all[i + 1].key}">‹ ${esc(all[i + 1].title)}</button>` : ""}${i > 0 ? ` · <button class="l" data-go="${all[i - 1].key}">${esc(all[i - 1].title)} ›</button>` : ""}</div>
    <div class="org-top"><h3>${n("From") ? `${day(n("From"))} to ${day(n("To"))}` : esc(r.title)}</h3></div>
    <div class="org-mu">Written by ${esc(fact(r, "By") || "an agent")} ${c.when(r.updated_at)} · the figures are snyvi's count, not the agent's</div>
    ${tiles(f)}
    ${(() => { const [well, wrong] = w.body.split(/^##\s+What went wrong\s*$/im); return wrong === undefined ? c.md(w.body, "") : `<div class="org-fx2"><div class="org-card pad">${c.md(well, "")}</div><div class="org-card pad">${c.md(`## What went wrong\n${wrong}`, "")}</div></div>`; })()}
    <div class="org-h">Proposals from this week${props.length + rules.length ? ` · ${props.length + rules.length}` : ""}</div>
    ${props.length + rules.length ? `<div class="org-card">${rules.map(x => `<div class="org-li"><b class="k">Handbook</b><div>Add “${esc(x.line)}”<small>from ${x.from.length} replies you changed</small></div><span class="org-u"><button class="l" data-rule="${x.id}">Open</button><button class="b p sm" data-ranswer="yes" data-id="${x.id}">Add</button><button class="b sm" data-ranswer="no" data-id="${x.id}">Not this</button></span></div>`).join("")}${props.map(c.propRow).join("")}</div>` : `<div class="org-em">None waits. What the review asked for was answered, or it asked for nothing.</div>`}
    <p class="org-mu">Nothing in a review takes effect until you accept that line. An agent may ask here for a higher level. It can never raise one itself.</p>`;
}

// ---------- A correction becomes a rule (47) ----------

function rule(c) {
  const s = c.S, { esc } = s.ctx, all = s.rd?.rules || [], r = all.find(x => x.id === s.rid) || all.find(x => x.state === "waiting");
  const learned = all.filter(x => x.state === "added");
  const list = `<div class="org-h">Rules learned this way · ${learned.length}</div>
    ${learned.length ? `<div class="org-card">${learned.map(x => `<div class="org-li"><div>${esc(x.line)}<small>${c.when(x.at)} · from ${x.from.length} corrections</small></div><span class="org-u"><button class="l" data-rundo="${x.log}">Undo</button></span></div>`).join("")}</div>` : `<div class="org-em">None yet.</div>`}
    <p class="org-mu"><b>Why two, not one.</b> One edit can be about one person. A rule from a single edit would fill the handbook with exceptions.</p>`;
  if (!r) return `<div class="org-top"><h3>Rules from your corrections</h3></div>
    <div class="org-em" style="margin-top:12px">Nothing is proposed. When you change a draft the same way a second time, an agent proposes one line for the handbook, and it waits here for your yes.${s.rd?.fixes ? ` ${c.plural(s.rd.fixes, "reply you changed is", "replies you changed are")} not named by any rule yet.` : ""}</div>${list}`;
  const st = { waiting: "", added: "Added to the handbook.", refused: "You said it is not a rule. An agent does not ask again about these replies.", undone: "Added, then undone." }[r.state];
  return `<div class="org-mu"><button class="l" data-view="knowledge">‹ Knowledge</button> · A correction becomes a rule</div>
    <div class="org-two"><div>
      <div class="org-h" style="margin-top:6px">What you changed · ${r.from.length} times</div>
      ${r.from.map(f => `<div class="org-card pad" style="margin-bottom:8px"><div class="org-mu">${esc(f.title)} · ${c.when(f.at)} · <button class="l" data-go="${f.key}">Open</button></div><div class="org-was">${esc(f.before)}</div><div>${esc(f.after)}</div></div>`).join("")}
      <p class="org-mu">Two changes of one kind make a proposal. One change is only a change.</p>
    </div><div class="org-side2">
      <div class="org-h" style="margin-top:6px">Proposed handbook line · ${esc(r.by || "an agent")}</div>
      ${s.redit ? `<textarea data-rline aria-label="The handbook line" style="min-height:70px">${esc(r.line)}</textarea>` : `<div class="org-rln">${esc(r.line)}</div>`}
      <div class="org-kv"><div>Why</div><div>${esc(r.why || "")}</div><div>Goes to</div><div>Your handbook, whose first lines are in every brief</div></div>
      ${r.state === "waiting" ? `<div class="org-fl" style="margin-top:10px"><button class="b p" data-ranswer="yes" data-id="${r.id}">Add the rule</button>${s.redit ? "" : `<button class="b" data-redit>Edit the words</button>`}<button class="b" data-ranswer="no" data-id="${r.id}">Not a rule</button></div>
        <small class="org-mu">“Not a rule” is remembered. The agent does not ask again about these replies.</small>` : `<div class="org-sg">${st}</div>`}
      ${list}
    </div></div>`;
}

// ---------- Settings (31) ----------

function settings(c) {
  const s = c.S, { esc } = s.ctx, d = s.data, rd = s.rd || {}, on = routines(c).filter(r => stateOf(r) === "on");
  const size = b => b > 1048576 ? `${(b / 1048576).toFixed(1)} MB` : `${Math.max(1, Math.round(b / 1024))} KB`;
  const row = (k, v, act = "") => `<div>${k}</div><div style="display:flex;gap:10px;align-items:baseline"><div style="flex:1;min-width:0">${v}</div>${act ? `<span class="org-u">${act}</span>` : ""}</div>`;
  return `<div class="org-top"><h3>${esc(d.name || "Organization")} · settings</h3></div>
    <div class="org-mu">Few settings, because most of what an organization is lives in About and Access. An agent may read all of this and change none of it.</div>
    <div class="org-fx2">
      <div class="org-card pad"><b>The organization</b><div class="org-kv">
        ${row("Name", esc(d.name || ""), `<span class="org-mu">the desk's name</span>`)}
        ${row("About", d.records.some(r => r.key === "about") ? "written" : "not written yet", `<button class="l" data-view="about">Open</button>`)}
        ${row("Handbook", d.handbook ? c.plural(c.lines(d.handbook.body).length, "line", "lines") : "no lines yet", `<button class="l" data-view="knowledge">Open</button>`)}
      </div></div>
      <div class="org-card pad"><b>Where it lives</b><div class="org-kv">
        ${row("Folder", `${esc(rd.folder || "")}/org`)}
        ${row("Holds", `${(rd.files || 0) >= 5000 ? "more than " : ""}${c.plural(rd.files || 0, "file", "files")} · ${size(rd.bytes || 0)} · plain Markdown`)}
        ${row("Copy", "It is a folder. Copy it, or keep it in git.")}
        ${row("Keys", s.keys ? `${c.plural(s.keys.length, "name", "names")} kept · no value is in a record` : "kept with this desk", `<button class="l" data-view="integrations">Integrations</button>`)}
      </div></div>
      <div class="org-card pad"><b>Standing jobs</b><div class="org-kv">
        ${on.length ? on.map(r => row(esc(r.title), esc(fact(r, "When") || "by hand"), `<button class="l" data-go="${r.key}">Change</button>`)).join("") : row("None on", "A routine is a job with a time.", `<button class="l" data-view="routines">Routines</button>`)}
      </div></div>
      <div class="org-card pad"><b>Agents here</b><div class="org-kv">
        ${row("Levels", esc(c.levels(d.access)), `<button class="l" data-view="access">Access</button>`)}
        ${row("A pressed Send", "waits one day for an agent, then asks again")}
        ${row("Pause", d.paused ? `paused since ${c.when(d.paused)}` : "not paused", d.paused ? `<button class="l" data-pause="0">Resume</button>` : `<button class="l" data-pause="1">Pause agents</button>`)}
      </div></div>
    </div>
    <div class="org-card pad"><div class="org-li" style="border:0;padding:0"><div><b>Take this organization out of view</b><small class="org-mu">It leaves the list of organizations and every agent on this desk loses its tools and its brief. The folder stays where it is, and opening Organization on this desk brings it back. Nothing is deleted.</small></div>
      <span class="org-u">${s.leave ? `<button class="b" data-leave="yes">Yes, remove from view</button><button class="l" data-leave="no">Keep it</button>` : `<button class="b" data-leave="ask">Remove from view</button>`}</span></div></div>`;
}

// ---------- Switching on a feature (14) ----------

const LATER = [
  ["Offers", "Know", "A page per product or plan: price, what is in it, who it suits.", "Answers “what does X include”; moves prices out of About.", "Nothing."],
  ["Content", "Do", "Ideas, drafts, what is scheduled, what went out.", "Turns one piece into the others; checks voice against About.", "An agent that can post, if you want it to publish."],
  ["Calendar", "Do", "What happens when: calls, launches, renewals.", "Prepares a page before a call; warns before a date.", "An agent that can read your calendar."],
  ["Money", "Count", "What came in, went out, is owed, renews.", "Matches a payment to a person; drafts an invoice. Never pays.", "A payments export, or an agent that can read the provider."],
];

function features(c) {
  const on = c.S.data.access.length + 3;
  return `<div class="org-top"><h3>Features</h3><span class="org-mu">${on} on · ${LATER.length} not in this version</span></div>
    <div class="org-mu">The organization grows when there is something to put in it. These four are planned and not here yet: each card says what it would hold, what an agent would do there, and what it needs first.</div>
    <div class="org-fx2">${LATER.map(([n, g, holds, agent, needs]) => `<div class="org-card pad"><div class="org-top" style="margin:0"><b>${n}</b><span class="org-tag">${g}</span><span class="org-u org-mu">later</span></div>
      <div class="org-kv"><div>Holds</div><div>${holds}</div><div>Agent</div><div>${agent}</div><div>Needs</div><div>${needs}</div></div></div>`).join("")}
      <div class="org-card pad"><div class="org-top" style="margin:0"><b>Numbers</b><span class="org-tag">Count</span><span class="org-u org-ok">on</span></div><div class="org-mu">The few figures you watch, each with a goal and where it comes from, and dashboards drawn from them. <button class="l" data-view="numbers">Open</button></div></div>
      <div class="org-card pad"><div class="org-top" style="margin:0"><b>Routines</b><span class="org-tag">Run</span><span class="org-u org-ok">on</span></div><div class="org-mu">Repeatable work with a time is here, under Run. <button class="l" data-view="routines">Open</button></div></div>
    </div>
    <p class="org-mu">Until one of these is built, what it would hold can live in Knowledge as a page. Nothing is deleted when a feature arrives.</p>`;
}

// ---------- A second organization (15) ----------

function all(c) {
  const s = c.S, { esc } = s.ctx, orgs = s.orgs || [], here = orgs.filter(o => !o.left), gone = orgs.filter(o => o.left);
  const need = o => o.waiting + o.back + o.gaps, sum = here.reduce((n, o) => n + need(o), 0);
  const card = o => `<div class="org-card pad"><div class="org-top" style="margin:0"><b>${esc(o.name)}</b><span class="org-mu">${esc(o.folder)}</span><span class="org-u">${o.desk === s.ctx.desk ? `<button class="b" data-view="today">Open</button>` : `<button class="b" data-other="${o.desk}">Open</button>`}</span></div>
      <div class="org-fl" style="margin:6px 0"><span class="org-tag">${o.waiting} waiting</span><span class="org-tag">${o.back} handed back</span><span class="org-tag">${c.plural(o.gaps, "gap", "gaps")}</span>${o.paused ? `<span class="org-tag org-wn">paused</span>` : ""}</div>
      ${o.lines.map(l => `<div class="org-li"><div>${esc(l)}</div></div>`).join("") || `<div class="org-mu">Nothing needs you here.</div>`}
      <div class="org-mu" style="margin-top:6px">${o.agent_at ? `An agent last did something ${c.ago(o.agent_at)}.` : "No agent has worked here yet."}</div></div>`;
  return `<div class="org-top"><h3>All organizations</h3><span class="org-mu">${new Date().toLocaleDateString([], { weekday: "long", day: "numeric", month: "long" })} · ${c.plural(sum, "thing needs", "things need")} you</span></div>
    <div class="org-fx2">${here.map(card).join("")}${here.length < 2 ? `<div class="org-em">One desk, one organization. To start a second, make a desk for the other business from Home and open Organization there: it gets its own folder, records, keys, access table and log.</div>` : ""}</div>
    ${gone.length ? `<div class="org-h">Out of view · ${gone.length}</div><div class="org-card">${gone.map(o => `<div class="org-li"><div>${esc(o.name)}<small>${esc(o.folder)} · nothing was deleted</small></div><span class="org-u"><button class="l" data-other="${o.desk}">Bring back</button></span></div>`).join("")}</div>` : ""}
    <div class="org-n3"><div><b>Nothing crosses by itself.</b> A person, a page or a key belongs to one organization.</div><div><b>An agent is told where it is.</b> Its tools reach its own desk's folder and no other.</div><div><b>A desk is one organization.</b> A panel never sees two sets of books.</div></div>`;
}

// ---------- reading, drawing and the presses ----------

const VIEWS = { routines: runs, review, rule, settings, features, all };

export const draw = (c, what) => VIEWS[what](c);

/** What a view needs before it is drawn. */
export async function open(c, view) {
  const s = c.S;
  if (view === "all") s.orgs = (await raw(c, "/api/org/all")).orgs;
  if (view === "settings") { s.leave = false; s.keys = await raw(c, `/api/desks/${s.ctx.desk}/keys`).then(j => (j.keys || []).map(k => k.name || k)).catch(() => null); if (s.keys && s.ctx.org) s.keys = [...new Set([...s.keys, ...s.ctx.org().keys])]; }
  if (view === "rule") s.redit = false;
}

/** Esc, while something of this chunk's is open. Whether it was. */
export function esc(c) {
  const s = c.S;
  if (s.redit || s.leave) { s.redit = s.leave = false; c.draw(); return true; }
  return false;
}

export async function click(c, b) {
  const s = c.S, ds = b.dataset, el = s.el, key = ["routine", "skill"].includes(s.whole?.kind) ? s.whole.key : "";
  const act = async body => { await c.api("/routine", body); await c.load(); };
  if (ds.rtab) { s.rtab = ds.rtab; await c.go("routines"); }
  else if (ds.starters) { await act({ act: "starters", what: ds.starters }); }
  else if (ds.rallow !== undefined) { await act({ act: "allow", key }); s.ctx.toast("Allowed as it is now", { sub: "It runs at its time while it is switched on" }); }
  else if (ds.ract) {
    await act({ act: ds.ract, key });
    if (ds.ract === "now") s.ctx.toast("It is due now", { sub: "The next agent on this desk that reads its brief runs it" });
  } else if (ds.wset !== undefined) { const i = el.querySelector('[name="when"]'); i.value = ds.wset; i.focus(); }
  else if (ds.wsave !== undefined) await act({ act: "when", key, when: el.querySelector('[name="when"]').value });
  else if (ds.rule) { s.rid = Number(ds.rule); await c.go("rule"); }
  else if (ds.redit !== undefined) { s.redit = true; c.draw(); el.querySelector("[data-rline]")?.focus(); }
  else if (ds.ranswer) {
    const r = s.rd.rules.find(x => x.id === Number(ds.id)), line = el.querySelector("[data-rline]")?.value.trim();
    const body = { yes: ds.ranswer === "yes", said: "" };
    // The reader's own words in place of the agent's: the handbook with that line.
    if (body.yes && line && line !== r.line) { const book = s.data.handbook?.body || ""; body.body = `${book.trimEnd()}${book.trim() ? "\n" : ""}- ${line}\n`; }
    await c.api(`/proposals/${r.proposal}`, body);
    s.redit = false; s.rid = r.id;
    await c.load();
  } else if (ds.rundo) { await c.api(`/log/${ds.rundo}/undo`, {}); await c.load(); }
  else if (ds.leave) {
    if (ds.leave !== "yes") { s.leave = ds.leave === "ask"; return c.draw(), true; }
    await c.api("/leave", {});
    s.ctx.toast("Out of view", { sub: "Open Organization on this desk to bring it back" });
    c.close();
  } else if (ds.other) {
    if (!s.ctx.other) return s.ctx.toast("Open that desk, then Organization", { sub: "This window cannot switch desks from here" }), true;
    const to = Number(ds.other);
    c.close();
    await s.ctx.other(to);
  } else return false;
  return true;
}
