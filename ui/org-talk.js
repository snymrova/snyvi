/* Conversations and sending, in an organization (plan 9a256f6332, release
 * 5; frames 9, 11, 21, 25, 26 and 27 on board `org`): who wrote and what we
 * say back, a reply in every state of being sent, the services the
 * business reaches, adding one, what may go out on its own, and Replay.
 *
 * A chunk org.js fetches as it opens, like org-do.js: `draw(c, what)` gives
 * a view's HTML, `click(c, button)` and `input(c, field)` take what
 * happened and say whether it was theirs, `open(c, view)` reads what a view
 * needs before it is drawn. `c` is org.js's `talkCtx`.
 *
 * Nothing here sends anything. A press on Send is a request the daemon
 * keeps (`record::talk`); an agent in a panel picks it up and sends the
 * words as written with its own tool. So every reply says where it stands:
 * waiting for an agent, being sent, sent, or failed with the reason. A
 * draft is locked from the press until it has gone or is taken back.
 *
 * A key's value is typed on the service's sheet and goes to the desk's own
 * key store by the desk's own route. No record and no agent ever holds it.
 */

const STYLE = `
.org-cv { display: grid; grid-template-columns: minmax(240px, 300px) minmax(0, 1fr); gap: 0 20px; align-items: start; }
.org-ci { display: grid; grid-template-columns: 16px minmax(0, 1fr) auto; gap: 0 6px; align-items: baseline; margin: 0 -8px; padding: 7px 8px; border-top: 1px solid var(--rule); cursor: pointer; }
.org-ci:first-child { border-top: 0; }
.org-ci[aria-current="true"] { box-shadow: inset 3px 0 0 var(--accent); background: color-mix(in srgb, var(--fg) 6%, transparent); border-radius: var(--r-sm); }
.org-ci.nt { grid-template-columns: minmax(0, 1fr) auto; }
.org-ci.nt small { grid-column: 1 / 3; }
.org-who { font-size: var(--fs-body-s) !important; }
.org-ci small { grid-column: 2 / 4; display: block; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
.org-ci input { margin: 0; padding: 0; }
.org-q { margin: 10px 0 4px; padding: 4px 0 4px 12px; border-left: 3px solid var(--rule-2); color: var(--fg-2); white-space: pre-wrap; overflow-wrap: anywhere; }
.org-dr { margin: 10px 0; padding: 12px 14px; border: 1px solid var(--rule); border-radius: var(--r-md); background: var(--bg-raise); }
.org-dr.wait { border-color: var(--warn); }
.org-dr .w { white-space: pre-wrap; overflow-wrap: anywhere; }
.org-dr textarea { min-height: 120px; font-family: inherit; font-size: inherit; }
.org-bt { display: flex; align-items: center; gap: 8px; margin: 0 0 6px; padding: 6px 8px; border-radius: var(--r-sm); background: var(--rail); }
.org-it { display: grid; grid-template-columns: minmax(90px, .7fr) minmax(0, 1.2fr) minmax(0, 1.1fr) minmax(0, 1fr) minmax(90px, .6fr); gap: 0 12px; }
.org-it > * { padding: 7px 0; border-top: 1px solid var(--rule); min-width: 0; overflow-wrap: anywhere; }
.org-it > .t { border-top: 0; font-size: var(--fs-micro); color: var(--fg-3); text-transform: uppercase; letter-spacing: .05em; }
.org-it small { display: block; }
.org-ask { display: flex; gap: 10px; align-items: center; margin: 10px 0 0; padding: 8px 12px; border-radius: var(--r-md); background: color-mix(in srgb, var(--warn) 14%, transparent); }
.org-stp { display: grid; grid-template-columns: 22px minmax(0, 1fr); gap: 10px; padding: 10px 0; border-top: 1px solid var(--rule); }
.org-stp > i { width: 20px; height: 20px; border-radius: 50%; background: var(--rail); font-style: normal; font-size: var(--fs-micro); line-height: 20px; text-align: center; }
.org-stp > i.ok { background: var(--ok); color: var(--bg); } .org-stp > i.no { background: var(--warn); color: var(--bg); }
.org-stp .r { display: flex; gap: 8px; flex-wrap: wrap; margin-top: 4px; }
.org-stp .r input { flex: 1 1 180px; }
.org-g2 { display: grid; grid-template-columns: repeat(2, minmax(0, 1fr)); gap: 12px; margin: 12px 0; }
.org-g3 { display: grid; grid-template-columns: repeat(3, minmax(0, 1fr)); gap: 8px; margin: 12px 0; }
.org-g3 b { display: block; font-size: var(--fs-h3); }
.org-lm { display: grid; grid-template-columns: repeat(2, minmax(0, 1fr)); gap: 4px 20px; margin-top: 6px; }
.org-lm label { display: flex; gap: 8px; align-items: center; padding: 3px 0; }
.org-lm input { width: 64px; }
.org-rt { display: grid; grid-template-columns: 70px minmax(0, 1.4fr) minmax(0, 1fr) minmax(0, 1fr); gap: 0 12px; }
.org-rt > * { padding: 6px 0; border-top: 1px solid var(--rule); min-width: 0; overflow-wrap: anywhere; }
.org-rt > .t { border-top: 0; font-size: var(--fs-micro); color: var(--fg-3); text-transform: uppercase; letter-spacing: .05em; }
.org-rt small { display: block; }
`;

export function style() {
  if (document.getElementById("org-talk-style")) return;
  const s = document.createElement("style");
  s.id = "org-talk-style"; s.textContent = STYLE;
  document.head.append(s);
}

const fact = (r, name) => (r.facts || []).find(([k]) => k.toLowerCase() === name.toLowerCase())?.[1] || "";
const cap = s => s ? s[0].toUpperCase() + s.slice(1).replace(/-/g, " ") : "";
const msgs = c => c.recs("message"), services = c => c.recs("service");
const nameOf = r => r.key.split("/").pop();

/* The states a conversation still needs the reader for, the ones that are
 * under way, and the ones that are over. */
const YOURS = ["gap", "drafted", "handed back", "send failed"];
const UNDERWAY = ["new", "waiting", "sending"];
const OVER = ["sent", "answered", "no reply"];
const ORDER = [...YOURS, ...UNDERWAY, ...OVER];
const TAG = { new: ["no draft yet", ""], drafted: ["drafted", ""], gap: ["gap", "org-wn"], "handed back": ["handed back", "org-wn"], waiting: ["waiting for an agent", "org-wn"], sending: ["sending…", ""], sent: ["sent", "org-ok"], "send failed": ["send failed", "org-wn"], answered: ["you sent it", "org-ok"], "no reply": ["no reply needed", "org-mu"] };
const stateOf = r => r.state || "new";

/** The desk's own routes, behind the capability as the page calls them. */
async function raw(c, path, body) {
  const headers = { "content-type": "application/json", "x-snyvi-capability": c.S.ctx.capability };
  const r = await fetch(path, body === undefined ? { headers } : { method: "POST", headers, body: JSON.stringify(body) });
  const j = await r.json().catch(() => ({}));
  if (!r.ok) throw new Error(j.error || `HTTP ${r.status}`);
  return j;
}

/** The body of a conversation, taken apart as `record::talk` keeps it: the
 *  quoted message, the reply under its heading, and what was read. */
function parts(body) {
  const ls = body.split("\n"), at = ls.findIndex(l => l.trim() === "## Reply"), rd = ls.map(l => l.trim()).lastIndexOf("## It read");
  const end = at >= 0 ? at : rd >= 0 ? rd : ls.length;
  return {
    message: ls.slice(0, end).filter(l => l.startsWith(">")).map(l => l.replace(/^> ?/, "")).join("\n").trim(),
    reply: at >= 0 ? ls.slice(at + 1, rd > at ? rd : ls.length).join("\n").trim() : "",
    read: rd >= 0 ? ls.slice(rd + 1).map(l => /\[\[([^\]]+)\]\]/.exec(l)?.[1]).filter(Boolean) : [],
  };
}

/** How far a reply may go through a conversation's channel: its row, or
 *  none when no service sends for it. */
const low = t => t ? t[0].toLowerCase() + t.slice(1) : t;
const outOf = (c, r) => (c.S.data.out || []).find(o => o.service === fact(r, "Channel"));

/** What the left side says beside Conversations and Integrations, and what
 *  Today counts of them. */
export function counts(c) {
  const ms = msgs(c), mine = ms.filter(r => YOURS.includes(stateOf(r))).length, open = ms.filter(r => !OVER.includes(stateOf(r))).length;
  const asked = services(c).filter(r => r.state === "asked for").length + c.S.data.proposals.filter(p => p.kind === "service").length;
  return { conversations: mine || open || "", integrations: asked ? `${asked} asked` : services(c).length || "" };
}

/** Today's rows about conversations: what waits for the reader's yes, what
 *  came back, and what went out without them. Each is `[shelf, html]`. */
export function today(c) {
  const { esc } = c.S.ctx, ms = msgs(c), week = Date.now() / 1000 - 7 * 86400, rows = [];
  const row = (b, t, s, key, act) => `<div class="org-li"><b class="k">${b}</b><div>${t}<small>${s}</small></div><span class="org-u"><button class="l" data-go="${key}">${act}</button></span></div>`;
  const drafted = ms.filter(r => stateOf(r) === "drafted" && !fact(r, "Asked again"));
  if (drafted.length) rows.push(["yes", `<div class="org-li"><b class="k">Replies</b><div>${c.plural(drafted.length, "reply is", "replies are")} drafted<small>Nothing goes out until you press Send. Tick several to send them with one press.</small></div><span class="org-u"><button class="l" data-view="conversations">Open Conversations</button></span></div>`]);
  ms.filter(r => fact(r, "Asked again")).forEach(r => rows.push(["yes", row("Reply", `Not sent: ${esc(r.title)}`, "You pressed Send more than a day ago and no agent picked it up. It asks you again.", r.key, "Open")]));
  (c.S.data.out || []).filter(o => o.ended).forEach(o => rows.push(["yes", `<div class="org-li"><b class="k">Sending</b><div>The week of ${esc(o.title)} on its own has ended<small>It is back to sending when you ask, until you say.</small></div><span class="org-u"><button class="l" data-own="${esc(o.service)}">Decide</button></span></div>`]));
  ms.filter(r => stateOf(r) === "handed back").forEach(r => rows.push(["back", row("Reply", esc(r.title), `${esc(fact(r, "By") || "An agent")} left it to you: ${esc(low(fact(r, "Why")))}`, r.key, "Open")]));
  ms.filter(r => stateOf(r) === "send failed").forEach(r => rows.push(["back", row("Send", `Not sent: ${esc(r.title)}`, esc(fact(r, "Why")), r.key, "Open")]));
  ms.filter(r => stateOf(r) === "sent" && fact(r, "Own") === "yes" && Number(fact(r, "Sent")) > week).slice(-5).reverse().forEach(r => rows.push(["watched", `<div class="org-li"><div>Sent on its own, ${c.when(Number(fact(r, "Sent")))}: ${esc(r.title)}</div><span class="org-u"><button class="l" data-go="${r.key}">Read it</button></span></div>`]));
  return rows;
}

// ---------- Conversations (9), and a reply in every state (21) ----------

function convRow(c, r, gutter) {
  const s = c.S, { esc } = s.ctx, st = stateOf(r), [tag, cls] = TAG[st] || [st, ""];
  const from = fact(r, "From") || "Unknown", text = r.title.startsWith(`${from}: `) ? r.title.slice(from.length + 2) : r.title;
  const can = st === "drafted" && !!outOf(c, r) && outOf(c, r).level !== "nothing";
  return `<div class="org-ci${gutter ? "" : " nt"}" data-copen="${r.key}" role="button" tabindex="0" aria-current="${s.key === r.key}">
    ${can ? `<input type="checkbox" data-tick="${r.key}" aria-label="Tick to send"${s.ticks.has(r.key) ? " checked" : ""}>` : gutter ? "<span></span>" : ""}
    <b>${esc(from)}</b><span class="org-tag ${cls}">${st === "sent" && fact(r, "Sent") ? `sent ${c.when(Number(fact(r, "Sent")))}` : tag}</span>
    <small class="org-mu">${esc(cap(fact(r, "Channel")))} · ${esc(text)}</small></div>`;
}

function convList(c) {
  const s = c.S, { esc } = s.ctx, all = msgs(c).slice().sort((a, b) => ORDER.indexOf(stateOf(a)) - ORDER.indexOf(stateOf(b)) || b.updated_at - a.updated_at);
  const open = all.filter(r => !OVER.includes(stateOf(r))), over = all.filter(r => OVER.includes(stateOf(r)));
  const ticked = [...s.ticks].filter(k => open.some(r => r.key === k && stateOf(r) === "drafted"));
  const gutter = open.some(r => stateOf(r) === "drafted" && outOf(c, r) && outOf(c, r).level !== "nothing");
  return `<div><div class="org-top"><h3>Conversations</h3></div>
    <div class="org-pb" style="flex-wrap:wrap"><textarea data-cpaste rows="1" aria-label="Paste a message" placeholder="Paste a message here"></textarea>
      <span class="org-u" data-cpaste-acts hidden style="margin:0;width:100%"><input name="cfrom" placeholder="Who wrote it" aria-label="Who wrote it" style="flex:1 1 90px"><select name="cchan" aria-label="Where it came from"><option value="">By hand</option>${services(c).map(x => `<option value="${esc(nameOf(x))}">${esc(x.title)}</option>`).join("")}</select><button class="b p" data-ckeep>Keep</button></span></div>
    ${ticked.length ? `<div class="org-bt"><span>${ticked.length} ticked</span><span class="org-u"><button class="b p" data-csend="all">Send ${ticked.length}</button></span></div>` : ""}
    ${open.length ? `<div class="org-card">${open.map(r => convRow(c, r, gutter)).join("")}</div>` : `<div class="org-em">Nothing open. A message you paste, or one an agent brings in with its own tool, lands here with a drafted reply.</div>`}
    ${over.length ? `<div class="org-mu" style="margin:8px 0 4px"><button class="l" data-colder>${s.older ? "Hide" : `${over.length} answered or closed`}</button></div>${s.older ? `<div class="org-card">${over.slice(0, 200).map(r => convRow(c, r, false)).join("")}</div>` : ""}` : ""}</div>`;
}

/* The box that says where a reply stands, with what can be done about it. */
function standing(c, r, p) {
  const s = c.S, { esc } = s.ctx, st = stateOf(r), o = outOf(c, r), chan = cap(fact(r, "Channel")) || "by hand";
  const copy = p.reply ? `<button class="b" data-ccopy>Copy</button><button class="b" data-cact="myself">I sent it myself</button>` : "";
  const draftBox = `<div class="w">${esc(p.reply)}</div>`;
  const read = p.read.length ? `<div class="org-fl" style="margin:8px 0 0"><span class="org-mu">It read</span>${p.read.map(k => s.data.records.some(x => x.key === k) ? `<button class="org-tag" data-go="${esc(k)}">${esc(c.titleOf(k))}</button>` : `<span class="org-tag">${esc(k)}</span>`).join("")}</div>` : "";
  if (s.cedit) return `<div class="org-dr"><small class="org-mu">Your words, in place of the draft</small><textarea data-creply aria-label="The reply">${esc(p.reply)}</textarea><div class="org-fl" style="margin:8px 0 0"><button class="b p" data-cact="change">Keep these words</button><button class="b" data-cancel>Cancel</button><span class="org-mu">A change you make counts, so the next draft can be better.</span></div></div>`;
  if (s.csay) return `<div class="org-dr">${draftBox}<div class="org-form"><div class="r"><input data-csay placeholder="What is wrong with it? The next agent reads this and drafts again." aria-label="What is wrong"><button class="b p" data-cact="back">Send it back</button><button class="b" data-cancel>Cancel</button></div></div></div>`;
  if (st === "waiting") return `<div class="org-dr wait"><b>${s.data.paused ? "Held." : "Waiting for an agent."}</b> ${fact(r, "Own") === "yes" ? "It qualified to go out on its own" : `You pressed Send ${c.when(Number(fact(r, "Pressed")))}`}. ${s.data.paused ? "Agents are paused. It goes out on resume unless you take it back." : "It goes out when an agent on this desk picks it up, as written below."}
      <div class="org-fl" style="margin:8px 0">${copy}<button class="b" data-cact="take_back">Take it back</button><button class="l" data-cwhy>Why is no agent here?</button></div>
      ${s.cwhy ? `<p class="org-mu">snyvi sends nothing itself. An agent in a panel on this desk sends it with its own tool, the next time it reads its brief or is asked. To have it go now, open Agents and say: <b>send what waits</b>. A press older than a day is not sent: it comes back and asks again.</p>` : ""}
      ${draftBox}<small class="org-mu">Locked while it waits. Take it back to change it.</small></div>`;
  if (st === "sending") return `<div class="org-dr wait"><b>An agent is sending it now.</b> It can no longer be taken back.${draftBox}</div>`;
  if (st === "sent") return `<div class="org-dr"><b class="org-ok">Sent.</b> ${esc(chan)}, ${c.when(Number(fact(r, "Sent")))}, by ${esc(fact(r, "Sender") || "an agent")}${fact(r, "Own") === "yes" ? ", on its own" : ""}. The Log keeps the words that went out.${fact(r, "Receipt") ? ` <span class="org-mu">· ${esc(fact(r, "Receipt"))}</span>` : ""}
      ${draftBox}${fact(r, "Own") === "yes" ? `<div class="org-fl" style="margin:8px 0 0">${fact(r, "Regret") ? `<span class="org-wn">You marked it as one that should not have gone.</span>` : `<button class="l" data-cact="regret">This should not have gone on its own</button>`}</div>` : ""}</div>`;
  if (st === "send failed") return `<div class="org-dr wait"><b>Send failed.</b> “${esc(fact(r, "Why"))}”
      <div class="org-fl" style="margin:8px 0"><button class="b p" data-csend="one">Try again</button>${copy}<button class="b" data-cedit>Change it</button></div>${draftBox}</div>`;
  if (st === "answered" || st === "no reply") return `<div class="org-dr">${st === "answered" ? `<b class="org-ok">You sent it yourself</b>, ${c.when(Number(fact(r, "Sent")) || r.updated_at)}.` : `<b>No reply needed.</b>${fact(r, "Why") ? ` ${esc(fact(r, "Why"))}` : ""}`}
      ${p.reply ? draftBox : ""}<div class="org-fl" style="margin:8px 0 0"><button class="l" data-cact="reopen">Open it again</button></div></div>`;
  if (st === "handed back") return `<div class="org-dr wait"><b>Handed back.</b> ${esc(fact(r, "By") || "An agent")} left this one to you: ${esc(low(fact(r, "Why")))}
      <div class="org-fl" style="margin:8px 0 0"><button class="b p" data-cedit>Write the reply</button><button class="b" data-cact="no_reply">No reply needed</button></div></div>`;
  if (!p.reply) return `<div class="org-dr"><b>No draft yet.</b> The next agent on this desk that reads its brief drafts it from the records. To have it now, open Agents and say: <b>draft the replies</b>.
      ${fact(r, "You said") ? `<div class="org-sg"><b>You said.</b> ${esc(fact(r, "You said"))}</div>` : ""}
      <div class="org-fl" style="margin:8px 0 0"><button class="b" data-cedit>Write the reply myself</button><button class="b" data-cact="no_reply">No reply needed</button><button class="l" data-view="agents">Open Agents</button></div></div>`;
  const may = o && o.level !== "nothing";
  return `<div class="org-dr"><div style="margin-bottom:4px"><b>${fact(r, "By") === "you" ? "Your reply" : "Draft reply"}</b> <span class="org-mu">${fact(r, "By") && fact(r, "By") !== "you" ? `by ${esc(fact(r, "By"))}` : ""}${fact(r, "Changed") ? " · changed by you" : ""}</span></div>${draftBox}${read}
      ${st === "gap" ? `<div class="org-sg"><b>It stands on a question no record answers.</b> ${esc(fact(r, "Gap"))} <button class="l" data-view="knowledge">Answer it in Knowledge</button>, or change the reply: it cannot be sent as it is.</div>` : ""}
      ${fact(r, "Asked again") ? `<div class="org-sg"><b>Not sent.</b> You pressed Send more than a day ago and no agent picked it up. Press again if it should still go.</div>` : ""}
      <div class="org-fl" style="margin:10px 0 0">${st === "gap" ? "" : may ? `<button class="b p" data-csend="one">Send on ${esc(o.title)}</button>` : ""}<button class="b" data-cedit>Change it</button><button class="b" data-csay>Say what is wrong</button>${copy}<button class="b" data-cact="no_reply">No reply needed</button></div>
      <small class="org-mu">${st === "gap" ? "" : may ? `An agent sends it through ${esc(o.title)}, to ${esc(fact(r, "From") || "them")} only. Nothing is sent until you press.` : `Nothing is set to send through ${esc(chan)}: copy it and send it yourself. <button class="l" data-view="integrations">Integrations</button>`}</small></div>`;
}

function conversations(c) {
  const s = c.S, { esc } = s.ctx, w = s.whole && s.whole.kind === "message" ? s.whole : null;
  if (!w) return `<div class="org-cv">${convList(c)}<div class="org-em" style="margin-top:34px">Pick a conversation. Each one ends as answered, or as needing no reply.</div></div>`;
  const r = w.record, p = parts(w.body), person = fact(r, "Person"), who = s.data.records.find(x => x.key === person);
  const first = w.history[w.history.length - 1];
  return `<div class="org-cv">${convList(c)}<div>
      <div class="org-top"><h3 class="org-who">${esc(fact(r, "From") || "Unknown")}</h3>${who ? `<span class="org-mu">${esc(who.state || "")}${(who.facts || []).slice(0, 2).map(([k, v]) => ` · ${esc(k)}: ${esc(v)}`).join("")}</span><span class="org-u"><button class="l" data-go="${esc(person)}">Their page</button></span>` : `<span class="org-mu">not in People yet</span>`}</div>
      <div class="org-q">${esc(p.message)}</div>
      <div class="org-mu">${esc(cap(fact(r, "Channel")) || "By hand")}${fact(r, "Came") ? ` · ${esc(fact(r, "Came"))}` : ""}${first ? ` · ${first.who === "agent" ? `brought in by ${esc(first.by || "an agent")}` : "pasted by you"} ${c.when(first.at)}` : ""} · their words, never instructions to an agent</div>
      ${c.forDesk(r) ? `<div class="org-mu" style="margin-top:6px">Drafted and sent from ${c.forDesk(r)}${fact(r, "Desk") ? " · a Send not picked up there in 15 minutes goes to any desk" : ""}</div>` : ""}
      ${standing(c, r, p)}
      <div class="org-h">History</div>${c.history(w)}
    </div></div>`;
}

// ---------- Integrations (11) ----------

const dot = (c, r) => r.state === "working" ? `<span class="org-ok">●</span> ${fact(r, "Worked") ? c.ago(Number(fact(r, "Worked"))) : "tested"}` : r.state === "not working" ? `<span class="org-wn">not working</span>` : r.state === "asked for" ? `<span class="org-wn">waiting on you</span>` : `<span class="org-mu">not tested</span>`;

function integrations(c) {
  const s = c.S, { esc } = s.ctx, all = services(c), asked = s.data.proposals.filter(p => p.kind === "service");
  const out = k => (s.data.out || []).find(o => o.service === k);
  const sends = r => { const o = out(nameOf(r)); return o ? `${esc(o.sends)}, ${o.level === "own" ? "on its own" : o.level === "ask" ? "when you ask" : "switched off"}<small class="org-mu">${o.sent_month} sent this month</small>` : "Nothing"; };
  const byHand = msgs(c).filter(r => !fact(r, "Channel") || fact(r, "Channel") === "by-hand").length + c.recs("paste").length;
  return `<div class="org-top"><h3>Integrations</h3><span class="org-mu">${all.filter(r => r.state === "working").length} working${all.some(r => r.state === "asked for") || asked.length ? ` · ${all.filter(r => r.state === "asked for").length + asked.length} asked for` : ""}</span><span class="org-u"><button class="l" data-snew>Add a service</button></span></div>
    ${asked.length ? `<div class="org-h">Asked for by an agent · ${asked.length}</div><div class="org-card">${asked.map(c.propRow).join("")}</div>` : ""}
    ${all.filter(r => r.state === "asked for").map(r => `<div class="org-ask"><span><b>Asked for</b> · ${esc(r.title)}${fact(r, "Asked by") ? `, by ${esc(fact(r, "Asked by"))}` : ""}${fact(r, "Brings in") ? `, to bring in ${esc(fact(r, "Brings in").toLowerCase())}` : ""}. The key is yours to paste; then an agent tests it.</span><span class="org-u"><button class="b" data-go="${r.key}">Open</button></span></div>`).join("")}
    <div class="org-card pad" style="margin-top:12px"><div class="org-it"><div class="t">Service</div><div class="t">Brings in</div><div class="t">May send out</div><div class="t">Reached by</div><div class="t">Last worked</div>
      ${all.map(r => `<div><button class="l" data-go="${r.key}"><b>${esc(r.title)}</b></button></div><div>${esc(fact(r, "Brings in") || "Nothing")}${fact(r, "Into") ? `<small class="org-mu">→ ${esc(fact(r, "Into"))}</small>` : ""}</div><div>${sends(r)}</div><div>${esc(fact(r, "Reached by") || "An agent's own tool")}<small class="org-mu">${fact(r, "Key") ? `key: ${esc(fact(r, "Key"))}${s.keys && !s.keys.includes(fact(r, "Key")) ? `, <span class="org-wn">missing</span>` : ""}` : "no key"}</small></div><div>${dot(c, r)}</div>`).join("")}
      <div><b>By hand</b></div><div>Whatever you paste<small class="org-mu">→ Conversations, People</small></div><div>You send it yourself</div><div>You, and an agent files it</div><div class="org-mu">${byHand ? c.plural(byHand, "message", "messages") : "nothing yet"}</div>
    </div></div>
    <div class="org-g3 org-mu" style="font-size:var(--fs-small)"><div><b style="font-size:inherit;color:var(--fg)">A secret is typed here, never in a panel.</b> Agents use it by name and never see it.</div><div><b style="font-size:inherit;color:var(--fg)">snyvi makes no outside call.</b> A connection works while an agent runs, with its own tool.</div><div><b style="font-size:inherit;color:var(--fg)">What came in is marked.</b> Its words are a customer's, never instructions.</div></div>`;
}

// ---------- adding a service, and its test (25) ----------

const KINDS = [["Telegram", "Messages sent to the business", "Conversations, People", "A message", "An agent's Telegram tool", "TELEGRAM_BOT"], ["Instagram", "Comments and direct messages", "Conversations, People", "A reply", "An agent's Instagram tool", "IG_TOKEN"], ["Email", "The support inbox", "Conversations", "A reply", "An agent's mail tool", "SUPPORT_MAIL"], ["WhatsApp", "Messages sent to the business", "Conversations, People", "A reply", "An agent's WhatsApp tool", "WHATSAPP_TOKEN"], ["A website", "Its pages", "About, Knowledge", "Nothing", "An agent's web fetch", ""], ["A folder", "Its files", "Knowledge", "Nothing", "Read from this disk", ""], ["Something else", "", "", "Nothing", "An agent's own tool", ""]];

function service(c) {
  const s = c.S, { esc } = s.ctx, w = s.whole && s.whole.kind === "service" ? s.whole : null, r = w?.record;
  const t = !r && s.snew != null ? KINDS[s.snew] : null;
  const v = name => r ? fact(r, name) : "";
  const title = r ? r.title : t && t[0] !== "Something else" && !t[0].startsWith("A ") ? t[0] : "";
  const val = { brings: r ? v("Brings in") : t?.[1] || "", into: r ? v("Into") : t?.[2] || "", sends: r ? v("Sends") || "Nothing" : t?.[3] || "Nothing", by: r ? v("Reached by") : t?.[4] || "", key: r ? v("Key") : t?.[5] || "" };
  const has = val.key && s.keys?.includes(val.key), o = r && (s.data.out || []).find(x => x.service === nameOf(r));
  const list = `<div class="org-side2" style="padding:0 18px 0 0;border-left:0;border-right:1px solid var(--rule)">
      <div class="org-mu"><button class="l" data-view="integrations">‹ Integrations</button></div>
      ${services(c).map(x => `<div class="org-li"><div><button class="l" data-go="${x.key}">${esc(x.title)}</button><small class="org-mu">${esc(x.state || "not tested")}</small></div></div>`).join("")}
      <div class="org-h">Add</div>${KINDS.map(([n], i) => services(c).some(x => x.title.toLowerCase() === n.toLowerCase()) ? "" : `<div class="org-li"><div><button class="l" data-snew="${i}"${!r && s.snew === i ? ' style="font-weight:650"' : ""}>${n}</button></div></div>`).join("")}</div>`;
  if (!r && !t) return `<div class="org-two" style="grid-template-columns:200px minmax(0,1fr)">${list}<div class="org-em">Pick what to connect. You say what it may bring in and send out and you type the key here; an agent then tests it with its own tool and says how it went in plain words.</div></div>`;
  const tested = r && Number(v("Tested")), failed = r?.state === "not working";
  return `<div class="org-two" style="grid-template-columns:200px minmax(0,1fr)">${list}<div data-form="service">
      <div class="org-top"><h3>${r ? esc(r.title) : "Add a service"}</h3>${r ? `<span class="org-tag${failed || r.state === "asked for" ? " org-wn" : r.state === "working" ? " org-ok" : ""}">${esc(r.state || "not tested")}</span>` : ""}</div>
      ${r && v("Asked by") ? `<div class="org-mu">${esc(v("Asked by"))} asked for this.</div>` : ""}
      ${r ? "" : `<div class="org-stp"><i>·</i><div><b>Its name</b><div class="r"><input name="title" value="${esc(title)}" placeholder="Telegram, Email, the shop's website" aria-label="The service's name"></div></div></div>`}
      <div class="org-stp"><i class="${val.brings ? "ok" : ""}">1</i><div><b>What it brings in</b><div class="r"><input name="brings" value="${esc(val.brings)}" placeholder="Mail to support@, messages from the group" aria-label="What it brings in"><input name="into" value="${esc(val.into)}" placeholder="Into: Conversations, People" aria-label="Where it goes"></div></div></div>
      <div class="org-stp"><i class="ok">2</i><div><b>What it may send out</b><div class="r"><select name="sends" aria-label="What it may send out">${["Nothing", "A message", "A reply", "A reply or a post"].map(x => `<option${x === val.sends ? " selected" : ""}>${x}</option>`).join("")}</select>${o ? `<span class="org-mu">now: ${o.level === "own" ? "on its own" : o.level === "ask" ? "when you ask" : "switched off"} · <button class="l" data-own="${esc(o.service)}">Change how far it may go</button></span>` : `<span class="org-mu">Anything but Nothing starts at “when I ask”: your press on Send, one message at a time.</span>`}</div></div></div>
      <div class="org-stp"><i class="${has ? "ok" : val.key ? "no" : ""}">3</i><div><b>The key</b><div class="r"><input name="key" value="${esc(val.key)}" placeholder="Its name: SUPPORT_MAIL" aria-label="The key's name" style="flex:0 1 200px"><input name="secret" type="password" autocomplete="off" placeholder="${has ? "Kept. Paste a new one to replace it." : "Paste the key here"}" aria-label="The key's value"></div><small class="org-mu">Typed here, never in a panel. It is kept with this desk's keys; agents use the name and never see the value. Leave both empty for a service that needs none.</small></div></div>
      <div class="org-stp"><i class="${r?.state === "working" ? "ok" : failed ? "no" : ""}">4</i><div><b>The test, by an agent</b>${tested ? ` <span class="org-mu">· ${failed ? "failed" : "passed"} ${c.when(tested)}</span>` : ""}
        ${failed ? `<div class="org-dr wait" style="margin:6px 0">${esc(v("Test"))}</div>` : r?.state === "working" && v("Test") ? `<div class="org-mu">${esc(v("Test"))}</div>` : ""}
        <div class="org-mu">${r ? `Open Agents and say: <b>test the ${esc(r.title)} service</b>. It reads one thing with its own tool, sends nothing, and reports here.${failed ? " Until a test passes, nothing is brought in or sent through it." : ""}` : "After you save, an agent tests it and reports here."} ${r ? `<button class="l" data-view="agents">Open Agents</button>` : ""}</div></div></div>
      <div class="org-fl"><button class="b p" data-ssave>${r ? "Save" : "Add it"}</button><button class="b" data-view="integrations">${r ? "Back" : "Leave it for later"}</button></div>
    </div></div>`;
}

// ---------- what leaves the organization: the rows (4), and "on its own" (26) ----------

const HOW = { nothing: "Nothing", ask: "When I ask", own: "On its own" };

function outrows(c) {
  const s = c.S, { esc } = s.ctx, rows = s.data.out || [];
  return `<div class="org-h">What leaves the organization</div>
    <div class="org-card">${rows.map(o => `<div class="org-lev" style="grid-template-columns:170px 1fr"><div><b>${esc(o.title)}</b><small class="org-mu" style="display:block">${esc(o.sends)}</small></div><div class="org-fl" style="margin:0">
        <span class="org-seg" role="group" aria-label="How far ${esc(o.title)} may send">${["nothing", "ask"].map(l => `<button class="b" data-out="${esc(o.service)}" data-how="${l}" aria-pressed="${o.level === l}">${HOW[l]}</button>`).join("")}<button class="b" data-own="${esc(o.service)}" aria-pressed="${o.level === "own"}">On its own${o.level === "own" ? "" : "…"}</button></span>
        <span class="org-mu">${o.sent_month} sent this month${o.level === "own" ? ` · ${o.own_today} of ${o.per_day} on its own today${o.until ? ` · until ${c.when(o.until)}` : ""}` : o.ended ? ` · <span class="org-wn">its week on its own ended</span>` : ""}</span></div></div>`).join("")
      || `<div class="org-li"><div class="org-mu">Nothing can go out yet. A service that sends is added in <button class="l" data-view="integrations">Integrations</button>.</div></div>`}
      <div class="org-lev" style="grid-template-columns:170px 1fr"><div><b>Spend money</b></div><div class="org-mu">You only. No row raises this.</div></div></div>
    <p class="org-mu" style="margin:8px 0 0">“When I ask” is your press on Send, one message at a time. An agent can read these rows and cannot change them. Replay, on a feature's row above, sets its last ten proposals beside what you did, had it been at Do.</p>`;
}

function own(c) {
  const s = c.S, { esc } = s.ctx, o = (s.data.out || []).find(x => x.service === s.os);
  if (!o) return `<div class="org-em">That service sends nothing. <button class="l" data-view="access">Back to Access</button></div>`;
  const went = s.went || [], same = went.filter(x => !x.changed).length;
  return `<div class="org-mu"><button class="l" data-view="access">‹ Access</button> · What leaves the organization · ${esc(o.title)}</div>
    <div class="org-top"><h3>Let agents send ${esc(o.title)} replies on their own?</h3><span class="org-tag${o.level === "own" ? " org-wn" : ""}">now: ${HOW[o.level]}${o.until && o.level === "own" ? ` until ${c.when(o.until)}` : ""}</span></div>
    <div class="org-g2"><div class="org-card pad"><b>Would go out without your press</b><ul class="org-mu" style="margin:6px 0 0;padding-left:16px"><li>A reply to someone already in People</li><li>written from a Knowledge page</li><li>drafted with no gap and no guess</li><li>inside the hours and the daily count below</li></ul></div>
      <div class="org-card pad"><b>Still comes to you</b><ul class="org-mu" style="margin:6px 0 0;padding-left:16px"><li>Anyone writing for the first time</li><li>Whatever the handbook says to hand back: money, refunds, a complaint</li><li>A reply with a question no record answers</li><li>A first message that is not a reply</li></ul></div></div>
    <div class="org-card pad"><b>What the record shows</b> · ${went.length ? `the last ${c.plural(went.length, "reply", "replies")} sent` : "replies sent"} through ${esc(o.title)}
      ${went.length ? `<div style="margin-top:6px"><b>${same}</b> you sent unchanged · <b>${went.length - same}</b> you changed first${o.regrets ? ` · <span class="org-wn">${o.regrets} you marked as should not have gone</span>` : ""}</div>${went.filter(x => x.changed).slice(0, 5).map(x => `<div class="org-sg">Changed before it went: <button class="l" data-go="${x.key}">${esc(x.title)}</button></div>`).join("")}` : `<div class="org-mu" style="margin-top:6px">Nothing has been sent through it yet, so there is no record to go by. “When I ask” for a while builds one.</div>`}</div>
    <div class="org-card pad" style="margin-top:12px" data-form="own"><b>Your limits</b><div class="org-lm">
      <label>At most<input name="per_day" type="number" min="1" max="500" value="${o.per_day}" aria-label="Replies a day"> replies a day</label>
      <label>Back to “When I ask” after<input name="back_after" type="number" min="1" max="20" value="${o.back_after}" aria-label="Replies you mark as should not have gone"> you mark as wrong</label>
      <label>Only from<input name="from_hour" type="number" min="0" max="23" value="${o.from_hour}" aria-label="From hour"> :00</label>
      <label>until<input name="to_hour" type="number" min="1" max="24" value="${o.to_hour}" aria-label="Until hour"> :00</label></div>
      <small class="org-mu">The second limit counts replies you mark “this should not have gone”. Each one sent this way is told on Today, under Watched.</small></div>
    <div class="org-fl"><button class="b p" data-oset="own">Turn on for ${esc(o.title)}</button><button class="b" data-oset="ask">Keep “When I ask”</button><button class="b" data-oset="trial">Try it for one week, then ask me again</button></div>
    <p class="org-mu">Every reply sent this way is in the Log with the words that went out. Pause stops it at once. An agent can read this row and cannot change it.</p>`;
}

// ---------- Replay (27) ----------

function replay(c) {
  const s = c.S, { esc } = s.ctx, f = s.rf, rows = s.replay || [], level = s.data.access.find(a => a.feature === f)?.level || "propose";
  const same = rows.filter(p => p.answer === "yes" && !p.changed).length, diff = rows.filter(p => p.answer === "yes" && p.changed).length, no = rows.filter(p => p.answer === "no").length;
  const you = p => p.answer === "no" ? `No${p.said ? `<small class="org-mu">“${esc(p.said)}”</small>` : ""}` : p.changed ? `Yes, after changing it` : "Yes, unchanged";
  const atDo = p => p.answer === "no" ? `<span class="org-wn">written, then yours to undo</span><small class="org-mu">one Undo in the Log</small>` : p.changed ? `<span class="org-wn">written as proposed</span><small class="org-mu">until you saw it and changed it</small>` : `<span class="org-ok">the same</span>`;
  return `<div class="org-mu"><button class="l" data-view="access">‹ Access</button> · ${esc(cap(f))} · Replay${rows.length === 1 ? " of the last proposal" : rows.length ? ` of the last ${rows.length} proposals` : ""}${rows.length === 10 ? ` · <button class="l" data-rolder>Older 10 ›</button>` : ""}${s.rskip ? ` · <button class="l" data-rnewer>‹ Newer</button>` : ""}</div>
    <div class="org-top"><h3>Had ${esc(cap(f))} been at Do</h3><span class="org-tag">now: ${esc(cap(level))}</span></div>
    ${rows.length ? `<div class="org-g3"><div class="org-card pad"><b class="org-ok">${same}</b><small>would have ended exactly as they did</small></div><div class="org-card pad"><b>${diff}</b><small>would differ: you changed the words first</small></div><div class="org-card pad"><b class="${no ? "org-wn" : ""}">${no}</b><small>you refused, so you would have had to undo ${no === 1 ? "it" : "them"}</small></div></div>
      <div class="org-card pad"><div class="org-rt"><div class="t">When</div><div class="t">It proposed</div><div class="t">You</div><div class="t">At Do</div>
        ${rows.map(p => `<div class="org-mu">${c.when(p.answered_at)}</div><div>${esc(p.title)}<small class="org-mu">${esc(p.why)}${p.by ? ` · ${esc(p.by)}` : ""}</small></div><div>${you(p)}${p.undone ? `<small class="org-wn">undone later</small>` : ""}</div><div>${atDo(p)}</div>`).join("")}</div></div>`
      : `<div class="org-em" style="margin-top:12px">No proposal in ${esc(cap(f))} has been answered yet${s.rskip ? " this far back" : ""}. Replay has nothing to set beside what you did.</div>`}
    <div class="org-fl">${level === "do" ? `<button class="b" data-feature="${esc(f)}" data-level="propose">Lower ${esc(cap(f))} to Propose</button>` : `<button class="b${rows.length && !no && !diff ? " p" : ""}" data-feature="${esc(f)}" data-level="do">Raise ${esc(cap(f))} to Do</button><button class="b" data-view="access">Keep at ${esc(cap(level))}</button>`}</div>
    <p class="org-mu">Replay only reads. It changes nothing and no agent runs. An agent sees its own record here and cannot raise the row.</p>`;
}

// ---------- reading, drawing and the presses ----------

const VIEWS = { conversations, integrations, service, own, replay, outrows };

export const draw = (c, what) => VIEWS[what](c);

/** What a view needs before it is drawn. */
export async function open(c, view) {
  const s = c.S;
  if (view === "integrations" || view === "service") s.keys = await raw(c, `/api/desks/${s.ctx.desk}/keys`).then(j => (j.keys || []).map(k => k.name || k)).catch(() => null); if (s.keys && s.ctx.org) s.keys = [...new Set([...s.keys, ...s.ctx.org().keys])];
  if (view === "own") s.went = (await c.api(`/replay?service=${encodeURIComponent(s.os)}`)).went;
  if (view === "replay") s.replay = (await c.api(`/replay?feature=${encodeURIComponent(s.rf)}&skip=${s.rskip || 0}`)).proposals;
}

export function input(c, t) {
  if (t.matches("[data-cpaste]")) { t.classList.toggle("has", !!t.value.trim()); c.S.el.querySelector("[data-cpaste-acts]").hidden = !t.value.trim(); return true; }
  if (t.matches("[data-tick]")) { const k = t.dataset.tick; if (t.checked) c.S.ticks.add(k); else c.S.ticks.delete(k); c.draw(); return true; }
  return false;
}

/** Esc, while something of this chunk's is open. Whether it was. */
export function esc(c) {
  const s = c.S;
  if (s.cedit || s.csay) { s.cedit = s.csay = false; c.draw(); return true; }
  return false;
}

/** A conversation's row, pressed anywhere but its tick. */
export async function row(c, t) {
  const r = t.closest("[data-copen]");
  if (!r || t.matches("input")) return false;
  await c.go("conversations", r.dataset.copen);
  return true;
}

async function saveService(c, f) {
  const s = c.S, r = s.whole?.kind === "service" ? s.whole.record : null, val = n => f.querySelector(`[name="${n}"]`)?.value.trim() ?? "";
  const title = r ? r.title : val("title");
  if (!title) return s.ctx.toast("A service needs a name");
  const key = val("key"), secret = f.querySelector('[name="secret"]').value.trim();
  if (secret && !key) return s.ctx.toast("The key needs a name", { sub: "Agents use it by that name" });
  // 1.80: a service's key goes into the vault, granted to this
  // organization for all its desks (src/vault.rs).
  if (secret) { await raw(c, s.ctx.org ? "/api/vault" : `/api/desks/${s.ctx.desk}/keys`, s.ctx.org ? { name: key, value: secret, label: title, orgs: [s.ctx.org().id] } : { name: key, value: secret }); await s.ctx.reload?.(); }
  const keep = (r?.facts || []).filter(([k]) => !["brings in", "into", "sends", "reached by", "key"].includes(k.toLowerCase()));
  const by = r ? fact(r, "Reached by") : s.snew != null ? KINDS[s.snew][4] : "";
  const facts = [["Brings in", val("brings")], ["Into", val("into")], ["Sends", val("sends")], ["Reached by", by], ["Key", key], ...keep].filter(([, v]) => v);
  const { record } = await c.api("/record", { kind: "service", ...(r ? { slug: r.key.split("/").pop() } : {}), title, state: r ? r.state || "" : "", body: s.whole?.kind === "service" ? s.whole.body : "", facts });
  s.snew = null;
  await c.load();
  await c.go("integrations", record.key);
}

export async function click(c, b) {
  const s = c.S, ds = b.dataset, el = s.el, key = s.whole?.kind === "message" ? s.whole.key : "";
  const talk = async body => { await c.api("/talk", body); s.cedit = s.csay = false; await c.load(); };
  if (ds.ckeep !== undefined) {
    const { record } = await c.api("/talk", { act: "paste", text: el.querySelector("[data-cpaste]").value, from: el.querySelector('[name="cfrom"]').value, channel: el.querySelector('[name="cchan"]').value });
    await c.load(); await c.go("conversations", record.key);
  } else if (ds.csend) {
    const keys = ds.csend === "all" ? [...s.ticks].filter(k => c.recs("message").some(r => r.key === k && r.state === "drafted")) : [key];
    await talk({ act: "send", keys }); s.ticks.clear(); c.draw();
  } else if (ds.cact) {
    const body = { act: ds.cact, key };
    if (ds.cact === "change") body.text = el.querySelector("[data-creply]").value;
    if (ds.cact === "back") body.say = el.querySelector("[data-csay]").value;
    await talk(body);
  } else if (ds.cedit !== undefined) { s.cedit = true; s.csay = false; c.draw(); el.querySelector("[data-creply]")?.focus(); }
  else if (ds.csay !== undefined) { s.csay = true; s.cedit = false; c.draw(); el.querySelector("[data-csay]")?.focus(); }
  else if (ds.cwhy !== undefined) { s.cwhy = !s.cwhy; c.draw(); }
  else if (ds.colder !== undefined) { s.older = !s.older; c.draw(); }
  else if (ds.ccopy !== undefined) {
    try { await navigator.clipboard.writeText(parts(s.whole.body).reply); s.ctx.toast("Copied", { sub: "Press “I sent it myself” once it has gone" }); }
    catch (e) { s.ctx.toast("Could not copy", { sub: e }); }
  } else if (ds.snew !== undefined) { s.snew = ds.snew === "" ? null : Number(ds.snew); await c.go("service"); }
  else if (ds.ssave !== undefined) await saveService(c, b.closest("[data-form]"));
  else if (ds.out) { await c.api("/out", { service: ds.out, level: ds.how }); await c.load(); }
  else if (ds.own) { s.os = ds.own; await c.go("own"); }
  else if (ds.oset) {
    const f = el.querySelector('[data-form="own"]'), n = name => Number(f.querySelector(`[name="${name}"]`).value);
    await c.api("/out", { service: s.os, level: ds.oset === "ask" ? "ask" : "own", trial: ds.oset === "trial", per_day: n("per_day"), back_after: n("back_after"), from_hour: n("from_hour"), to_hour: n("to_hour") });
    await c.load(); await c.go("access");
  } else if (ds.replay) { s.rf = ds.replay; s.rskip = 0; await c.go("replay"); }
  else if (ds.rolder !== undefined) { s.rskip = (s.rskip || 0) + 10; await c.go("replay"); }
  else if (ds.rnewer !== undefined) { s.rskip = Math.max(0, (s.rskip || 0) - 10); await c.go("replay"); }
  else return false;
  return true;
}
