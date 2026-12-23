/* ui/desk/21-routine-sheet.js: a part of desk.js, one module. build.rs joins ui/desk/*.js in name
 * order (src/strip.rs `source`); SNYVI_UI_DIR serves the same join. */
// ---------- a routine's sheet ----------

/* What it does · When · What its file says · Before it runs on its own ·
 * History (2.5, plan 607bac8090 part 7). Over the desk, never in it, so it
 * moves nothing, and beside the rail, so the row it is for stays in sight
 * (U10); Esc closes it. Opened by Enter in the Routines field (the draft's
 * own reply), from a row, from History, and from Accept… on an agent's
 * offer.
 *
 * The reader changes three things here: whether it is on (the switch in
 * its head), its When (one line, 28-routine-when.js), and, for a routine
 * of their own words, the words. Everything else it runs with is its
 * file's to say -- `model`, `effort` and `ask-before` in its head, a check
 * as `gate.sh` beside it -- and is shown, with what snyvi still keeps for
 * it from before the file could say it. 1.53-2.4 edited all of that here:
 * an ask-before editor, Only if, words a time, Try with words, the limits,
 * and a fold for the command's author. Nine controls are three.
 *
 * A draft or an offer: Try once now, Start it (a time first, C3), Cancel
 * -- nothing runs on its own before Start, which allows the file as it is
 * now. A live one: Save once something changed (U12), Run now or Stop,
 * Remove from view. One whose file has a new version runs on as allowed,
 * and says so with what changed: Allow the new version, or Keep the old. */

/** The sheet: `{ id, j, err, at, diff, form, was }`, `at` the part to show
 *  first, `form` what it says while the reader changes it, `was` what it
 *  said as read (Save waits for a change). `{ ended: true }` is the list
 *  of routines that ended. */
let rtOpen = null;

/** Read it again. `fresh` after the sheet's own save: what it says is the
 *  daemon's again. */
async function rtSheetGet(id, at = "", fresh = false) {
  const d = current();
  if (!d) return;
  let j;
  try { j = await ctx.api(`/api/desks/${d.id}/routines/${id}`); }
  catch (e) { rtOpen = { id, j: null, err: ctx.sayErr(e).why, at }; return rtSheet(); }
  // A file changes on disk with no event: what the sheet read is the row's too.
  const i = rts.findIndex(x => x.id === id);
  if (i >= 0 && JSON.stringify(rts[i]) !== JSON.stringify(j.routine)) { rts[i] = j.routine; rail(); }
  const was = rtOpen && rtOpen.id === id ? rtOpen : null;
  rtOpen = { id, j, err: was ? was.err : "", at, diff: was ? was.diff : false,
    form: was && !fresh ? was.form : null, was: was && !fresh ? was.was : null, redraw: fresh };
  rtSheet();
}

/** The sheet from a reply that already holds it: Enter's. */
function rtSheetShow(j) {
  rtOpen = { id: j.routine.id, j, err: "", at: "", diff: false, form: null, was: null, redraw: true };
  rtSheet();
}

function rtClose() {
  document.querySelector(".rt-sheet")?.remove();
  rtOpen = null;
}

/** A run's why, in the sheet's words. */
const RT_WHY = { clock: "at its time", you: "Run now", try: "Try once now", answer: "your answers", card: "a Run card", event: "its watch" };

/** A run's outcome, in one word each (`routine::outcome`): the four a run
 *  can come to, and a tone for the two the reader looks at. */
const RT_CAME = { did: ["did", ""], nothing: ["nothing to do", "quiet"], "needs you": ["needs you", "accent"], failed: ["failed", "warn"] };

/** A while to the minute, as History says it: `2 h 10 min`, `40 min`. */
function rtWhile(s) {
  const h = s / 3600 | 0, m = (s % 3600) / 60 | 0;
  return h ? `${h} h${m ? ` ${m} min` : ""}` : `${Math.max(1, m)} min`;
}

/* Why a run started, said once: a clock's and a try's `woke` already say
 *  it ("at its hour (09:30) · case"), so it stands alone; an answer's woke
 *  is only what came with it. */
function rtWoke(x) {
  const why = RT_WHY[x.why] || x.why;
  if (!x.woke) return why;
  return x.why === "clock" || x.why === "try" ? x.woke : `${why} · ${x.woke}`;
}

/* A run's line: its hour, why, and how late it started; its outcome in one
 * word, with the state behind a failure, the minutes it ran -- without the
 * ones the machine slept through, said apart (#198) -- and how far it moved
 * the five-hour window (R12); then the line it left. A day's runs that
 * found nothing are one line, with how many (R10). */
function rtRuns(j, e) {
  return (j.runs || []).map(x => {
    const [word, tone] = RT_CAME[x.outcome] || [x.state || (x.ended_at ? "" : "running"), ""];
    const why = x.outcome === "failed" && x.state && x.state !== "failed" ? ` · ${x.state}` : "";
    return `<li><span class="rt-when">${e(new Date(x.started_at * 1000).toLocaleString([], { day: "numeric", month: "short", hour: "numeric", minute: "2-digit" }))}</span>` +
      `<span class="rt-why">${e(rtWoke(x))}${x.late_s ? ` · ${rtWhile(x.late_s)} late` : ""}</span>` +
      `<span class="rt-st"><b class="rt-came${tone ? ` ${tone}` : ""}">${e(word)}</b>${e(why)}${x.more ? ` · ${x.more + 1} today` : ""}${x.ended_at && x.started_at && x.ended_at > x.started_at ? ` · ${Math.max(1, (x.ended_at - x.started_at - (x.slept_s || 0)) / 60 | 0)} min` : ""}${x.slept_s ? ` · slept ${rtWhile(x.slept_s)}` : ""}` +
      `${x.five_before >= 0 && x.five_after >= 0 ? ` · window moved ${Math.max(0, Math.round(x.five_after - x.five_before))}%` : ""}</span>` +
      (x.line ? `<span class="rt-line">${e(x.line)}</span>` : x.why === "card" ? `<code class="rt-line">${e(x.what)}</code>` : "") + `</li>`;
  }).join("");
}

/** What it does: the file and where it lives, or the reader's words; and
 *  for a new version, what changed, with the two answers. */
function rtRunsPart(j, e) {
  const r = j.routine, p = j.place;
  if (r.org_id) {
    return `<div class="rt-part"><h4>What it does</h4><p>${e(r.name)}</p>` +
      `<p class="rt-fine">${r.kind === "script" ? "a script of the organization, run by snyvi with no session" : "a routine of the organization: snyvi starts a session here, and it is handed the steps"} · ${e(r.cmd)}</p></div>`;
  }
  if (!r.cmd) {
    const words = rtOpen.form ? rtOpen.form.name : r.name;
    return `<div class="rt-part"><h4>What it does</h4><textarea name="words" rows="2" spellcheck="true" aria-label="Your words, the prompt">${e(words)}</textarea>` +
      `<p class="rt-fine">your words, said to a new Claude in a panel in the back</p></div>`;
  }
  const live = r.state !== "draft" && r.state !== "offer";
  const fresh = live && (r.health === "new" || (r.health === "stopped" && r.file === "changed"));
  // A version passed over: it runs on as allowed, and can still be taken.
  const keptOld = live && !fresh && r.file === "changed"
    ? `<p class="rt-fine">it runs as you allowed it; the file has changed since · <button type="button" class="rt-limline" data-rt="allow">allow the new version</button></p>` : "";
  const file = { ok: "", new: "", reworded: "", changed: "", gone: "the file is gone", two: "two files hold this name: rename one" }[r.file] ?? r.file;
  const whose = p ? { "yours · skill": "one of your skills", "yours · command": "one of your commands", "project · skill": "this project's skill", "project · command": "this project's command" }[p.where] || p.where : "";
  const keys = (j.keys || []).map(k => `<span class="rt-key${k.has ? "" : " no"}">${e(k.name)} ${k.has ? "✓" : "· not on this desk"}</span>`).join("");
  const diff = j.diff
    ? `<button type="button" class="rt-limline" data-rt="diff" aria-expanded="${!!rtOpen.diff}">${rtOpen.diff ? "Fold what changed" : "See what changed"}</button>` +
      (rtOpen.diff ? `<pre class="rt-diff">${j.diff.split("\n").map(l => `<span class="${l.startsWith("+") ? "add" : l.startsWith("-") ? "del" : ""}">${e(l)}</span>`).join("\n")}</pre>` : "")
    : "";
  const version = fresh
    ? `<div class="rt-new"><p><b>It has a new version.</b> ${r.health === "new" ? "It runs on as you allowed it, from the copy snyvi kept." : "It does not run until you allow it."}</p>${diff}` +
      `<p class="rt-newacts"><button type="button" class="rt-fixb pri" data-rt="allow" data-tip="Allow the new version" data-tip-sub="it runs as the file is now, from its next run">Allow the new version</button>` +
      (r.health === "new" ? `<button type="button" class="rt-fixb" data-rt="keep" data-tip="Keep the old one" data-tip-sub="it runs on as you allowed it; this goes until the file changes again">Keep the old one</button>` : "") + `</p></div>`
    : "";
  return `<div class="rt-part"><h4>What it does</h4><p><code>/${e(r.name)}</code>${j.about ? ` · ${e(j.about)}` : ""}</p>` +
    `<p class="rt-fine" data-tip="${e(p ? p.file : r.path)}">${whose ? `${e(whose)} · ` : ""}${e(p ? p.file : r.path)}${file ? ` · ${e(file)}` : ""}</p>${version}${keptOld}` +
    (keys ? `<p class="rt-keys">${keys}</p>` : "") + `</div>`;
}

/** What its file says it runs with, shown and never edited here: the model
 *  and effort in its head, what it asks the reader before, its check, its
 *  scripts, and the one rule every routine stops by. What snyvi still keeps
 *  for it from before 2.5 is marked, until the file says it. */
function rtFilePart(j, e) {
  const r = j.routine;
  if (!r.cmd || r.org_id) return "";
  const head = j.head || {}, kept = j.kept || {};
  const row = (k, v, tip = "") => `<div class="rt-fk">${k}</div><div class="rt-fv"${tip ? ` data-tip="${e(tip)}"` : ""}>${v}</div>`;
  const keptMark = `<span class="rt-kept" data-tip="Kept by snyvi" data-tip-sub="set here before 2.5; write it in the file's head and it is the file's">kept by snyvi</span>`;
  const pick = (a, b) => a ? e(a) : b ? `${e(b)} ${keptMark}` : `<span class="rt-fine">the default</span>`;
  const asks = (j.catches || []).map(c => `<li><code>${e(c.pattern)}</code>${c.kept ? ` ${keptMark}` : ""}${c.lines.length ? `<span class="rt-fine"> · line${c.lines.length > 1 ? "s" : ""} ${c.lines.join(" ")}</span>` : ""}</li>`).join("");
  const sug = (j.suggested || []).map(x => `<code data-tip="${e(x.why)}" data-tip-sub="the file runs this; add it to ask-before in its head to be asked first">${e(x.pattern)}</code>`).join(" ");
  const sc = j.scripts && j.scripts.folder ? j.scripts : null;
  const files = sc && sc.files && sc.files.length ? `${e(sc.files.slice(0, 5).join(" "))}${sc.files.length > 5 ? ` +${sc.files.length - 5}` : ""}` : "none";
  return `<div class="rt-part"><h4>What its file says</h4><div class="rt-facts">` +
    row("model", pick(head.model, kept.model)) + row("effort", pick(head.effort, kept.effort)) +
    row("asks you before", asks ? `<ul class="rt-caught">${asks}</ul>` : `<span class="rt-fine">nothing: it does every step itself</span>`, "When it gets there it stops and gives you the command on a card, with Run") +
    (sug ? row("it also runs", `${sug}`) : "") +
    row("check", j.check ? `<code>gate.sh</code><span class="rt-fine"> · asked before each timed run: exit 0 runs, 1 is nothing to do</span>` : `<span class="rt-fine">none: every time starts a session</span>`) +
    (sc ? row("scripts", `<span data-tip="${e(sc.folder)}" data-tip-sub="called by name in a run; a change in them is a new version">${files}</span>`) : "") +
    row("stops", `<span class="rt-fine">after ${j.minutes || 25} min · waits when your five-hour window is ${j.five_hour || 80}% used</span>`) +
    `</div><p class="rt-fine">Said in the file's head (<code>model</code>, <code>effort</code>, <code>ask-before</code>) and by a <code>gate.sh</code> beside it. Ask an agent to change it; a change is a new version for you to allow.</p></div>`;
}

/** Before it runs on its own: what would stop a run, each with its fix as
 *  a button or words; what is fine in one quiet line under them. */
function rtReadyPart(j, e) {
  const all = (j.ready || []).filter(x => !x.author);
  if (!all.length || j.routine.org_id) return "";
  const line = x => {
    const fix = !x.fix ? "" : typeof x.fix === "string" ? ` <span class="rt-fix">· ${e(x.fix)}</span>` : `<button type="button" class="rt-fixb" data-rt="${e(x.fix.act)}">${e(x.fix.label)}</button>`;
    return `<li class="no"><span class="rt-mark" aria-hidden="true">!</span><span>${e(x.says)}${fix}</span></li>`;
  };
  const no = all.filter(x => !x.ok).map(line).join("");
  const ok = all.filter(x => x.ok).map(x => e(x.says));
  return `<div class="rt-part"><h4>Before it runs on its own</h4>${no ? `<ul class="rt-ready">${no}</ul>` : `<p class="rt-fine">Nothing stops it.</p>`}` +
    (ok.length ? `<p class="rt-fine">✓ ${ok.join(" · ")}</p>` : "") + `</div>`;
}

/** The acts, by state. Pause and Resume are the head's switch. */
function rtActs(j, e) {
  const r = j.routine, running = !!r.running_since;
  // Try once, then start: until a try has run, Try is the main button
  // and Start the second (R7); after one, Start is.
  const tried = (j.runs || []).length > 0;
  const stop = `${r.pane ? `<button type="button" data-rt="panel">Show the panel</button>` : ""}<button type="button" data-rt="stop" data-tip="Stop" data-tip-sub="ends the run under way, as its minutes would">Stop</button>`;
  if (r.org_id) return `<div class="rt-acts">${running ? stop : `<button type="button" class="pri" data-rt="run">Run now</button>`}<button type="button" data-rt="close">Close</button></div>`;
  if (r.state === "draft" || r.state === "offer") {
    const start = `<button type="button"${tried ? ` class="pri"` : ""} data-rt="start" data-tip="Start it" data-tip-sub="from its next time it runs on its own, as the file is now">Start it</button>`;
    return `<div class="rt-acts">${running ? stop : `<button type="button"${tried ? "" : ` class="pri"`} data-rt="try" data-tip="Try once now" data-tip-sub="one run in a panel in the back, while you watch; its questions come to On you">${tried ? "Try again" : "Try once now"}</button>`}` +
      start + `<button type="button" data-rt="cancel">${r.state === "offer" ? "Not this one" : "Cancel"}</button></div>`;
  }
  return `<div class="rt-acts"><button type="button" class="pri" data-rt="save" disabled data-tip="Save" data-tip-sub="once something here changed">Save</button>` +
    (running ? stop : `<button type="button" data-rt="run">Run now</button>`) +
    `<button type="button" data-rt="cancel" data-tip="Remove from view" data-tip-sub="it stops and leaves the rail; nothing is deleted">Remove from view</button><button type="button" data-rt="close">Close</button></div>`;
}

/** Its state, as the head says it (U7). */
function rtHeadSays(r, e) {
  const n = r.runs ? ` · ran ${r.runs} time${r.runs === 1 ? "" : "s"}` : "";
  const now = Date.now() / 1000;
  const next = r.next_at || r.due_at ? `next ${rtNextAt(r.next_at || r.due_at)}` : "";
  const says = r.state === "offer" ? `offered by ${r.suggested_by} · nothing runs until you start it`
    : r.state === "draft" ? (r.running_since ? "draft · trying now" : !r.every ? "draft · when?" : "draft · try it once, then start it")
    : r.running_since ? `running ${Math.max(1, (now - r.running_since - (r.slept_s || 0)) / 60 | 0)} min`
    : r.paused_at ? "off"
    : ["on", next].filter(Boolean).join(" · ");
  return e(says + (r.state === "draft" || r.state === "offer" ? "" : n));
}

/** The head's switch, on a routine that was started: on, or off (paused).
 *  It is the size it is whichever way it stands, so a press moves nothing. */
function rtSwitch(r) {
  if (r.state === "draft" || r.state === "offer" || r.org_id) return "";
  const on = !r.paused_at;
  return `<button type="button" class="rt-sw${on ? " on" : ""}" role="switch" aria-checked="${on}" data-rt="${on ? "pause" : "resume"}" aria-label="It runs on its own" data-tip="${on ? "On" : "Off"}" data-tip-sub="${on ? "it runs at its times; press to pause it" : "paused: its times pass by; press to resume"}"><span aria-hidden="true"></span></button>`;
}

/** The routines of this desk that ended, newest first, each with Again. */
function rtEndedSheet(el, e) {
  const rows = rtsEnded.map(r => `<li><span class="rt-when">${e(new Date(r.ended_at * 1000).toLocaleDateString([], { day: "numeric", month: "short" }))}</span>` +
    `<span class="rt-why">${e(r.cmd ? `/${r.name}` : r.name)}</span><span class="rt-st"><button type="button" class="rt-fixb" data-rt="again" data-r="${r.id}" data-tip="Again" data-tip-sub="it is on the rail again, and runs from its next time">Again</button></span>` +
    (r.last_line ? `<span class="rt-line">${e(r.last_line)}</span>` : "") + `</li>`).join("");
  el.dataset.r = "ended";
  el.innerHTML = `<header class="rt-head"><b>Ended</b><span class="rt-fine">their job is over · nothing is deleted</span><button type="button" class="rt-x" data-rt="close" aria-label="Close">✕</button></header>` +
    `<div class="rt-part rt-runs">${rows ? `<ul>${rows}</ul>` : `<p class="rt-fine">None.</p>`}</div>` +
    `<p class="rt-err" role="alert"${rtOpen.err ? "" : " hidden"}>${e(rtOpen.err || "")}</p>`;
}

function rtSheet() {
  rtStyle();
  let el = document.querySelector(".rt-sheet");
  if (!rtOpen) { el?.remove(); return; }
  const e = ctx.esc, j = rtOpen.j;
  if (!el) {
    el = document.createElement("section");
    el.className = "rt-sheet";
    el.setAttribute("role", "dialog");
    el.setAttribute("aria-label", "Routine");
    document.body.append(el);
    el.addEventListener("click", rtSheetClick);
    el.addEventListener("keydown", ev => { ev.stopPropagation(); if (ev.key === "Escape") rtClose(); });
    for (const k of ["input", "change"]) el.addEventListener(k, ev => { if (!rtOpen || !rtOpen.j) return; if (ev.target.name === "when") rtWhenRead(el); rtStartDraw(el); rtDirtyDraw(el); });
  }
  rtBeside(el);
  if (rtOpen.ended) return rtEndedSheet(el, e);
  // A read from outside (the clock redraws the rail often) keeps what is
  // being typed or was changed: only the head, the acts and History are
  // the daemon's to say again.
  if (el.dataset.r === String(rtOpen.id) && !rtOpen.redraw && j && (rtTyping(el) || rtDirty(el))) return rtSheetPatch(el, j, e);
  // Drawn from the daemon's read: that is what a change is measured from.
  if (!rtOpen.redraw) { rtOpen.form = null; rtOpen.was = null; }
  rtOpen.redraw = false;
  el.dataset.r = String(rtOpen.id);
  if (!j) { el.innerHTML = `<p class="rt-err" role="alert">${e(rtOpen.err || "Could not read it")}</p><div class="rt-acts"><button type="button" data-rt="close">Close</button></div>`; return; }
  const f = rtOpen.form, r = j.routine;
  const runs = rtRuns(j, e);
  el.innerHTML = `<header class="rt-head"><b>${e(r.cmd && !r.org_id ? `/${r.name}` : f ? f.name : r.name)}</b><span class="rt-fine">${rtHeadSays(r, e)}</span>${rtSwitch(r)}<button type="button" class="rt-x" data-rt="close" aria-label="Close">✕</button></header>` +
    rtRunsPart(j, e) + rtWhenPart(j, e) + rtFilePart(j, e) + rtReadyPart(j, e) +
    `<p class="rt-err" role="alert"${rtOpen.err ? "" : " hidden"}>${e(rtOpen.err || "")}</p>` +
    rtActs(j, e) +
    `<div class="rt-part rt-runs"><h4>History</h4>${runs ? `<ul>${runs}</ul>` : `<p class="rt-fine">Nothing yet.</p>`}</div>`;
  el.dataset.running = String(!!r.running_since);
  if (!rtOpen.was) rtOpen.was = JSON.stringify(rtSheetBody(el, r));
  if (f) rtWhenRead(el);
  rtStartDraw(el); rtDirtyDraw(el);
  if (rtOpen.at === "runs") el.querySelector(".rt-runs")?.scrollIntoView({ block: "nearest" });
  // The focus goes to its ✕, not a field: an accent ring on a field no one
  // has touched read as an error (R8). Esc still closes it. A redraw of the
  // sheet's own leaves it where its click put it.
  else if (!f) el.querySelector(".rt-x")?.focus({ preventScroll: true });
}

/* The reader is in a field of the sheet. Its ✕ has the focus from the
 *  moment it opens, and a button held is no reason to keep a stale body. */
function rtTyping(el) {
  const a = document.activeElement;
  return !!a && el.contains(a) && a.matches("input, select, textarea");
}

/** The head, the acts while the focus is not in them, and History, said
 *  again from a new read, with nothing typed lost. */
function rtSheetPatch(el, j, e) {
  const head = el.querySelector(".rt-head .rt-fine");
  if (head) head.innerHTML = rtHeadSays(j.routine, e);
  const runs = el.querySelector(".rt-runs"), list = rtRuns(j, e);
  if (runs) runs.innerHTML = `<h4>History</h4>${list ? `<ul>${list}</ul>` : `<p class="rt-fine">Nothing yet.</p>`}`;
  const acts = el.querySelector(".rt-acts"), on = String(!!j.routine.running_since);
  if (acts && el.dataset.running !== on && !acts.contains(document.activeElement)) {
    acts.outerHTML = rtActs(j, e); el.dataset.running = on;
    rtStartDraw(el); rtDirtyDraw(el);
  }
}

/** Whether the sheet says something other than it did as read. */
const rtDirty = el => !!(rtOpen && rtOpen.j && rtOpen.was) && JSON.stringify(rtSheetBody(el, rtOpen.j.routine)) !== rtOpen.was;
/** Save, only once something changed (U12). */
function rtDirtyDraw(el) {
  const b = el.querySelector("[data-rt=save]");
  if (b) b.disabled = !rtDirty(el);
}
/** Start, only with a time (C3), said on the button. */
function rtStartDraw(el) {
  const b = el.querySelector("[data-rt=start]");
  if (!b || !rtOpen || !rtOpen.j) return;
  const ok = rtHasWhen(el);
  b.disabled = !ok;
  b.dataset.tipSub = ok ? "from its next time it runs on its own, as the file is now" : "say a when first: a time";
}

/** Beside the rail when it is open, so the row it is for stays in sight
 *  (U10); over it when the window has no room for both. */
function rtBeside(el) {
  const t = ctx.tocEl, at = t && t.offsetParent ? t.getBoundingClientRect() : null;
  const right = at && at.width && at.left - 16 - 480 >= 16 ? innerWidth - at.left + 16 : 16;
  el.style.right = `${right}px`;
}

/** What the sheet says now, as Save sends it: its line and its When. */
function rtSheetBody(el, r) {
  const v = n => el.querySelector(`[name=${n}]`)?.value ?? "";
  return { name: r.cmd ? r.name : v("words").trim() || r.name, when: v("when").trim() };
}

async function rtSheetClick(ev) {
  const b = ev.target.closest("[data-rt]");
  if (!b || !rtOpen) return;
  const d = current(), el = document.querySelector(".rt-sheet"), id = rtOpen.id, w = b.dataset.rt;
  if (w === "close") return rtClose();
  if (!d) return;
  // One that ended, started again: it is on the rail, and the list is read.
  if (w === "again") {
    b.disabled = true;
    try { await ctx.api(`/api/desks/${d.id}/routines/${+b.dataset.r}/again`, {}); rtOpen.err = ""; }
    catch (e) { rtOpen.err = ctx.sayErr(e).why; }
    await routinesGet(d.id);
    if (rtOpen && rtOpen.ended) { if (rtsEnded.length || rtOpen.err) rtSheet(); else rtClose(); }
    return;
  }
  if (!rtOpen.j) return;
  // A redraw of the sheet's own keeps what it says.
  const again = () => { if (!rtOpen.form) rtOpen.form = rtSheetBody(el, rtOpen.j.routine); rtOpen.redraw = true; rtSheet(); };
  if (rtWhenClick(w, b, el)) return;
  if (w === "diff") { rtOpen.diff = !rtOpen.diff; return again(); }
  const r = rtOpen.j.routine, base = `/api/desks/${d.id}/routines/${id}`;
  if (w === "panel") { rtClose(); return drawer(r.pane); }
  if (w === "cancel") { rtClose(); return rtRemove(d, r, { a: "rt-x", r: String(id) }); }
  b.disabled = true;
  try {
    if (w === "login") { await ctx.api("/api/start-at-login", {}); }
    // A draft's Try and Start keep what the sheet says first.
    else if (w === "try" || w === "start") {
      await ctx.api(base, rtSheetBody(el, r));
      await ctx.api(`${base}/${w}`, {});
      if (w === "start") { rtClose(); rtSaidStarted(id); routinesGet(d.id); return; }
    }
    else if (["run", "stop", "pause", "resume", "allow", "keep"].includes(w)) await ctx.api(`${base}/${w}`, {});
    else if (w === "save") { await ctx.api(base, rtSheetBody(el, r)); rtClose(); routinesGet(d.id); return; }
    rtOpen.err = "";
    rtSheetGet(id, rtOpen.at, w === "try" || w === "allow" || w === "keep");
  } catch (e) {
    rtOpen.err = ctx.sayErr(e).why;
    const no = el.querySelector(".rt-err");
    if (no) { no.textContent = rtOpen.err; no.hidden = false; }
    b.disabled = false; rtStartDraw(el); rtDirtyDraw(el);
  }
  routinesGet(d.id);
}

// The When's own rules (`28-routine-when.js`) join these in `rtStyle`, at
// use: that part loads after this one, so naming it here would throw.
const RT_SHEET_CSS = `
.rt-sheet { position: fixed; z-index: var(--z-pop, 30); top: 56px; right: 16px; width: min(480px, calc(100vw - 32px)); max-height: calc(100vh - 80px); overflow: auto;
  background: var(--bg-raise); color: var(--fg); border: 1px solid var(--rule); border-radius: var(--r-md); box-shadow: var(--shadow-3, var(--shadow)); padding: 12px 14px; font-size: 13px; }
.rt-head { display: flex; align-items: baseline; gap: 10px; margin-bottom: 6px; }
.rt-head b { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; min-width: 0; }
.rt-head .rt-fine { margin-right: auto; }
.rt-x { background: none; border: 0; color: var(--fg-3); cursor: pointer; font: inherit; }
.rt-fine { color: var(--fg-3); font-size: 11px; margin: 2px 0 0; }
.rt-part { margin: 10px 0 0; }
.rt-part h4 { margin: 0 0 4px; font-size: 11px; font-weight: 600; color: var(--fg-2); }
.rt-part p { margin: 0; }
.rt-part textarea { width: 100%; box-sizing: border-box; font: inherit; font-family: var(--pn-font, monospace); font-size: 12px; color: var(--fg); background: var(--bg); border: 1px solid var(--rule); border-radius: var(--r-xs); padding: 4px 6px; }
.rt-part textarea[name=words] { font-family: inherit; }
.rt-part textarea::placeholder { font-family: var(--sans); }
.rt-part textarea { resize: vertical; min-height: 40px; }
.rt-limline { background: none; border: 0; padding: 0; color: var(--fg-2); cursor: pointer; font: inherit; font-size: 11px; text-align: left; text-decoration: underline dotted; }
.rt-keys { display: flex; flex-wrap: wrap; gap: 4px 10px; margin-top: 4px; font-size: 11px; }
.rt-key.no { color: var(--warn); }
.rt-caught { list-style: none; margin: 0; padding: 0; display: grid; gap: 2px; }
.rt-facts { display: grid; grid-template-columns: auto minmax(0, 1fr); gap: 3px 12px; font-size: 12px; align-items: baseline; }
.rt-fk { color: var(--fg-3); font-size: 11px; white-space: nowrap; }
.rt-fv { min-width: 0; overflow-wrap: anywhere; }
.rt-fv code, .rt-part p code { font-family: var(--pn-font, monospace); font-size: 11px; }
.rt-kept { font-size: 11px; color: var(--warn); border: 1px solid color-mix(in srgb, var(--warn) 40%, transparent); border-radius: var(--r-pill); padding: 0 5px; white-space: nowrap; }
.rt-new { margin-top: 6px; padding: 6px 8px; border: 1px solid color-mix(in srgb, var(--accent) 45%, var(--rule)); border-radius: var(--r-xs); background: color-mix(in srgb, var(--accent) 6%, transparent); }
.rt-newacts { display: flex; flex-wrap: wrap; gap: 6px; margin-top: 6px !important; }
.rt-newacts .rt-fixb { margin-left: 0; padding: 2px 10px; font-size: 12px; }
.rt-fixb.pri { background: var(--accent); border-color: var(--accent); color: var(--bg); }
.rt-sw { flex: none; align-self: center; width: 30px; height: 16px; padding: 0; border-radius: var(--r-pill); border: 1px solid var(--rule); background: var(--bg); cursor: pointer; position: relative; }
.rt-sw span { position: absolute; top: 2px; left: 2px; width: 10px; height: 10px; border-radius: 50%; background: var(--fg-3); transition: transform .12s; }
.rt-sw.on { background: var(--accent); border-color: var(--accent); }
.rt-sw.on span { background: var(--bg); transform: translateX(14px); }
@media (prefers-reduced-motion: reduce) { .rt-sw span { transition: none; } }
.rt-came { font-weight: 500; color: var(--fg); }
.rt-came.quiet { color: var(--fg-3); font-weight: 400; }
.rt-came.accent { color: var(--accent-d); }
.rt-came.warn { color: var(--warn); }
.rt-ready { list-style: none; margin: 0; padding: 0; display: grid; gap: 3px; font-size: 12px; }
.rt-ready li { display: grid; grid-template-columns: 14px 1fr; gap: 0 4px; }
.rt-ready li.ok { color: var(--fg-3); }
.rt-ready li.no .rt-mark { color: var(--warn); font-weight: 600; }
.rt-fix { color: var(--fg-2); }
.rt-fixb { margin-left: 6px; font: inherit; font-size: 11px; padding: 0 8px; border-radius: var(--r-pill); border: 1px solid var(--rule); background: none; color: var(--fg); cursor: pointer; }
.rt-diff { margin: 4px 0 0; padding: 6px; max-height: 220px; overflow: auto; font-family: var(--pn-font, monospace); font-size: 11px; background: var(--bg); border: 1px solid var(--rule); border-radius: var(--r-xs); white-space: pre-wrap; }
.rt-diff .add { color: var(--ok, var(--accent-d)); }
.rt-diff .del { color: var(--danger); }
.rt-whens { display: flex; flex-wrap: wrap; gap: 4px 6px; margin-top: 4px; align-items: baseline; }
.rt-when-b { font: inherit; font-size: 11px; padding: 0 7px; border-radius: var(--r-pill); border: 1px solid var(--rule); background: none; color: var(--fg-2); cursor: pointer; }
.rt-when-b:hover { border-color: var(--fg-3); color: var(--fg); }
.rt-acts { display: flex; flex-wrap: wrap; gap: 6px 8px; margin-top: 12px; }
.rt-acts button { font: inherit; padding: 3px 10px; border-radius: var(--r-pill); border: 1px solid var(--rule); background: none; color: var(--fg); cursor: pointer; }
.rt-acts button:disabled { opacity: .5; cursor: default; }
.rt-acts .pri { background: var(--accent); border-color: var(--accent); color: var(--bg); }
.rt-err { color: var(--warn); margin: 8px 0 0; }
.rt-runs ul { list-style: none; margin: 0; padding: 0; display: grid; gap: 4px; }
.rt-runs li { display: grid; grid-template-columns: auto minmax(0, auto) 1fr; gap: 0 8px; font-size: 11px; color: var(--fg-2); }
.rt-runs .rt-why { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
.rt-runs .rt-line { grid-column: 1 / -1; color: var(--fg-3); overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
`;
