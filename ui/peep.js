/* ui/peep.js: Peep, Walk and the hover card (2.1, plan 356e300854).
 *
 * Peep opens anything the page names -- a document, a desk, a panel, a file
 * in a desk's folder, a note, a PR, a link, a row of Needs you -- over the
 * page, without leaving it. It has three sizes: in the centre over a scrim,
 * at the side pinned (⌘\), where the page under it is still yours, and full,
 * which is the thing's own page. ↑ ↓ step through the list it came from; a
 * Peep opened from inside a Peep is a crumb, and the crumbs walk back. Esc
 * puts it away and gives the focus back to what opened it.
 *
 * It replaces the drawer (D1): On you's tray, off a desk, is a Peep at the
 * side (corner.js `c.peepTray`), so the page has one overlay that opens
 * things, and the five-overlay rule (docs/DESIGN.md §8) holds.
 *
 * What it shows, it only shows. A panel is its screen's text, asked for
 * again while it is open; Reply types the reader's own words into it, through
 * the daemon's guarded `press` (src/server/press.rs), and never anything the
 * Peep shows: a quote goes to the desk's focus, which the agent reads. A
 * file opens only inside a desk's folder (`/api/resolve`), and an HTML one is
 * drawn sandboxed, with no script and no network. A link is its address and
 * a button that opens it in the browser: nothing outside snyvi is fetched.
 *
 * Walk is Needs you one row at a time, a key each, with a bar of how far:
 * Enter does the step, Space peeps it, l is Later, → and ← move, z undoes,
 * Esc stops. It ends by saying so, and how long it took. */

/* The modifier as this machine names it. */
const MOD = /Mac/.test(navigator.platform) ? "⌘" : "Ctrl ";
let c = null, el = null, P = null, walkEl = null, W = null, hc = null, hcTimer = 0;
const cache = new Map();
const reduced = () => matchMedia("(prefers-reduced-motion: reduce)").matches;
const SIDE_KEY = "snyvi.peep.side";

export function init(ctx) {
  c = ctx;
  style();
  document.addEventListener("pointerover", hoverIn);
  document.addEventListener("pointerout", hoverOut);
  return { open, close, isOpen: () => !!P, tray, walk, escape, step };
}

/* ---------- the overlay ---------- */

function frame() {
  if (el) return el;
  el = document.createElement("div");
  el.id = "pp";
  el.className = "pp";
  el.hidden = true;
  el.innerHTML = `<div class="pp-scrim"></div><section class="pp-box" role="dialog" aria-modal="true" aria-labelledby="pp-t" tabindex="-1">
    <header class="pp-head"><span class="pp-steps"><button type="button" class="pp-ib" data-pp="up" aria-label="Previous" data-tip="Previous" data-tip-sub="↑">↑</button><button type="button" class="pp-ib" data-pp="down" aria-label="Next" data-tip="Next" data-tip-sub="↓">↓</button></span>
    <nav class="pp-crumbs" aria-label="Peeps"></nav><span class="pp-gap"></span>
    <button type="button" class="pp-ib" data-pp="pin" data-tip="Pin to the side" data-tip-sub="${MOD}\\">⇥</button>
    <button type="button" class="pp-ib pp-open" data-pp="full" data-tip="Open it" data-tip-sub="its own page">Open</button>
    <button type="button" class="pp-ib" data-pp="x" aria-label="Close" data-tip="Close" data-tip-sub="Esc">✕</button></header>
    <div class="pp-body"></div><footer class="pp-foot" hidden></footer></section>`;
  document.body.append(el);
  el.querySelector(".pp-scrim").addEventListener("click", () => close());
  el.addEventListener("click", onClick);
  el.addEventListener("keydown", onKey);
  el.addEventListener("mouseup", grabQuote);
  return el;
}

/** Peep `ref` ({kind, v, desk, …}); `from` is what opened it, for the morph
 *  and for the focus back; `o.list` and `o.at` are the list ↑ ↓ step in. */
export async function open(ref, from, o = {}) {
  frame();
  const inside = from && el.contains(from);
  if (!P) P = { side: sideWanted(), crumbs: [], list: null, at: -1, opener: from || document.activeElement, timer: 0 };
  if (inside && P.ref) P.crumbs.push(P.ref);
  else if (!inside) { P.crumbs = []; P.opener = from || P.opener; }
  if (o.list) { P.list = o.list; P.at = o.at ?? -1; } else if (!inside) { P.list = null; P.at = -1; }
  P.ref = ref;
  const first = el.hidden;
  el.hidden = false;
  lay();
  if (first) morph(from);
  await show();
  if (first || !P.side) el.querySelector(".pp-box").focus({ preventScroll: true });
}

/** Where it sits: the centre, over a scrim, or the side, pinned, with the
 *  page under it still the reader's. A pin is remembered. */
function sideWanted() { try { return localStorage.getItem(SIDE_KEY) === "1"; } catch { return false; } }
function lay() {
  el.classList.toggle("side", !!P.side);
  const box = el.querySelector(".pp-box");
  box.setAttribute("aria-modal", String(!P.side));
  const pin = el.querySelector('[data-pp="pin"]');
  pin.dataset.tip = P.side ? "Back to the centre" : "Pin to the side";
  pin.setAttribute("aria-pressed", String(!!P.side));
  const steps = el.querySelector(".pp-steps");
  steps.hidden = !(P.list && P.list.length > 1);
  if (!steps.hidden) {
    el.querySelector('[data-pp="up"]').disabled = P.at <= 0;
    el.querySelector('[data-pp="down"]').disabled = P.at >= P.list.length - 1;
  }
}

/** The opener's box grows into the Peep's (FLIP), under 200 ms, and not at
 *  all for a reader who asked for less motion. */
function morph(from) {
  const box = el.querySelector(".pp-box");
  if (reduced() || !from?.getBoundingClientRect) return;
  const a = from.getBoundingClientRect(), b = box.getBoundingClientRect();
  if (!a.width || !b.width) return;
  const sx = a.width / b.width, sy = Math.max(.05, a.height / b.height);
  box.animate([
    { transformOrigin: "0 0", transform: `translate(${a.left - b.left}px, ${a.top - b.top}px) scale(${sx}, ${sy})`, opacity: .4 },
    { transformOrigin: "0 0", transform: "none", opacity: 1 }], { duration: 180, easing: "cubic-bezier(.2,.7,.2,1)" });
  el.querySelector(".pp-scrim").animate([{ opacity: 0 }, { opacity: 1 }], { duration: 180 });
}

export function close(back = true) {
  if (!P) return false;
  clearInterval(P.timer);
  const was = P.ref, list = P.list;
  let opener = P.opener;
  // Stepped with ↑ ↓ from a row: the focus goes to the row it ended on.
  if (list && was?.kind === "row") opener = document.querySelector(`[data-oy="${window.CSS.escape(was.v)}"]`) || opener;
  P = null;
  el.hidden = true;
  el.querySelector(".pp-body").replaceChildren();
  if (was?.kind === "onyou") c.trayClosed?.();
  was?.closed?.();
  if (back && opener?.isConnected) opener.focus({ preventScroll: true });
  return true;
}
/** Esc, from the page's own handler (09-answers.js): a hover card first,
 *  then the Walk, then the Peep. True when it took something down. */
export function escape() {
  if (hc && !hc.hidden) { hc.hidden = true; return true; }
  if (W) { endWalk(); return true; }
  return close();
}

/** ↑ ↓: the next or the one before in the list the Peep came from. */
export function step(d) {
  if (!P?.list) return false;
  const at = P.at + d;
  if (at < 0 || at >= P.list.length) return false;
  P.at = at; P.crumbs = []; P.ref = P.list[at];
  lay(); show();
  return true;
}

/** The crumbs: each a Peep this one was opened from, a click back to it. */
function crumbs(title) {
  const nav = el.querySelector(".pp-crumbs");
  nav.replaceChildren(...P.crumbs.map((r, i) => {
    const b = document.createElement("button");
    b.type = "button"; b.className = "pp-crumb"; b.dataset.pp = "crumb"; b.dataset.i = i;
    b.textContent = r.label || r.title || r.kind;
    return b;
  }), Object.assign(document.createElement("h2"), { id: "pp-t", className: "pp-t", textContent: title }));
}

async function show() {
  const ref = P.ref, body = el.querySelector(".pp-body"), foot = el.querySelector(".pp-foot");
  clearInterval(P.timer);
  foot.hidden = true; foot.replaceChildren();
  crumbs(ref.title || "…");
  body.replaceChildren(note("Opening…"));
  let out;
  try { out = await (KINDS[ref.kind] || KINDS.none)(ref); }
  catch (e) { out = { title: ref.title || "Not there", node: note(e.status === 403 ? "That is outside your desks' folders." : e.status === 404 ? "It is not there any more." : `It did not open: ${c.sayErr(e).why}`) }; }
  if (!P || P.ref !== ref) return;
  ref.label = out.title;
  crumbs(out.title);
  body.replaceChildren(out.node);
  body.scrollTop = 0;
  P.full = out.full || null;
  el.querySelector('[data-pp="full"]').hidden = !P.full;
  if (out.reply) reply(out.reply);
}

function onClick(e) {
  const b = e.target.closest("[data-pp]");
  if (b) {
    const a = b.dataset.pp;
    if (a === "x") close();
    else if (a === "pin") pin();
    else if (a === "full") { const f = P.full; close(false); f?.(); }
    else if (a === "up" || a === "down") step(a === "up" ? -1 : 1);
    else if (a === "crumb") { const i = +b.dataset.i; P.ref = P.crumbs[i]; P.crumbs = P.crumbs.slice(0, i); show(); }
    else if (a === "peep") open(JSON.parse(b.dataset.ref), b);
    return;
  }
  // On you's rows, and a row's strip, act as they do in the tray.
  const ca = e.target.closest('[data-a^="cn-"], [data-a^="tn-"]');
  if (ca) { c.corner().then(m => m.act(ca.dataset.a, ca)); return; }
  const a = e.target.closest('a[href^="/d/"]');
  if (a && !e.metaKey && !e.ctrlKey) { e.preventDefault(); open({ kind: "doc", v: a.getAttribute("href").slice(3) }, a); }
}
function pin() {
  P.side = !P.side;
  try { localStorage.setItem(SIDE_KEY, P.side ? "1" : "0"); } catch {}
  lay();
}
function onKey(e) {
  const field = e.target.closest("input, textarea, select, [contenteditable]");
  if ((e.metaKey || e.ctrlKey) && e.key === "\\") { e.preventDefault(); pin(); return; }
  if (e.key === "Escape") { e.preventDefault(); e.stopPropagation(); escape(); return; }
  if (field) return;
  // ↑ ↓ step while the focus is on the Peep itself or its head; in its
  // body they scroll, as anywhere.
  if ((e.key === "ArrowDown" || e.key === "ArrowUp") && P?.list && (e.target.matches(".pp-box") || e.target.closest(".pp-head"))) {
    if (step(e.key === "ArrowUp" ? -1 : 1)) e.preventDefault();
    return;
  }
  // The centre holds the focus; the side lets it go to the page.
  if (e.key === "Tab" && P && !P.side) {
    const fs = [...el.querySelectorAll(".pp-box button:not([disabled]):not([hidden]), .pp-box [href], .pp-box textarea, .pp-box [tabindex='0']")].filter(n => n.getClientRects().length);
    if (!fs.length) return;
    const i = fs.indexOf(document.activeElement);
    if (e.shiftKey && i <= 0) { e.preventDefault(); fs.at(-1).focus(); }
    else if (!e.shiftKey && i === fs.length - 1) { e.preventDefault(); fs[0].focus(); }
  }
}

/* ---------- On you's tray, as a Peep at the side (D1) ---------- */

/** corner.js draws the tray and hands it here, again on each draw; null
 *  when it closes. Off a desk only: a desk keeps its rail's own. */
export function tray(html) {
  if (html == null) { if (P?.ref?.kind === "onyou") close(); return; }
  frame();
  if (P?.ref?.kind === "onyou") {
    const body = el.querySelector(".pp-body .pp-tray");
    if (body && body.dataset.h !== html) { body.innerHTML = html; body.dataset.h = html; }
    return;
  }
  const opener = document.activeElement;
  P = { side: true, crumbs: [], list: null, at: -1, opener, timer: 0, ref: { kind: "onyou", title: "On you", html } };
  el.hidden = false;
  lay();
  morph(document.querySelector(".oy-pill"));
  show().then(() => el.querySelector(".pp-tray button, .pp-box")?.focus({ preventScroll: true }));
}

/* ---------- what each kind shows ---------- */

const esc = s => String(s ?? "").replace(/[&<>"']/g, ch => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;", "'": "&#39;" })[ch]);
function note(text) { const p = document.createElement("p"); p.className = "pp-none"; p.textContent = text; return p; }
function div(cls, html) { const d = document.createElement("div"); d.className = cls; if (html != null) d.innerHTML = html; return d; }
const get = async p => { const r = await fetch(p); if (!r.ok) throw Object.assign(new Error(`HTTP ${r.status}`), { status: r.status }); return r.json(); };
async function home() {
  const h = cache.get("home");
  if (h && Date.now() - h.at < 10000) return h.j;
  const j = await c.api("/api/home");
  cache.set("home", { at: Date.now(), j });
  return j;
}
const deskOf = async id => (await home()).desks?.find(d => d.id === +id);
const peepBtn = (ref, label, cls = "pp-link") => `<button type="button" class="${cls}" data-pp="peep" data-ref="${esc(JSON.stringify(ref))}">${label}</button>`;

/** A document's body, as the page draws it, its diagrams left to its own
 *  page (they need the page's room and its driver). */
function prose(html) {
  const d = div("prose pp-prose", html);
  d.querySelectorAll(".doc-head").forEach(n => n.remove());
  d.querySelectorAll("pre.mermaid").forEach(n => n.replaceWith(Object.assign(div("pp-mmd"), { textContent: "A diagram: Open shows it" })));
  d.querySelectorAll("script").forEach(n => n.remove());
  return d;
}

const KINDS = {
  /* 2.2: a screen its own chunk draws and listens to (an organization's
   * proposal, gap or paste, ui/org.js): the Peep only holds the node, and
   * says when it was put away (`ref.closed`). */
  node: ref => ({ title: ref.title, node: ref.node }),
  async doc(ref) {
    const j = await get(`/api/docs/${encodeURIComponent(ref.v)}`), d = j.doc || {};
    const wrap = div("pp-doc");
    wrap.append(div("pp-meta", `${esc(d.desk?.name || d.project || "")}${d.created_at ? ` · ${esc(c.rel(d.created_at))}` : ""}`), j.html ? prose(j.html) : note("Nothing to show here: Open has it."));
    return { title: d.title || "A document", node: wrap, full: () => c.showDoc(ref.v),
      reply: ref.pane ? { pane: ref.pane, desk: ref.desk, doc: ref.v, title: d.title } : null };
  },
  async desk(ref) {
    const d = await deskOf(ref.v);
    if (!d) throw Object.assign(new Error("gone"), { status: 404 });
    const panes = (d.panes || []).map(p => `<li>${peepBtn({ kind: "panel", v: p.id, desk: d.id, title: p.name || p.title }, esc(p.name || p.title || "a panel"))}<small>${p.agent === "working" ? "working" : p.agent === "needs_you" || p.blocked ? "asks you" : ""}</small></li>`).join("");
    const node = div("pp-desk", `<p class="pp-meta">${esc(d.left_off ? `Left off: ${d.left_off.text}` : d.goal || "Nothing left off")}</p>` +
      (panes ? `<p class="pp-h">Panels</p><ul class="pp-ul">${panes}</ul>` : `<p class="pp-none">No panels yet.</p>`));
    return { title: d.name, node, full: () => c.showDesk(d.id, true) };
  },
  async panel(ref) {
    const node = div("pp-panel", `<pre class="pp-term" aria-live="off"></pre><p class="pp-meta pp-st"></p>`);
    const pre = node.firstChild, st = node.lastChild;
    const poll = async () => {
      try {
        const j = await c.deskApi(`/api/panes/${encodeURIComponent(ref.v)}/glance`);
        const end = pre.scrollHeight - pre.scrollTop - pre.clientHeight < 8;
        pre.textContent = (j.lines || []).join("\n").replace(/\s+$/, "") || "(nothing on its screen)";
        if (end) pre.scrollTop = pre.scrollHeight;
        st.textContent = !j.running ? "Not running" : j.agent === "working" ? "Working" : j.agent === "needs_you" ? "Asks you" : "At rest";
      } catch (e) { st.textContent = e.status === 404 ? "That panel is gone." : "Its screen did not come."; clearInterval(P?.timer); }
    };
    await poll();
    pre.scrollTop = pre.scrollHeight;
    P.timer = setInterval(() => { if (P?.ref === ref && !document.hidden) poll(); }, 1500);
    return { title: ref.title || "A panel", node, full: () => c.showDesk(ref.desk, true),
      reply: { pane: ref.v, desk: ref.desk, doc: ref.doc || "", title: ref.docTitle || "" } };
  },
  async file(ref) {
    // Only from a desk: the daemon opens a file inside a desk's folder (D5).
    if (!ref.desk) throw Object.assign(new Error("no desk"), { status: 403 });
    const r = await c.deskApi("/api/resolve", { word: ref.v, desk: ref.desk, open: true });
    if (!r || !r.root) throw Object.assign(new Error("not found"), { status: 404 });
    const name = (r.rel || ref.v).split("/").pop();
    if (r.kind === "dir") return { title: name, node: note("A folder: Open shows it."), full: () => c.showBrowse(r.root, r.rel) };
    const j = await get(`/api/browse/${r.root}/file?path=${encodeURIComponent(r.rel)}`), f = j.file || {};
    const node = div("pp-file", `<p class="pp-meta">${esc(r.rel)}</p>`);
    if (f.preview === "html" && f.preview_url) {
      // An HTML page, drawn with nothing of its own let run: no script, no
      // form, no fetch beyond the daemon's own preview of it.
      const fr = document.createElement("iframe");
      fr.className = "pp-frame"; fr.setAttribute("sandbox", ""); fr.setAttribute("referrerpolicy", "no-referrer"); fr.src = f.preview_url;
      node.append(fr);
    } else if (f.preview === "image" && f.preview_url) {
      node.append(Object.assign(document.createElement("img"), { className: "pp-img", src: f.preview_url, alt: name }));
    } else if (f.html) node.append(f.kind === "markdown" ? prose(f.html) : div("pp-code", f.html));
    else node.append(note("Not a file to read here: Open has it."));
    return { title: name, node, full: () => c.showBrowse(r.root, r.rel) };
  },
  async note(ref) {
    const j = await c.deskApi(`/api/desks/${ref.desk}/notes`);
    const n = (j.notes || []).map(x => x.note || x).find(x => +x.id === +ref.v);
    if (!n) throw Object.assign(new Error("gone"), { status: 404 });
    const node = div("pp-note", `<p class="pp-meta">note #${esc(n.id)}${n.state ? ` · ${esc(n.state)}` : ""}</p>`);
    node.append(Object.assign(div("pp-ntext"), { textContent: n.text || n.body || "" }));
    return { title: `Note #${n.id}`, node, full: () => c.showDesk(ref.desk, true) };
  },
  async pr(ref) {
    const a = document.querySelector(`a[href*="/pull/${window.CSS.escape(String(ref.v))}"]`);
    const url = a && /^https:\/\//.test(a.href) ? a.href : "";
    const node = div("pp-link", `<p class="pp-meta">PR ${esc(ref.v)}</p>` + (url ? `<p class="pp-url">${esc(url)}</p><button type="button" class="pp-btn" data-go>Open in the browser ↗</button>` : `<p class="pp-none">Its address is on its desk's thread.</p>`));
    node.querySelector("[data-go]")?.addEventListener("click", () => window.open(url, "_blank", "noopener"));
    return { title: `PR ${ref.v}`, node, full: ref.desk ? () => c.showDesk(ref.desk, true) : null };
  },
  async link(ref) {
    let u;
    try { u = new URL(ref.v); } catch { throw new Error("not an address"); }
    if (!/^https?:$/.test(u.protocol)) throw new Error("not a web address");
    const node = div("pp-link", `<p class="pp-meta">${esc(u.host)}</p><p class="pp-url">${esc(u.href)}</p><button type="button" class="pp-btn" data-go>Open in the browser ↗</button>`);
    node.querySelector("[data-go]").addEventListener("click", () => window.open(u.href, "_blank", "noopener"));
    return { title: u.host.replace(/^www\./, ""), node };
  },
  /** A row of Needs you: its ask, with its buttons, and what it is about. */
  async row(ref) {
    const m = await c.corner(), html = m.rowHtml?.(ref.v) || "", thing = m.peepOf?.(ref.v);
    const node = div("pp-row");
    node.append(div("td-oy pp-ask", `<ul class="cn-list td-ul">${html}</ul>`));
    node.querySelectorAll("[data-oy]").forEach(n => n.removeAttribute("tabindex"));
    let full = null, reply = null, title = "Needs you";
    if (thing) {
      try {
        const out = await KINDS[thing.kind]({ ...thing });
        node.append(out.node);
        full = out.full; reply = out.reply;
        title = out.title || title;
      } catch { /* the ask alone */ }
    }
    return { title, node, full, reply };
  },
  async node(ref) { return { title: ref.title, node: ref.node, full: ref.desk ? () => c.showDesk(ref.desk, true) : null }; },
  async onyou(ref) {
    const d = div("pp-tray"); d.innerHTML = ref.html; d.dataset.h = ref.html;
    return { title: "On you", node: d };
  },
  async none(ref) { return { title: ref.kind, node: note("Nothing to show for that.") }; },
};

/* ---------- Reply ---------- */

/** What the reader selected in the Peep, to go with a Reply as its quote. */
function grabQuote(e) {
  if (!P || e.target.closest(".pp-reply")) return;
  const s = getSelection()?.toString().trim().replace(/\s+/g, " ") || "";
  const q = el.querySelector(".pp-quote");
  if (!q) return;
  if (s && el.querySelector(".pp-body").contains(getSelection().anchorNode)) {
    q.dataset.q = s.slice(0, 240);
    q.hidden = false;
    q.querySelector("span").textContent = `“${q.dataset.q}${s.length > 240 ? "…" : ""}”`;
  }
}
/** The reader's own words, into the panel, when it is at its prompt. */
function reply(r) {
  const foot = el.querySelector(".pp-foot");
  foot.hidden = false;
  foot.innerHTML = `<form class="pp-reply"><p class="pp-quote" hidden><span></span><button type="button" class="pp-ib" data-q-x aria-label="Drop the quote">✕</button></p>
    <textarea rows="2" placeholder="Reply to the panel…" aria-label="Reply to the panel"></textarea>
    <div class="pp-rrow"><small class="pp-said" role="status"></small><span class="pp-gap"></span><button type="submit" class="pp-btn rec">Send <kbd>${MOD}↵</kbd></button></div></form>`;
  const f = foot.firstChild, ta = f.querySelector("textarea"), said = f.querySelector(".pp-said"), q = f.querySelector(".pp-quote");
  f.querySelector("[data-q-x]").addEventListener("click", () => { q.hidden = true; delete q.dataset.q; });
  ta.addEventListener("keydown", e => { if ((e.metaKey || e.ctrlKey) && e.key === "Enter") { e.preventDefault(); f.requestSubmit(); } });
  f.addEventListener("submit", async e => {
    e.preventDefault();
    const text = ta.value.trim();
    if (!text) return ta.focus();
    said.textContent = "Sending…";
    try {
      const j = await c.deskApi(`/api/panes/${encodeURIComponent(r.pane)}/say`, { text, doc: r.doc || "", title: r.title || "", quote: q.hidden ? "" : q.dataset.q || "" });
      if (j.sent === "typed") { said.textContent = "Typed into the panel"; ta.value = ""; q.hidden = true; }
      else said.textContent = `Not sent: ${j.why || "the panel is busy"}. Your words stay here.`;
    } catch (err) { said.textContent = `Not sent: ${c.sayErr(err).why}`; }
  });
}

/* ---------- Walk ---------- */

/** Walk `keys` (row keys of Needs you), or "old": what is folded on Today. */
export async function walk(keys) {
  const m = await c.corner();
  if (keys === "old" || keys === "fresh") keys = m.tdKeys?.()[keys] || [];
  if (!keys?.length) return;
  close(false);
  W = { keys, i: 0, m, t0: Date.now(), done: 0, opener: document.activeElement };
  if (!walkEl) {
    walkEl = document.createElement("div");
    walkEl.className = "pp pp-walk";
    walkEl.innerHTML = `<div class="pp-scrim"></div><section class="pp-box" role="dialog" aria-modal="true" aria-label="Walk" tabindex="-1"><div class="pp-bar"></div><div class="pp-wc td-oy"></div><div class="pp-wpeek"></div>
      <footer class="pp-keys"><span><kbd>↵</kbd> do it</span><span><kbd>Space</kbd> peep</span><span><kbd>l</kbd> later</span><span><kbd>→</kbd> next</span><span><kbd>←</kbd> back</span><span><kbd>z</kbd> undo</span><span><kbd>Esc</kbd> stop</span></footer></section>`;
    document.body.append(walkEl);
    walkEl.addEventListener("keydown", walkKey);
    walkEl.addEventListener("click", e => {
      const ca = e.target.closest('[data-a^="cn-"], [data-a^="tn-"]');
      if (ca) { c.corner().then(m => { m.act(ca.dataset.a, ca); setTimeout(walkRedraw, 650); }); return; }
      if (e.target.closest("[data-w=end]")) endWalk();
      else if (e.target.matches(".pp-scrim")) endWalk();
    });
  }
  walkEl.hidden = false;
  walkDraw();
  walkEl.querySelector(".pp-box").focus({ preventScroll: true });
}
function walkDraw() {
  const box = walkEl.querySelector(".pp-wc"), bar = walkEl.querySelector(".pp-bar");
  walkEl.querySelector(".pp-wpeek").replaceChildren();
  bar.innerHTML = W.keys.map((k, i) => `<i class="${W.m.isSaid?.(k) ? "dn" : i === W.i ? "cu" : ""}"></i>`).join("");
  if (W.i >= W.keys.length) {
    const min = Math.max(1, Math.round((Date.now() - W.t0) / 60000));
    box.innerHTML = `<div class="pp-wend"><p class="pp-t">That's all of it</p><p class="pp-meta">${W.done} of ${W.keys.length} done · ${min} min</p><button type="button" class="pp-btn rec" data-w="end">Done</button></div>`;
    box.querySelector("[data-w=end]").focus();
    return;
  }
  const html = W.m.rowHtml?.(W.keys[W.i]) || "";
  box.innerHTML = html ? `<p class="pp-meta">${W.i + 1} of ${W.keys.length}</p><ul class="cn-list td-ul">${html}</ul>` : `<p class="pp-none">This one is gone already.</p>`;
  box.querySelectorAll("[data-oy]").forEach(n => n.removeAttribute("tabindex"));
}
function walkRedraw() {
  if (!W) return;
  const k = W.keys[W.i];
  if (k && W.m.isSaid?.(k)) { W.done++; setTimeout(() => { if (W && W.keys[W.i] === k) { W.i++; walkDraw(); } }, 500); }
  walkDraw();
}
async function walkKey(e) {
  if (e.target.closest("input, textarea, select")) { if (e.key === "Escape") { e.preventDefault(); e.target.blur(); } return; }
  const card = walkEl.querySelector(".pp-wc"), k = e.key;
  const click = sel => { const b = card.querySelector(sel); if (b) { b.click(); return true; } return false; };
  if (k === "Escape") { e.preventDefault(); e.stopPropagation(); endWalk(); }
  else if (k === "Enter" && W.i < W.keys.length) { e.preventDefault(); if (click(".rec") || click(".cn-opt, .tn-opt")) setTimeout(walkRedraw, 650); }
  else if (k === " ") {
    e.preventDefault();
    const pk = walkEl.querySelector(".pp-wpeek");
    if (pk.childNodes.length) { pk.replaceChildren(); return; }
    const t = W.m.peepOf?.(W.keys[W.i]);
    if (!t) return;
    try { const out = await KINDS[t.kind]({ ...t }); pk.replaceChildren(out.node); } catch { pk.replaceChildren(note("It did not open.")); }
  }
  else if (k === "l") { e.preventDefault(); click(".cn-rx, .tn-x"); }
  else if (k === "z") { e.preventDefault(); if (click(".cn-undo")) setTimeout(walkRedraw, 650); }
  else if (k === "ArrowRight" || k === "j") { e.preventDefault(); if (W.i < W.keys.length) { W.i++; walkDraw(); } }
  else if (k === "ArrowLeft" || k === "k") { e.preventDefault(); if (W.i > 0) { W.i--; walkDraw(); } }
}
function endWalk() {
  const o = W?.opener;
  W = null;
  if (walkEl) walkEl.hidden = true;
  c.corner().then(m => m.redraw?.()).catch(() => {});
  if (o?.isConnected) o.focus({ preventScroll: true });
}

/* ---------- the hover card on a ref ---------- */

function hoverIn(e) {
  const b = e.target.closest?.(".rf");
  if (!b || matchMedia("(hover: none)").matches) return;
  clearTimeout(hcTimer);
  hcTimer = setTimeout(() => card(b), 450);
}
function hoverOut(e) {
  if (!e.target.closest?.(".rf") || e.relatedTarget?.closest?.(".pp-hc")) return;
  clearTimeout(hcTimer);
  if (hc) hc.hidden = true;
}
async function card(b) {
  if (!b.isConnected) return;
  hc ||= Object.assign(document.body.appendChild(document.createElement("div")), { className: "pp-hc", role: "tooltip" });
  const kind = b.dataset.ref, v = b.dataset.v, desk = +b.dataset.d || +b.closest("[data-desk]")?.dataset.desk || 0, key = `${kind}:${desk}:${v}`;
  const head = { file: "A file", note: "A note", pr: "A pull request", link: "A link" }[kind] || "";
  let body = cache.get(key);
  if (body == null) {
    body = esc(v);
    if (kind === "note" && desk) {
      try { const j = await c.deskApi(`/api/desks/${desk}/notes`); const n = (j.notes || []).map(x => x.note || x).find(x => +x.id === +v); if (n) body = esc((n.text || "").slice(0, 280)); } catch {}
    }
    cache.set(key, body);
  }
  if (!b.matches(":hover")) return;
  hc.innerHTML = `<p class="pp-meta">${head}</p><p>${body}</p><p class="pp-meta">A click peeps it</p>`;
  const r = b.getBoundingClientRect();
  hc.style.left = `${Math.min(innerWidth - 300, Math.max(8, r.left))}px`;
  hc.style.top = `${r.bottom + 6 + 120 > innerHeight ? r.top - 6 - 120 : r.bottom + 6}px`;
  hc.hidden = false;
}

/* ---------- the look ---------- */

let styled = false;
function style() {
  if (styled) return;
  styled = true;
  document.head.append(Object.assign(document.createElement("style"), { id: "peep-drawn", textContent: CSS }));
}
/* Hidden wins in every size (2.1.1). .pp.side sets display: block and came
 * after .pp[hidden], which weighs the same, so a Peep at the side -- On
 * you's tray off a desk among them -- stayed drawn once closed: empty, its
 * head still there, and its ✕ and Esc with nothing left to close. */
const CSS = `
.pp { position: fixed; inset: 0; z-index: var(--z-dialog); display: grid; place-items: center; }
.pp[hidden], .pp.side[hidden] { display: none; }
.pp-scrim { position: absolute; inset: 0; background: var(--scrim); }
.pp-box { position: relative; display: flex; flex-direction: column; width: min(760px, calc(100vw - 48px)); height: min(78vh, 900px); box-sizing: border-box; border: 1px solid var(--rule-2); border-radius: var(--r-2); background: var(--bg); box-shadow: var(--shadow); outline: none; overflow: hidden; }
/* At the side the page is still the reader's: no scrim, nothing held. */
.pp.side { inset: 0 0 0 auto; width: min(440px, 100vw); display: block; pointer-events: none; }
.pp.side .pp-scrim { display: none; }
.pp.side .pp-box { width: 100%; height: 100%; border-width: 0 0 0 1px; border-radius: 0; box-shadow: var(--shadow); pointer-events: auto; }
.pp-head { flex: none; display: flex; align-items: center; gap: 4px; min-height: 42px; padding: 0 8px 0 10px; border-bottom: 1px solid var(--rule); }
.pp-steps { display: inline-flex; gap: 2px; margin-right: 4px; }
.pp-steps[hidden] { display: none; }
.pp-crumbs { display: flex; align-items: center; gap: 4px; min-width: 0; overflow: hidden; }
.pp-crumb { flex: none; max-width: 140px; padding: 0 2px; border: 0; background: none; font: inherit; font-size: var(--fs-2); color: var(--fg-3); white-space: nowrap; overflow: hidden; text-overflow: ellipsis; cursor: pointer; }
.pp-crumb:hover { color: var(--fg); }
.pp-crumb::after { content: " ›"; color: var(--fg-3); }
.pp-t { min-width: 0; margin: 0; font-size: var(--fs-3); font-weight: 600; color: var(--fg); white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
.pp-gap { flex: 1; }
.pp-ib { display: inline-grid; place-items: center; min-width: 26px; height: 26px; padding: 0 6px; border: 0; border-radius: var(--r-1); background: none; font: inherit; font-size: var(--fs-2); color: var(--fg-2); cursor: pointer; }
.pp-ib:hover:not([disabled]), .pp-ib[aria-pressed="true"] { background: var(--rule); color: var(--fg); }
.pp-ib[disabled] { opacity: .35; cursor: default; }
.pp-ib[hidden] { display: none; }
.pp-open { border: 1px solid var(--rule-2); }
.pp-body { flex: 1; min-height: 0; overflow: auto; padding: 14px 20px 20px; overscroll-behavior: contain; }
.pp-foot { flex: none; padding: 8px 12px 10px; border-top: 1px solid var(--rule); background: var(--bg-raise); }
.pp-foot[hidden] { display: none; }
.pp-meta { margin: 0 0 8px; font-size: var(--fs-1); color: var(--fg-3); }
.pp-none { margin: 12px 0; color: var(--fg-3); font-size: var(--fs-2); }
.pp-h { margin: 14px 0 4px; font-size: var(--fs-1); font-weight: 600; color: var(--fg-3); }
.pp-ul { list-style: none; margin: 0; padding: 0; }
.pp-ul > li { display: flex; align-items: baseline; gap: 8px; padding: 3px 0; }
.pp-ul small { color: var(--fg-3); font-size: var(--fs-1); }
.pp-link, .pp-btn { padding: 0; border: 0; background: none; font: inherit; color: var(--fg); text-decoration: underline dotted; cursor: pointer; }
.pp-btn { display: inline-flex; align-items: center; gap: 6px; height: 28px; padding: 0 12px; border: 1px solid var(--rule-2); border-radius: var(--r-1); background: var(--bg-raise); font-size: var(--fs-2); text-decoration: none; }
.pp-btn.rec { border-color: var(--fg); background: var(--fg); color: var(--bg); }
.pp .pp-btn kbd:not(.prose kbd) { border: 1px solid currentColor; background: none; color: inherit; opacity: .6; }
.pp-url { margin: 0 0 12px; font-family: var(--mono); font-size: var(--fs-2); color: var(--fg-2); overflow-wrap: anywhere; }
/* A document in a Peep reads smaller than on its page: the Peep is a
   glance, and Open is the page. */
.pp-prose { max-width: none; font-size: var(--fs-4); line-height: 1.6; }
.pp-prose :is(h1, h2, h3, h4) { margin: 1.4em 0 .4em; }
.pp-prose h1 { font-size: 1.4em; }
.pp-prose h2 { font-size: 1.2em; }
.pp-prose h3 { font-size: 1.05em; }
.pp-prose > :first-child { margin-top: 0; }
.pp-prose p, .pp-prose :is(ul, ol) { margin-bottom: .9em; }
.pp-mmd { margin: 10px 0; padding: 14px; border: 1px dashed var(--rule-2); border-radius: var(--r-2); color: var(--fg-3); font-size: var(--fs-2); text-align: center; }
.pp-code { font-family: var(--mono); font-size: var(--fs-2); overflow-x: auto; }
.pp-frame { width: 100%; height: 60vh; border: 1px solid var(--rule); border-radius: var(--r-2); background: var(--bg); }
.pp-img { display: block; max-width: 100%; max-height: 60vh; margin: 0 auto; border-radius: var(--r-1); }
.pp-ntext { white-space: pre-wrap; font-size: var(--fs-3); line-height: 1.5; }
.pp-term { margin: 0; max-height: calc(78vh - 190px); min-height: 180px; overflow: auto; padding: 10px 12px; border-radius: var(--r-2); background: var(--bg-raise); font: 12px/1.45 var(--mono); color: var(--fg); white-space: pre; }
.pp.side .pp-term { max-height: calc(100vh - 210px); }
.pp-panel .pp-st { margin: 6px 0 0; }
.pp-row .pp-ask { margin: -6px -12px 12px; padding-bottom: 10px; border-bottom: 1px solid var(--rule); }
.pp-row .pp-ask .td-ul > li { padding-right: 8px; }
.pp-row .pp-ask .cn-rx { display: none; }
.pp-tray { margin: -14px -20px; }
.pp-tray .oy-tray { width: auto; border: 0; box-shadow: none; animation: none; background: none; }
.pp-tray .oy-scroll { max-height: none; }
/* The Peep's head is the tray's: its own head and ✕ would say it twice. */
.pp-tray .oy-head { display: none; }
.pp-reply textarea { display: block; width: 100%; box-sizing: border-box; resize: vertical; min-height: 44px; padding: 6px 8px; border: 1px solid var(--rule-2); border-radius: var(--r-2); background: var(--bg); font: inherit; font-size: var(--fs-3); color: var(--fg); }
.pp-reply textarea:focus { outline: none; border-color: var(--accent); }
.pp-quote { display: flex; align-items: start; gap: 6px; margin: 0 0 6px; padding: 4px 4px 4px 8px; border-left: 2px solid var(--rule-2); font-size: var(--fs-2); color: var(--fg-2); }
.pp-quote[hidden] { display: none; }
.pp-quote span { flex: 1; min-width: 0; overflow: hidden; display: -webkit-box; -webkit-box-orient: vertical; -webkit-line-clamp: 2; }
.pp-rrow { display: flex; align-items: center; gap: 8px; margin-top: 6px; }
.pp-said { color: var(--fg-3); font-size: var(--fs-1); }
/* Walk: one card in the centre, a bar of how far, the keys under it. */
.pp-walk .pp-box { height: auto; max-height: 82vh; width: min(640px, calc(100vw - 48px)); padding: 16px 18px 12px; }
.pp-bar { display: flex; gap: 3px; margin-bottom: 14px; }
.pp-bar > i { flex: 1; height: 3px; border-radius: var(--r-1); background: var(--rule-2); }
.pp-bar > i.cu { background: var(--fg); }
.pp-bar > i.dn { background: var(--ok); }
.pp-wc .td-ul > li { padding: 4px 0; background: none !important; }
.pp-wc .cn-rx { display: none; }
.pp-wpeek:not(:empty) { max-height: 40vh; overflow: auto; margin-top: 10px; padding-top: 10px; border-top: 1px solid var(--rule); }
.pp-wend { padding: 24px 0 12px; text-align: center; }
.pp-wend .pp-t { font-size: var(--fs-4, 18px); white-space: normal; margin-bottom: 6px; }
.pp-keys { display: flex; flex-wrap: wrap; gap: 4px 14px; margin-top: 14px; padding-top: 10px; border-top: 1px solid var(--rule); font-size: var(--fs-1); color: var(--fg-3); }
.pp-hc { position: fixed; z-index: var(--z-tip); width: 290px; padding: 8px 10px; border: 1px solid var(--rule-2); border-radius: var(--r-2); background: var(--bg-raise); box-shadow: var(--shadow); font-size: var(--fs-2); color: var(--fg); pointer-events: none; }
.pp-hc[hidden] { display: none; }
.pp-hc p { margin: 0; overflow-wrap: anywhere; }
.pp-hc p + p { margin-top: 4px; }
@media (prefers-reduced-motion: reduce) { .pp-box { animation: none; } }
`;
