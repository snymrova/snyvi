/* The agent's loop in an organization (plan 9a256f6332, release 3; frames
 * 4, 6, 12, 16, 17, 19, 24, 30 and 46 on board `org`): the access table
 * with what each row has earned, the log with its Undo, a proposal opened
 * to before and after, a gap being answered, Pause, the box that finds a
 * record from anywhere, and the "You · Agent" switch with the brief's words
 * counted.
 *
 * A chunk org.js fetches as it opens, and it draws inside that one's shell:
 * `draw(c, what)` gives a view's HTML, `click(c, button)` and `input(c,
 * field)` take what happened and say whether it was theirs. `c` is org.js's
 * `loopCtx`.
 *
 * Everything here is the reader's: a level, a budget, an answer, Pause and
 * Undo are routes behind the capability that no agent's token reaches.
 * snyvi starts no agent, so the box finds records by itself and hands the
 * reader the sentence to say in a panel for an answer in words.
 */

const STYLE = `
.org-ac { display: grid; grid-template-columns: minmax(110px, .8fr) auto minmax(0, 2fr) auto; gap: 0 14px; align-items: center; }
.org-ac > * { padding: 7px 0; border-top: 1px solid var(--rule); min-width: 0; }
.org-ac > .t, .org-lg > .t { border-top: 0; font-size: var(--fs-micro); color: var(--fg-3); text-transform: uppercase; letter-spacing: .05em; }
.org-fig { display: grid; grid-template-columns: repeat(auto-fit, minmax(150px, 1fr)); gap: 10px; margin: 12px 0; }
.org-fig b { display: block; font-size: var(--fs-h3); }
.org-lg { display: grid; grid-template-columns: 104px 96px minmax(0, 1.4fr) minmax(0, 1.2fr) 52px; gap: 0 12px; }
.org-lg > * { padding: 6px 0; border-top: 1px solid var(--rule); min-width: 0; overflow-wrap: anywhere; }
.org-lg .x { color: var(--fg-3); text-decoration: line-through; }
.org-ck { box-decoration-break: clone; -webkit-box-decoration-break: clone; }
.org-pre .org-ck { padding: 0; }
.org-ga { min-height: 92px !important; border-color: var(--accent) !important; font-family: inherit !important; font-size: inherit !important; }
.org-ban { margin: 12px 0; padding: 10px 14px; border: 1px solid var(--warn); border-radius: var(--r-md); background: color-mix(in srgb, var(--warn) 10%, var(--bg-raise)); }
.org-ask { position: absolute; inset: 0; display: flex; justify-content: center; align-items: flex-start; padding-top: 70px; background: color-mix(in srgb, var(--bg) 70%, transparent); }
.org-ask > div { width: min(640px, 92%); max-height: 70%; overflow: auto; padding: 10px 14px; border: 1px solid var(--rule-2); border-radius: var(--r-md); background: var(--bg); box-shadow: var(--shadow); }
.org-ask input { width: 100%; }
.org-sw { display: flex; gap: 2px; margin: 6px; padding: 2px; border: 1px solid var(--rule); border-radius: var(--r-pill); }
.org-sw button { flex: 1; padding: 2px 0; border: 0; border-radius: var(--r-pill); background: none; color: var(--fg-3); font: inherit; font-size: var(--fs-small); cursor: pointer; }
.org-sw button[aria-pressed="true"] { background: var(--fg); color: var(--bg); }
.org-pre.tall { max-height: none; font-size: var(--fs-small); }
.org-say { margin: 8px 0; padding: 9px 12px; border: 1px solid var(--rule-2); border-radius: var(--r-md); background: var(--bg-raise); font-family: var(--mono); font-size: var(--fs-small); overflow-wrap: anywhere; }
`;

export function style() {
  if (document.getElementById("org-loop-style")) return;
  const s = document.createElement("style");
  s.id = "org-loop-style"; s.textContent = STYLE;
  document.head.append(s);
}

const NAME = { about: "About", people: "People", knowledge: "Knowledge", conversations: "Conversations", work: "Work", integrations: "Integrations", routines: "Routines", numbers: "Numbers" };
const LEVEL = { none: "None", read: "Read", propose: "Propose", do: "Do" };
const BUDGETS = [2000, 6000, 12000, 30000, 0];
const words = t => (t.trim().match(/\S+/g) || []).length;
const num = n => n.toLocaleString();

// ---------- Access (4) ----------

function access(c) {
  const { esc } = c.S.ctx, d = c.S.data;
  const row = a => {
    const e = d.earned.find(x => x.feature === a.feature) || { answered: 0, unchanged: 0, written: 0, undone: 0 };
    const budget = (d.budgets.find(([f]) => f === a.feature) || [0, 6000])[1];
    const said = [
      e.answered ? `<b>${e.unchanged} of ${e.answered}</b> proposals used unchanged` : a.level === "propose" ? "No proposals answered yet" : "",
      e.written ? `${c.plural(e.written, "change", "changes")} written on its own${e.undone ? ` · <span class="org-wn">${e.undone} undone by you</span>` : ""}` : "",
      a.level === "propose" && e.answered >= 10 && e.unchanged / e.answered >= 0.9 ? `<span class="org-ok">ready to raise?</span>` : "",
      a.level === "do" && e.undone > 1 ? `<span class="org-wn">lower it?</span>` : "",
      a.level === "none" ? "Not shown to agents. Their answers say so." : "",
    ].filter(Boolean).join(" · ");
    const opts = [...new Set([...BUDGETS, budget])].sort((x, y) => (x || 1e9) - (y || 1e9));
    return `<div><b>${esc(NAME[a.feature] || a.feature)}</b></div>
      <div><span class="org-seg" role="group" aria-label="Level of ${esc(NAME[a.feature] || a.feature)}">${c.LEVELS.map(l => `<button class="b" data-feature="${esc(a.feature)}" data-level="${l}" aria-pressed="${a.level === l}">${LEVEL[l]}</button>`).join("")}</span></div>
      <div class="org-mu">${said}${e.answered ? ` · <button class="l" data-replay="${esc(a.feature)}">Replay</button>` : ""}</div>
      <div><select data-budget="${esc(a.feature)}" aria-label="Words of ${esc(a.feature)} an agent reads in a run">${opts.map(n => `<option value="${n}"${n === budget ? " selected" : ""}>${n ? num(n) : "No limit"}</option>`).join("")}</select></div>`;
  };
  return `<div class="org-top"><h3>What agents may do</h3></div>
    <div class="org-mu">Read: sees every record. Propose: its change waits in Today. Do: it changes the record, up to 20 an hour, and the Log keeps the undo.</div>
    <div class="org-card pad" style="margin-top:12px"><div class="org-ac"><div class="t">Feature</div><div class="t">Level</div><div class="t">Its record, last 30 days</div><div class="t">Words a run</div>${d.access.map(row).join("")}</div></div>
    <p class="org-mu">An agent reads this table in its brief and cannot change a row: only you raise or lower one. The words are how much of a feature one panel reads in one run; at the budget it stops, says what it left unread, and asks.</p>`;
}

// ---------- Log (12) ----------

const ACT = { batch: "Brought in", wrote: "Wrote", accepted: "Said yes to", declined: "Said no to", proposed: "Proposed", pasted: "Pasted", gap: "Filed a gap:", refused: "Turned away while paused:", undid: "Undid", level: "Level of", budget: "Budget of", paused: "Paused", resumed: "Resumed", took: "Took", checked: "Showed proof on", finished: "Finished", "handed back": "Handed back", freed: "Gave up", "sent back": "Sent back", closed: "Accepted as done",
  "brought in": "Brought in", drafted: "Drafted a reply to", "asked to send": "Pressed Send on", "took back": "Took back", changed: "Changed the reply to", "picked up": "Picked up to send:", sent: "Sent", "send failed": "Could not send", "not sent": "Did not send", answered: "Sent by hand:", "no reply": "No reply needed:", "opened again": "Opened again", regretted: "Should not have gone:", tested: "Tested", outward: "Sending through",
  "switched on": "Switched on", "switched off": "Switched off", "set when": "Set the time of", ran: "Ran", "could not run": "Could not run", reviewed: "Wrote the review", set: "Set a field of", measured: "Measured", "moved in": "Moved in" };
const FILTERS = [["", "All"], ["agents", "By agents"], ["you", "By you"], ["undone", "Undone"], ["people", "People"], ["knowledge", "Knowledge"], ["about", "About"], ["conversations", "Conversations"], ["work", "Work"], ["numbers", "Numbers"], ["routines", "Routines"]];
const passes = (l, f) => !f || (f === "agents" ? l.who === "agent" : f === "you" ? l.who === "you" : f === "undone" ? l.undone || l.act === "undid" : l.feature === f);

function log(c) {
  const { esc } = c.S.ctx, d = c.S.data, w = d.week, f = c.S.logf || "";
  const rows = d.log.filter(l => passes(l, f));
  const what = l => l.key && d.records.some(r => r.key === l.key) ? `<button class="l" data-go="${l.key}"><span style="color:var(--fg)">${ACT[l.act] || esc(l.act)}</span> ${esc(l.title || l.key)}</button>` : `${ACT[l.act] || esc(l.act)} ${esc(l.title || l.key || "")}`;
  return `<div class="org-top"><h3>Log</h3><span class="org-mu">Every change to a record, by you or an agent, with its reason. snyvi writes it; nobody edits it.</span>${d.records.some(r => r.kind === "review") ? `<span class="org-u"><button class="l" data-view="review">Read the weekly review</button></span>` : ""}</div>
    <div class="org-fig">${[[w.by_agents, "changes by agents"], [`${w.unchanged} of ${w.answered}`, "proposals used unchanged"], [w.undone, "undone by you"], [w.gaps, "gaps raised"]].map(([n, t]) => `<div class="org-card pad"><b>${n}</b><span class="org-mu">${t} · 7 days</span></div>`).join("")}</div>
    <div class="org-fl">${FILTERS.map(([v, n]) => `<button class="org-tag" data-logf="${v}" aria-pressed="${f === v}">${n}</button>`).join("")}</div>
    <div class="org-card pad"><div class="org-lg"><div class="t">When</div><div class="t">Who</div><div class="t">What</div><div class="t">Why</div><div class="t"></div>
      ${rows.map(l => `<div class="org-mu">${c.when(l.at)}</div><div><span class="org-tag${l.who === "agent" ? "" : " org-ok"}">${esc(l.who === "agent" ? l.by || "agent" : l.who)}</span>${l.who !== "agent" && l.by && l.by !== "you" ? ` <small>from ${esc(l.by)}</small>` : ""}</div><div${l.undone ? ' class="x"' : ""}>${what(l)}</div><div class="org-mu">${esc(l.why || "")}</div><div>${l.can_undo ? `<button class="l" data-undo="${l.id}">Undo</button>` : l.undone ? `<span class="org-mu">undone</span>` : ""}</div>`).join("")}
    </div>${rows.length ? "" : `<div class="org-mu" style="padding:6px 0">Nothing here yet.</div>`}</div>
    <p class="org-mu">Undo puts a record back to what it said before that line, and is itself a line. A record a line made goes out of the list and is kept. The newest 200 lines are shown.</p>`;
}

// ---------- a proposal, opened (16) ----------

function proposal(c) {
  const S = c.S, { esc } = S.ctx, all = S.data.proposals, at = all.findIndex(p => p.id === S.pid), p = all[at];
  if (!p) return `<div class="org-mu"><button class="l" data-view="today">‹ Today</button></div><div class="org-em" style="margin-top:12px">That proposal has been answered.</div>`;
  const before = S.before, home = c.HOME[p.kind], level = S.data.access.find(a => a.feature === home)?.level || "propose";
  const have = new Set(c.lines(before?.body || ""));
  const after = p.body.split("\n").map(l => !l.trim() || have.has(l.trim()) ? esc(l) : `<span class="org-ck">${esc(l)}</span>`).join("\n");
  const facts = f => (f || []).map(([k, v]) => `${esc(k)}: ${esc(v)}`).join("\n");
  const next = all[(at + 1) % all.length];
  return `<div class="org-top org-mu"><span>${S.under ? "" : `<button class="l" data-view="today">‹ Today</button> · `}Waiting for your yes</span><span class="org-u">${at + 1} of ${all.length}${all.length > 1 ? ` · <button class="l" data-popen="${next.id}">Next ›</button>` : ""}</span></div>
    <div class="org-top"><h3>${p.new ? "New: " : "Change: "}${esc(p.title)}</h3></div>
    <div class="org-mu">${esc(c.HOME_NAME[home] || "Record")} · proposed by ${esc(p.by || "an agent")}, ${c.when(p.created_at)} · its level here is ${LEVEL[level]}</div>
    <div class="org-cols" style="margin-top:6px"><div><div class="org-h">Before</div>
        ${before ? `<div class="org-pre">${esc(`${facts(before.facts)}${before.facts?.length ? "\n\n" : ""}${before.body}`)}</div>` : `<div class="org-em">There is no such record yet.</div>`}
      </div><div><div class="org-h">After${S.pedit ? " · as you change it" : S.pdash ? " · its text" : ""}</div>
        ${S.pedit ? `<textarea data-pbody aria-label="The record as it will be written">${esc(p.body)}</textarea>` : `<div class="org-pre">${p.facts ? `${facts(p.facts)}\n\n` : ""}${after}</div>`}
      </div></div>
    ${!S.pedit && S.pdash ? `<div class="org-h">As it would be drawn</div>${S.pdash.problems?.length ? `<div class="org-wn">${S.pdash.problems.map(esc).join(" · ")}</div>` : ""}${c.drawn()}` : ""}
    <div class="org-cols" style="margin-top:12px"><div class="org-card pad"><div class="org-h" style="margin-top:0">Why</div><div>${esc(p.why)}</div>
        <div class="org-h">It read</div><div>${p.read.length ? p.read.map(k => S.data.records.some(r => r.key === k) ? `<button class="org-tag" data-go="${k}">${esc(c.titleOf(k))}</button>` : `<span class="org-tag">${esc(k)}</span>`).join(" ") : `<span class="org-mu">It named nothing.</span>`}</div>
      </div><div class="org-card pad"><div class="org-h" style="margin-top:0">If you say yes</div>
        <div>${p.new ? `“${esc(p.title)}” is made, as org/${esc(p.key)}.md.` : `org/${esc(p.key)}.md is written whole, as After shows.`} The Log gets one line with Undo, which puts back what it said before. The agent is told your answer in its next brief.</div>
      </div></div>
    ${S.psay ? `<div class="org-form"><div class="r"><input data-said placeholder="What is wrong with it, in a line" aria-label="What is wrong with it"><button class="b p" data-pno>Send it back</button><button class="b" data-pcancel>Cancel</button></div></div>`
      : `<div class="org-top" style="margin-top:14px"><button class="b p" data-pyes>${S.pedit ? "Yes, with my changes" : "Yes"}</button>${S.pedit ? `<button class="b" data-pcancel>Cancel</button>` : `<button class="b" data-pedit>Change it</button><button class="b" data-psay>Say what is wrong</button><button class="b" data-pno>No</button>`}${p.new ? "" : `<button class="l" data-go="${p.key}">Open the record</button>`}</div>`}
    <p class="org-mu">Nothing changes until you press. A yes you changed is counted as changed in Access, which is the evidence for raising or lowering a row.</p>`;
}

// ---------- a gap, being answered (17) ----------

function gap(c) {
  const S = c.S, { esc } = S.ctx, all = S.data.gaps, at = all.findIndex(g => g.id === S.gid), g = all[at];
  if (!g) return `<div class="org-mu"><button class="l" data-view="knowledge">‹ Knowledge</button></div><div class="org-em" style="margin-top:12px">That gap has been answered.</div>`;
  return `<div class="org-two"><div>
      <div class="org-top org-mu"><span>${S.under ? "" : `<button class="l" data-view="knowledge">‹ Knowledge</button> · `}Gaps</span><span class="org-u">${at + 1} of ${all.length}${all.length > 1 ? ` · <button class="l" data-gopen="${all[(at + 1) % all.length].id}">Next ›</button>` : ""}</span></div>
      <div class="org-top"><h3>${esc(g.question)}</h3></div>
      <div class="org-mu">Raised by ${esc(g.by || "an agent")} on ${c.when(g.created_at)} · asked ${c.plural(g.asked, "time", "times")}${g.later ? " · you said later" : ""}</div>
      <div class="org-h">Your answer</div>
      <textarea data-gtext class="org-ga" aria-label="Your answer" placeholder="Write it as you would say it to a new helper."></textarea>
      <div class="org-mu">It is saved as a Knowledge page in your words, and every agent is told in its next brief.</div>
      <div class="org-top" style="margin-top:12px"><button class="b p" data-ganswer="page">Save as a page</button><button class="b" data-ganswer="handbook">Always hand these to me</button><button class="l" data-ganswer="later">Later</button></div>
      <p class="org-mu">“Always hand these to me” writes a handbook line instead of a page. Agents then stop on this question and hand it to you.</p>
    </div><div class="org-side2">
      <div class="org-h" style="margin-top:0">It will become</div>
      <div class="org-mu">Knowledge ›</div><textarea data-gtitle aria-label="The page's title" rows="2" style="min-height:52px;font-family:inherit;font-size:inherit;resize:none">${esc(g.question)}</textarea>
      <div class="org-mu">a new page · written by you</div>
      <div class="org-h">Where the agent looked</div><div>${esc(g.looked || "It did not say.")}</div>
      <div class="org-h">Until you answer</div><div class="org-mu">Agents are told this question waits on you, and not to guess at it.</div>
    </div></div>`;
}

// ---------- Pause (19) ----------

/** Today's head: the quiet way to pause, or what being paused means. */
function pause(c) {
  const { esc } = c.S.ctx, d = c.S.data;
  if (!d.paused) return "";
  const turned = d.log.filter(l => l.act === "refused" && l.at >= d.paused);
  return `<div class="org-h">Held while paused${turned.length ? ` · ${turned.length}` : ""} <span class="org-mu" style="text-transform:none;letter-spacing:0;font-weight:400">since ${c.when(d.paused)}</span></div>
    <div class="org-card">${turned.slice(0, 8).map(l => `<div class="org-li"><b class="k">Held</b><div>${esc(l.title || l.key)}<small>${esc(l.by || "An agent")} would have changed it · ${c.when(l.at)}</small></div></div>`).join("") || `<div class="org-li"><div class="org-mu">Nothing has been turned away while paused.</div></div>`}
      <div class="org-li"><div class="org-mu">Every agent here reads only: no proposals, no changes, no gaps filed. Its brief opens with “Paused by the owner. Read only.” and it cannot resume itself. You read, edit, paste, answer and undo as before.</div></div></div>`;
}

// ---------- the box (24) ----------

const SAY = q => `Answer from the organization's records, and name every record you read: ${q}`;

function ask(c) {
  const { esc } = c.S.ctx, a = c.S.ask;
  return `<div class="org-ask" data-ask-shade><div role="dialog" aria-label="Find a record"><input data-ask value="${esc(a.q)}" placeholder="Find a record by its words, or type a question" aria-label="Find a record"><div data-ask-r>${found(c)}</div></div></div>`;
}

function found(c) {
  const S = c.S, { esc } = S.ctx, a = S.ask, d = S.data;
  const hits = a.hits.map(h => `<div class="org-li"><b>${esc(c.HOME_NAME[c.HOME[h.kind]] || "Record")}</b><div><button class="l" data-go="${h.key}">${esc(h.title)}</button><small>${esc(h.line)}</small></div></div>`).join("");
  return `${a.q.trim() ? `<div class="org-h">Records with these words · ${a.hits.length}</div>${hits ? `<div>${hits}</div>` : `<div class="org-mu">No record has them.</div>`}
      <div class="org-h">An answer in words</div><div class="org-mu">An agent answers and names what it read. Say this in a panel:</div><div class="org-say" data-ask-say>${esc(SAY(a.q.trim()))}</div><button class="l" data-ask-copy>Copy it</button> · <button class="l" data-view="agents">Open a desk</button>` : ""}
    <div class="org-h">Do</div>
    <div class="org-li"><div><button class="l" data-view="knowledge">Go to Knowledge</button>${d.gaps.length ? ` <span class="org-mu">· ${c.plural(d.gaps.length, "gap", "gaps")} open</span>` : ""}</div></div>
    <div class="org-li"><div><button class="l" data-pause="${d.paused ? 0 : 1}">${d.paused ? "Resume agents" : "Pause agents"}</button></div></div>
    <div class="org-mu" style="margin-top:8px">This organization only · Esc closes</div>`;
}

// ---------- You · Agent (30, 46) ----------

/** The switch at the foot of the left side. */
const swtch = c => `<div class="org-sw" role="group" aria-label="See this screen as you or as an agent"><button data-agent="0" aria-pressed="${!c.S.agent}">You</button><button data-agent="1" aria-pressed="${!!c.S.agent}">Agent</button></div>`;

const SCREEN = { today: "The brief", about: "About", people: "People", knowledge: "Knowledge", work: "Work", conversations: "Conversations", integrations: "Integrations", routines: "Routines" };
/* The brief's parts, each with its words: a part opens with a line in capitals. */
function parts(text) {
  const out = []; let cur = null;
  for (const l of text.split("\n")) {
    if (/^[A-Z][A-Z ,']+$/.test(l.trim())) { cur = { head: l.trim(), n: 0 }; out.push(cur); }
    else if (cur) cur.n += words(l);
  }
  return out;
}

function agent(c) {
  const S = c.S, { esc } = S.ctx, text = S.agentText || "", d = S.data;
  const brief = !S.key && !["people", "knowledge", "about"].includes(S.view);
  const name = S.key ? c.titleOf(S.key) : SCREEN[S.view] || "The brief";
  const runs = d.reads.map(r => `<div class="org-li"><div>${esc(NAME[r.feature] || r.feature)}<small>${c.plural(r.records, "record", "records")} read · ${num(r.words)}${r.budget ? ` of ${num(r.budget)}` : ""} words · since ${c.when(r.since)}</small></div></div>`).join("");
  return `<div class="org-two"><div>
      <div class="org-top"><h3>${esc(name)}</h3><span class="org-tag">as an agent reads it</span><span class="org-mu">${num(words(text))} ${brief ? "" : (() => { const b = (d.budgets.find(([f]) => f === S.view) || [0, 6000])[1]; return b ? `of its ${num(b)}-word budget` : "words"; })()}${brief ? " words" : ""}</span><span class="org-u"><button class="b" data-agent-copy>Copy</button></span></div>
      <div class="org-pre tall" data-agent-text>${esc(text)}</div>
    </div><div class="org-side2">
      ${brief ? `<div class="org-h" style="margin-top:0">Where the words go</div>${parts(text).map(p => `<div class="org-li"><div>${esc(p.head)}</div><span class="org-mu">${p.n}</span></div>`).join("")}
        <div class="org-h">Four layers, smallest first</div>
        <div class="org-li"><div>Brief<small>arrives by itself when a panel starts</small></div></div>
        <div class="org-li"><div>Index<small>one call, one line a record</small></div></div>
        <div class="org-li"><div>Record<small>one call each: the facts, the links, the text</small></div></div>
        <div class="org-li"><div>What changed<small>one call, since a time</small></div></div>` : `<div class="org-h" style="margin-top:0">What this is</div><div class="org-mu">The answer an agent gets when it asks for this, ending in what it may do here. It is the real answer, not a picture of one.</div>`}
      <div class="org-h">Read by panels since their brief</div>${runs || `<div class="org-mu">No panel has read a record since its brief.</div>`}
      <div class="org-mu" style="margin-top:6px">The budget for each feature is set in <button class="l" data-view="access">Access</button>. Opening this view costs an agent nothing.</div>
      <div class="org-h">Not shown here</div><div class="org-mu">Key values, another organization, and anything Access hides from agents.</div>
    </div></div>`;
}

// ---------- drawing and the presses ----------

const VIEWS = { access, log, proposal, gap, pause, ask, agent, swtch };

/** One view's HTML: `what` is a name in `VIEWS`. */
export const draw = (c, what) => VIEWS[what](c);

/** Find again as the box's words change, without taking the caret. */
let asked = 0;
async function find(c) {
  const S = c.S, n = ++asked, q = S.ask.q.trim();
  let hits = [];
  if (q) try { hits = (await c.api(`/find?q=${encodeURIComponent(q)}`)).hits; } catch { hits = []; }
  if (c.S !== S || !S.ask || n !== asked) return;
  S.ask.hits = hits;
  const r = S.$("[data-ask-r]");
  if (r) r.innerHTML = found(c);
}

/** Open the box, or close it. */
export function box(c, open) {
  const S = c.S;
  S.ask = open ? { q: "", hits: [] } : null;
  c.draw();
  S.$(open ? "[data-ask]" : ".org-nav")?.focus();
}

export async function input(c, t) {
  const S = c.S;
  if (t.matches("[data-ask]")) { S.ask.q = t.value; clearTimeout(S.askSoon); S.askSoon = setTimeout(() => find(c), 120); return true; }
  if (t.matches("[data-budget]")) { await c.api("/access", { feature: t.dataset.budget, budget: Number(t.value) }); await c.load(); return true; }
  return false;
}

const copy = (c, text) => navigator.clipboard.writeText(text).then(() => c.S.ctx.toast("Copied"), err => c.S.ctx.toast("Could not copy", { sub: err }));

/** A press that is this chunk's; false when it is not. */
export async function click(c, b) {
  const S = c.S, ds = b.dataset;
  if (S.ask && (ds.view || ds.go)) S.ask = null;
  if (ds.popen) await c.go("proposal", "", Number(ds.popen));
  else if (ds.gopen) await c.go("gap", "", Number(ds.gopen));
  else if (ds.pedit !== undefined) { S.pedit = true; c.draw(); S.$("[data-pbody]")?.focus(); }
  else if (ds.psay !== undefined) { S.psay = true; c.draw(); S.$("[data-said]")?.focus(); }
  else if (ds.pcancel !== undefined) { S.pedit = S.psay = false; c.draw(); }
  else if (ds.pyes !== undefined || ds.pno !== undefined) {
    const yes = ds.pyes !== undefined, all = S.data.proposals, at = all.findIndex(p => p.id === S.pid);
    const body = yes && S.pedit ? S.$("[data-pbody]").value : undefined;
    await c.api(`/proposals/${S.pid}`, { yes, said: S.$("[data-said]")?.value || "", ...(body === undefined ? {} : { body }) });
    const next = all.length > 1 ? all[(at + 1) % all.length].id : 0;
    await c.load();
    await (next ? c.go("proposal", "", next) : c.back());
  } else if (ds.ganswer) {
    const text = S.$("[data-gtext]").value.trim(), g = S.data.gaps.find(x => x.id === S.gid);
    const body = ds.ganswer === "page" ? { how: "page", title: S.$("[data-gtitle]").value, text }
      : ds.ganswer === "handbook" ? { how: "handbook", text: `Hand this to me, do not draft an answer: ${g.question}${text ? ` (${text.replace(/\s+/g, " ")})` : ""}` }
      : { how: "later" };
    const { record } = await c.api(`/gaps/${S.gid}`, body);
    await c.load();
    await (record ? c.go(c.HOME[record.kind], record.key) : c.back());
  } else if (ds.undo) {
    const { done } = await c.api(`/log/${ds.undo}/undo`, {});
    S.ctx.toast("Undone", { sub: done });
    await c.load();
  } else if (ds.logf !== undefined) { S.logf = ds.logf; c.draw(); }
  else if (ds.pause !== undefined) { await c.api("/pause", { on: ds.pause === "1" }); S.ask = null; await c.load(); }
  else if (ds.agent !== undefined) { S.agent = ds.agent === "1"; await c.see(); c.draw(); }
  else if (ds.agentCopy !== undefined) await copy(c, S.agentText || "");
  else if (ds.askCopy !== undefined) await copy(c, SAY(S.ask.q.trim()));
  else return false;
  return true;
}
