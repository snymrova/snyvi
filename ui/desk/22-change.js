/* ui/desk/22-change.js: a part of desk.js, one module. build.rs joins ui/desk/*.js in name
 * order (src/strip.rs `source`); SNYVI_UI_DIR serves the same join. */
// ---------- the change (1.56, audit B1) ----------
/*
 * The change a panel is making is the unit of a builder's work, so it has a
 * row of its own at the head of Notes, above the lines it carries: its name,
 * the panel at it, its PR and checks, its notes. Nothing is fetched for it:
 * the rows are the desk's threads (09-thread.js `filed`) that a panel is at.
 *
 * It had eight stages and a menu to move it among them until 2.6. It is open
 * until its PR merges, or until the reader's Done here, on the panel's row
 * or by the agent; Rename and Remove are the row's ⋯. One no panel is at, or
 * still for two weeks, is at rest and is on no list.
 */

/** Which change's menu is open, by thread id. */
let chMenu = 0;

/** The rows at the head of Notes: one per change a panel here is making. */
function changeRows(d, esc) {
  if (filedAt !== d.id) return "";
  const gone = filedGone && filedGone.k === "d" && filedGone.at === "notes" ? filedGone : null;
  const ts = filed.threads.filter(t => (!t.done && !restOf(d, t)) || (gone && t.id === gone.id));
  if (!ts.length) return "";
  return `<ul class="dk-list dk-changes" aria-label="Changes on this desk">${ts.map(t => gone && t.id === gone.id ? goneRow("d", t.id, gone.text, esc) : changeRow(d, t, esc)).join("")}</ul>`;
}

function changeRow(d, t, esc) {
  const slot = slotOf(d, t.pane), v = views.get(t.pane), field = thInput(t);
  // Its panel by name, and by number where the name is the change's own.
  const pn = v?.pane?.name, at = slot ? (pn && pn !== t.name ? pn : `panel ${slot}`) : "";
  const tone = /fail|error/i.test(t.ci || "") ? " fail" : /pass|success/i.test(t.ci || "") ? " pass" : "";
  const pr = t.pr ? `<span class="dk-stage dk-ch-pr${tone}" data-tip="PR ${esc(t.pr)}" data-tip-sub="${esc(t.ci ? `checks ${t.ci}` : "no checks yet")} · its merge ends the thread">PR ${esc(t.pr)}${t.ci ? ` ${esc(t.ci)}` : ""}</span>` : "";
  const notes = t.notes.length ? `<span class="dk-stage dk-ch-notes" data-tip="Its notes" data-tip-sub="the lines under this row it answers">${t.notes.map(n => `#${n}`).join(" ")}</span>` : "";
  return `<li class="dk-note dk-change" data-t="${t.id}">` +
    `<span class="dk-lead"><span class="dk-ch-ico" aria-hidden="true">${ico("branch")}</span></span>` +
    (field || `<span class="nm" data-tip="${esc(t.name)}" data-tip-sub="${esc(threadSub(t))}" data-tip-overflow><span class="nm-t" data-tip-cut>${esc(t.name)}</span></span>`) +
    `<span class="dk-tail"><span class="dk-tools"><button type="button" data-a="ch-menu" data-t="${t.id}" aria-haspopup="menu" aria-expanded="${chMenu === t.id}" data-tip="More" aria-label="More for ${esc(t.name)}">⋯</button></span></span>` +
    `<span class="dk-meta"><span class="dk-marks">` +
    (at ? `<span class="dk-stage dk-ch-at" data-tip="The panel at it" data-tip-sub="panel ${slot}">${esc(at)}</span>` : "") + pr + notes +
    `</span></span>` + changePop(t, esc) + errLine(`t${t.id}`, esc) + `</li>`;
}

/** The row's menu: Done, Rename…, Remove (09-thread.js `threadMenu`). */
function changePop(t, esc) {
  if (chMenu !== t.id) return "";
  const item = (a, label, extra = "") => `<button type="button" role="menuitem" data-a="${a}" data-t="${t.id}"${extra}>${label}</button>`;
  return `<span class="dk-due-pop dk-ch-pop" role="menu" aria-label="${esc(t.name)}">` +
    item("th-done", "✓ Done", ` data-v="notes" data-tip="Done" data-tip-sub="${DONE_TIP}"`) + item("ch-rename", "Rename…") + item("th-x", "Remove", ` class="danger"`) + `</span>`;
}

/** The row's presses; true when one of them was this part's. Any other
 *  press closes an open menu. */
function changeAct(a, b, d) {
  if (a !== "ch-menu" && a !== "ch-rename") { chMenu = 0; return false; }
  const t = filed.threads.find(x => x.id === +b.dataset.t);
  if (!t || !d) return true;
  chMenu = a === "ch-menu" && chMenu !== t.id ? t.id : 0;
  if (chMenu) menuOpen(`[data-a="ch-menu"][data-t="${t.id}"]`, ".dk-ch-pop", () => { if (chMenu === t.id) { chMenu = 0; rail(); } });
  if (a === "ch-rename") { thField = { kind: "rename", id: t.id, at: "notes" }; thDraft = t.name; }
  rail();
  if (chMenu) ctx.tocEl.querySelector(".dk-ch-pop button")?.focus();
  return true;
}

const CHANGE_CSS = `
/* The change's row at the head of Notes: a note row's shape, the branch
   where the circle is, and its facts on the line under the name. */
.dk-changes { margin-bottom: 4px; }
.dk-change .dk-ch-ico { display: grid; place-items: center; width: 14px; height: 14px; color: var(--fg-3); }
.dk-change .dk-ch-ico svg { width: 12px; height: 12px; }
.dk-change > .nm { font-weight: 600; }
.dk-change > .th-in { flex: 1; margin: 0 8px 0 0; min-width: 0; }
.dk-meta .dk-marks > .dk-ch-pr.pass { color: var(--ok); }
.dk-meta .dk-marks > .dk-ch-pr.fail { color: var(--warn); }
.dk-meta .dk-marks > .dk-ch-at { color: var(--fg-2); }
.dk-ch-pop > .danger { color: var(--danger); }
`;
