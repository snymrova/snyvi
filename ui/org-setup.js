/* Setting up an organization (plan 9a256f6332, release 2; frames 1 and 13
 * on board `org`): the same six steps as a form to type into, or as an
 * interview an agent holds in a panel while this page shows what it wrote.
 *
 * A chunk org.js fetches when Setup is opened, and it draws inside that
 * one's shell: `draw(c)` gives the main part's HTML and `click(c, button)`
 * takes a press, saying whether it was its own. `c` is org.js's `setupCtx`.
 *
 * It writes what any page here writes: the About record by the reader's
 * save, a person by their Add, a level by their press. The interview
 * writes nothing from here: the agent proposes, and its proposals wait
 * where every proposal does. snyvi starts no agent and types into no
 * panel; the reader opens one and says the sentence this page gives them.
 */

const STEPS = ["Name", "What it is", "Who is in it", "Connected to", "What agents may do", "What it tracks"];
/* The parts of About the form asks for, and the hint beside each. */
const PARTS = [["What we sell", "one line"], ["Prices", ""], ["Who it is for", ""], ["How we sound", "plain, formal, funny; which languages"], ["What we never say", "one per line"]];
const SAY = "Read the snyvi skill's org.md and interview me to set up this organization.";
const ON = ["Today", "About", "People", "Knowledge", "Access", "Log"];
const LATER = ["Documents", "Work", "Conversations", "Routines", "Integrations"];

const STYLE = `
.org-sf { display: grid; grid-template-columns: 200px minmax(0, 1fr); gap: 0 24px; align-items: start; }
.org-sf > :first-child { align-self: stretch; padding-right: 14px; border-right: 1px solid var(--rule); }
.org-sf .org-nav i { flex: 0 0 14px; font-style: normal; }
.org-sf .org-nav.todo { color: var(--fg-3); }
.org-sf .org-nav[aria-current="step"] { background: var(--bg-raise); box-shadow: 0 0 0 1px var(--rule); }
.org-fm { max-width: 640px; }
.org-fm label { display: block; margin: 12px 0 3px; font-weight: 600; }
.org-fm label small { font-weight: 400; margin-left: 6px; }
.org-fm :is(input, textarea) { width: 100%; }
.org-fm textarea { min-height: 54px; font-family: inherit; font-size: inherit; }
.org-fm .g { background: color-mix(in srgb, var(--warn) 12%, var(--bg-raise)); }
.org-ft { display: flex; gap: 10px; align-items: center; flex-wrap: wrap; margin-top: 18px; }
.org-strip { display: flex; gap: 14px; flex-wrap: wrap; align-items: center; padding-bottom: 10px; margin-bottom: 14px; border-bottom: 1px solid var(--rule); color: var(--fg-3); }
.org-strip .d { color: var(--ok); } .org-strip .c { color: var(--fg); font-weight: 600; }
.org-say { margin: 10px 0; padding: 12px 14px; border: 1px solid var(--rule-2); border-radius: var(--r-md); background: var(--bg-raise); font-family: var(--mono); font-size: var(--fs-small); }
.org-wr { display: grid; gap: 8px; }
`;

/** About's body as headed parts, in the file's order. */
function sections(body) {
  const out = []; let cur = { head: "", text: [] };
  const push = () => { if (cur.head || cur.text.join("").trim()) out.push({ head: cur.head, text: cur.text.join("\n").trim() }); };
  for (const l of body.split("\n")) {
    const h = /^##\s+(.*)$/.exec(l.trim());
    if (h) { push(); cur = { head: h[1].trim(), text: [] }; } else cur.text.push(l);
  }
  push();
  return out;
}

const compose = secs => secs.filter(s => s.text).map(s => `${s.head ? `## ${s.head}\n` : ""}${s.text}\n`).join("\n");
const unmarked = (c, t) => t.split("\n").map(l => l.replace(c.GUESS, "").trimEnd()).join("\n").trim();
const aboutOf = c => c.S.data.records.find(r => r.key === "about");
const st = c => (c.S.setup ||= { mode: "form", step: aboutOf(c) ? 2 : 1, about: null });

/* The About page as it is, read once a visit and again after each save. */
async function readAbout(c) {
  const s = st(c);
  s.at = aboutOf(c)?.updated_at || 0;
  s.about = aboutOf(c) ? (await c.api("/record?key=about")).record : { title: `About ${c.S.data.name}`, body: "" };
}

/* Which steps have something behind them. */
function done(c) {
  const d = c.S.data, people = d.records.filter(r => r.kind === "person").length;
  return [true, !!aboutOf(c), people > 0, false, d.access.some(a => a.level !== "propose"), false];
}

export function draw(c) {
  if (!document.getElementById("org-setup-style")) {
    const s = document.createElement("style");
    s.id = "org-setup-style"; s.textContent = STYLE;
    document.head.append(s);
  }
  const s = st(c);
  // About moved under it (an agent's proposal was accepted): read it again.
  if (s.about && s.at !== (aboutOf(c)?.updated_at || 0)) s.about = null;
  if (!s.about) { readAbout(c).then(() => c.S && c.S.view === "setup" && c.draw(), e => c.S?.ctx.toast("Could not read About", { sub: e })); return `<div class="org-mu">Reading what is here…</div>`; }
  return s.mode === "talk" ? talk(c) : form(c);
}

// ---------- the form (13) ----------

function form(c) {
  const s = st(c), ok = done(c);
  const next = s.step < 6 ? `<button class="b p" data-next>Next: ${STEPS[s.step].toLowerCase()}</button>` : `<button class="b p" data-open>Open the organization</button>`;
  return `<div class="org-sf"><div>
      <div class="org-name" style="padding-left:6px">Set up ${c.S.ctx.esc(c.S.data.name)}</div>
      ${STEPS.map((n, i) => `<button class="org-nav${ok[i] || s.step === i + 1 ? "" : " todo"}" data-step="${i + 1}"${s.step === i + 1 ? ' aria-current="step"' : ""}><i class="org-ok">${ok[i] && s.step !== i + 1 ? "✓" : ""}</i>${i + 1} · ${n}</button>`).join("")}
      <button class="org-nav" data-mode="talk" style="margin-top:18px;color:var(--accent)">Let an agent ask me instead</button>
    </div><div class="org-fm">${[step1, step2, step3, step4, step5, step6][s.step - 1](c)}
      <div class="org-ft">${s.step > 1 ? `<button class="b" data-back>Back</button>` : ""}${next}<span class="org-mu">You can leave at any step and finish later.</span>${s.step < 6 ? `<span class="org-u"><button class="l" data-open>Open the organization now</button></span>` : ""}</div>
    </div></div>`;
}

const step1 = c => `<h3>Name</h3><p>This desk is the organization: <b>${c.S.ctx.esc(c.S.data.name)}</b>. To call it something else, rename the desk.</p>
  <p class="org-mu">Its records are plain Markdown files in the folder <code>org/</code> inside the desk's folder. You can read, search and back them up like any file, and a file you edit by hand is the record.</p>`;

function step2(c) {
  const { esc } = c.S.ctx, secs = sections(st(c).about.body);
  const kept = secs.filter(x => !PARTS.some(([h]) => h.toLowerCase() === x.head.toLowerCase()));
  return `<h3>What it is</h3><div class="org-mu">This becomes the About page. Its first lines go into every agent's brief, so short is better.</div>
    ${kept.length ? `<div class="org-sg"><b>Already on About, and kept as it is:</b> ${esc(kept.map(x => `${x.head ? `${x.head}: ` : ""}${unmarked(c, x.text)}`).join(" · ").slice(0, 400))}<small class="org-mu">What you type below is added beside it. Edit About itself to change this.</small></div>` : ""}
    ${PARTS.map(([head, hint], i) => {
      const text = secs.find(x => x.head.toLowerCase() === head.toLowerCase())?.text || "", guess = text.includes(c.GUESS);
      return `<label for="org-part-${i}">${head}${hint ? `<small>${hint}</small>` : ""}${guess ? ` <small class="org-wn">guessed · <button class="l" data-right-part="${i}">This is right</button></small>` : ""}</label>
        <textarea id="org-part-${i}" data-part="${i}"${guess ? ' class="g"' : ""}>${esc(unmarked(c, text))}</textarea>`;
    }).join("")}
    <p class="org-mu">Saved when you press Next. What you change is yours; a guessed line you leave as it is stays marked until you say it is right.</p>`;
}

function step3(c) {
  const { esc } = c.S.ctx, people = c.S.data.records.filter(r => r.kind === "person");
  return `<h3>Who is in it</h3><div class="org-mu">You, whoever helps you, and the people you serve. One record each; an agent keeps them right later.</div>
    <div class="org-card" style="margin:12px 0">${people.map(p => `<div class="org-li"><div><button class="l" data-go="${p.key}">${esc(p.title)}</button></div><span class="org-mu">${esc(p.state || "")}</span></div>`).join("") || `<div class="org-li"><div class="org-mu">No one yet.</div></div>`}</div>
    <div class="r" style="display:flex;gap:8px"><input data-pname placeholder="Name" aria-label="Name"><select data-pstate aria-label="Who they are" style="flex:0 0 120px"><option>owner</option><option>helper</option><option>member</option><option>lead</option></select><button class="b" data-addp style="flex:none">Add</button></div>
    <p class="org-mu">A list of members or customers? Paste it on Today and an agent makes the people.</p>`;
}

function step4(c) {
  const keys = c.S.ctx.keys?.() || [];
  return `<h3>Connected to</h3><div class="org-mu">snyvi makes no outside calls. An agent brings a connection with its own tools, and uses a key by its name: it never reads or prints one.</div>
    <div class="org-h">Keys on this desk, by name</div>
    <div class="org-card">${keys.map(k => `<div class="org-li"><div><code>${c.S.ctx.esc(typeof k === "string" ? k : k.name || "")}</code></div></div>`).join("") || `<div class="org-li"><div class="org-mu">None yet. Add one from the desk's keys when an agent asks for it by name.</div></div>`}</div>
    <p class="org-mu">Until something is connected, paste what customers send you on Today. Both work.</p>`;
}

const step5 = c => `<h3>What agents may do</h3><div class="org-mu">The starting point: read everything, propose anything, write nothing without your yes. Raise a row when an agent has earned it; only you can.</div>
  <div class="org-card" style="margin:12px 0">${c.S.data.access.map(a => `<div class="org-lev"><b>${c.S.ctx.esc(a.feature)}</b><span class="org-fl" style="margin:0">${c.LEVELS.map(l => `<button class="b" data-feature="${c.S.ctx.esc(a.feature)}" data-level="${l}" aria-pressed="${a.level === l}">${l}</button>`).join("")}</span></div>`).join("")}</div>
  <p class="org-mu">none: not shown. read: may read. propose: a change waits for your yes. do: it is written at once and logged.</p>`;

const step6 = () => `<h3>What it tracks</h3><div class="org-mu">What is switched on now, and what arrives in later releases.</div>
  <div class="org-fl">${ON.map(n => `<span class="org-tag">${n}</span>`).join("")}</div>
  <div class="org-h">Later</div><div class="org-fl" style="margin-top:4px">${LATER.map(n => `<span class="org-tag org-mu">${n}</span>`).join("")}</div>`;

/** Step 2's fields, written into About: the five parts first, in order,
 *  then whatever else the page already said. */
async function saveAbout(c, confirm = -1) {
  const s = st(c), secs = sections(s.about.body);
  const fields = [...c.S.el.querySelectorAll("[data-part]")];
  if (!fields.length) return;
  const parts = PARTS.map(([head], i) => {
    const old = secs.find(x => x.head.toLowerCase() === head.toLowerCase())?.text || "", typed = fields[i].value.trim();
    // Left as the agent wrote it, it keeps its mark; changed or confirmed, it is the reader's.
    return { head, text: i !== confirm && typed === unmarked(c, old) ? old : typed };
  });
  const rest = secs.filter(x => !PARTS.some(([h]) => h.toLowerCase() === x.head.toLowerCase()));
  const body = compose([...parts, ...rest]);
  if (body.trim() === s.about.body.trim() || !body.trim()) return;
  await c.api("/record", { kind: "about", title: s.about.title || `About ${c.S.data.name}`, body });
  s.about = null;
  await c.load();
}

// ---------- the interview (1) ----------

function talk(c) {
  const { esc } = c.S.ctx, d = c.S.data, s = st(c), ok = done(c), docked = c.S.el.classList.contains("dock");
  const secs = sections(s.about.body), people = d.records.filter(r => r.kind === "person");
  const waiting = d.proposals.length;
  const written = `<div class="org-wr">
      <div class="org-card pad"><b>About</b> <small>· ${secs.filter(x => x.head && x.text).length} parts</small>${secs.filter(x => x.text).map(x => { const g = x.text.includes(c.GUESS); return `<br>${x.head ? `${esc(x.head)}: ` : ""}<span${g ? ' class="org-ck"' : ""}>${esc(unmarked(c, x.text).split("\n")[0])}</span>${g ? ' <span class="org-wn">guessed</span>' : ""}`; }).join("") || `<br><span class="org-mu">Not written yet.</span>`}</div>
      <div class="org-card pad"><b>People</b> <small>· ${people.length}</small><br>${people.map(p => esc(p.title)).join(", ") || `<span class="org-mu">No one yet.</span>`}</div>
      <div class="org-card pad"><b>What agents may do</b><br>${d.access.map(a => `${esc(a.feature)} ${a.level}`).join(" · ")}</div>
      ${waiting ? `<div class="org-card pad"><b class="org-wn">${c.plural(waiting, "change waits", "changes wait")} for your yes</b><br><button class="l" data-view="today">Open Today to answer</button></div>` : ""}
    </div>`;
  if (docked) return `<div class="org-top"><b>Written so far</b><span class="org-u"><button class="l" data-mode="talk">Back to setup</button></span></div><div style="margin-top:10px">${written}</div>`;
  return `<div class="org-strip">${STEPS.map((n, i) => `<span class="${ok[i] ? "d" : ""}">${ok[i] ? "✓ " : `${i + 1} · `}${n}</span>`).join("")}<span class="org-u"><button class="l" data-mode="form">Fill in a form instead</button></span></div>
    <div class="org-cols"><div>
      <h3>An agent asks, you answer</h3>
      <p>The interview happens in a panel, with your own agent. Open a new one, so it is offered the organization's tools, and say:</p>
      <div class="org-say">${esc(SAY)}</div>
      <div class="org-ft" style="margin-top:0"><button class="b" data-copy>Copy</button><button class="b p" data-dock>Open Agents, and keep this beside it</button></div>
      <p class="org-mu">It asks one question at a time and proposes each record as you answer. What it guessed is marked until you confirm it. snyvi starts no agent and types nothing into a panel: the words are yours to say.</p>
    </div><div><div class="org-h" style="margin-top:0">Written so far</div>${written}
      <div class="org-ft"><button class="b" data-open>Open the organization</button></div></div></div>`;
}

// ---------- the presses ----------

/** A press inside setup. True when it was setup's own. */
export async function click(c, b) {
  const s = st(c), ds = b.dataset;
  if (ds.step || ds.next !== undefined || ds.back !== undefined || ds.open !== undefined || ds.mode) {
    if (s.mode === "form" && s.step === 2) await saveAbout(c);
    if (ds.open !== undefined) { c.S.setup = null; await c.go("today"); return true; }
    if (ds.mode) { s.mode = ds.mode; c.S.el.classList.remove("dock"); c.S.el.setAttribute("aria-modal", "true"); }
    else s.step = ds.step ? Number(ds.step) : Math.min(6, Math.max(1, s.step + (ds.next !== undefined ? 1 : -1)));
    if (!s.about) await readAbout(c);
    c.draw();
    return true;
  }
  if (ds.rightPart) { await saveAbout(c, Number(ds.rightPart)); if (!st(c).about) await readAbout(c); c.draw(); return true; }
  if (ds.addp !== undefined) {
    const name = c.S.el.querySelector("[data-pname]").value.trim();
    if (name) { await c.api("/record", { kind: "person", title: name, state: c.S.el.querySelector("[data-pstate]").value, body: "" }); await c.load(); }
    return true;
  }
  if (ds.copy !== undefined) { await navigator.clipboard.writeText(SAY); b.textContent = "Copied"; return true; }
  if (ds.dock !== undefined) { c.dock(); return true; }
  // A record changed while setup is open: read About again on the next draw.
  if (ds.level || ds.answer) s.about = null;
  return false;
}
