/* ui/friends.js: Friends, a section of the Settings sheet (plan bc3cece875,
 * wireframe wf-settings). On the kit (ui/kit.js).
 *
 * Until 2.0 the friends were a widget on Home's side column, and pairing a
 * button in Home's foot: a setting about who may send, kept beside the day's
 * work. Here they are with the other things that change how snyvi is set up.
 * What a friend sent -- a line, an offer -- is On you's, and everything
 * between the reader and one friend is their page (/friend/{id}, ui/friend.js);
 * a click on the name opens it.
 *
 * A row a friend: the name, where their things land (a desk, or their own
 * row in the Library), what became of the last thing that went to them, and
 * Mute, read receipts, Rename and Remove. Removing keeps the keys: the row
 * stays with an Undo for a moment, and the removed are a Restore away after
 * (snyvi never deletes). Read when the sheet opens, and again when the daemon
 * says the friends moved. */
let K = null, cx = null, host = null, peers = null, justGone = 0, goneT = 0, renaming = 0, off = false;

const live = () => (peers?.friends || []).filter(f => !f.removed_at || f.id === justGone);
const gone = () => (peers?.friends || []).filter(f => f.removed_at && f.id !== justGone);
const post = (url, body = {}) => fetch(url, { method: "POST", headers: { "content-type": "application/json" }, body: JSON.stringify(body) })
  .then(r => r.ok, () => false);
const sentAt = x => x.done_at || x.read_at || x.arrived_at || x.held_at || x.sent_at;
const sentWord = x => x.done_at ? `${x.promise ? "kept" : "done"} ✓` : x.read_at ? "read" : x.arrived_at ? "arrived" : x.held_at ? "held, they’re away" : "sent";

/** The line under a friend's name: what last went to them and how far it
 *  got, or that they are away, or when they were last heard from. */
function sub(f) {
  const last = (peers?.sent || []).find(x => x.peer_id === f.id);
  let t = last ? `you sent “${last.what}” · ${sentWord(last)}${sentAt(last) ? ` ${cx.rel(sentAt(last))}` : ""}`
    : f.last_from ? `last heard from ${cx.rel(f.last_from)}` : `paired ${cx.rel(f.paired_at)}`;
  if (f.away) t = `away now; what you send waits · ${t}`;
  return t;
}

/** What has not gone yet: stopped ones with Retry, or a count. */
function outbox(f) {
  const { html, nothing } = K, mine = (peers?.outbox || []).filter(o => o.peer_id === f.id);
  if (!mine.length) return nothing;
  const stopped = mine.find(o => o.stopped);
  if (stopped) return html`<span class="fs-warn" data-tip=${stopped.error || "it stopped trying"}>${mine.filter(o => o.stopped).length} stopped</span>
    <button type="button" class="k-btn quiet" @click=${e => retry(e.currentTarget, stopped.id)}>Retry</button>`;
  return html`<span class="fs-q" data-tip=${mine[0].error || "it goes when they or the relay can be reached"}>${mine.length} waiting to go</span>`;
}

function landing(f) {
  const { html } = K, ds = (cx.desks() || []).filter(d => !d.parked);
  if (!ds.length) return K.nothing;
  return html`<label class="fs-to" data-tip="Where their documents land">→ <select aria-label=${`Where ${f.name}'s things land`} @change=${e => land(f, +e.target.value)}>
    <option value="0" ?selected=${!f.desk_id}>their own row</option>
    ${ds.map(d => html`<option value=${d.id} ?selected=${f.desk_id === d.id}>${d.name}</option>`)}</select></label>`;
}

function friendRow(f) {
  const { html, nothing } = K;
  if (f.id === justGone) return html`<div class="fs-r"><span class="fs-n">${f.name}</span><span class="fs-q">Removed</span><span class="k-gap"></span>
    <button type="button" class="k-btn quiet" @click=${e => restore(e.currentTarget, f.id)}>Undo</button></div>`;
  const name = renaming === f.id
    ? html`<input class="fs-ren" .value=${f.name} maxlength="60" aria-label=${`Name for ${f.name}`} spellcheck="false" autocomplete="off"
        @keydown=${e => { if (e.key === "Enter") { e.preventDefault(); rename(f, e.target.value); } else if (e.key === "Escape") { e.preventDefault(); e.stopPropagation(); renaming = 0; draw(); } }}
        @blur=${e => rename(f, e.target.value)}>`
    : html`<a class="fs-n" href=${`/friend/${f.id}`} data-close @click=${e => { e.preventDefault(); cx.open(f.id); }}>${f.name}</a>`;
  return html`<div class="fs-r">
    <div class="fs-top">${name}${f.muted ? html`<span class="fs-q">muted</span>` : nothing}<span class="k-gap"></span>${outbox(f)}${landing(f)}</div>
    <div class="fs-sub">${sub(f)}</div>
    <div class="fs-acts">
      <button type="button" class="k-btn quiet" @click=${() => toggle(f, "mute", { muted: !f.muted })} data-tip=${f.muted ? "What they send lights up again" : "What they send arrives read"}>${f.muted ? "Unmute" : "Mute"}</button>
      <button type="button" class="k-btn quiet" @click=${() => toggle(f, "receipts", { on: !f.read_receipts })} data-tip=${f.read_receipts ? `${f.name} is told when you open what they sent` : `${f.name} hears only that it arrived`}>${f.read_receipts ? "Stop telling reads" : "Tell them when read"}</button>
      <button type="button" class="k-btn quiet" @click=${() => { renaming = f.id; draw(); host.querySelector(".fs-ren")?.select(); }}>Rename…</button>
      <button type="button" class="k-btn quiet" @click=${e => remove(e.currentTarget, f.id)} data-tip="Keys kept; Restore brings them back">Remove</button>
    </div></div>`;
}

function draw() {
  if (!host || !K) return;
  const { html, render, empty, nothing } = K;
  const pair = html`<button type="button" class="k-btn" @click=${() => cx.pair()}>Pair with a friend…</button>`;
  const xs = live(), was = gone();
  render(html`
    ${off && !peers ? empty("Could not read the friends.") : !peers ? empty("Loading…") : nothing}
    ${xs.map(friendRow)}
    ${was.length ? html`<p class="fs-gone">Removed: ${was.map((f, i) => html`${i ? " · " : ""}${f.name} <button type="button" class="k-btn quiet" @click=${e => restore(e.currentTarget, f.id)}>Restore</button>`)}</p>` : nothing}
    <div class="fs-foot"><span class="fs-q">${peers && !xs.length ? "Three words said over a call pair two snyvis. What you send is sealed to them; the relay reads none of it." : ""}</span>${pair}</div>`, host);
}

async function load() {
  const r = await fetch("/api/peers").then(r => r.ok ? r.json() : null, () => null);
  if (!host) return;
  if (r) { peers = r; off = false; } else off = true;
  draw();
}

async function retry(b, id) {
  b.disabled = true;
  const ok = await fetch(`/api/peers/outbox/${encodeURIComponent(id)}/retry`, { method: "POST" }).then(r => r.ok, () => false);
  if (!ok) { b.disabled = false; cx.toast("Could not try again"); } else load();
}
async function toggle(f, what, body) {
  if (!(await post(`/api/peers/${f.id}/${what}`, body))) return cx.toast("Could not change that");
  load();
}
async function land(f, desk) {
  try { await cx.deskApi(`/api/peers/${f.id}/desk`, { desk }); f.desk_id = desk; }
  catch (e) { cx.toast("Could not change that", { sub: cx.sayErr(e).why }); }
  draw();
}
async function rename(f, v) {
  if (renaming !== f.id) return;
  renaming = 0;
  const next = v.trim();
  if (next && next !== f.name) { if (await post(`/api/peers/${f.id}/rename`, { name: next })) f.name = next; else cx.toast(`Could not rename ${f.name}`); }
  draw();
}
async function remove(b, id) {
  b.disabled = true;
  if (!(await post(`/api/peers/${id}/remove`))) { b.disabled = false; return cx.toast("Could not remove the friend"); }
  justGone = id; clearTimeout(goneT);
  goneT = setTimeout(() => { justGone = 0; draw(); }, 6000);
  load();
}
async function restore(b, id) {
  b.disabled = true;
  if (!(await post(`/api/peers/${id}/restore`))) { b.disabled = false; return cx.toast("Could not restore the friend"); }
  if (justGone === id) { justGone = 0; clearTimeout(goneT); }
  load();
}

/** Draw the friends into `c.host`. `c`: host, rel, desks (the window's,
 *  or null), deskApi, toast, sayErr, open (a friend's page), pair. */
export async function show(c) {
  K ||= await import(`/assets/kit.js${new URL(import.meta.url).search}`);
  cx = c; host = c.host;
  draw();
  load();
}
/** The daemon said the friends moved: read again, when shown. */
export function refresh() { if (host?.isConnected) load(); }
export function hide() { if (host && K) K.render(K.nothing, host); host = null; renaming = 0; }

const CSS = `
#set-friends { padding: 0 var(--sp-2) 0 var(--sp-4); }
.fs-r { padding: var(--sp-3) 0; border-bottom: 1px solid var(--rule); }
.fs-top { display: flex; align-items: center; gap: var(--sp-3); min-height: 28px; }
.fs-n { font-weight: 600; color: var(--fg); text-decoration: none; }
a.fs-n:hover { text-decoration: underline; }
.fs-ren { font: inherit; font-weight: 600; padding: 2px var(--sp-2); border: 1px solid var(--accent); border-radius: var(--r-1); background: var(--bg); color: var(--fg); }
.fs-sub { font-size: var(--fs-2); color: var(--fg-3); overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
.fs-acts { display: flex; flex-wrap: wrap; gap: var(--sp-2); margin-top: var(--sp-2); }
.fs-q { font-size: var(--fs-2); color: var(--fg-3); }
.fs-warn { font-size: var(--fs-2); color: var(--warn); }
.fs-to { font-size: var(--fs-2); color: var(--fg-3); white-space: nowrap; }
.fs-to select { font: inherit; color: var(--fg-2); background: none; border: 0; padding: 0; cursor: pointer; max-width: 140px; }
.fs-gone { font-size: var(--fs-2); color: var(--fg-3); margin: var(--sp-3) 0 0; }
.fs-foot { display: flex; align-items: center; gap: var(--sp-4); padding: var(--sp-3) 0; }
.fs-foot > .fs-q { flex: 1; }
`;
{ const s = document.createElement("style"); s.textContent = CSS; document.head.append(s); }
