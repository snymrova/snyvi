/* ui/desk/28-routine-when.js: a part of desk.js, one module. build.rs joins ui/desk/*.js in name
 * order (src/strip.rs `source`); SNYVI_UI_DIR serves the same join. */
// ---------- a routine's when: one line ----------

/* When a routine runs, in one line (2.5, plan 607bac8090 part 7):
 *
 *   every day 9 13:00; every mon 9:30 case; every hour 8-20; tomorrow 9
 *
 * Lines are split by `;`. One that starts with `every` (or `daily`,
 * `weekdays`, `hourly`) comes back; any other is once, and a routine whose
 * only time was once ends after it ran. Words after the hours are added to
 * the prompt at that hour, and `always` at a line's end skips its check.
 * The daemon reads it as it is typed (`GET …/routines/read?when=`) and says
 * each line back with when it next runs: the window has no grammar of its
 * own.
 *
 * 1.63-2.4 asked this as up to six rows of three fields and a tick each,
 * then Only if, then Runs with: three parts and nine controls. What a
 * routine runs with is its file's to say now, and the sheet shows it
 * (21-routine-sheet.js). */

/** The forms the field offers, each one press away. */
const RT_WHENS = ["every day 9", "every weekday 9", "every mon 9:30", "every hour 8-20", "tomorrow 9"];

/** When it runs next, short: `tomorrow 9:00`, `Wed 9:00`. */
function rtNextAt(at) {
  const d = new Date(at * 1000), now = new Date();
  const day = d.toDateString() === now.toDateString() ? "today"
    : d.toDateString() === new Date(now.getTime() + 86400000).toDateString() ? "tomorrow"
    : d.toLocaleDateString([], { weekday: "short", day: "numeric", month: "short" });
  return `${day} ${d.toLocaleTimeString([], { hour: "numeric", minute: "2-digit" })}`;
}

/** The When as the sheet says it now, or the daemon's read of it. */
const rtWhenNow = j => rtOpen.form ? rtOpen.form.when : j.when || "";

/** The part: the line, what the daemon makes of it, and the forms. Its read
 *  keeps two lines of room, so what it says never moves the parts under it. */
function rtWhenPart(j, e) {
  const r = j.routine;
  if (r.org_id) {
    return `<div class="rt-part"><h4>When</h4><p>${e(r.every || "by hand")}</p>` +
      `<p class="rt-fine">${r.due_at ? `next ${e(rtNextAt(r.next_at || r.due_at))} · ` : ""}its when is on its page, under the organization's Routines</p></div>`;
  }
  return `<div class="rt-part rt-whenp"><h4>When</h4>` +
    `<input name="when" value="${e(rtWhenNow(j))}" placeholder="every day 9 · every mon 9:30 · tomorrow 9" spellcheck="false" autocomplete="off" aria-label="When it runs, in one line" aria-describedby="rt-when-said">` +
    `<p class="rt-fine rt-when-said" id="rt-when-said" aria-live="polite">${e(rtWhenSaid(j.times || [], r))}</p>` +
    `<p class="rt-fine rt-whens">${RT_WHENS.map(w => `<button type="button" class="rt-when-b" data-rt="when" data-w="${w}" data-tip="${w}" data-tip-sub="${/^every|^hourly/.test(w) ? "it comes back" : "once: it ends after it ran"} · click to add it">${w}</button>`).join("")}</p></div>`;
}

/** What the daemon made of the line: each of its times and when it is next. */
function rtWhenSaid(lines, r) {
  if (!lines.length) return r.state === "draft" || r.state === "offer" ? "no time yet: say one to Start it" : "no time: it runs only on Run now";
  const first = r.state === "draft" || r.state === "offer" ? "first" : "next";
  // A once says its date a single time.
  return lines.map(l => {
    const once = !/^every/.test(l.every), words = l.words ? ` “${l.words}”` : "";
    if (once && l.next) return `once, ${rtNextAt(l.next)}${words}`;
    return `${l.every}${words}${l.next ? ` · ${first} ${rtNextAt(l.next)}` : " · passed"}`;
  }).join("  ·  ");
}

/** Whether the sheet says a time (C3): Start waits for one. */
const rtHasWhen = el => !!(el.querySelector("[name=when]")?.value || "").trim();

/** The line read by the daemon, 200 ms after its last key. */
let rtWhenT = 0, rtWhenN = 0;
function rtWhenRead(el) {
  const d = current(), inp = el.querySelector("[name=when]"), out = el.querySelector(".rt-when-said");
  if (!d || !rtOpen || !rtOpen.j || !inp || !out) return;
  clearTimeout(rtWhenT);
  const n = ++rtWhenN, r = rtOpen.j.routine;
  rtWhenT = setTimeout(() => {
    ctx.api(`/api/desks/${d.id}/routines/read?when=${encodeURIComponent(inp.value)}`).then(j => {
      if (n !== rtWhenN || !out.isConnected) return;
      // The forms an error lists are the buttons under it: here it is what
      // is wrong, in a line, so nothing below moves.
      out.textContent = j.error ? j.error.split(": write it like")[0].replace(/`/g, "") : rtWhenSaid(j.lines || [], r);
      out.classList.toggle("rt-warn", !!j.error);
    }).catch(() => {});
  }, 200);
}

/** A form pressed: added to the line, after a `;` when it has one already. */
function rtWhenClick(w, b, el) {
  if (w !== "when") return false;
  const inp = el.querySelector("[name=when]");
  if (!inp) return true;
  const was = inp.value.trim().replace(/;$/, "");
  inp.value = was ? `${was}; ${b.dataset.w}` : b.dataset.w;
  inp.focus();
  inp.dispatchEvent(new Event("input", { bubbles: true }));
  return true;
}

const RT_WHEN_CSS = `
.rt-part input[name=when] { width: 100%; box-sizing: border-box; font: inherit; font-family: var(--pn-font, monospace); font-size: 12px; color: var(--fg); background: var(--bg); border: 1px solid var(--rule); border-radius: var(--r-xs); padding: 4px 6px; }
.rt-part input[name=when]::placeholder { font-family: var(--sans); }
.rt-part .rt-when-said { min-height: 28px; margin-top: 5px; }
.rt-warn { color: var(--warn); }
`;
