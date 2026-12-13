# snyvi, for an agent working in this tree

snyvi is a local document viewer with desks: a Rust daemon on 127.0.0.1:7777
(axum, SQLite, PTYs) embedding a vanilla-JS page, a separate `snyvi-app`
window that opens it, an MCP server and Claude Code hooks that feed it.
Read this, then `docs/MODULES.md` when you need the longer map.

## Where things live

| Owns | Module | Must not |
|---|---|---|
| the `App`, the router, `run`, the one `doc` event | `src/server/mod.rs` | hold handlers; each concern has its file below |
| who may call what: token, capability, window secret, host gate | `src/server/auth.rs` | be copied into a handler |
| what the browser loads: shell pages, the `ASSETS` table, fonts | `src/server/assets.rs` | serve a path a URL names |
| the library API, the receive endpoint, asides, folders | `src/server/api_docs.rs` | — |
| the page's side of a desk: Home, desks, panels, notes, keys | `src/server/api_desk.rs` | skip `refuse_desk` |
| the agent's side: `/api/panes/{id}/*`, agents | `src/server/api_agent.rs` | reach the store before `agent_pane` |
| the line: a desk's goal, queue and claims (`src/desk/line.rs`); its routes and Start next (`src/server/api_line.rs`); `next_work` (`src/mcp/line.rs`). Pipelines are gone (1.67); `src/pipeline.rs` keeps their tables | | start a panel from a token route; type a note's text into a terminal; let an agent reorder |
| routines (1.50; the field and the draft, 1.53): rows, runs, drafts (`src/routine.rs`), where a `/name` lives in Claude Code's order (`src/routine/places.rs`), the Waits suggested and matched (`src/routine/waits.rs`), the cadence (`src/due/every.rs`); the runner (`src/server/routine_run.rs`); the window's routes (`src/server/api_routine.rs`); the rail's section and field (`ui/desk/19-routine.js`), the sheet (`ui/desk/21-routine-sheet.js`) | | start, save or widen one from a token route; run a file the reader has not allowed; take an agent's words as a prompt |
| a restore after a crash (1.58): the marks for the next start, live while an agent is in (`src/desk/marks.rs`); the queue, two at a time (`src/server/restore_run.rs`); the window's routes (`src/server/api_restore.rs`); Home's line (`ui/home.js`), a desk's strip (`ui/desk/26-restore.js`) | | start anything a click did not name; stop a panel the reader is using; leave a 3 behind on an exit it runs |
| a desk's page and the wall: the draft, the Page view's routes, the press, the outbox, the daily line, Home's section | `src/page.rs` (+ `page/`), `src/server/api_page.rs`, `src/wall.rs`, `src/server/api_wall.rs`, `src/mcp/page.rs`, `wall/` (the Worker) | publish on a token; make input of what comes back; serve the page's draft to the wall |
| a friend's snyvi: pairing, Send to…, offers, the link | `src/server/api_peer.rs`, `src/server/peer_link.rs` (the socket to the relay), `src/peer.rs` (keys, code, frame, relay client, tables), `relay/` (the Worker) | send on an agent's word; parse a frame before its key is pinned; wait at the relay with anything but the one socket |
| Music: stations, the reader's streams and folder | `src/server/api_media.rs`, `src/music.rs` (the station list, the relay, the folder), `ui/music.js` | play on an agent's word; relay a URL that isn't on the list or the reader's own |
| the reader's press typed into a panel: an answer, an Approve | `src/server/press.rs`, `src/pane/press.rs` | type anything an agent or a friend wrote; type on a token route; type into a panel not at its prompt |
| voice: the helper fetched, started, spoken to (`docs/VOICE.md`) | `src/voice.rs`, `src/server/api_voice.rs`, `ears/` (the helper, a workspace of its own), `ui/voice.js` (the match) | act on a word in the daemon; open to a token; reach a PTY |
| the desk socket · SSE · browse mode · restart, update, reset | `src/server/{ws,events,api_browse,lifecycle}.rs` | — |
| the route table test | `src/server/tests.rs` | lag the router: the count must match |
| documents on disk + SQLite index + FTS | `src/store.rs` | know about HTTP or panes |
| a board: `design/<board>/`, its frames and `board.json` | `src/board.rs` (`docs/BOARD.md`) | build a path before the name is checked; write outside the desk's folder |
| desks, panes rows, notes, keys (names) | `src/desk.rs` | run processes; `pane.rs` does |
| organizations above desks: `orgs`, `org_desks`, which desk is in which, an organization's folder and keys | `src/org.rs`; `src/server/api_orgs.rs` (make, name, move a desk in, remove, keys); `ui/app/11-orgs.js` (the left side's block) | let an agent make one or move a desk: capability only; guess which desks belong together |
| an organization's records: files under `org/`, their index, the access table, the log, proposals (`docs/ORG.md`) | `src/record.rs`, `src/record/{access,log,propose,gap,run,undo,say,task,talk,out,routine,review,fields}.rs`, figures and dashboards (`src/record/{number,watch,dashboard,script}.rs`, 1.78); `src/server/api_org.rs`, `api_org_run.rs` and `api_org_num.rs` (the page's side), `src/server/script_run.rs` (a collector the reader allowed, run with no agent), `src/server/api_org_agent.rs` (an agent's), `src/mcp/org.rs` (its tools); `ui/org.js`, `ui/org-setup.js`, `ui/org-loop.js`, `ui/org-do.js`, `ui/org-talk.js`, `ui/org-run.js`, `ui/org-num.js` (its screens, lazy) | make a path from a caller's string; write a record except through `record::write`; let a token answer a proposal or a gap, set a level or a budget, pause, resume or undo; word an agent's answer anywhere but `record::say`; send anything, or let a token set what may go out (`record::out`); start an agent, or let a token switch a routine or a skill on; run a script whose file is not the one the reader allowed |
| a PTY, its process, its screen | `src/pane.rs`, `src/screen.rs` | touch the store |
| every transport's way in | `src/receive.rs` → `render.rs` | be bypassed; hook, MCP, CLI, watch all call it |
| who may call what | `src/capability.rs`, `src/config.rs` (token), `src/secrets.rs` (desk key values) | be duplicated in `server.rs` |
| Claude Code side | `src/hook.rs`, `src/brief.rs`, `src/session.rs`, `src/statusline.rs`, `src/setup.rs`, `src/skill/` (the skill `init-claude` writes) | write hooks for another binary |
| MCP tools | `src/mcp.rs`, `src/agents.rs` (which agent has what) | reach the store directly; they go through `client.rs` |
| CLI → daemon | `src/client.rs`, `src/main.rs` | be the only path a test knows |
| self-update, restart | `src/update.rs`, `src/platform.rs`, `src/desktop.rs` | — |
| what's new: the feature list, the page an update files, Show me, the dots, a first desk's steps | `features.toml` → `src/features.rs`, `src/whats_new.rs`, `ui/guide.js`, `ui/desk/20-first.js`; release notes by `scripts/notes.mjs`, pictures by `bench/stills.mjs` | grow `update.rs` (over its ceiling); name a selector a document can set |
| the window | `src/bin/app.rs` | hold daemon logic |
| every message from outside: the corner's card, pill and tray (On you, Lately) | `ui/corner.js`, `src/lately.rs` (kept, `lately_log` beside each event), `ui/desk/10-onyou.js` (the desk's corner) | put a message anywhere else, or let one go on a timer (`docs/DESIGN.md` §4.5) |
| first paint | `ui/index.html`, `ui/boot.js`, `ui/app/*.js` (joined into `app.js`), `ui/app.css`, `ui/themes.css` | grow past the budget (`bench/bytes.mjs`) |
| lazy chunks | `ui/desk/*.js` (joined into `desk.js`), `ui/board/*.js` (joined into `board.js`), `ui/home.js`, `ui/about.js`, `ui/mmd.js`, `ui/menu.js`, `ui/peer.js`, `ui/voice.js`, … | be imported by first paint |
| the strip, the join, the embed | `build.rs`, `src/strip.rs` (`source` joins `ui/app/*.js` and `ui/desk/*.js` in name order; `SNYVI_UI_DIR` serves the same join) | serve a part on its own |

## The flows

1. **Document**: hook / MCP / CLI → `POST /api/send` (token) → `receive::receive` → `render` → `store` → broadcast → SSE `/api/events` → `app.js` redraws.
2. **Panel**: `app.js`/`desk.js` → `WS /api/desk` (capability) → `pane` PTY → `screen` frames → canvas paint. Input goes PTY-ward only from the reader: their keys from the page, and their own press on a card (an answer, an Approve), which the daemon types in snyvi's fixed words (`server/press.rs`).
3. **Agent in a panel**: `SNYVI_SESSION` in the pane env → MCP `read_desk`, `mark_desk_note`, `suggest`, `leave_off`, `name_panel`, `offer` → `client.rs` → `/api/panes/{id}/*` (token) → `desk` → SSE.
4. **A friend** (`docs/PEER.md`): Send to… → `api_peer` seals + signs → `relay.snyvi.com` mailbox → pushed down the other daemon's link (`peer_link`) → `peer::open` against the pinned key → `receive::receive` (origin `peer`, project "From <name>") → the same `doc` event.
5. **A routine** (`docs/TERMINAL.md` §9b): the Routines field's line → `api_routine` (capability) → a draft row → Try once now / Start it → the clock (`lifecycle::ring_due` → `routine_run::ring`) → `claude --permission-mode auto --settings <waits> -- /<line>` in a panel in the back → its cards → the reader's answers → the next session's argv.
6. **A record** (`docs/ORG.md`): `org_propose` → `client.rs` → `/api/panes/{id}/org/propose` (token) → `record::propose` asks the access table → it waits for the reader's yes (`/api/desks/{id}/org/proposals/{p}`, capability) or, at Do, is written → the file under `org/`, its row, a line of the log → the `org` event. One field goes by `org_set` (`record::fields`): an observed one is written at once with its source, a decided one waits as a one-field proposal.

## Invariants (do not move them)

- Local only. Bind 127.0.0.1; every route checks `Host`/`Origin`; no accounts, no telemetry. What leaves the machine is what the reader pressed: a frame they pressed Send on, sealed to a friend's pinned key (`docs/PEER.md`), which the relay reads none of; and a page they pressed Publish on, to the wall in the clear and signed by the daemon's key, or to friends sealed (`docs/WALL.md`). A token never publishes. Unpressed, the daemon only reads: the wall's `wall.json` (an hour apart) and its pictures while Home shows the section, never when it is hidden. The one thing fetched on the reader's press is the station they pressed Play on in Music, relayed by the daemon (`src/music.rs`), never a URL a request names. Sound from the microphone (voice, 1.70) is heard on this machine by a helper the reader fetched, and kept nowhere (`docs/VOICE.md`).
- **Capability ≠ token.** The capability is the window's (desk routes, reader actions). The token is the agent's (`send`, `aside`, `panes/{id}/*`). A token never mints a capability and never starts a command. A token writes a record only through the access table (`record::propose`), and never a level, a key, a send or a routine's switch.
- snyvi never makes input from content it received. Agents send, snyvi shows. No command runner. What the daemon types into a panel is the reader's own press and snyvi's fixed words round it, on a capability route only. A pipeline (1.40) is the one place a model's text becomes a prompt: made and started only from the window, each step one argv entry of a new session in a worktree, never keystrokes (`docs/TERMINAL.md` §9a). A routine (1.50) starts the reader's own allowed slash command, skill or words at the reader's hour, once they pressed Start, and its next prompt is the reader's answers, or the ids its own allowed watch or gate printed, in the shape the reader allowed (§9b). A gate and a watch are commands the reader allowed, run as a widget's is. A spoken command (1.70) moves the reader about, to a desk, a panel, a view or a palette command, decided in the window; it types nothing.
- Nothing is deleted. A ✕ removes from view and stays recoverable. Documents are immutable; a resend is a new version. A record changes; its history does not: every write keeps what the file said before in the log.
- No layout shift: nothing that comes and goes may move the page.
- First paint ≤ the budget in `bench/bytes.mjs`. Files ≤ 2,500 lines, functions ≤ 120 (`bench/size.mjs`); what is over may only shrink.
- One `Mutex<Connection>` for SQLite; migrations run once by `user_version`.

## Verify

```
cargo test
cargo +<CI stable> clippy --all-targets -- -D warnings    # CI's Rust is newer than local
node bench/bytes.mjs --bin <sandbox binary> --check && node bench/lint-ui.mjs --check && node bench/size.mjs --check
snyvi bench --check
```

Run and review in the sandbox, never the daemon on 7777: `bench/sandbox.sh up` (a scratch HOME, a spare port, a binary built from this tree, `ui/` hot-reloaded), then `run <snyvi args>`, `status`, `shot`, `restart`, `down`. Do not start, stop, restart or `init-claude` a snyvi by hand from this checkout, and off CI give a bench its binary (`--bin`), the sandbox's.

## Working here

- Another session may be editing this checkout or a sibling worktree. Stage by hunk; never touch files you did not change.
- One PR, one push at the end: builds are costly. The version bump (`Cargo.toml` + `Cargo.lock`) goes in the work PR.
- Prose in `ui/` is free: `build.rs` strips it. Write the why above the code.
- `app.js` and `desk.js` are parts: add code to the part it belongs to, or a new numbered part; never recreate the whole file.
- A new route goes in its `api_*.rs`, the router, and the table in `tests.rs`, or the count test fails.
- Plans and docs for the maker go to snyvi (`send_document`), with Mermaid flows and a before/after.
- A commit that finishes a desk note names it, `(#129)` or `(#129-#131)`, and the agent ticks the note with that commit once it is checked; the note reads "on a branch" until the commit is on main (`git::main_since`), and the user's merge closes only the notes its commits name. Never write a PR's number as a bare `#N`; write `PR #79`.
