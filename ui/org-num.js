/* Numbers (plan f25cf31d68, parts 3 and 4): the figures an organization
 * watches, its dashboards drawn, the tiles at the head of Today, and the
 * source behind every number.
 *
 * A chunk org.js fetches as it opens, like org-run.js: `draw(c, what)` gives
 * a view's HTML, `click(c, button)` takes a press and says whether it was its
 * own, `load(c)` reads what Numbers shows (`/org/numbers`), `open(c, view)`
 * reads what one dashboard or one figure needs, and `after(c)` runs once the
 * HTML is in the page (the count-up). `c` is org.js's `numCtx`.
 *
 * Everything is drawn here as SVG from the daemon's values: no library. A
 * number with no value, or a panel naming a figure that is not there, is
 * drawn as waiting, never as zero. A number is a button: pressed, it says
 * where it came from and when, and its last values, in a box laid over the
 * page so nothing under it moves.
 */

const STYLE = `
.org-nt { display: grid; grid-template-columns: repeat(auto-fill, minmax(170px, 1fr)); gap: 10px; margin: 12px 0; }
.org-nt.today { height: 86px; grid-template-rows: 86px; grid-auto-rows: 86px; overflow: hidden; margin: 10px 0 2px; }
.org-ti { position: relative; padding: 9px 12px; border: 1px solid var(--rule); border-radius: var(--r-md); background: var(--bg-raise); min-width: 0; height: 100%; box-sizing: border-box; }
.org-ti .n { display: block; color: var(--fg-3); font-size: var(--fs-micro); white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
.org-ti .v { font-size: var(--fs-h3); font-weight: 650; font-variant-numeric: tabular-nums; }
.org-ti small { display: block; color: var(--fg-3); font-size: var(--fs-micro); white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
.org-ti svg { position: absolute; right: 10px; bottom: 9px; width: 70px; height: 24px; }
.org-nv { padding: 0; border: 0; background: none; color: inherit; font: inherit; cursor: pointer; border-bottom: 1px dotted var(--fg-3); font-variant-numeric: tabular-nums; }
.org-nv.wait { color: var(--fg-3); border-bottom-style: dashed; }
.org-pn { position: relative; margin: 14px 0; padding: 12px 14px; border: 1px solid var(--rule); border-radius: var(--r-md); background: var(--bg-raise); }
.org-pn h4 { margin: 0 0 6px; font-size: var(--fs-ui); display: flex; gap: 8px; align-items: baseline; }
.org-pn h4 small { margin-left: auto; font-weight: 400; }
.org-pn svg { display: block; width: 100%; height: auto; overflow: visible; }
.org-pn svg text { font-size: 11px; fill: var(--fg-3); font-family: inherit; }
.org-main svg .ln, .org-nt svg .ln { fill: none; stroke-width: 2; vector-effect: non-scaling-stroke; }
.org-main svg .pl { fill: none; stroke: var(--fg-3); stroke-width: 1.5; stroke-dasharray: 5 4; vector-effect: non-scaling-stroke; }
.org-pn .ev { stroke: var(--rule-2); stroke-width: 1; }
.org-pn .gl { stroke: var(--ok); stroke-width: 1; stroke-dasharray: 2 3; }
.org-key { display: flex; gap: 12px; flex-wrap: wrap; margin: 6px 0 0; font-size: var(--fs-micro); color: var(--fg-3); }
.org-key i { display: inline-block; width: 10px; height: 3px; margin-right: 5px; vertical-align: middle; border-radius: var(--r-xs); }
.org-fu { display: grid; grid-template-columns: minmax(80px, 140px) minmax(0, 1fr) minmax(170px, auto); gap: 6px 10px; align-items: center; }
.org-fu .b { height: 18px; border-radius: var(--r-xs); background: var(--accent); opacity: .75; }
.org-fu .w { background: var(--warn); opacity: 1; }
.org-fu small { color: var(--fg-3); }
.org-src { position: absolute; z-index: 5; left: 0; min-width: min(320px, 80vw); top: calc(100% + 4px); padding: 9px 12px; border: 1px solid var(--rule-2); border-radius: var(--r-md); background: var(--bg); box-shadow: var(--shadow); font-size: var(--fs-small); }
.org-pn > .org-src { left: 14px; right: 14px; top: 34px; }
.org-fl2 > .org-srow { grid-column: 1 / -1; height: 0; padding: 0; border: 0; overflow: visible; position: relative; display: block; }
.org-srow > .org-src { top: -4px; right: 0; }
.org-src .vals { display: flex; gap: 6px; flex-wrap: wrap; margin-top: 6px; }
.org-src .vals span { padding: 1px 7px; border-radius: var(--r-xs); background: var(--rail); font-variant-numeric: tabular-nums; }
.org-fl2 { display: grid; grid-template-columns: minmax(0, 1.3fr) minmax(0, 1.1fr) minmax(0, 1fr) minmax(0, 1fr) minmax(0, .8fr) 80px; gap: 0 12px; align-items: center; }
.org-fl2 > * { padding: 7px 0; border-top: 1px solid var(--rule); min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; align-self: stretch; display: flex; flex-direction: column; justify-content: center; align-items: flex-start; }
.org-fl2 > .w { white-space: normal; overflow-wrap: anywhere; }
.org-fl2 small { display: block; font-size: var(--fs-micro); }
.org-fl2 .cl { display: -webkit-box; -webkit-line-clamp: 2; -webkit-box-orient: vertical; overflow: hidden; }
.org-fl2 > .t { border-top: 0; font-size: var(--fs-micro); color: var(--fg-3); text-transform: uppercase; letter-spacing: .05em; }
.org-fl2 svg { width: 80px; height: 22px; display: block; }
@keyframes org-draw { from { stroke-dashoffset: var(--len); } to { stroke-dashoffset: 0; } }
.org-new { stroke-dasharray: var(--len); animation: org-draw var(--dur-moment) var(--ease-out) both; }
@media (prefers-reduced-motion: reduce) { .org-new { animation: none; stroke-dasharray: none; } }
`;

export function style() {
  if (document.getElementById("org-num-style")) return;
  const s = document.createElement("style");
  s.id = "org-num-style"; s.textContent = STYLE;
  document.head.append(s);
}

/* The series' colours: the accent, then the theme's own tones. */
const COLORS = ["var(--accent)", "var(--ok)", "var(--warn)", "var(--fg-2)", "#8a7fd0", "#c97b5a"];
const still = () => matchMedia("(prefers-reduced-motion: reduce)").matches;

/** A number as people read it: 45,210 · 3.4 · 0.125. */
export function fmt(v) {
  if (v == null || !isFinite(v)) return "—";
  const a = Math.abs(v);
  return v.toLocaleString("en-US", { maximumFractionDigits: a >= 1000 ? 0 : a >= 10 ? 1 : 3 });
}
const unit = (f, v) => f.unit === "%" ? `${fmt(v)}%` : f.unit ? `${fmt(v)} ${f.unit}` : fmt(v);
const ageOf = at => {
  if (!at) return "brought in";
  const s = Math.max(0, Date.now() / 1000 - at);
  return s < 60 ? "just now" : s < 3600 ? `${Math.floor(s / 60)} min ago` : s < 86400 ? `${Math.floor(s / 3600)} h ago` : `${Math.floor(s / 86400)} days ago`;
};
const delta = f => {
  const l = f.latest, w = f.week_ago;
  if (!l || w == null || w === 0) return "";
  const p = (l.value - w) / Math.abs(w) * 100;
  return `${p >= 0 ? "+" : ""}${p.toFixed(Math.abs(p) < 10 ? 1 : 0)}% in 7 days`;
};

/** What Numbers shows, read with the rest. */
export async function load(c) {
  const s = c.S;
  s.nd = await c.api("/numbers").catch(() => s.nd || null);
  // What is open is read again too, so a value that arrives shows where it is looked at.
  if (/^(numbers|dashboards)\//.test(s.key || "")) await open(c, "", s.key, true);
  else if (s.view === "numbers" && s.ntab) await open(c, "numbers", "", true);
}

const figs = c => c.S.nd?.figures || [];
const fig = (c, key) => figs(c).find(f => f.key === key);

/** What the left side says beside Numbers: crossings still open. */
export function counts(c) {
  const open = (c.S.nd?.crossings || []).filter(x => !x.cleared_at).length;
  return { numbers: open ? `${open} crossed` : "" };
}

/** Today's rows: a watch that crossed this week, once each. */
export function today(c) {
  const { esc } = c.S.ctx;
  return (c.S.nd?.crossings || []).slice(0, 6).map(x => ["watched", `<div class="org-li"><div>${esc(x.line)}<small>${c.when(x.at)}${x.cleared_at ? " · back since" : ""}</small></div><span class="org-u"><button class="l" data-go="${x.key}">Open</button></span></div>`]);
}

// ---------- the small drawings ----------

/* Points of a series in a box: x by date across the window, y by value. */
function scale(series, w, h, lo, hi, d0, d1) {
  const t = d => Date.parse(d + "T00:00:00Z") / 86400000;
  const [a, b] = [t(d0), t(d1)], span = b - a || 1, vs = hi - lo || 1;
  return series.map(([d, v]) => [((t(d) - a) / span) * w, h - ((v - lo) / vs) * h]);
}
const path = pts => pts.map(([x, y], i) => `${i ? "L" : "M"}${x.toFixed(1)},${y.toFixed(1)}`).join("");

/** A sparkline of one series. Its last segment draws itself once, when new. */
function spark(series, color = "var(--accent)", fresh = false) {
  // One value is no line: drawing it flat would say it held still.
  if (!(series?.length > 1)) return "";
  const vs = series.map(s => s[1]), lo = Math.min(...vs), hi = Math.max(...vs);
  const pts = scale(series, 70, 22, lo, hi, series[0][0], series.at(-1)[0]).map(([x, y]) => [x, y + 1]);
  const last = pts.length > 1 && fresh ? `<path class="ln org-new" style="--len:80;stroke:${color}" d="${path(pts.slice(-2))}"/>` : "";
  return `<svg viewBox="0 0 70 24" aria-hidden="true"><path class="ln" style="stroke:${color}" d="${path(fresh ? pts.slice(0, -1) : pts)}"/>${last}</svg>`;
}

/** A number as a button that says where it came from. */
function num(c, f, v = f.latest?.value, at = "") {
  if (f.latest == null) return `<button class="org-nv wait" data-nsrc="${f.key}${at}" aria-label="${c.S.ctx.esc(f.title)}: no value yet">waiting</button>`;
  return `<button class="org-nv" data-nsrc="${f.key}${at}" data-count="${v}">${unit(f, v)}</button>`;
}

/** The box a pressed number opens: its source, its age, its last values. */
function source(c, f) {
  const { esc } = c.S.ctx, l = f.latest;
  const vals = (f.series || []).slice(-6).reverse().map(([d, v]) => `<span>${d.slice(5)} ${fmt(v)}</span>`).join("");
  return `<div class="org-src" role="dialog" aria-label="Where this number came from"><b>${esc(f.title)}</b> · ${esc(f.key)}
    <div class="org-mu">${l ? `${esc(l.source || f.source || "no source given")} · ${l.date} · ${ageOf(l.at)}` : `no value yet${f.source ? ` · comes from ${esc(f.source)}` : ""}`}${f.goal != null ? ` · goal ${unit(f, f.goal)}` : ""}${f.planned != null ? ` · plan ${fmt(f.planned)}` : ""}</div>
    ${vals ? `<div class="vals">${vals}</div>` : ""}<div style="margin-top:6px"><button class="l" data-go="${f.key}">Open the figure</button> · <button class="l" data-nsrc="">Close</button></div></div>`;
}

/** A panel's age: its freshest figure's. */
const panelAge = fs => { const at = Math.max(0, ...fs.map(f => f.latest?.at || 0)); return at ? ageOf(at) : fs.some(f => f.latest) ? "brought in" : ""; };

function tile(c, f, open) {
  const { esc } = c.S.ctx;
  return `<div class="org-ti"><span class="n">${esc(f.title)}</span>${num(c, f)}<small>${f.latest ? esc(delta(f) || f.latest.date) : esc(f.source || "no value yet")}</small>${spark(f.series)}${open === f.key ? source(c, f) : ""}</div>`;
}

/* A plan's value on a day, as the daemon reads one (`number::plan_at`):
 * a straight line between its points, none before it starts, its last
 * value after it ends. */
function planAt(series, d) {
  const t = x => Date.parse(x + "T00:00:00Z");
  if (!series.length || d < series[0][0]) return null;
  for (let i = 0; i + 1 < series.length; i++) {
    const [a, va] = series[i], [b, vb] = series[i + 1];
    if (d <= b) return va + (vb - va) * ((t(d) - t(a)) / ((t(b) - t(a)) || 1));
  }
  return series.at(-1)[1];
}

/* A plan cut to the days the figures have: a plan to next June must not
 * squeeze this month into a corner. */
function clip(series, d0, d1) {
  const a = planAt(series, d0), b = planAt(series, d1);
  return [...(a == null ? [] : [[d0, a]]), ...series.filter(([d]) => d > d0 && d < d1), ...(b == null || d1 === d0 ? [] : [[d1, b]])];
}

function line(c, p, open) {
  const { esc } = c.S.ctx, W = 600, H = 170;
  const own = p.figures.flatMap(f => f.series || []);
  // Every day (`days: all`): the plan runs to its end, as far as the goal. A window: the plan is cut to it.
  const whole = p.days === 0, plan0 = p.planned?.series || [];
  const span = [...(own.length ? own : plan0), ...(whole ? plan0 : [])].map(s => s[0]).sort();
  if (!span.length) return `<div class="org-em">No values in this window yet.</div>`;
  const d0 = span[0], d1 = span.at(-1);
  const planned = plan0.length ? (whole ? plan0 : clip(plan0, d0, d1)) : [];
  const all = [...own, ...planned];
  const last = own.length ? own.map(s => s[0]).sort().at(-1) : d1, planNow = plan0.length ? planAt(plan0, last) : null;
  const goals = p.figures.map(f => f.goal).filter(g => g != null);
  const vs = [...all.map(s => s[1]), ...goals.filter(g => g <= Math.max(...all.map(s => s[1])) * 1.5)];
  let lo = Math.min(...vs), hi = Math.max(...vs);
  if (lo > 0 && lo < hi * 0.5) lo = 0;
  const pad = (hi - lo) * 0.08 || 1; hi += pad; lo = lo === 0 ? 0 : lo - pad;
  const y = v => H - ((v - lo) / (hi - lo)) * H;
  const t = d => Date.parse(d + "T00:00:00Z"), xs = d => ((t(d) - t(d0)) / ((t(d1) - t(d0)) || 1)) * W;
  const ev = (p.events || []).filter(([d]) => d >= d0 && d <= d1).map(([d, words]) => `<line class="ev" x1="${xs(d)}" x2="${xs(d)}" y1="0" y2="${H}"><title>${esc(d)}: ${esc(words)}</title></line>`).join("");
  const gl = goals.filter(g => g >= lo && g <= hi).map(g => `<line class="gl" x1="0" x2="${W}" y1="${y(g)}" y2="${y(g)}"/><text x="${W}" y="${y(g) - 3}" text-anchor="end">goal ${fmt(g)}</text>`).join("");
  const plan = planned.length > 1 ? `<path class="pl" d="${path(scale(planned, W, H, lo, hi, d0, d1))}"/>` : "";
  const lines = p.figures.map((f, i) => f.series?.length ? `<path class="ln" style="stroke:${COLORS[i % COLORS.length]}" d="${path(scale(f.series, W, H, lo, hi, d0, d1))}"/>` : "").join("");
  const key = [...p.figures.map((f, i) => `<span><i style="background:${COLORS[i % COLORS.length]}"></i>${esc(f.title)} ${num(c, f, undefined, `@${p.i}`)}</span>`), ...(planned.length ? [`<span><i style="background:var(--fg-3)"></i>plan: ${esc(p.planned.title)} ${planNow == null ? "starts later" : `${num(c, p.planned, planNow, `@${p.i}`)} on ${esc(last)}`}</span>`] : [])].join("");
  const opened = [...p.figures, p.planned].find(f => f && open === `${f.key}@${p.i}`);
  return `<svg viewBox="-34 -6 ${W + 40} ${H + 22}" role="img" aria-label="${esc(p.title || "A line of figures")}">
      <text x="-6" y="${y(hi - pad) + 4}" text-anchor="end">${fmt(hi - pad)}</text><text x="-6" y="${H}" text-anchor="end">${fmt(lo)}</text>
      <line class="ev" x1="0" x2="${W}" y1="${H}" y2="${H}"/>${ev}${gl}${plan}${lines}
      <text x="0" y="${H + 15}">${d0}</text><text x="${W}" y="${H + 15}" text-anchor="end">${d1}</text></svg>
    <div class="org-key">${key}</div>${opened ? source(c, opened) : ""}`;
}

/* One figure in buckets of a day, a week or a month: its last value, or the sum. */
function buckets(series, by, how) {
  const key = d => by === "month" ? d.slice(0, 7) : by === "day" ? d : (() => { const t = new Date(d + "T00:00:00Z"), wd = (t.getUTCDay() + 6) % 7; t.setUTCDate(t.getUTCDate() - wd); return t.toISOString().slice(0, 10); })();
  const m = new Map();
  for (const [d, v] of series) { const k = key(d); m.set(k, how === "sum" ? (m.get(k) || 0) + v : v); }
  return [...m];
}

function bars(c, p, open) {
  const { esc } = c.S.ctx, W = 600, H = 150;
  const rows = p.figures.length === 1 ? buckets(p.figures[0].series || [], p.by || "week", p.how || "last") : p.figures.map(f => [f.title, f.latest?.value ?? 0]);
  if (!rows.length) return `<div class="org-em">No values in this window yet.</div>`;
  const hi = Math.max(...rows.map(r => r[1]), 0) || 1, bw = W / rows.length;
  const rects = rows.map(([label, v], i) => { const h = (v / hi) * H; return `<rect x="${i * bw + bw * 0.15}" y="${H - h}" width="${bw * 0.7}" height="${h}" rx="2" fill="var(--accent)" opacity=".8"><title>${esc(label)}: ${fmt(v)}</title></rect>${rows.length <= 14 ? `<text x="${i * bw + bw / 2}" y="${H - h - 4}" text-anchor="middle">${fmt(v)}</text>` : ""}`; }).join("");
  const labels = rows.length <= 14 ? rows.map(([label], i) => `<text x="${i * bw + bw / 2}" y="${H + 14}" text-anchor="middle">${esc(String(label).length > 10 ? String(label).slice(5) : label)}</text>`).join("") : `<text x="0" y="${H + 14}">${esc(rows[0][0])}</text><text x="${W}" y="${H + 14}" text-anchor="end">${esc(rows.at(-1)[0])}</text>`;
  const opened = p.figures.find(f => open === `${f.key}@${p.i}`);
  return `<svg viewBox="0 -14 ${W} ${H + 32}" role="img" aria-label="${esc(p.title || "Bars")}">${rects}${labels}</svg>
    <div class="org-key">${p.figures.map(f => `<span>${esc(f.title)} ${num(c, f, undefined, `@${p.i}`)}</span>`).join("")}</div>${opened ? source(c, opened) : ""}`;
}

function funnel(c, p, open) {
  const { esc } = c.S.ctx, hi = Math.max(...p.steps.map(s => s.value || 0)) || 1;
  const byKey = k => p.figures.find(f => f.key === k);
  const rows = p.steps.map(s => {
    const f = byKey(s.key) || { key: s.key, title: s.title, latest: s.value == null ? null : { value: s.value } };
    const rate = s.rate == null ? "" : `${(s.rate * 100).toFixed(1)}%${s.plan != null ? ` <small>plan ${(s.plan * 100).toFixed(1)}%</small>` : ""}`;
    return `<div>${esc(s.title)}</div><div><div class="b${s.weak ? " w" : ""}" style="width:${Math.max(1, (s.value || 0) / hi * 100)}%"></div></div><div>${num(c, f, s.value, `@${p.i}`)} ${rate}${s.weak ? ` <b class="org-wn">weakest</b>` : ""}</div>`;
  }).join("");
  const opened = p.figures.find(f => open === `${f.key}@${p.i}`);
  return `<div class="org-fu">${rows}</div>${opened ? source(c, opened) : ""}`;
}

function table(c, p, open) {
  const { esc } = c.S.ctx;
  if (p.items?.length || p.names?.[0]?.startsWith("goals/")) {
    const items = p.items || [], done = items.filter(i => i.done).length;
    return `<div class="org-mu">${done} of ${items.length} done</div><div class="org-card">${items.map(i => `<div class="org-li"><b class="${i.done ? "org-ok" : "org-mu"}">${i.done ? "✓" : "○"}</b><div>${i.key ? `<button class="l t" data-go="${i.key}">${esc(i.title)}</button>` : esc(i.title)}</div>${i.state ? `<span class="org-tag">${esc(i.state)}</span>` : ""}</div>`).join("") || `<div class="org-li org-mu">No tasks and no checklist yet.</div>`}</div>`;
  }
  const opened = p.figures.find(f => open === `${f.key}@${p.i}`);
  return `<div class="org-fl2"><span class="t">Figure</span><span class="t">Value</span><span class="t">Goal</span><span class="t">Source</span><span class="t">Age</span><span class="t">7 days</span>
    ${p.figures.map(f => `<div class="w"><button class="l t" data-go="${f.key}">${esc(f.title)}</button></div><div>${num(c, f, undefined, `@${p.i}`)}</div><div>${f.goal != null ? unit(f, f.goal) : "—"}</div><div class="org-mu w"><span class="cl">${esc(f.latest?.source || f.source || "—")}</span></div><div class="org-mu">${f.latest ? ageOf(f.latest.at) : "waiting"}</div><div>${esc(delta(f).replace(" in 7 days", "")) || "—"}</div>${opened === f ? `<div class="org-srow">${source(c, f)}</div>` : ""}`).join("")}</div>`;
}

/** One panel drawn, with its title and its age. */
function panel(c, p, i) {
  const { esc } = c.S.ctx, open = c.S.nsrc;
  p.i = i;
  const head = `<h4>${esc(p.title || (p.kind === "text" ? "" : p.figures?.map(f => f.title).join(" · ") || `A ${p.kind} panel`))}<small class="org-mu">${p.problem ? "waiting" : panelAge(p.figures || [])}</small></h4>`;
  if (p.problem) return `<div class="org-pn">${head}<div class="org-em">Waiting: ${esc(p.problem)}.</div></div>`;
  if (p.kind === "text") return `<div class="org-pn">${p.title ? head : ""}${c.md(p.text || "")}</div>`;
  if (p.kind === "tile") return `<div class="org-nt">${p.figures.map(f => tile(c, f, open && open.split("@")[0])).join("")}</div>`;
  const body = p.kind === "line" ? line(c, p, open) : p.kind === "bars" ? bars(c, p, open) : p.kind === "funnel" ? funnel(c, p, open) : table(c, p, open);
  return `<div class="org-pn">${head}${body}</div>`;
}

/** A dashboard, prose and panels in order. */
function dashboard(c, d) {
  if (!d) return `<div class="org-em">This dashboard did not load.</div>`;
  return d.parts.map((part, i) => part.panel ? panel(c, part.panel, i) : c.md(part.text)).join("") || `<div class="org-em">Nothing in it yet. Its text holds panels as \`\`\`panel blocks; ask an agent to write one from a sentence.</div>`;
}

// ---------- the tiles at the head of Today (P10) ----------

/** The pinned figures, a row of fixed height; nothing when none is pinned. */
export function tiles(c) {
  const pinned = figs(c).filter(f => f.pinned);
  if (!pinned.length) return "";
  const open = c.S.nsrc?.split("@")[0];
  const fresh = pinned.filter(f => isNew(c, f));
  return `<div class="org-nt today">${pinned.map(f => `<div class="org-ti"><span class="n">${c.S.ctx.esc(f.title)}</span>${num(c, f)}<small>${c.S.ctx.esc(delta(f) || f.latest?.date || "no value yet")}</small>${spark(f.series, "var(--accent)", fresh.includes(f) && !still())}${open === f.key ? source(c, f) : ""}</div>`).join("")}</div>`;
}

/* A pinned figure whose newest value this page has not shown yet. */
const seenKey = (c, f) => `snyvi.num.${c.S.data?.org?.id || c.S.ctx.desk}.${f.key}`;
function isNew(c, f) {
  if (!f.latest) return false;
  const was = localStorage.getItem(seenKey(c, f));
  return was !== null && was !== `${f.latest.date}:${f.latest.value}`;
}

/** Once the HTML is in: a new value counts up once, and is then seen. */
export function after(c) {
  for (const f of figs(c).filter(f => f.pinned && f.latest)) {
    const k = seenKey(c, f), was = localStorage.getItem(k), now = `${f.latest.date}:${f.latest.value}`;
    if (was === now) continue;
    localStorage.setItem(k, now);
    if (was === null || still()) continue;
    const from = Number(was.split(":")[1]), to = f.latest.value;
    const el = c.S.$(`.org-nt.today [data-nsrc="${f.key}"]`);
    if (!el || !isFinite(from)) continue;
    const t0 = performance.now();
    const step = t => { const k2 = Math.min(1, (t - t0) / 700); el.textContent = unit(f, from + (to - from) * (1 - (1 - k2) ** 3)); if (k2 < 1 && el.isConnected) requestAnimationFrame(step); };
    requestAnimationFrame(step);
  }
}

// ---------- Numbers (P9) and a figure's page ----------

function numbers(c) {
  const s = c.S, { esc } = s.ctx, nd = s.nd || { figures: [], dashboards: [] };
  const tab = s.ntab && nd.dashboards.some(d => d.key === s.ntab) ? s.ntab : "";
  const tabs = `<span class="org-seg"><button class="b" data-ntab="" aria-pressed="${!tab}">Every figure</button>${nd.dashboards.map(d => `<button class="b" data-ntab="${d.key}" aria-pressed="${tab === d.key}">${esc(d.title)}${d.problems.length ? ` <span class="org-wn" data-tip="${d.problems.length === 1 ? "A panel waits" : `${d.problems.length} panels wait`}" data-tip-sub="${esc(d.problems[0])}">!</span>` : ""}</button>`).join("")}</span>`;
  let head = `<div class="org-fl">${tabs}<span class="org-u">${tab ? `<button class="l" data-go="${tab}">Its text</button>` : ""}</span></div>`;
  if (tab) return head + dashboard(c, s.ndash);
  head += c.waits();
  if (!nd.figures.length) return `${head}<div class="org-em">No figures yet. A collector routine adds them (<code>snyvi measure app-mau 45210 --source "counts API"</code>), or an agent proposes one with where its values come from. A dashboard is a sentence to an agent: “Make me a dashboard of the app: MAU against plan, and the install funnel.”</div>`;
  const open = s.nsrc;
  const rows = nd.figures.map(f => `<div class="w"><button class="l t" data-go="${f.key}">${esc(f.title)}</button>${f.pinned ? ` <span class="org-tag">pinned</span>` : ""}</div>
      <div>${num(c, f, undefined, "@list")}</div>
      <div>${f.goal != null ? unit(f, f.goal) : "—"}${f.state && f.state !== "waiting" ? ` <small class="${f.state === "behind plan" ? "org-wn" : f.state === "goal met" ? "org-ok" : "org-mu"}">${esc(f.state)}</small>` : ""}</div>
      <div class="org-mu w"><span class="cl">${esc(f.latest?.source || f.source || "—")}</span></div><div class="org-mu">${f.latest ? ageOf(f.latest.at) : "waiting"}</div><div>${spark(f.series)}</div>${open === `${f.key}@list` ? `<div class="org-srow">${source(c, f)}</div>` : ""}`).join("");
  return `${head}<div class="org-fl2"><span class="t">Figure</span><span class="t">Value</span><span class="t">Goal</span><span class="t">Source</span><span class="t">Age</span><span class="t">30 days</span>${rows}</div>
    ${(nd.crossings || []).length ? `<div class="org-h">Crossed this week</div><div class="org-card">${nd.crossings.map(x => `<div class="org-li"><div>${esc(x.line)}<small>${c.when(x.at)}${x.cleared_at ? " · back since" : ""}</small></div></div>`).join("")}</div>` : ""}`;
}

/** Above a figure's own page: its line, every value, and its pin. */
function figure(c) {
  const s = c.S, { esc } = s.ctx, d = s.nfig, f = d?.figure;
  if (!f) return "";
  const p = { kind: "line", title: "", figures: [f], planned: null, events: [], i: "fig" };
  return `<div class="org-pn"><h4>${f.latest ? `${num(c, f, undefined, "@fig")} <span class="org-mu">${esc(f.latest.date)}${delta(f) ? ` · ${esc(delta(f))}` : ""}</span>` : "No value yet"}<small><button class="l" data-npin="${f.pinned ? "" : "yes"}">${f.pinned ? "Unpin from Today" : "Pin to Today"}</button></small></h4>
      ${f.series.length > 1 ? line(c, p, s.nsrc) : ""}
      ${d.unknown?.length ? `<div class="org-wn" style="margin-top:6px">Watch has words snyvi does not know: ${esc(d.unknown.join(", "))}. It knows below goal, behind plan, falls 20%, stale 36h.</div>` : ""}
      ${d.crossings?.length ? `<div class="org-h">Crossed</div>${d.crossings.map(x => `<div class="org-mu">${c.when(x.at)} · ${esc(x.line)}${x.cleared_at ? " · back since" : ""}</div>`).join("")}` : ""}</div>`;
}

const VIEWS = { numbers, figure, dashboard: c => dashboard(c, c.S.ndash), proposed: c => dashboard(c, c.S.pdash) };

export const draw = (c, what) => VIEWS[what](c);

/** What a view needs before it is drawn: the dashboard on its tab, a figure's values. */
export async function open(c, view, key = "", keep = false) {
  const s = c.S;
  if (!keep) s.nsrc = "";
  if (view === "numbers" && s.ntab) s.ndash = await c.api(`/numbers?key=${encodeURIComponent(s.ntab)}`).catch(() => null);
  if (key.startsWith("dashboards/")) s.ndash = await c.api(`/numbers?key=${encodeURIComponent(key)}`).catch(() => null);
  if (key.startsWith("numbers/")) s.nfig = await c.api(`/numbers?key=${encodeURIComponent(key)}`).catch(() => null);
}

/** Esc, while a number's source box is open. Whether it was. */
export function esc(c) {
  if (!c.S.nsrc) return false;
  c.S.nsrc = ""; c.draw();
  return true;
}

export async function click(c, b) {
  const s = c.S, ds = b.dataset;
  if (ds.nsrc !== undefined) { s.nsrc = s.nsrc === ds.nsrc ? "" : ds.nsrc; c.draw(); }
  else if (ds.ntab !== undefined) { s.ntab = ds.ntab; await open(c, "numbers"); c.draw(); }
  else if (ds.npin !== undefined) {
    await c.api("/field", { key: s.whole.key, field: "Pin", value: ds.npin });
    await c.load();
  } else return false;
  return true;
}
