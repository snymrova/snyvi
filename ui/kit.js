/* ui/kit.js: the kit (plan bc3cece875, layer 2). A lazy chunk: a screen built
 * on it fetches it, with lit-html, when it opens.
 *
 * Every screen was drawing its own rows, heads, buttons, tabs, badges and
 * empty lines (ten row families, fifteen button families, twenty empty-state
 * classes, counted on 1.80). This is the one of each. A component is a
 * function that returns a lit template and one block of CSS below under its
 * `k-` name; nothing here knows what screen it is on.
 *
 * Two things make it cheap to keep on screen all day:
 *   - templates are keyed (`repeat`), so a change to one row touches one row,
 *     where `innerHTML =` rebuilt the list and lost focus and scroll;
 *   - `list` draws only the rows in view. Five hundred documents are about
 *     thirty rows of DOM, whatever the length.
 */
const L = await import(`/assets/lit.js${new URL(import.meta.url).search}`);
export const { html, svg, render, nothing, repeat } = L;

/** A store: one object, patched; a subscriber hears once per turn however
 *  many keys moved, and only if one of the keys it named did. */
export function createStore(state) {
  const subs = new Set();
  let dirty = new Set(), queued = false;
  const flush = () => {
    queued = false;
    const d = dirty; dirty = new Set();
    for (const s of [...subs]) if (!s.keys || s.keys.some(k => d.has(k))) s.fn(state, d);
  };
  return {
    state,
    set(patch) {
      for (const k in patch) if (state[k] !== patch[k]) { state[k] = patch[k]; dirty.add(k); }
      if (dirty.size && !queued) { queued = true; queueMicrotask(flush); }
    },
    on(keys, fn) { const s = { keys, fn }; subs.add(s); return () => subs.delete(s); },
  };
}

/* Icons: Lucide's grammar (24 box, 2 px round stroke), the subset in use. */
const ICONS = {
  doc: svg`<path d="M14 2.5H6.5a2 2 0 0 0-2 2v15a2 2 0 0 0 2 2h11a2 2 0 0 0 2-2V8z"/><path d="M14 2.5V8h5.5M9 13h6M9 16.5h6"/>`,
  find: svg`<circle cx="11" cy="11" r="6.5"/><path d="m20.5 20.5-4.9-4.9"/>`,
  x: svg`<path d="M6 6l12 12M18 6 6 18"/>`,
  pin: svg`<path d="M9 3.5h6l-1 6 3.5 3.5h-11L10 9.5zM12 13v7.5"/>`,
  open: svg`<path d="M14 4h6v6M20 4l-9 9M18 14v4a2 2 0 0 1-2 2H6a2 2 0 0 1-2-2V8a2 2 0 0 1 2-2h4"/>`,
  folder: svg`<path d="M3.5 18.5v-13h6l2 2.5h9v10.5z"/>`,
  save: svg`<path d="M12 4v11M7 10.5l5 5 5-5M4.5 20h15"/>`,
  more: svg`<circle cx="5.5" cy="12" r="1"/><circle cx="12" cy="12" r="1"/><circle cx="18.5" cy="12" r="1"/>`,
  "eye-off": svg`<path d="M10.7 5.1A10.4 10.4 0 0 1 21.9 12a10.8 10.8 0 0 1-1.4 2.2M14.1 14.2a3 3 0 0 1-4.2-4.2M17.5 17.5A10.4 10.4 0 0 1 2.1 12a10.4 10.4 0 0 1 4.4-5.5M2 2l20 20"/>`,
};
export const icon = (k, px = 16) => html`<svg class="k-ico" viewBox="0 0 24 24" width=${px} height=${px} fill="none" stroke="currentColor" stroke-width=${+(36 / px).toFixed(2)} stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">${ICONS[k]}</svg>`;

/** A count. `tone`: "" (quiet), "accent" (yours to read), "warn" (waits on you). */
export const badge = (n, tone = "") => n ? html`<span class="k-badge ${tone}">${n}</span>` : nothing;

/** A Row: one line, or a title over a line of facts. 28 px, or 44 with `sub`. */
export const row = ({ title, sub, lead, end, on = false, mark = false, tab = false, attrs = {} }) => html`
  <div class="k-row ${sub ? "two" : ""} ${on ? "on" : ""}" role="option" aria-selected=${on ? "true" : "false"} tabindex=${on || tab ? 0 : -1} data-k=${attrs.k ?? nothing} data-id=${attrs.id ?? nothing}>
    ${lead ?? (mark ? html`<i class="k-dot"></i>` : html`<i class="k-dot off"></i>`)}
    <span class="k-row-m"><span class="k-row-t">${title}</span>${sub ? html`<span class="k-row-s">${sub}</span>` : nothing}</span>
    ${end ? html`<span class="k-row-e">${end}</span>` : nothing}
  </div>`;

/** A Section head: a name, a count, and what can be done to the section. */
export const section = (name, { count, acts } = {}) => html`<div class="k-sec-h"><span class="k-sec-n">${name}</span>${count != null ? html`<span class="k-sec-c">${count}</span>` : nothing}<span class="k-gap"></span>${acts ?? nothing}</div>`;

/** A Button. `kind`: "" (plain), "primary", "quiet". One per job on a screen is primary. */
export const button = (label, { kind = "", ico, on, key, disabled = false } = {}) => html`<button type="button" class="k-btn ${kind}" ?disabled=${disabled} data-key=${key ?? nothing} @click=${on}>${ico ? icon(ico, 14) : nothing}${label}</button>`;

/** Tabs: views of one thing. The current one is underlined in the accent. */
export const tabs = (items, cur, pick) => html`<div class="k-tabs" role="tablist">${items.map(([k, name, n]) => html`<button type="button" role="tab" aria-selected=${k === cur ? "true" : "false"} tabindex=${k === cur ? 0 : -1} @click=${() => pick(k)}>${name}${n ? html`<span class="k-tabs-n">${n}</span>` : nothing}</button>`)}</div>`;

/** A Field: one line of text, with an icon and a way to clear it. */
export const field = ({ value, placeholder, label, input, ico = "find", key }) => html`<label class="k-field">${icon(ico, 14)}<input type="search" .value=${value} placeholder=${placeholder} aria-label=${label || placeholder} data-key=${key ?? nothing} spellcheck="false" autocomplete="off" @input=${e => input(e.target.value)}></label>`;

/** What a list says when it has nothing: one line, and at most one way on. */
export const empty = (text, act) => html`<div class="k-empty"><span>${text}</span>${act ?? nothing}</div>`;

/** A list that draws only what is in view. `scroller` is what scrolls (the
 *  Stage), `host` where the rows go; every row is `rowH` tall, which is what
 *  lets the length be known without drawing it. Returns `set(items)`, `see(i)`
 *  (bring a row into view) and `end()`. */
export function list(host, { scroller, rowH, key, draw, over = 6, pad = 0 }) {
  let items = [], from = -1, to = -1, drawn = null, raf = 0, extra = null;
  const paint = () => {
    raf = 0;
    const port = scroller.getBoundingClientRect(), box = host.getBoundingClientRect();
    const y = Math.max(0, port.top + pad - box.top);
    const a = Math.max(0, Math.floor(y / rowH) - over), b = Math.min(items.length, Math.ceil((y + port.height) / rowH) + over);
    if (a === from && b === to && drawn === items && !extra) return;
    from = a; to = b; drawn = items; extra = null;
    render(html`<div class="k-list" role="listbox" style="height:${items.length * rowH}px"><div class="k-list-w" style="transform:translateY(${a * rowH}px)">${repeat(items.slice(a, b), key, (it, i) => draw(it, a + i))}</div></div>`, host);
  };
  const soon = () => { raf ||= requestAnimationFrame(paint); };
  scroller.addEventListener("scroll", soon, { passive: true });
  const ro = new ResizeObserver(soon); ro.observe(scroller);
  return {
    set(next) { items = next; extra = 1; paint(); },
    again() { extra = 1; paint(); },
    see(i) {
      const port = scroller.getBoundingClientRect(), top = host.getBoundingClientRect().top + i * rowH;
      if (top < port.top + pad) scroller.scrollTop += top - port.top - pad;
      else if (top + rowH > port.bottom) scroller.scrollTop += top + rowH - port.bottom;
      paint();
    },
    end() { cancelAnimationFrame(raf); scroller.removeEventListener("scroll", soon); ro.disconnect(); render(nothing, host); },
  };
}

const CSS = `
.k-ico { flex: none; }
.k-gap { flex: 1; }
.k-badge { flex: none; min-width: 8px; padding: 0 var(--sp-3); border-radius: var(--r-pill); background: var(--rule); color: var(--fg-2); font-size: var(--fs-1); font-weight: 600; line-height: 16px; text-align: center; font-variant-numeric: tabular-nums; }
.k-badge.accent { background: var(--accent); color: var(--on-accent); }
.k-badge.warn { background: none; color: var(--warn); padding: 0; }
.k-row { box-sizing: border-box; display: flex; align-items: center; gap: var(--sp-4); height: 28px; padding: 0 var(--sp-4); border-radius: var(--r-1); color: var(--fg); cursor: pointer; }
.k-row.two { height: 44px; }
.k-row:hover { background: var(--rule); }
.k-row.on { background: var(--accent-bg); box-shadow: inset 2px 0 0 var(--accent); }
.k-row:focus-visible { outline: none; box-shadow: inset 0 0 0 2px var(--accent); }
.k-row-m { flex: 1; min-width: 0; display: flex; flex-direction: column; justify-content: center; gap: 1px; }
.k-row-t { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; font-size: var(--fs-3); font-weight: var(--fw-row); }
.k-row-s { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; font-size: var(--fs-2); color: var(--fg-3); }
.k-row-e { flex: none; display: flex; align-items: center; gap: var(--sp-4); font-size: var(--fs-2); color: var(--fg-3); font-variant-numeric: tabular-nums; }
.k-dot { flex: none; width: 6px; height: 6px; border-radius: 50%; background: var(--accent); }
.k-dot.off { background: none; }
.k-row:has(.k-dot:not(.off)) .k-row-t { font-weight: 600; }
.k-sec-h { display: flex; align-items: center; gap: var(--sp-4); height: 28px; padding: 0 var(--sp-4); font-size: var(--fs-1); font-weight: 600; color: var(--fg-3); }
.k-sec-c { font-variant-numeric: tabular-nums; }
.k-sec-h .k-btn { height: 24px; padding: 0 var(--sp-3); font-size: var(--fs-2); font-weight: 500; }
.k-btn { display: inline-flex; align-items: center; gap: var(--sp-3); height: 28px; padding: 0 var(--sp-6); border: 1px solid var(--rule-2); border-radius: var(--r-1); background: var(--bg-raise); color: var(--fg); font: inherit; font-size: var(--fs-3); font-weight: 500; white-space: nowrap; cursor: pointer; transition: background var(--t), border-color var(--t); }
.k-btn:hover { background: var(--rule); }
.k-btn:active { transform: translateY(1px); }
.k-btn.primary { border-color: transparent; background: var(--accent); color: var(--on-accent); font-weight: 600; }
.k-btn.primary:hover { background: color-mix(in oklab, var(--accent), var(--fg) 12%); }
.k-btn.quiet { border-color: transparent; background: none; color: var(--fg-2); }
.k-btn.quiet:hover { background: var(--rule); color: var(--fg); }
.k-btn:disabled { opacity: .45; cursor: default; }
.k-tabs { display: flex; align-items: stretch; gap: var(--sp-7); height: 36px; border-bottom: 1px solid var(--rule); }
.k-tabs > button { display: flex; align-items: center; gap: var(--sp-3); padding: 0; border: 0; background: none; color: var(--fg-3); font: inherit; font-size: var(--fs-3); cursor: pointer; transition: color var(--t); }
.k-tabs > button:hover { color: var(--fg); }
.k-tabs > button[aria-selected="true"] { color: var(--fg); font-weight: 600; box-shadow: inset 0 -2px 0 var(--accent); }
.k-tabs-n { font-size: var(--fs-1); font-weight: 600; color: var(--fg-3); font-variant-numeric: tabular-nums; }
.k-field { display: flex; align-items: center; gap: var(--sp-3); height: 28px; padding: 0 var(--sp-4); border: 1px solid var(--rule-2); border-radius: var(--r-1); background: var(--bg-raise); color: var(--fg-3); transition: border-color var(--t); }
.k-field:focus-within { border-color: var(--accent); }
.k-field > input { flex: 1; min-width: 0; border: 0; background: none; color: var(--fg); font: inherit; font-size: var(--fs-3); outline: none; }
.k-field > input::placeholder { color: var(--fg-3); }
.k-empty { display: flex; align-items: center; gap: var(--sp-4); min-height: 44px; padding: 0 var(--sp-4); color: var(--fg-3); font-size: var(--fs-3); }
.k-list { position: relative; }
.k-list-w { will-change: transform; }
`;
{ const s = document.createElement("style"); s.dataset.kit = ""; s.textContent = CSS; document.head.append(s); }
