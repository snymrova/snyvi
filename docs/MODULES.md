# Modules

The longer map behind `CLAUDE.md`: what each file is for, what it talks to,
and the sizes the ratchet in `bench/size.mjs` holds. Line counts are from
1.13.0; `node bench/size.mjs` prints today's.

## Daemon

| File | Lines | What |
|---|---|---|
| `src/main.rs` | 623 | the CLI: one match arm per subcommand, then `server::run` |
| `src/server/mod.rs` | 653 | the `App`, `new_app`, the router (one layer in front: the host gate), `run`, the one `doc` event every arrival ends in |
| `src/server/auth.rs` | 259 | the three leaves (token, capability, window secret), the host gate, `refuse_desk`, `refuse_reader` |
| `src/server/assets.rs` | 648 | the shell pages, the `ASSETS` table (routes, hashes and the live read all come from it), fonts, Mermaid, a document's files |
| `src/server/api_docs.rs` | 1105 | the library over HTTP, the receive endpoint, Lately's routes and `lately_log` (what every writer calls beside its event), terminal and reveal |
| `src/server/api_desk.rs` | 1535 | Home, desks, panels, notes, keys, pastes, Ctrl-clicked paths; every route behind `refuse_desk` |
| `src/server/api_groups.rs` | 280 | 1.57: a desk's tabs -- make, rename, move, show (the reopen default), close and restore one, and a panel into another (#217) |
| `src/server/api_agent.rs` | 638 | `/api/agents`, connect, and what an agent in a panel says (`/api/panes/{id}/*`, token + running pane) |
| `src/server/api_peer.rs` | 820 | a friend's snyvi: pairing, the friends list, Send to…, a line, an agent's offer, what is done with a frame (`docs/PEER.md`) |
| `src/server/api_friend.rs` | 90 | a friend as one place: `/friend/{id}`, `/api/peers/{id}/talk`, and a new version landing with its earlier ones (1.49) |
| `src/server/peer_link.rs` | 260 | the link: one WebSocket to the relay for as long as there is a friend; frames pushed, acked, swept over HTTP when the socket will not open |
| `src/record.rs` | 1240 | 1.71: an organization's records (`docs/ORG.md`) -- a Markdown file each under `org/` in the desk's folder, the index rebuilt from the files, search, links, the brief an agent starts from |
| `src/record/access.rs` | 109 | the access table: none, read, propose or do, a row per feature; only the reader sets one |
| `src/record/log.rs` | 135 | who changed what and why, with what the file said before; the week in figures |
| `src/record/propose.rs` | 520 | an agent's change: refused, waiting for the reader's yes, or written, as the table says; the answer told once; what a feature's agents earned |
| `src/record/gap.rs` | 270 | 1.73: a question no record answered, filed by an agent, answered once by the reader as a page or a handbook line |
| `src/record/run.rs` | 205 | 1.73: whether a desk has an organization, Pause, and the words a panel has read of a feature against its budget |
| `src/record/route.rs` | 102 | 1.77: work that names a desk: the `Desk` fact on a task, a routine or a conversation, held for that desk's agents while it is open; a pressed Send goes to any desk after 15 minutes |
| `src/record/undo.rs` | 150 | 1.73: a log line's change taken back: the file put back, or a record a line made put away |
| `src/record/task.rs` | 440 | 1.74: Work. A task's holder, its done-means lines and their proof; an agent takes, checks, finishes or hands back, and only the reader closes |
| `src/record/talk.rs` | 940 | 1.75: Conversations. A message kept as it came, its reply drafted by an agent, and the states of sending: the reader's press is a request an agent picks up and reports on |
| `src/record/out.rs` | 545 | 1.75: the services a business reaches and how far a reply may go through each: nothing, when I ask, or on its own inside the reader's limits; a service's test |
| `src/record/number.rs` | 866 | 1.78: a figure, its values an append-only CSV beside it, indexed in `org_values`; `measure` the one door; a goal's Progress filled from its Measure |
| `src/record/watch.rs` | 269 | 1.78: below goal, behind plan, falls N%, stale Nh, a funnel's weakest; a crossing once, cleared when it holds no more; the brief's NUMBERS |
| `src/record/dashboard.rs` | 512 | 1.78: a dashboard is prose with ```panel blocks; parsed, checked, drawn into numbers for the page and words for an agent |
| `src/record/script.rs` | 310 | 1.78: a routine's Script: its file allowed by hash, held when it changes, its runs and failures in a row; 2.5: `on`, for Run now on its row |
| `src/record/routine.rs` | 1032 | 1.76: routines and skills as records. A routine's `When`, when it is next due, the reader's switch, Run now and Pause; skills counted as they are read; the starting ones. 2.5: `standing` (what the one clock mirrors), `begin` (the run snyvi started for a panel), the steps handed to that panel; the brief no longer says DUE NOW |
| `src/record/review.rs` | 530 | 1.76: the week counted by the daemon and its review, corrections, a rule proposed from two of them, and one organization's card among all |
| `src/record/say.rs` | 165 | 1.73: every answer an agent gets about the records, as text; the same text the reader's "You · Agent" switch shows |
| `src/record/fields.rs` | 825 | 1.78: a kind's fields (`collections/<kind>.md` or the defaults), observed or decided, each value's source in `org_fields`; `set` for an agent, `mine` for the reader, a desk's record |
| `src/record/kind.rs` | 442 | 2.4: a kind of the business's own -- named by `collections/<name>.md`, kept for the daemon's life (`intern`), its records in `<name>/`; its stages under `## Stages`, the gate on a stage that is the reader's (`gate`), an agent's move (`move_to`), and the brief's YOUR KINDS |
| `src/record/batch.rs` | 986 | 2.4: many records under one yes -- `org_batches`, `org_batch_rows`, migration 52; a batch always waits, the first yes writes what it defines and a sample of ten, the second the rest; a row that could not be read is a gap; one line of the Log, one Undo |
| `src/vault.rs` | 600 | 1.80: the one key vault -- `vault_keys`, `vault_grants`, `vault_desks`, migration 51 (each key there was keeps its reach and its value's account); which keys reach a desk, the guard that no desk gets two of one name |
| `src/server/api_vault.rs` | 260 | 1.80: the vault's page, a key kept, relabelled, its value replaced, removed, granted to an organization or narrowed to some of its desks; capability only |
| `src/org.rs` | 520 | 1.77: organizations above desks -- `orgs`, `org_desks`, migration 48 (a 1.76 organization carried over with its desk's id, the rest in Personal), the folder, the desk a proposal or gap came from |
| `src/server/api_orgs.rs` | 320 | 1.77: the organizations for the page: the list, make, name, a desk moved in, an empty one removed; capability only |
| `src/server/api_org.rs` | 590 | the records for the page: the list, one record, the reader's save, their yes or no to a proposal, a level and a budget, Pause, a gap answered, Undo, the agent's view, a search; behind `refuse_desk` |
| `src/server/api_org_agent.rs` | 400 | the records for an agent in a panel: brief, find or index, read, changed, propose, gap, and whether there is an organization (token + running pane, its own desk only) |
| `src/server/api_org_run.rs` | 315 | 1.76: routines, skills, rules, the week, Settings and all organizations for the page; a routine's run and the review for an agent |
| `src/server/api_org_num.rs` | 179 | 1.78: Numbers for the page (figures, a dashboard drawn, a figure's values) and `POST /api/org/measure` for `snyvi measure` |
| `src/server/script_run.rs` | 387 | 2.5: an organization's side of the one clock: every half minute its routine records are mirrored onto rows (`routine::org`), and a script row that rings is run here with no agent, on the routine gate's ground, as the reader allowed it; the figures' watches |
| `src/mcp/org.rs` | 250 | `org_brief`, `org_find`, `org_read`, `org_changed`, `org_propose`, `org_set`, `org_gap`, `org_task`; listed in a panel whose desk has an organization |
| `ui/org.js`, `ui/org-setup.js`, `ui/org-loop.js` | 580, 200, 290 | the organization's shell, Today, About, People, Knowledge, a record's page, a paste; Setup as a form or an interview; and 1.73's loop: Access, the Log, a proposal and a gap opened, Pause, the box, "You · Agent". Lazy chunks |
| `ui/org-talk.js` | 385 | 1.75: Conversations with a reply in every state of being sent, Integrations and a service's sheet, "on its own", and Replay |
| `ui/org-run.js` | 370 | 1.76: Routines and Skills, a correction becomes a rule, the weekly review, Settings, Features |
| `ui/org-kind.js` | 211 | 2.4: Records (a kind's records in a table or by stage), Kinds under Settings, and a waiting batch's card on Today |
| `ui/org-num.js` | 359 | 1.78: Numbers, a dashboard drawn as SVG, the pinned tiles on Today, the source behind every number |
| `ui/org-do.js` | 330 | 1.74's Do: Work with goals and tasks, a task opened, the desk's notes as a tab, Documents, and Agents: the shell as a left side over the desk, with an edge notes and documents peek from |
| `src/skill/org.md` | 205 | what an agent reads before a setup interview, filing a paste, a task, a reply, a send, a routine or the week |
| `src/server/api_browse.rs` | 378 | browse mode over HTTP, ranged file serving |
| `src/server/events.rs` | 249 | SSE: the stream, the window/agent mark, `resync`, focus |
| `src/server/ws.rs` | 291 | the desk socket |
| `src/server/lifecycle.rs` | 912 | health, about, restart and the planned exit, the update watcher, relaunch, reset |
| `src/server/api_peep.rs` | 130 | 2.1: a panel's screen as text for a Peep (`/api/panes/{id}/glance`) and Reply (`/api/panes/{id}/say`): the reader's words, typed through `press`, the quote kept in the desk's focus |
| `src/server/press.rs` | 160 | 1.67: the reader's press typed into the panel that asked -- an answer, a card's answers, an Approve's go-ahead -- with `src/pane/press.rs` (the pane's side: at rest at its prompt, or why not) and `src/thread/press.rs` (a card's questions) |
| `src/server/restore_run.rs` | 485 | after a crash or a stop (1.58): the offers this start found, the queue that brings them back two at a time under memory pressure, the marks' sink |
| `src/server/api_restore.rs` | 75 | `GET`/`POST /api/restore`: what is on offer, Restore all, a desk's, Choose…, Stop, ✕ (capability) |
| `src/desk/marks.rs` | 190 | `panes.resume_next`: the marks for the next start, the live mark a crash leaves, how an offer ages and lapses |
| `src/server/tests.rs` | 830 | the route table every route must be in, and the rest of the server's tests |
| `src/store.rs` | 2320 | documents on disk, SQLite index, FTS5, versions, projects, workflows, inbox |
| `src/store/friends.rs` | 270 | the store's side of friends, thin over `peer`: moved out of `store.rs` at its 2,500 lines (1.49) |
| `src/receive.rs` | 525 | the one entry every transport calls: locate, read, render, file; a friend's bytes come in here too |
| `src/board.rs` | 590 | a board (1.58, `docs/BOARD.md`): `design/<board>/` with `board.json` and a file per frame; names checked before paths, paths kept under the desk root; write, hide, arrange, tokens, export; each frame a quiet `board` version through `receive` |
| `src/board_pic.rs` | 290 | 2.3: a board's pictures (`docs/BOARD.md`, By the screen): the key of everything a section is drawn from, PNGs at three sizes in the data folder, whole once the height is said, the longest unseen out past 500 MB |
| `src/focus.rs` | 200 | the reader's focus (1.58): where they are in a desk's view, one per desk in memory; checked, one line, said in the brief for half an hour |
| `src/peer.rs` | 1460 | the daemon's identity, the word code, SPAKE2 pairing, the sealed frame, the relay client, the link's address, messages and backoff, the peers tables |
| `src/peer/timeline.rs` | 220 | everything between the reader and one friend, merged by time, for their page (1.49) |
| `src/render.rs` | 1760 | Markdown → HTML once, at receive time; outline; code; Mermaid left to the page |
| `src/browse.rs` | 818 | a folder read from disk, nothing stored |
| `src/watch.rs` | 357 | mtime change detection for browse and `snyvi watch` |
| `src/lately.rs` | 438 | Lately: everything that came from outside, kept (documents, versions, a friend's line, reply, tick, answers), one seen watermark, news pruned after 14 days (`docs/DESIGN.md` §4.5) |
| `src/thread.rs` | 1151 | threads, turns (Your turn) and suggested panels: the tables, the stages, who is told what (#90) |
| `src/server/api_thread.rs` | 734 | threads over HTTP: the agent's and the mod's on `/api/panes/{id}/…`, the page's on `/api/desks/{id}/…`, the held question's long-poll |
| `src/server/api_board.rs` | 440 | a board over HTTP (1.58): the agent's `board_*`/`frame_*`/`read_focus` on the token, the page's read and focus on the capability; frames are documents, so no frame HTML is served here |
| `src/mcp/merged.rs` | 435 | the merged tools (1.67): `read_desk`'s sections, `mark_desk_note` done, `suggest`, `offer`, `show_card` clear and pin, `board_read` look, `board_arrange` export; the old names answer, unlisted |
| `src/mcp/board.rs` | 300 | the board tools and how they say a board |
| `src/claude_mod.rs` | 230 | the snyvi mod (`mod/`) built in, written to the data folder (other versions' folders pruned at start once no daemon has started on them for 30 days, 1.79), named in a panel's `CLAUDE_CODE_PLUGIN_DIRS` |
| `src/mcp/threads.rs` | 247 | the eight #90 MCP tools: start_thread, move_thread, ask, hand_over, settle_asks, remove_card, suggest_panel, suggest_desk |
| `src/project.rs` | 168 | cwd → project (git root) |
| `src/git.rs` | 251 | branch, dirt, unpushed, recent commits for Home |
| `src/gh.rs` | 200 | a thread's PR as `gh pr view` says it: open, merged, closed, the merge and who made it, the checks; who gh is signed in as (1.43) |
| `src/resolve.rs` | 211 | a Ctrl-clicked word → a path |

## Desks

| File | Lines | What |
|---|---|---|
| `src/desk.rs` | 2935 | **over.** desks, panes rows, panes_closed, desk_notes, desk_keys names, the brief's data; shared ops the UI and the agent path both call |
| `src/desk/groups.rs` | 560 | 1.57: a desk's tabs, which the code calls groups: `desk_groups`, the `panes` rebuild for `UNIQUE(desk_id, grp, slot)`, the first tab's split, close and restore, a panel to another tab (#217) |
| `src/pane/glance.rs` | 20 | 2.1: the last 60 lines of a pane's screen, for a Peep |
| `src/pane.rs` | 2175 | a PTY and the process on it; `SNYVI_SESSION` and key values into the env |
| `src/pane/idle.rs` | 50 | a pane with no process, no page watching and nothing unsaved, let go of after 10 quiet minutes; `get` reads it back from disk |
| `src/screen.rs` | 1995 | vte → cells → frames the page paints |
| `src/prompt.rs` | 571 | snyvi's own shell prompt |
| `src/routine.rs` | 1734 | routines (1.50): the table, a line read as one, Save, Start, the acts, what is due, a run's start and end, History. 2.5: kinds, ending and Again, the hold (`retry_at`), idle runs, one run a desk, the allowed copy's hash |
| `src/routine/times.rs` | 537 | 1.63: a routine's times; 2.5: a When read from one line (`when`), once, a time made due again (`unring`) |
| `src/routine/outcome.rs`, `copy.rs`, `org.rs` | 186, 250, 188 | 2.5: a run's end read into did, nothing, needs you or failed, and `finished:`; the copy of what was allowed that a routine runs on from; an organization's routine mirrored as a row, and the words it is started with |
| `src/routine/places.rs`, `waits.rs` | 720, 437 | the commands and skills a name resolves to, in Claude Code's order, and the scripts folder hashed with them; the file's head (`model`, `effort`, `ask-before`); what each ask-before pattern catches |
| `src/server/routine_run.rs` | 1713 | the runner, the one clock: its look, the check, the 5 s tick, one run a desk, the limit's hold, a run from the allowed copy, an organization's row started, the run's end read, didn't start, Stop, the settings file and arguments |
| `src/server/routine_gate.rs` | 380 | 1.63: the gate's ground, which 1.78's collectors (`script_run`) share: a cleared environment, the scripts first, only the keys named; the gate's run (Only if) |
| `src/server/shell_path.rs` | 150 | the login shell's PATH, read once at start, and the process care every routine command shares (the drained read, the group stopped); the widget runner's start-up until 1.79 |
| `src/server/api_routine.rs` | 1221 | a desk's routines over HTTP, every route behind `refuse_desk`: the rail and the ended, the read (a line, a When), the sheet with what the file says, Save (a line and a When), the acts with `keep` and `again` |
| `src/secrets.rs` | 300 | key values, by the vault key's account: keychain on macOS/Windows, 0600 file on Linux |
| `src/capability.rs` | 184 | the window's 32-byte capability, minted per launch, saved 0600 |
| `src/config.rs` | 101 | paths, port, the write token |

## Agents

| File | Lines | What |
|---|---|---|
| `src/hook.rs` | 1190 | Claude Code hooks: SessionStart brief, prompt/tool/stop status, Markdown writes sent |
| `src/brief.rs` | 627 | the desk brief text |
| `src/session.rs` | 128 | session id ↔ cwd/pane bookkeeping shared by hook and MCP |
| `src/statusline.rs` | 514 | Claude Code status line: feeds the panel, prints its line in a desk panel |
| `src/links.rs` | 252 | a desk's links in the rail's foot (`pin_link`) |
| `src/due.rs` | 530 | a date on a line (1.47): the tail grammar (`by fri 10`), the local offset read once, the clock that raises one `due` card at the hour, its Done and Later |
| `src/onyou.rs` | 558 | On you, widened (1.54): every row that is the reader's -- cards, dated lines, a routine's line, plans, lines to keep, left-offs -- ranked into one list with its sentence; when the tray opens itself (`arrive`); Tomorrow and Not this on a left-off; what the brief says was Not this |
| `src/gallery.rs`, `src/server/api_gallery.rs`, `src/mcp/gallery.rs` | 460, 295, 90 | a desk's Gallery (a section of its rail since 1.79, a widget box before): what an image or video model made, copied in by hash, added by `add_to_gallery` or `snyvi gallery add` without asking, picked by the reader |
| `src/layout.rs`, `src/server/api_layout.rs` | 250, 45 | the sidebars' sections, their order and what is hidden (`/sidebars`, `POST /api/layout`, the `layout` event); `widget.rs` until 1.79, keeping the widget tables' schema and migrations |
| `src/desk/closed.rs` | 120 | Recently closed (1.67): the panels and tabs a ✕ took from a desk's view, newest first, a tab with the panels that closed with it; read only, for `GET /api/desks/{id}/closed` and the desk's ⋯ |
| `src/desk/goal.rs` | 95 | what outlived the line (1.67-1.78): a desk's goal, one line in the reader's words (Welcome, "Another project…", `POST /api/desks/{id}/goal` in `api_groups.rs`, Home's pick-up card), and the guard that keeps a note to the one open panel working it |
| `src/thread/facts.rs` | 60 | A thread's stage read from what happened (1.67): `stage` moves it forward on a first commit (building) or an open PR (review), `not_yours` refuses those and shipped from an agent once git or a PR was seen on it |
| `src/onyou/prompt.rs` | 62 | Claude's own prompt open in a panel (1.67): one Waiting row per panel that says `needs_you`, "Go to panel", counted as an agent stuck; nothing stored |
| `src/waiting.rs` | 198 | what waits on the reader (1.47): `needs` on a left-off, Approve on a plan and on a left-off, Home's Waiting on you rows |
| `src/mcp.rs` | 1040 | the stdio MCP server |
| `src/agents.rs` | 1157 | the registry: claude, codex, cursor, gemini; what each has |
| `src/client.rs` | 1153 | CLI/MCP → daemon over HTTP with the token; starts the daemon if needed |
| `src/setup.rs` | 1,049 | `init-claude`, undo, PATH, the skill in `src/skill/` (SKILL.md, cards.md, board.md, launch.md, grow.md, routine.md, notes.md, org.md), which `mcp.rs` also serves as resources (`snyvi://skill/<file>`); `sync_skill` writes it only from the binary Claude Code runs |

## Lifecycle

| File | Lines | What |
|---|---|---|
| `src/update.rs` | 2920 | **over.** check, stage, verify (minisign), apply, roll back |
| `src/platform.rs` | 962 | open URL, notify, kill, autostart, per OS |
| `src/desktop.rs` | 284 | which face opens the viewer |
| `src/reset.rs` | 301 | back to a fresh install |
| `src/bench.rs` | 1044 | `snyvi bench`: the budgets as tests |
| `src/strip.rs` | 500 | comments and indentation out of `ui/` on the way into the binary; `source` joins a script kept as parts |
| `src/bin/app.rs` | 866 | the native window; nothing else |
| `build.rs` | 105 | runs the strip; records commit and target |

## Page

| File | Lines | Loaded | What |
|---|---|---|---|
| `ui/index.html`, `ui/boot.js`, `ui/app.css`, `ui/themes.css` | — | first paint | shell, theme before paint, styles |
| `ui/app/01-shell.js` … `10-boot.js` | 119–871 each | first paint | `app.js`, as ten parts in one function scope: shell and helpers, tree, queue and what moved, documents and connect, notes and live refresh, the rail, navigation, desks, what snyvi says back, boot. `build.rs` joins them in name order |
| `ui/desk/01-head.js` … `08-style.js` | 123–882 each | lazy | `desk.js`, as eight parts of one module: head, socket, screen, keys and a pane, the desk, the rail, actions and the seam, style |
| `ui/desk/23-groups.js` | 330 | lazy | 1.57: a desk's tabs -- `inTab` (the desk as the shown tab sees it, through `current()`), the head's row, the hidden boxes the other tabs' panels run in, switching, the tab's menu |
| `ui/desk/25-views.js` | 190 | lazy | 1.58: views over a desk -- in the ⋯ with the head's chip (1.60), the folder's head and dock, `open_view`, a board over the grid with one panel docked, focus told on open and close |
| `ui/desk/35-verbs.js` | 65 | lazy | 1.69: what the palette's `> note`, `> routine`, `> goal` call (`noteSay`, `routineSay`, `goalSay`), each by the rail's own save |
| `ui/desk/36-path.js` | 190 | lazy | 1.70: the path pill, Home › desk › tab › panel-or-view, each part drawn only with a second thing at its level (`pathSlot`, `pathTab` for 23-groups, `pathMenu` for the tab and panel menus, `pathViews` for menu.js's desk menu); the board dot and the "Claude made a board" card under it |
| `ui/desk/38-places.js` | 65 | lazy | 1.70: a desk's place on its history entry -- the tab and the focused panel (`placeKeep`, from `layout`), a press that moves the reader pushed as a step and presses a moment apart folded (`placeNext`), Back's place for `open` (`placeBack`), and the title that names it, which ui/nav.js reads for Back's tip |
| `ui/board/01-canvas.js` … `06-style.js` | 30–90 each | lazy | `board.js` (1.58), imported by the desk's views part when a board opens: the world under a transform, frames as sandboxed iframes by `src`, the board's own bar of frames and tokens (03-list.js, 1.60), selection as the reader's focus, live redraw, style |
| `ui/lit.js`, `ui/kit.js` | 4, 150 | lazy | 2.0: lit-html, vendored (`ui/lit.LICENSE`), and the kit on it: a store, icons (Lucide's grammar, `ui/lucide.LICENSE`), row, section, button, tabs, field, empty, a windowed list |
| `ui/library.js` | 330 | lazy | 2.0: the Inbox and the Library, one list screen: tabs All, Waiting, Pinned, Removed; arrows move, the Side previews; Undo in the row; projects hidden from the Inbox |
| `ui/today.js` | 540 | lazy | 2.0: Today, over every desk or one organization's: Needs you, the note bar, Restore, Your week, what shipped and was not told; 2.1: the head, "+ Note", the rows' keys, the quiet Side |
| `ui/peep.js` | 600 | lazy | 2.1: Peep (centre, side, open), its renderers, Reply, Walk, and the hover card on a ref; On you's tray off a desk |
| `ui/friends.js` | 157 | lazy | 2.0: Settings, Friends: rename, mute, receipts, the landing desk, remove with Undo, Pair… |
| `ui/peer.js` | 237 | lazy | pairing, Send to…, a line for a friend, an agent's offer |
| `ui/friend.js` | 250 | lazy | a friend's page: everything between you, both ways, and a foot that sends (1.49) |
| `ui/about.js` | 1025 | lazy | About, updates that ask |
| `ui/mmd.js` | 987 | lazy | Mermaid driver |
| `ui/game.js` | 701 | lazy | the rocket |
| `ui/menu.js` | 571 | lazy | context menus |
| `ui/look.js` | 358 | lazy | theme, accent, Aa |
| `ui/corner.js` | 743 | lazy | the corner on every page: the card that rises, the pill, the tray (On you and Lately), snyvi's own lines, the chime; a desk's corner draws its parts (`docs/DESIGN.md` §4.5) |
| `ui/palette.js` | 304 | lazy | ⌘K |
| `ui/player.js` | 114 | lazy | a song's own controls, and one player sounding at a time; fetched on the first press |
| `ui/gallery.js` | 142 | lazy | the Gallery's viewer: a tile opened, the outputs stepped through, the reader's pick |
| `ui/sidebars.js` | 175 | lazy | /sidebars: each side's sections in order, hidden or shown |
| `ui/plan.js` | 34 | lazy | Approve on a plan's head (1.47); fetched on the first press |
| `ui/toast.js`, `ui/tip.js`, `ui/keys.js`, `ui/paths.js`, `ui/frame.js`, `ui/find.js`, `ui/browse.js`, `ui/diff.js` | < 200 each | lazy | one thing each |

## Benches (`bench/`)

`bytes.mjs` first-paint budget · `lint-ui.mjs` design-system debt ratchet ·
`size.mjs` file/function size ratchet · `ui.mjs` page behaviour ·
`restart.mjs`, `update.mjs` lifecycle on a spare port · `webkit.py --desk`
paint cost under Xvfb (target < 15 %) · `open.mjs` the window's first request ·
`media.mjs`, `film/` the README's camera.

## The relay (`relay/`)

One Cloudflare Worker, `relay/src/index.ts`, two Durable Object classes
(`Room` for the minute of pairing, `Mailbox` per address, which holds each
daemon's WebSocket through hibernation and pushes a frame as it lands),
tested by `relay/test/relay.test.mjs` against `wrangler dev` in CI, the
link included, deployed by hand. See `relay/README.md` and `docs/PEER.md`.
