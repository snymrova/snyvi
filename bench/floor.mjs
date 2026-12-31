/* The rows of 2.8 (plan e91e53a929), run by bench/ui.mjs: one rule for what
 * shuts a menu, and a board's floor. With a real mouse and real keys: a
 * `.click()` has no press before it, and the press is where the old menus
 * went wrong. Each makes a desk of its own. */

import { mkdtempSync } from "node:fs";
import { join } from "node:path";
import { tab, evaluate, sleep } from "./chrome.mjs";

/** A page of its own, with a hand on the mouse and the keys. */
async function hand(cdp, size = { width: 1440, height: 900 }) {
  const { targetId, sessionId: s } = await tab(cdp);
  await cdp.send("Emulation.setDeviceMetricsOverride", { ...size, deviceScaleFactor: 1, mobile: false }, s);
  const ev = x => evaluate(cdp, s, x);
  const until = async (x, tries = 60) => { for (let i = 0; i < tries; i++) { if (await ev(`!!(${x})`)) return true; await sleep(100); } return false; };
  const mouse = async (x, y, button = "left") => {
    await cdp.send("Input.dispatchMouseEvent", { type: "mouseMoved", x, y }, s);
    for (const type of ["mousePressed", "mouseReleased"]) await cdp.send("Input.dispatchMouseEvent", { type, x, y, button, clickCount: 1 }, s);
  };
  return {
    ev, until, mouse,
    goto: async url => { await cdp.send("Page.navigate", { url }, s); await until("document.readyState === 'complete'"); },
    size: v => cdp.send("Emulation.setDeviceMetricsOverride", { ...v, deviceScaleFactor: 1, mobile: false }, s),
    at: sel => ev(`(() => { const e = [...document.querySelectorAll(${JSON.stringify(sel)})].find(e => e.getClientRects().length); if (!e) return null; const r = e.getBoundingClientRect(); return { x: r.left + r.width / 2, y: r.top + r.height / 2 }; })()`),
    hover: async a => { if (a) { await cdp.send("Input.dispatchMouseEvent", { type: "mouseMoved", x: a.x, y: a.y }, s); await sleep(80); } },
    key: async (key, code = key, vk = { Escape: 27, Enter: 13, Tab: 9 }[key] || 0, text) => {
      await cdp.send("Input.dispatchKeyEvent", { type: text ? "keyDown" : "rawKeyDown", key, code, windowsVirtualKeyCode: vk, ...(text ? { text } : {}) }, s);
      await cdp.send("Input.dispatchKeyEvent", { type: "keyUp", key, code, windowsVirtualKeyCode: vk }, s);
      await sleep(60);
    },
    end: () => cdp.send("Target.closeTarget", { targetId }).catch(() => {}),
  };
}

/** The daemon, as the window and as an agent's panel. */
async function daemon(base, token, win, tmp) {
  const json = { "content-type": "application/json" };
  const cap = (await (await fetch(`${base}/api/capability`, { method: "POST", headers: { "x-snyvi-window": win } })).json()).capability;
  const say = async (path, body, h) => { const r = await fetch(base + path, { method: "POST", headers: { ...json, ...h }, body: JSON.stringify(body || {}) }); return r.json().catch(() => ({})); };
  const page = (path, body) => say(path, body, { "x-snyvi-capability": cap });
  const agent = (path, body) => say(path, body, { authorization: `Bearer ${token}` });
  // A folder of its own: a desk with none keeps its boards in the home folder.
  const root = (await agent("/api/browse", { path: mkdtempSync(join(tmp, "floor-")) })).root.id;
  const made = await page("/api/desks", { root, name: "floor" }), desk = made.desk ? made.desk.id : made.id;
  const pane = (await page(`/api/desks/${desk}/panes`)).pane.id;
  await page(`/api/panes/${pane}/start`, { cmd: "while :; do read -r x; done" });
  await sleep(400);
  // Its panel stopped, its desk gone and its folder closed: one left behind is
  // the desk "touched last", which Home's note bar then writes to.
  const end = async () => {
    await page(`/api/panes/${pane}/stop`).catch(() => {});
    await page(`/api/desks/${desk}/delete`).catch(() => {});
    await agent(`/api/browse/${root}/close`).catch(() => {});
  };
  return { cap, page, agent, desk, pane, end };
}

const section = (h, word) => ({ html: `<style>body{margin:0;background:#fff;font:16px system-ui}</style><div style="height:${h}px;padding:20px;box-sizing:border-box">${word}</div>`, w: 760, h });
/** Ten sections in columns, a gap of 40 between them: at the zoom they open
 *  at there is no room for a name above most, which is what a real board is. */
async function tenSections(d) {
  const foot = [0, 0, 0];
  for (let i = 0; i < 10; i++) {
    const c = i % 3, h = 380 + (i * 97) % 240;
    await d.agent(`/api/panes/${d.pane}/board/ten/frames/part-${i}`, { ...section(h, `Part ${i}`), x: c * 800, y: foot[c] });
    foot[c] += h + 40;
  }
}

/** Every opener a desk has: pressed, pressed again, pressed outside, Esc. */
export async function menuRuleRows(cdp, base, token, win, tmp) {
  const rows = [], d = await daemon(base, token, win, tmp), p = await hand(cdp);
  try {
    await d.page(`/api/desks/${d.desk}/notes`, { text: "Send the invoice tomorrow 9" });
    await d.agent(`/api/panes/${d.pane}/thread`, { name: "Calmer hero" });
    await d.page(`/api/desks/${d.desk}/routines`, { text: "Say what changed here" });
    await tenSections(d);
    const side = t => async () => { const a = await p.at(`#toc .dk-stabs [data-t="${t}"]`); if (a) await p.mouse(a.x, a.y); await sleep(250); };
    const board = async () => {
      if (await p.at(".bd-title")) return;
      const a = await p.at("#doc .dk-vs [data-vs=board]");
      if (a) await p.mouse(a.x, a.y);
      await p.until(`document.querySelector(".bd-pct")?.textContent && document.querySelectorAll(".bd-frame").length === 10`);
      await sleep(400);
    };
    const all = [
      ["the desk's ⋯", null, ".dk-head [data-desk-menu]", "#ctx"],
      ["+ Panel", null, ".dk-head [data-plus]", "#ctx"],
      ["the path", null, '.dk-path [data-path="desk"]', "#ctx"],
      ["+ New desk", null, "#side [data-newdesk]", "#ctx"],
      ["a note's date", side("notes"), '[data-a="note-due"]', ".dk-due-pop", ".dk-note"],
      ["a thread's ⋯", side("notes"), '[data-a="ch-menu"]', ".dk-ch-pop", ".dk-change"],
      ["a routine's ⋯", side("routines"), '[data-a="rt-menu"]', ".rt-pop", ".dk-rt"],
      ["a board's title", board, ".bd-title", ".dk-bl"],
      ["the switch's Board", board, "#doc .dk-vs [data-vs=board]", ".dk-bl"],
      ["every section", board, "[data-bd-secs]", ".bd-secbox"],
    ];
    await p.goto(`${base}/desk/${d.desk}#cap=${d.cap}`);
    await p.until(`document.querySelector(".dk-head [data-plus]") && document.querySelector(".dk-grid > .pn")`);
    await sleep(500);
    for (const [name, before, btn, box, row] of all) {
      if (before) await before();
      const open = `[...document.querySelectorAll(${JSON.stringify(box)})].some(e => e.getClientRects().length && getComputedStyle(e).visibility !== "hidden")`;
      const press = async want => {
        if (row) await p.hover(await p.at(row));
        const a = await p.at(btn);
        if (!a) return false;
        await p.mouse(a.x, a.y);
        const got = await p.until(want ? open : `!(${open})`, 15);
        await sleep(80);   // and it holds: the old menu shut, then opened again
        return got && (await p.ev(open)) === want;
      };
      const why = [];
      if (!(await press(true))) why.push((await p.at(btn)) ? "did not open" : `no ${btn}`);
      else {
        if (!(await press(false))) { why.push("its button again left it open"); await p.key("Escape"); }
        if (!(await press(true))) why.push("shut by its button, it did not open again");
        // Ground: nothing of its own to press, and not the menu's box.
        const g = await p.ev(`(() => { for (const y of [.5, .7, .3, .86]) for (const x of [.45, .3, .6, .7]) { const X = innerWidth * x, Y = innerHeight * y, t = document.elementFromPoint(X, Y); if (t && !t.closest(${JSON.stringify(box)}) && !t.closest("a, button, input, .bd-frame")) return { x: X, y: Y }; } return null; })()`);
        if (g) await p.mouse(g.x, g.y);
        if (!g || !(await p.until(`!(${open})`, 15))) { why.push("a press outside left it open"); await p.key("Escape"); }
        if (!(await press(true))) why.push(`shut from outside, it did not open again${await p.ev(`!!document.querySelector(${JSON.stringify(btn)})`) ? "" : ": its button is gone"}`);
        const at = await p.ev("location.href");
        await p.key("Escape");
        await sleep(150);
        if (await p.ev(open)) why.push("Esc left it open");
        if ((await p.ev("location.href")) !== at) why.push("Esc left the page with it");
        if (!(await p.ev(`!!document.activeElement?.matches(${JSON.stringify(btn)})`))) why.push(`after Esc the focus is on ${await p.ev(`document.activeElement?.className || document.activeElement?.tagName`)}`);
      }
      rows.push([`${name}: its button, outside, Esc`, !why.length, why.length ? why.join("; ") : "opens, shuts, shuts, shuts, the focus on its button"]);
    }
  } finally { await p.end(); await d.end(); }
  return rows;
}

/** The board: what is always in reach, at two widths, and by the keyboard. */
export async function boardFloorRows(cdp, base, token, win, tmp) {
  const rows = [], d = await daemon(base, token, win, tmp), p = await hand(cdp);
  try {
    await tenSections(d);
    await p.goto(`${base}/desk/${d.desk}#cap=${d.cap}`);
    await p.until(`document.querySelector("#doc .dk-vs [data-vs=board]")`);
    await p.until(`document.querySelector("#doc .dk-vs [data-vs=board]").dataset.tipSub?.includes("ten") || true`);
    const b = await p.at("#doc .dk-vs [data-vs=board]");
    await p.mouse(b.x, b.y);
    const up = await p.until(`document.querySelector(".bd-pct")?.textContent && document.querySelectorAll(".bd-frame").length === 10`);
    if (!up) return [["a board of ten sections opens", false, "it did not"]];
    const pct = async () => parseInt(await p.ev(`document.querySelector(".bd-pct").textContent`), 10);
    const on = () => p.ev(`[...document.querySelectorAll(".bd-frame.bd-on")].map(e => e.dataset.id).join(",")`);
    const act = () => p.ev(`document.activeElement?.dataset?.id || ""`);
    const fitted = async () => { const a = await p.at('[data-bd-zoom="fit"]'); await p.mouse(a.x, a.y); await sleep(350); };
    const heights = [];
    for (const size of [{ width: 1440, height: 900 }, { width: 1100, height: 760 }]) {
      await p.size(size); await sleep(300); await fitted();
      const bar = await p.ev(`(() => { const L = document.querySelector(".bd-list").getBoundingClientRect(), r = q => document.querySelector(q).getBoundingClientRect(); const t = r(".bd-title"), c = r(".bd-chips"), z = r(".bd-right"); return { h: L.height, ok: t.left >= L.left - 1 && t.right <= c.left + 1 && c.right <= z.left + 1 && z.right <= L.right + 1 && t.width > 40, secs: r("[data-bd-secs]").width, zoom: r(".bd-fit").width }; })()`);
      heights.push(bar.h);
      rows.push([`${size.width} px: the title, every section and the zoom are in the bar, clear of the chips`, bar.ok && bar.secs > 20 && bar.zoom > 20, bar.ok ? `${bar.h} px high` : JSON.stringify(bar)]);
      const names = await p.ev(`(() => { const fs = [...document.querySelectorAll(".bd-frame:not(.bd-tiny)")], bad = [], bot = document.querySelector(".bd-list").getBoundingClientRect().bottom;
        for (const f of fs) { const l = f.querySelector(".bd-label").getBoundingClientRect(), me = f.querySelector(".bd-sheet").getBoundingClientRect();
          if (l.width > me.width + 1) bad.push(f.dataset.id + "'s name is wider than it");
          if (l.top < bot) bad.push(f.dataset.id + "'s name is under the bar");
          for (const g of fs) { if (g === f) continue; const s = g.querySelector(".bd-sheet").getBoundingClientRect(); if (l.left < s.right - 1 && l.right > s.left + 1 && l.top < s.bottom - 1 && l.bottom > s.top + 1) bad.push(f.dataset.id + "'s name is over " + g.dataset.id); } }
        return { n: fs.length, bad }; })()`);
      rows.push([`${size.width} px: at Fit no name lies over another section, or under the bar`, names.n > 0 && !names.bad.length, names.n ? names.bad.join("; ") || `${names.n} names` : "no name shows"]);
    }
    await p.size({ width: 1440, height: 900 }); await sleep(300); await fitted();
    const far = await pct();
    const s0 = await p.at('.bd-frame[data-id="part-0"] .bd-sheet');
    await p.mouse(s0.x, s0.y); await p.mouse(s0.x, s0.y); await sleep(250);
    const near = await pct();
    rows.push(["a double-click zooms to a section, Fit goes back", near > far * 2 && (await on()) === "part-0", `${far} % → ${near} %`]);
    await fitted();
    // Keys: a press on empty canvas drops the pick and leaves the board with
    // the keyboard.
    await p.key("Escape");
    await p.ev(`document.querySelector(".bd").focus(), 1`);
    const steps = [];
    for (const k of ["ArrowRight", "ArrowRight", "ArrowDown", "ArrowLeft"]) { await p.key(k); steps.push(await act()); }
    rows.push(["the arrows go to the nearest section that way", steps[0] === "part-0" && steps[1] === "part-1" && steps[2] === "part-4" && steps[3] === "part-3", steps.join(" → ")]);
    const stops = await p.ev(`document.querySelectorAll('.bd-frame[tabindex="0"]').length`);
    await p.key(" ", "Space", 32); const spaced = await on();
    await p.key("Enter"); await sleep(250); const entered = await pct();
    rows.push(["one stop for Tab, Space picks, Enter zooms", stops === 1 && spaced === "part-3" && entered > far * 2, `${stops} stop, picked ${spaced}, ${far} % → ${entered} %`]);
    await fitted();
    const s3 = await p.at('.bd-frame[data-id="part-3"] .bd-sheet');
    await p.mouse(s3.x, s3.y, "right"); await sleep(200);
    const menu = await p.ev(`[...document.querySelectorAll(".bd-ctx button span")].map(e => e.textContent).join(" | ")`), other = await p.ev(`!!document.querySelector("#ctx:not([hidden])")`);
    await p.key("Escape");
    const shut = !(await p.at(".bd-ctx")), kept = await on();
    rows.push(["a right-click has the bar's actions, and Esc shuts only it", /Zoom to it/.test(menu) && /Hide/.test(menu) && !other && shut && kept === "part-3", menu || "no menu"]);
    const href = await p.ev("location.href");
    for (let i = 0; i < 4; i++) await p.key("Escape");
    await sleep(200);
    rows.push(["Esc drops the pick and stops at the board", (await on()) === "" && (await p.ev("location.href")) === href && !!(await p.at(".bd-frame")), (await p.ev("location.href")) === href ? "four Escs, still here" : "it left the board"]);
    rows.push(["the bar keeps its height through all of it", new Set([...heights, await p.ev(`document.querySelector(".bd-list").getBoundingClientRect().height`)]).size === 1, heights.join(", ")]);
  } finally { await p.end(); await d.end(); }
  return rows;
}
