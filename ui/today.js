/* ui/today.js: Today, the screen the window opens on (plan bc3cece875,
 * wireframe wf-today). On the kit (ui/kit.js).
 *
 * It answers two questions, in this order: what needs me, and where was I.
 * Until 2.0 two pages each answered half: Home (every desk, On you, Claude)
 * and an organization's Today (its records, its proposals), and the window
 * opened on one or the other. This is the one page. For an organization it
 * is narrowed to that organization's desks, and the organization's own
 * shelves follow in the slot under it (ui/org.js draws there).
 *
 * The Stage: a note bar (a line on any desk's list without opening it),
 * after a crash or a stop the offer to bring the conversations back, Needs
 * you (On you's own rows, a friend's lines and an agent's offers, answered
 * where they stand; the rows and their buttons are corner.js's), Your week
 * (Sunday evening to Tuesday morning only: what shipped, and the three lines
 * for the week ahead), Where you left off (a row a desk, with its next step),
 * Parked and Shipped, not told, both folded.
 * The Side: the agents working now, what is left of Claude's quota, and
 * This week -- the log, day by day and desk by desk, and the week as a
 * document on a button. Since 2.0 these are all Today's: the Home of 1.x
 * (ui/home.js) is gone, and its friends are a section of Settings
 * (ui/friends.js).
 *
 * One read (`GET /api/home`), held in a store, drawn from it; asked for
 * again, a moment later, when the daemon says something it shows moved.
 *
 * 2.1 (plan 356e300854): Today made calm. The head says the day and how
 * much is new, and the note bar opens from "+ Note" over the page, since a
 * note is the rarest thing done here and it held the top line. Needs you is
 * corner.js `todayHtml`: one row, one button, counts that add up, and what
 * is older than a day folded. The rows take keys -- j and k, Space peeps,
 * Enter does the step, l is Later, W walks the fold -- and anything they
 * name opens in a Peep (ui/peep.js) without leaving the page. The Side is
 * quiet: the quota in grey until a fifth is left, and This week a line a
 * desk a day, its lines a click away in a Peep. */
let K = null, cx = null, st = null, top = null, slot = null, tail = null, sideEl = null, oyEl = null, off = [], timer = 0, corner = null, shown = true, orgN = null;
/** What the page holds between reads: the bar's desk, line and last word;
 *  Restore's Choose… list; the log's open days; Your week's draft. */
const ui = { nb: false, to: 0, text: "", said: null, rsSaid: "", picks: null, skip: new Set(), allDays: false, wk: null, wkSaid: "", sent: "" };
const DAY = 86400, DAYS_FIRST = 3;
const startOfDay = t => { const d = new Date(t * 1000); return new Date(d.getFullYear(), d.getMonth(), d.getDate()).getTime() / 1000; };
const clock = t => new Date(t * 1000).toLocaleTimeString(undefined, { hour: "2-digit", minute: "2-digit" });
function dayName(t) {
  const n = Math.round((startOfDay(Date.now() / 1000) - startOfDay(t)) / DAY);
  if (n <= 0) return "Today";
  if (n === 1) return "Yesterday";
  const d = new Date(t * 1000);
  return n < 7 ? d.toLocaleDateString(undefined, { weekday: "long" }) : d.toLocaleDateString(undefined, { weekday: "short", day: "numeric", month: "short" });
}
function group(xs, key) {
  const m = new Map();
  for (const x of xs) { const k = key(x); if (!m.has(k)) m.set(k, []); m.get(k).push(x); }
  return m;
}

const need = p => p.blocked || p.agent === "needs_you", work = p => p.agent === "working";
const mine = j => { const ids = cx.scope(); return (j.desks || []).filter(d => !ids || ids.includes(d.id)); };
const stepOf = d => d.left_off ? d.left_off.text : d.goal || (d.panes.length ? "Nothing left off" : "No panels yet");
function word(d) {
  const n = d.panes.filter(need).length, w = d.panes.filter(work).length;
  return n ? `${n} ${n === 1 ? "asks" : "ask"} you` : w ? `${w} working` : "";
}
const when = d => { const at = d.left_off ? d.left_off.at : d.touched; return at ? cx.rel(at) : ""; };

function deskRows(ds) {
  const { row, html } = K;
  return ds.map(d => row({ title: d.name, sub: stepOf(d), mark: d.panes.some(need), tab: true, attrs: { k: d.id },
    end: html`${word(d) ? html`<span class="td-w ${d.panes.some(need) ? "need" : ""}">${word(d)}</span>` : K.nothing}${when(d)}` }));
}

/** What is left of one quota window, as Home said it. */
function left(l) {
  if (!l) return null;
  if (l.resets_at <= Date.now() / 1000) return { left: 100, text: "full" };
  const n = Math.round(100 - Math.max(0, Math.min(100, l.used)));
  return { left: n, hot: n <= 20, text: `${n}% left · resets ${new Date(l.resets_at * 1000).toLocaleTimeString([], { hour: "numeric", minute: "2-digit" })}` };
}

function drawSide(j) {
  const { html, render, section, row, empty, nothing } = K;
  if (!shown || !j) { render(nothing, sideEl); return; }
  // The page's own redraw of the Side (its contents list) may have taken it.
  if (!sideEl.isConnected) { cx.side.replaceChildren(sideEl); cx.rail.classList.remove("empty"); }
  const ps = mine(j).flatMap(d => d.panes.filter(work).map(p => ({ d, p })));
  const qs = (j.quotas && j.quotas.length ? j.quotas : j.quota ? [j.quota] : []).filter(q => q.five_hour || q.seven_day);
  // One line a window, in grey until a fifth is left; when it resets is
  // the bar's tip. It was two lines, the accent's red at half left.
  const bar = (name, l) => { const w = left(l); return w ? html`<div class="td-q" data-tip=${`${name}: ${w.text}`}><span>${name}</span><div class="td-bar ${w.hot ? "hot" : ""}"><i style="width:${w.left}%"></i></div><small>${w.left}%</small></div>` : nothing; };
  render(html`<div class="td-side" @click=${go}>
    ${section("Working", { count: ps.length || undefined })}
    ${ps.length ? ps.map(({ d, p }) => row({ title: (p.title || "").trim() || "working", sub: `${d.name} · ${p.name || `panel ${p.slot}`}`, end: p.agent_since ? cx.rel(p.agent_since) : "", tab: true, attrs: { k: d.id } }))
      : empty("No agent is working.")}
    ${section("Claude")}
    ${qs.length ? qs.map(q => html`${qs.length > 1 ? html`<p class="td-acct">${q.label || "your login"}</p>` : nothing}${bar("5 hours", q.five_hour)}${bar("7 days", q.seven_day)}`)
      : empty("The quota shows here once a Claude in a panel has answered.")}
    ${weekSide(j)}
  </div>`, sideEl);
}

function draw() {
  if (!st) return;
  const s = st.state, j = s.j, { html, render, section, empty, button, nothing } = K;
  drawSide(j);
  if (!shown) return;
  const date = new Date().toLocaleDateString(undefined, { weekday: "long", day: "numeric", month: "long" });
  if (s.off && !j) { render(html`<p class="td-date">${date}</p>${empty("Could not reach snyvi", button("Retry", { on: load }))}`, top); return; }
  if (!j) { render(html`<p class="td-date">${date}</p>${empty("Loading…")}`, top); return; }
  if (!j.desks) { render(html`<p class="td-date">${date}</p>${empty(html`Desks are in the snyvi window; a browser tab cannot see them. What your agents sent is in <a href="/inbox" data-nav="inbox">the Inbox</a>.`)}`, top); return; }
  if (!j.desks.length) {
    render(html`<div class="td-ask"><h2>What are you working on?</h2><p>A desk is one project: its folder, its agents, and what they write.</p>
      <button type="button" class="k-btn primary" data-w="pick">Choose its folder…</button></div>`, top);
    return;
  }
  const ds = mine(j), live = ds.filter(d => !d.parked).sort((a, b) => (b.touched || 0) - (a.touched || 0)), parked = ds.filter(d => d.parked);
  const untold = (j.threads || []).filter(t => t.stage === "shipped" && !t.told_at && !t.removed_at && ds.some(d => d.id === t.desk_id));
  const org = !!cx.scope(), o = corner && corner.onyou(), fr = corner ? corner.offerCount?.() || 0 : 0;
  // A friend's lines and an agent's offers are On you's too: the tray has
  // them under its shelves, and so does this.
  const offers = corner ? corner.offersHtml() : "";
  const rows = (o ? corner.todayHtml() : "") + (offers ? `<ul class="cn-list">${offers}</ul>` : "") + (corner ? corner.linesHtml() : "");
  if (oyEl.dataset.h !== rows) {
    const at = oyEl.contains(document.activeElement) ? document.activeElement.closest("[data-oy]")?.dataset.oy : "";
    oyEl.innerHTML = rows; oyEl.dataset.h = rows;
    // The row the keys were on keeps them across a redraw.
    if (at) oyEl.querySelector(`[data-oy="${window.CSS.escape(at)}"]`)?.focus({ preventScroll: true });
  }
  const any = fr || (o && (o.left || o.todo || (o.news || []).length || o.older || (o.rows || []).length));
  const fresh = corner?.tdKeys ? corner.tdKeys().fresh.length : 0, busy = ds.reduce((n, d) => n + d.panes.filter(work).length, 0);
  const sum = [o ? (fresh ? `${fresh} since yesterday` : "nothing new since yesterday") : "", busy ? `${busy} ${busy === 1 ? "agent" : "agents"} working` : ""].filter(Boolean).join(" · ");
  render(html`<div class="td-head"><h1 class="td-date">${date}</h1><span class="td-sum">${sum}</span><span class="k-gap"></span>
      ${noteBar(live.length ? live : ds)}</div>
    ${restore(j)}
    <div class="td-ny" @keydown=${rowKey} @click=${rowClick}>${any ? oyEl : empty(!o || (org && orgN == null) ? "Loading…" : orgN ? `${orgN} ${orgN === 1 ? "thing waits" : "things wait"} for you, just below.` : "Nothing needs you.")}</div>`, top);
  // 2.2: under an organization its shelves come next (the slot), and the
  // week and the desks after them, so what waits is never below the fold.
  render(html`${yourWeek(j)}
    ${section("Where you left off", { count: live.length })}
    <div class="td-list" @click=${go} @keydown=${e => { if (e.key === "Enter") go(e); else if (e.key === " " && e.target.matches(".k-row[data-k]")) { e.preventDefault(); cx.peep?.({ kind: "desk", v: +e.target.dataset.k }, e.target); } }}>${live.length ? deskRows(live) : empty(parked.length ? "Every desk is parked." : "No desk here yet.")}</div>
    ${parked.length ? html`<details class="td-fold"><summary>Parked · ${parked.length}</summary><div class="td-list" @click=${go}>${deskRows(parked)}</div></details>` : nothing}
    ${untold.length ? html`<details class="td-fold"><summary>Shipped, not told · ${untold.length}</summary>
      ${untold.map(t => K.row({ title: t.name, sub: (j.desks.find(d => d.id === t.desk_id) || {}).name || "", end: t.shipped_at ? cx.rel(t.shipped_at) : "", tab: true, attrs: { k: t.desk_id } }))}</details>` : nothing}`, tail);
}

/* ---------- the note bar ----------
 * A line on any desk's list, without opening the desk: the desk in a
 * select, the line in a field, Enter adds it. What was added is said in
 * the bar with an Undo, which takes the line off its desk (the ✕'s way, so
 * nothing is deleted) and puts it back in the field. 1.x's bar also took
 * pictures and a "#desk" in the line; a desk's Notes tab has both. */
function noteBar(ds) {
  const { html, nothing } = K;
  if (!ds.length || !cx.post) return nothing;
  const to = ds.find(d => d.id === ui.to) || ds[0], said = ui.said;
  const btn = html`<button type="button" class="k-btn td-nb-b" aria-expanded=${ui.nb ? "true" : "false"} data-tip="A note on a desk" data-tip-sub="without opening it" @click=${() => { ui.nb ? nbClose() : nbOpen(); }}>+ Note <kbd>a</kbd></button>`;
  // The button sits in the same box open or shut, so opening moves nothing.
  if (!ui.nb) return html`<div class="td-nbw">${btn}</div>`;
  return html`<div class="td-nbw">${btn}<div class="td-nb" @keydown=${e => { if (e.key === "Escape") { e.preventDefault(); e.stopPropagation(); nbClose(true); } }}>
    <select class="td-nb-to" aria-label="The desk the note goes on" @change=${e => { ui.to = +e.target.value; draw(); }}>
      ${ds.map(d => html`<option value=${d.id} ?selected=${d.id === to.id}>${d.name}</option>`)}</select>
    <input class="td-nb-t" data-key="a" placeholder=${`A note for ${to.name}`} aria-label=${`A new note on ${to.name}`} .value=${ui.text} maxlength="200" spellcheck="false" autocomplete="off"
      @input=${e => { ui.text = e.target.value; if (ui.said?.err) { ui.said = null; draw(); } }}
      @keydown=${e => { if (e.key === "Enter" && !e.isComposing) { e.preventDefault(); addNote(to); } }}>
    ${said ? html`<span class="td-nb-s ${said.err ? "err" : ""}" role="status">${said.err || `Added to ${said.name}`}${said.id ? html` · <button type="button" class="k-btn quiet" @click=${undoNote}>Undo</button>` : nothing}</span>` : nothing}
  </div></div>`;
}
/** The bar over the page, under its button: nothing under it moves. A
 *  press outside it, or Esc, puts it away; what was typed stays for next
 *  time. */
function nbOpen() {
  ui.nb = true; draw();
  top?.querySelector(".td-nb-t")?.focus({ preventScroll: true });
  setTimeout(() => document.addEventListener("pointerdown", nbOut, true));
}
function nbClose(back = false) {
  ui.nb = false; ui.said = ui.said?.err ? null : ui.said;
  document.removeEventListener("pointerdown", nbOut, true);
  draw();
  if (back) top?.querySelector(".td-nb-b")?.focus();
}
function nbOut(e) { if (!e.target.closest?.(".td-nbw")) nbClose(); }
async function addNote(d) {
  const text = ui.text.trim();
  if (!text) return;
  // Typing sets ui.text without a draw, so lit last wrote "" to the field and
  // would not write "" again: the field is cleared here, as well as the state.
  const f = top?.querySelector(".td-nb-t");
  if (f) f.value = "";
  ui.text = ""; ui.to = d.id; ui.said = null; draw();
  try {
    const r = await cx.post(`/api/desks/${d.id}/notes`, { text });
    ui.said = { desk: d.id, name: d.name, id: r?.note?.id, text };
  } catch (e) {
    if (!ui.text) ui.text = text;
    ui.said = { err: `Could not add the note${/keeps \d+ notes/.test(e?.message || "") ? ` · ${d.name} is full` : ""}` };
  }
  draw(); soon();
}
async function undoNote() {
  const s = ui.said;
  if (!s?.id) return;
  ui.said = null;
  try { await cx.post(`/api/desks/${s.desk}/notes/${s.id}/remove`, {}); }
  catch { ui.said = { err: "Could not take it back" }; draw(); return; }
  if (!ui.text.trim()) { ui.text = s.text; ui.to = s.desk; }
  draw(); soon();
  top?.querySelector(".td-nb-t")?.focus({ preventScroll: true });
}
/** The `a` key on Today: the hand in the bar. True when there was one. */
export function focusBar() { if (!shown || !top || !cx?.post) return false; nbOpen(); return !!top.querySelector(".td-nb-t"); }

/* ---------- after a crash or a stop ----------
 * What Claude had open when snyvi stopped, on offer once (1.58,
 * `restore_run`): Restore all, Choose… (by desk, all ticked), or Not now;
 * each panel still offers its own. */
/* The line keeps its place once it was shown on this visit: Not now, or the
 * last panel back, turns it into a quiet note of the same height rather than
 * taking it away, so nothing under it moves under the reader's pointer
 * (`ui.rsSaid`, cleared when Today is left). */
function restore(j) {
  const { html, nothing } = K, r = j.restore;
  // The note takes the line's own height, measured at the press: a line that
  // wrapped at this width is taller than one row, and what is under it stays.
  const kept = () => ui.rsSaid ? html`<div class="td-rs said" role="status" style=${ui.rsH ? `min-height:${ui.rsH}px` : ""}><span>${ui.rsSaid}</span></div>` : nothing;
  if (!r || r.hidden || !cx.post) return kept();
  if (r.queued) { ui.rsSaid = "All back on their desks"; return html`<div class="td-rs"><span>${r.back} of ${r.total} back</span><span class="k-gap"></span>${K.button("Stop", { kind: "quiet", on: e => rsDo(e.currentTarget, { stop: true }) })}</div>`; }
  if (!r.left) return kept();
  ui.rsSaid = "Not now · each desk still offers its panels";
  const desks = Object.keys(r.desks || {}).length;
  const what = `${cx.plural(r.left, "conversation")}${desks > 1 ? ` on ${desks} desks` : ""}`;
  const picks = ui.picks && html`<div class="td-rsp" role="group" aria-label="Choose what to restore">
    ${[...group(ui.picks, p => p.desk).values()].map(ps => html`<p class="td-rsp-h">${ps[0].desk_name}</p>
      ${ps.map(p => html`<label class="td-rsp-t"><input type="checkbox" .checked=${!ui.skip.has(p.id)} @change=${() => { ui.skip.has(p.id) ? ui.skip.delete(p.id) : ui.skip.add(p.id); draw(); }}>${p.name || `Panel ${p.slot}`}</label>`)}`)}
    <div class="td-rsp-f">${K.button("Cancel", { kind: "quiet", on: () => { ui.picks = null; draw(); } })}
      ${K.button(`Restore ${ui.picks.filter(p => !ui.skip.has(p.id)).length}`, { kind: "primary", disabled: ui.picks.every(p => ui.skip.has(p.id)),
        on: e => rsDo(e.currentTarget, { ids: ui.picks.filter(p => !ui.skip.has(p.id)).map(p => p.id) }) })}</div></div>`;
  return html`<div class="td-rs ${r.crashed ? "crash" : ""}"><span>${r.crashed ? "snyvi closed unexpectedly" : "Claude was open when snyvi stopped"} · ${what}</span><span class="k-gap"></span>
    ${K.button("Restore all", { kind: "primary", on: e => rsDo(e.currentTarget, { all: true }) })}
    ${K.button("Choose…", { kind: "quiet", on: rsPick })}
    ${K.button("Not now", { kind: "quiet", on: e => rsDo(e.currentTarget, { hide: true }) })}</div>${picks || K.nothing}`;
}
async function rsPick() {
  if (ui.picks) { ui.picks = null; draw(); return; }
  try { ui.picks = (await cx.api("/api/restore?panes=1")).panes || []; ui.skip = new Set(); draw(); }
  catch (e) { cx.toast("Could not read what to restore", { sub: cx.sayErr(e).why }); }
}
async function rsDo(b, body) {
  b.disabled = true;
  ui.rsH = b.closest(".td-rs")?.offsetHeight || 0;
  try { await cx.post("/api/restore", body); ui.picks = null; soon(); }
  catch (e) { b.disabled = false; cx.toast("Could not restore", { sub: cx.sayErr(e).why }); }
}

/* ---------- Your week (1.48, `crate::week`) ----------
 * Sunday 20:00 to Tuesday 06:00 only: what shipped and whether it was told,
 * a few numbers, and three lines for the week ahead -- what ships, who
 * hears of it, what is dropped -- each filed on the desk the daemon picked. */
function yourWeek(j) {
  const { html, nothing } = K, w = j.week;
  if (!w) return nothing;
  const d = ui.wk && ui.wk.at === w.at ? ui.wk : (ui.wk = { at: w.at, ship: w.ship?.text || "", tell: w.tell?.text || "", drop: w.drop?.text || "" });
  const name = id => (j.desks.find(x => x.id === id) || {}).name || "a desk", n = w.numbers || {};
  const nums = [
    n.ticked ? `${n.without_you} of ${cx.plural(n.ticked, "line")} ticked with nothing asked of you` : "",
    n.shipped ? `told ${n.told} of ${n.shipped} shipped in thirty days` : "",
    n.routine_runs ? `routines ran ${cx.plural(n.routine_runs, "time")}${n.routine_waits ? `, ${n.routine_waits} waited on you` : ""}` : "",
  ].filter(Boolean);
  const field = (k, label, ph, p) => p ? html`<label class="td-wk-f"><span>${label}</span>
    <input maxlength="200" placeholder=${ph} .value=${d[k]} @input=${e => { d[k] = e.target.value; }}><small>${name(p.desk)}</small></label>` : nothing;
  const any = w.ship || w.tell || w.drop;
  return html`${K.section("Your week", { acts: K.button("Hide for good", { kind: "quiet", on: e => wkDo(e.currentTarget, "off") }) })}
    <div class="td-wk">
      ${(w.shipped || []).length ? w.shipped.map(t => K.row({ title: t.name, sub: name(t.desk), end: t.told_at ? "told" : "not told" })) : K.empty("Nothing shipped this week.")}
      ${nums.length ? html`<p class="td-wk-n">${nums.join(" · ")}</p>` : nothing}
      ${field("ship", "Next week I ship", "what goes out", w.ship)}${field("tell", "I tell", "who hears of what", w.tell)}${field("drop", "I drop", "leave empty to keep it", w.drop)}
      <div class="td-wk-a">${any ? K.button("File it", { kind: "primary", on: e => wkDo(e.currentTarget, "go") }) : nothing}
        ${K.button(any ? "Not this week" : "Done", { kind: "quiet", on: e => wkDo(e.currentTarget, "skip") })}
        ${ui.wkSaid ? html`<span class="td-nb-s err" role="status">${ui.wkSaid}</span>` : nothing}</div>
    </div>`;
}
async function wkDo(b, k) {
  const w = st?.state.j?.week, d = ui.wk;
  if (!w) return;
  b.disabled = true;
  try {
    if (k === "go") {
      const f = (p, text) => p && text.trim() ? { text: text.trim(), desk: p.desk, thread: p.thread } : null;
      await cx.post("/api/home/week", { ship: f(w.ship, d.ship), tell: f(w.tell, d.tell) });
      if (w.drop && d.drop.trim()) await cx.post(`/api/desks/${w.drop.desk}/leftoff`, { text: "" });
    } else await cx.post("/api/home/week", { hide: k === "off" ? "off" : "week" });
    ui.wkSaid = "";
  } catch { b.disabled = false; ui.wkSaid = "Could not do that · Try again"; draw(); return; }
  soon();
}

/* ---------- This week, in the Side ----------
 * What happened, day by day and desk by desk: lines ticked (with the commit
 * and the evidence), documents sent, commits, and where the work was left.
 * The last three days with anything in them, the rest on a button; a desk's
 * day shows its first few lines. A commit an agent named when it ticked a
 * line is that line's, and is not listed again. */
function entry(day, id, name, rs) {
  const { html } = K;
  const ticks = rs.filter(r => r.kind === "tick"), named = ticks.map(t => t.commit).filter(Boolean);
  const commits = rs.filter(r => r.kind === "commit" && !named.some(h => h.startsWith(r.hash) || r.hash.startsWith(h)));
  const seen = new Set(), docs = rs.filter(r => r.kind === "doc" && !seen.has(r.text) && seen.add(r.text));
  const left = rs.filter(r => r.kind === "left").pop(), li = [];
  const line = (at, g, body) => li.push([at, html`<li><span class="td-g">${g}</span><span class="td-t">${body}</span><small>${clock(at)}</small></li>`]);
  if (left) line(left.at, "✎", `Left off: ${left.text}`);
  for (const t of ticks) line(t.at, "✓", html`${t.text}${t.commit ? html` <code>${t.commit.slice(0, 7)}</code>` : K.nothing}${t.evidence ? html` <a href=${t.evidence} target="_blank" rel="noopener">see it ↗</a>` : K.nothing}`);
  for (const x of docs) line(x.at, "·", html`<a href=${`/d/${x.id}`} data-id=${x.id}>${x.text}</a>`);
  if (commits.length) { const c = commits.at(-1); line(c.at, "⎇", `${cx.plural(commits.length, "commit")} · ${c.text}`); }
  li.sort((a, b) => b[0] - a[0]);
  // 2.1: a desk's day is one line, what happened counted, and its lines
  // open in a Peep. Every line cut off at the rail's width told nothing.
  const what = [ticks.length ? `${ticks.length} ticked` : "", docs.length ? cx.plural(docs.length, "doc") : "",
    commits.length ? cx.plural(commits.length, "commit") : "", left ? "left off" : ""].filter(Boolean).join(", ");
  const open = e => {
    const node = document.createElement("div");
    node.className = "td-pk";
    K.render(html`<ul class="td-log">${li.map(x => x[1])}</ul>`, node);
    cx.peep?.({ kind: "node", title: `${name} · ${dayName(day)}`, node, desk: id }, e.currentTarget);
  };
  return html`<button type="button" class="td-wl" data-tip=${name} data-tip-sub=${what} @click=${open}><span class="td-wn">${name}</span><span class="td-wc">${what}</span><small>${li.length ? clock(li[0][0]) : ""}</small></button>`;
}
function weekSide(j) {
  const { html, nothing, empty, section, button } = K;
  if (!j.desks || !j.days) return nothing;
  const names = new Map(mine(j).map(d => [d.id, d.name])), rows = j.days.filter(r => names.has(r.desk));
  const days = [...group(rows, r => startOfDay(r.at)).values()].reverse(), cut = ui.allDays ? days : days.slice(0, DAYS_FIRST);
  const send = rows.length ? button(ui.sent || "Send as a doc", { kind: "quiet", on: e => sendWeek(e.currentTarget) }) : nothing;
  return html`${section("This week", { acts: send })}
    ${!rows.length ? empty("Notes ticked, documents sent and commits on your desks show here, day by day.") : nothing}
    ${cut.map(rs => html`<div class="td-day"><p class="td-day-h">${dayName(rs[0].at)}</p>
      ${[...group(rs, r => r.desk)].sort((a, b) => b[1].at(-1).at - a[1].at(-1).at).map(([id, xs]) => entry(startOfDay(rs[0].at), id, names.get(id), xs))}</div>`)}
    ${days.length > DAYS_FIRST ? html`<p class="td-more">${button(ui.allDays ? "Show fewer days" : `${days.length - DAYS_FIRST} earlier ${days.length - DAYS_FIRST === 1 ? "day" : "days"}`, { kind: "quiet", on: () => { ui.allDays = !ui.allDays; draw(); } })}</p>` : nothing}`;
}
/** The last seven days of one desk, as markdown, oldest day first. */
function weekMd(name, title, rs) {
  const line = r => r.kind === "tick" ? `- ✓ ${r.text}${r.commit ? ` (\`${r.commit.slice(0, 7)}\`)` : ""}${r.evidence ? ` · [see it](${r.evidence})` : ""}`
    : r.kind === "doc" ? `- Sent [${r.text}](/d/${r.id})` : r.kind === "commit" ? `- Commit \`${r.hash}\` ${r.text}` : `- Left off: ${r.text}`;
  const out = [`# ${name} · ${title}`, ""];
  for (const day of group(rs, r => startOfDay(r.at)).values())
    out.push(`## ${new Date(day[0].at * 1000).toLocaleDateString(undefined, { weekday: "long", day: "numeric", month: "long" })}`, "", ...day.map(line), "");
  return out.join("\n");
}
/** A document for each desk, in its own project: the last seven days. */
async function sendWeek(b) {
  const j = st?.state.j;
  if (!j?.days || b.disabled || !cx.post) return;
  const names = new Map(mine(j).map(d => [d.id, d.name])), since = startOfDay(Date.now() / 1000) - 6 * DAY;
  const per = group(j.days.filter(r => r.at >= since && names.has(r.desk)), r => r.desk);
  const title = `the week to ${new Date().toLocaleDateString(undefined, { day: "numeric", month: "long" })}`, sent = [];
  b.disabled = true; ui.sent = "Sending…"; draw();
  for (const [id, rs] of per) {
    try { await cx.post(`/api/desks/${id}/week`, { title: `${names.get(id)} · ${title}`, content: weekMd(names.get(id), title, rs) }); sent.push(names.get(id)); } catch {}
  }
  ui.sent = !per.size ? "Nothing to send" : sent.length ? `Sent: ${sent.join(", ")}` : "Could not send · Try again";
  draw();
  setTimeout(() => { ui.sent = ""; draw(); }, 6000);
}

function go(e) {
  if (e.target.closest("a, button")) return;
  const r = e.target.closest(".k-row[data-k]");
  if (r) cx.openDesk(+r.dataset.k);
}

/* ---------- the rows' keys and Peeps (2.1) ----------
 * A row of Needs you, once it has the focus (a click on it, Tab, or j from
 * the letters): j or ↓ and k or ↑ move, Space peeps it, Enter does its step
 * (the filled button), l opens its Later. A button or a field in the row
 * keeps its own keys. A click on the row, not on anything in it, peeps it
 * too, and so does Space on a desk under Where you left off. */
const ROW = "[data-oy]";
const rowsShown = () => oyEl ? [...oyEl.querySelectorAll(ROW)].filter(r => r.getClientRects().length) : [];
function rowKey(e) {
  if (e.ctrlKey || e.metaKey || e.altKey || e.target.closest("input, textarea, select")) return;
  const row = e.target.closest(ROW), k = e.key;
  if (k === "j" || k === "k" || ((k === "ArrowDown" || k === "ArrowUp") && row)) {
    if (step(k === "j" || k === "ArrowDown" ? 1 : -1)) { e.preventDefault(); e.stopPropagation(); }
    return;
  }
  if (k === "W") { if (walk()) e.preventDefault(); return; }
  if (!row || e.target !== row) return;
  if (k === " " || k === "Enter" || k === "l") e.stopPropagation();
  if (k === " ") { e.preventDefault(); peepRow(row); }
  else if (k === "Enter") { e.preventDefault(); row.querySelector(".rec:not([data-a$=-x]), .cn-opt, .tn-opt")?.click(); }
  else if (k === "l") { e.preventDefault(); row.querySelector(".cn-rx, .tn-x")?.click(); }
}
function rowClick(e) {
  if (e.target.closest("a, button, input, textarea, select, summary, .tn-later")) return;
  const row = e.target.closest(ROW);
  if (row && !getSelection()?.toString()) peepRow(row);
}
/** The focus to the next row or the one before; true when there was one. */
export function step(d) {
  const rows = rowsShown();
  if (!shown || !rows.length) return false;
  const i = rows.indexOf(document.activeElement?.closest?.(ROW));
  rows[Math.max(0, Math.min(rows.length - 1, i < 0 ? 0 : i + d))].focus();
  return true;
}
/** A row in a Peep, with the rows around it a step away (↑ ↓ in the Peep). */
function peepRow(row) {
  const keys = rowsShown().map(r => r.dataset.oy);
  cx.peep?.({ kind: "row", v: row.dataset.oy, desk: +row.dataset.desk || 0 }, row, { list: keys.map(k => ({ kind: "row", v: k })), at: keys.indexOf(row.dataset.oy) });
}
/** `w` on Today: the Walk, through the fold if there is one, else the rows
 *  open. False when there is nothing to walk, so the key does its other job. */
export function walk(which) {
  if (!shown || !corner?.tdKeys) return false;
  const t = corner.tdKeys(), keys = which === "old" || (!which && t.old.length) ? t.old : t.fresh;
  if (!keys.length) return false;
  cx.walk?.(keys);
  return true;
}

async function load() {
  if (!st) return;
  let j = null;
  try { j = await cx.api("/api/home"); } catch {}
  if (!st) return;
  st.set(j ? { j, off: false } : { off: true });
}

/** Draw it in `c.host`. Returns the slot under it, for what follows Today
 *  on the same page (an organization's shelves). `c.scope()` is the desks
 *  it is narrowed to, or null for every desk. */
export async function show(c) {
  hide(false);
  K ||= await import(`/assets/kit.js${new URL(import.meta.url).search}`);
  if (!c.here()) return null;
  cx = c;
  top = document.createElement("div"); top.className = "td";
  slot = document.createElement("div"); slot.className = "td-org";
  tail = document.createElement("div"); tail.className = "td td-tail"; orgN = null;
  oyEl = document.createElement("div"); oyEl.className = "td-oy";
  oyEl.addEventListener("click", e => { const b = e.target.closest("[data-a]"); if (b && corner) corner.act(b.dataset.a, b); });
  c.host.replaceChildren(top, slot, tail);
  sideEl = document.createElement("div");
  c.side.replaceChildren(sideEl); c.rail.classList.remove("empty");
  st = K.createStore({ j: null, off: false });
  off = [st.on(null, draw)];
  shown = true;
  draw();
  c.corner().then(m => { corner = m; if (!m.onyou()) m.refresh?.(); draw(); }, () => {});
  load();
  return slot;
}
/** Only on the organization's Today: its other views have the Stage to themselves. */
export function only(on) {
  if (!st || shown === on) return;
  shown = on; top.hidden = tail.hidden = !on;
  // Its other views are drawn for the Stage's width, not Today's column.
  slot.classList.toggle("wide", !on);
  cx.rail.classList.toggle("empty", !on);
  draw();
}
/** How much waits in the organization's own shelves (org.js counts them),
 *  so the first line never says nothing does while they hold something. */
export function waits(n) { if (!st || orgN === n) return; orgN = n; draw(); }
/** Something it shows moved: read again, soon, so a burst is one read. */
export function soon() { if (!st) return; clearTimeout(timer); timer = setTimeout(load, 400); }
/** On you's rows changed (corner.js): drawn again from what is held. */
export function redraw() { draw(); }
/** Today put away. `left`: the reader went elsewhere, and what the restore
 *  line said goes with it; Today drawn again in place (show) keeps it. */
export function hide(left = true) {
  clearTimeout(timer);
  if (left) { ui.rsSaid = ""; ui.rsH = 0; ui.picks = null; }
  for (const f of off) f();
  if (st) { K.render(K.nothing, top); K.render(K.nothing, tail); K.render(K.nothing, sideEl); }
  top?.remove(); slot?.remove(); tail?.remove(); sideEl?.remove();
  st = cx = top = slot = tail = sideEl = oyEl = null; off = [];
}

const CSS = `
.td, .td-org:not(:empty) { box-sizing: border-box; max-width: 880px; margin: 0 auto; padding: 0 var(--sp-9); }
.td { padding-top: var(--sp-6); padding-bottom: var(--sp-7); }
.td:has(+ .td-org:not(:empty)) { padding-bottom: 0; }
.td-tail { padding-top: 0; }
/* 2.2: off Today the organization's screens have the Stage, not the reading column. */
#doc:has(> .td-org.wide) { max-width: none; }
.td-org.wide:not(:empty) { max-width: 1088px; padding-top: var(--sp-6); }
.td-date { margin: 0 0 var(--sp-4); font-size: var(--fs-2); color: var(--fg-3); }
.td-head { display: flex; align-items: baseline; gap: var(--sp-4); margin: 0 0 var(--sp-5, 12px); }
.td-head > .td-date { margin: 0; font-size: var(--fs-t1, 18px); font-weight: 650; color: var(--fg); letter-spacing: -.01em; }
.td-sum { font-size: var(--fs-2); color: var(--fg-3); }
.td-head .k-btn { height: 26px; padding: 0 var(--sp-4); font-size: var(--fs-2); }
.td-nb-b kbd { margin-left: 2px; }
.td-nbw { position: relative; align-self: center; }
.td-nbw > .td-nb { position: absolute; top: calc(100% + 6px); right: 0; z-index: 5; width: min(460px, 80vw); margin: 0; box-shadow: var(--shadow); }
.td-nb-to { appearance: none; padding-right: 14px !important; background: linear-gradient(45deg, transparent 50%, var(--fg-3) 50%) right 5px top 52% / 4px 4px no-repeat, linear-gradient(-45deg, transparent 50%, var(--fg-3) 50%) right 1px top 52% / 4px 4px no-repeat !important; }
.td-ny { margin: 0 calc(var(--sp-4) * -1); }
.td-ny > .td-oy, .td-ny > .k-empty { margin: 0; }
.td-wl { display: flex; align-items: baseline; gap: var(--sp-3); width: 100%; padding: 3px var(--sp-4); border: 0; border-radius: var(--r-1); background: none; font: inherit; font-size: var(--fs-2); color: var(--fg-2); text-align: left; cursor: pointer; }
.td-wl:hover { background: var(--rule); color: var(--fg); }
.td-wn { flex: none; max-width: 45%; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; color: var(--fg); }
.td-wc { flex: 1; min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; color: var(--fg-3); }
.td-wl > small { flex: none; font-size: var(--fs-1); color: var(--fg-3); font-variant-numeric: tabular-nums; }
.td-pk .td-log > li { padding: 4px 0; font-size: var(--fs-3); }
.td-pk .td-t { white-space: normal; }
.td .k-sec-h { margin: var(--sp-7) calc(var(--sp-4) * -1) var(--sp-2); }
.td .k-sec-h:first-of-type { margin-top: var(--sp-4); }
.td-list, .td-fold > .k-row { margin: 0 calc(var(--sp-4) * -1); }
.td-w { color: var(--fg-2); }
.td-w.need { color: var(--warn); font-weight: 600; }
.td-fold { margin-top: var(--sp-6); }
.td-fold > summary { height: 28px; display: flex; align-items: center; font-size: var(--fs-1); font-weight: 600; color: var(--fg-3); cursor: pointer; list-style: none; }
.td-fold > summary::-webkit-details-marker { display: none; }
.td-fold > summary::before { content: "▸"; width: var(--sp-6); }
.td-fold[open] > summary::before { content: "▾"; }
.td-fold > summary:hover { color: var(--fg); }
.td-ask { padding: var(--sp-9) 0; }
.td-ask > h2 { margin: 0 0 var(--sp-3); font-size: var(--fs-t1); font-weight: 600; }
.td-ask > p { margin: 0 0 var(--sp-6); color: var(--fg-3); font-size: var(--fs-3); }
.td-side { padding: var(--sp-4) var(--sp-6); }
.td-side .k-sec-h { margin-top: var(--sp-6); padding: 0 var(--sp-4); }
.td-acct { margin: var(--sp-4) var(--sp-4) 0; font-size: var(--fs-2); color: var(--fg-3); }
.td-q { display: grid; grid-template-columns: 56px 1fr 34px; align-items: center; gap: var(--sp-4); padding: var(--sp-2) var(--sp-4); font-size: var(--fs-2); color: var(--fg-2); }
.td-q > small { font-size: var(--fs-1); color: var(--fg-3); font-variant-numeric: tabular-nums; text-align: right; }
.td-bar { height: 4px; border-radius: var(--r-pill); background: var(--rule); overflow: hidden; }
.td-bar > i { display: block; height: 100%; border-radius: var(--r-pill); background: var(--fg-3); }
.td-bar.hot > i { background: var(--warn); }
.td-nb { display: flex; align-items: center; gap: var(--sp-3); height: 36px; margin: 0 calc(var(--sp-4) * -1) var(--sp-2); padding: 0 var(--sp-4); border: 1px solid var(--rule-2); border-radius: var(--r-2); background: var(--bg-raise); }
.td-nb:focus-within { border-color: var(--accent); }
.td-nb-to { flex: none; max-width: 160px; font: inherit; font-size: var(--fs-2); font-weight: 600; color: var(--fg-2); background: none; border: 0; padding: 0; cursor: pointer; }
.td-nb-t { flex: 1; min-width: 0; height: 100%; font: inherit; font-size: var(--fs-3); color: var(--fg); background: none; border: 0; outline: 0; }
.td-nb-s { flex: none; font-size: var(--fs-2); color: var(--fg-3); white-space: nowrap; }
.td-nb-s.err { color: var(--warn); }
.td-rs { display: flex; align-items: center; gap: var(--sp-3); min-height: 36px; margin: var(--sp-4) calc(var(--sp-4) * -1) 0; padding: 0 var(--sp-2) 0 var(--sp-4); border-radius: var(--r-2); background: var(--rule); font-size: var(--fs-3); color: var(--fg-2); }
.td-rs.crash > span:first-child { color: var(--warn); font-weight: 600; }
.td-rs.said { background: none; box-shadow: inset 0 0 0 1px var(--rule); color: var(--fg-3); }
.td-rsp { margin: var(--sp-2) calc(var(--sp-4) * -1) 0; padding: var(--sp-3) var(--sp-4); border: 1px solid var(--rule-2); border-radius: var(--r-2); font-size: var(--fs-3); }
.td-rsp-h { margin: var(--sp-3) 0 var(--sp-1); font-size: var(--fs-2); font-weight: 600; color: var(--fg-3); }
.td-rsp-t { display: flex; align-items: center; gap: var(--sp-3); height: 28px; cursor: pointer; }
.td-rsp-f { display: flex; justify-content: flex-end; gap: var(--sp-3); margin-top: var(--sp-3); }
.td-wk { margin: 0 calc(var(--sp-4) * -1); }
.td-wk-n { margin: var(--sp-3) var(--sp-4); font-size: var(--fs-2); color: var(--fg-3); }
.td-wk-f { display: grid; grid-template-columns: 140px 1fr auto; align-items: center; gap: var(--sp-4); height: 36px; padding: 0 var(--sp-4); font-size: var(--fs-3); color: var(--fg-2); }
.td-wk-f > input { height: 28px; padding: 0 var(--sp-3); font: inherit; color: var(--fg); background: var(--bg-raise); border: 1px solid var(--rule-2); border-radius: var(--r-1); }
.td-wk-f > small { font-size: var(--fs-1); color: var(--fg-3); }
.td-wk-a { display: flex; align-items: center; gap: var(--sp-3); padding: var(--sp-3) var(--sp-4); }
.td-day-h { margin: var(--sp-4) var(--sp-4) var(--sp-1); font-size: var(--fs-2); font-weight: 600; color: var(--fg-2); }
.td-log { list-style: none; margin: 0; padding: 0; }
.td-log > li { display: flex; align-items: baseline; gap: var(--sp-3); padding: 2px 0; font-size: var(--fs-2); color: var(--fg-2); }
.td-g { flex: none; width: 12px; color: var(--fg-3); text-align: center; }
.td-t { flex: 1; min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
.td-t a { color: inherit; }
.td-t code { font-size: var(--fs-1); color: var(--fg-3); }
.td-log small { flex: none; font-size: var(--fs-1); color: var(--fg-3); font-variant-numeric: tabular-nums; }
.td-more { margin: var(--sp-2) var(--sp-2); }
`;
{ const s = document.createElement("style"); s.textContent = CSS; document.head.append(s); }
