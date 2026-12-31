# Desks: real shells in the window, and what keeps them there

A **desk** is a named workspace rooted at a folder, holding up to four panes
a tab and up to four more in the back (1.49). Several desks can exist, and two can share a
root. A desk takes the whole of `#main`: it is a view, not a band under a
document, and it is not a document. It has its own tables and its own id
space, and it never appears in search, the inbox or the queue.

`docs/TERMINAL.md` declined this feature in 2026-09 and section 9 there says
what changed. This file is the feature as built: the model, the security
premises and where each one is enforced, the wire protocol, and answers to
the questions the design left open.

## 1. The model

| Thing | Where it lives | Survives a restart |
|---|---|---|
| A desk: name, root, two divider fractions, the slot in Zen's middle (`full_slot`) | `desks` table, `src/desk.rs` | yes |
| A tab of a desk (1.57): its name, folder, place in the row, dividers, the slot in Zen's middle and focused panel | `desk_groups` table, `src/desk/groups.rs`; a pane's tab is `panes.grp`, a document's `docs.desk_grp` | yes |
| A pane: slot 1–4, its name, the folder its shell was last in, the command it last ran | `panes` table, `src/desk.rs` | yes |
| A closed pane, for Undo | `panes_closed` table, until `snyvi prune` | yes |
| That Claude was open in a pane when the daemon stopped | `panes.resume_next`: 1 after a planned restart, 2 after any other stop, 3 while an agent is in it (so a crash leaves it), 4 an offer a crash left, 5 an offer a window has seen (`src/desk/marks.rs`) | until the panel starts, or the second start after a window saw it |
| A pane's last screen, as plain text | `panes/<id>.txt` beside the store | yes, shown greyed |
| The PTY, the process, the live screen | memory, `src/pane.rs` | **no** |
| What the program in a pane said of itself (1.67.1): `working`, `needs_you`, `done`, `error` and the name it gave | memory, `Status::said` and `said_app`, from `OSC 7501` | no; gone when its command or its process ends |
| The agent's model and context-window use | memory, from `snyvi statusline` | no |
| A desk's links in the rail's foot, the hidden ones too | `desks.links`, JSON, `src/links.rs` | yes |
| A routine: its line, Waits list, limits, its panel, the file its name resolved to and its hash (with its scripts folder's), its Start (a draft has none), its gate, model, effort and context, and its runs (its watch and shape columns, 1.63-1.78, stay unread) | `routines`, `routine_runs`, `src/routine.rs`; the text as allowed, for its diff, in `routines/<id>/allowed.md` | yes; a run under way when the daemon stops is ended, said so |
| A routine's times, each with its words and Only if | `routine_times` (1.63, `src/routine/times.rs`); `routine_events`, the lines a watch printed until 1.79, stays unread | yes |

**A desk can have tabs (1.57, #217).** A tab is a group of panels inside one
desk -- `website`, `insta`, `bot` -- with its own four in the grid and four
in the back, its own dividers, Zen's middle and focused panel. Every tab is in
the desk's folder: a tab is a set of panels, not another project. The desk
keeps one name, one list of notes, one thread list, one left-off, one set of
keys and one account, and its rail is one list: the shown tab's panels, a
folded line for each other tab, and the desk's documents, notes and threads.
No row wears a tab's name as a chip; a document's tip says which tab's panel
sent it, and a working line's words which tab its agent is in. The code says
*group* (`desk_groups`, `panes.grp`, `.dk-groups`): the `[n]` panel tabs own
the word there.

- A desk with no tabs is at `grp = 0` everywhere and is the desk it was,
  with only the `+` after its name. The first press makes two: "Tab 1" for
  the panels already there, holding their dividers, and "Tab 2", shown with
  a shell started. A tab is "Tab n" until renamed (n counts every tab the
  desk ever had, so a name never comes back); a double-click on the shown
  one renames it in place.
  Every pane, closed pane and document of the desk at 0 goes to the first in
  the same transaction, so no row of it is left at 0.
- Slots run 1 to 8 in each tab; `UNIQUE(desk_id, grp, slot)` holds it, which
  is why step 35 rebuilds `panes` (its old `UNIQUE(desk_id, slot)` was inline
  and SQLite cannot change one in place). A close, a move, a send to the back
  and their documents' renumbering stay in their tab.
- Panels in a tab out of sight keep running: they are mounted in a hidden
  box laid out as the grid is, as the back's are in the drawer, so the `!` on
  a tab can light. Three tabs of eight is twenty-four processes on one desk.
- The tab shown is each window's own; the daemon keeps only where the desk
  reopens (`desks.grp_shown`, `/groups/{grp}/show`). `⌃⌥⇧[` and `⌃⌥⇧]`
  switch tabs, matched on `e.code`; `⌃⌥[` and `⌃⌥]` still cycle panels.
- Each tab has a ✕ (on hover, and always on the shown one): it closes the
  tab's panels the way a panel's ✕ does, with Undo in a toast. The last open
  tab has none and cannot be closed, and one tab left draws no names: it
  reads as a desk without tabs. A panel moved to another tab takes its
  documents.
- What makes a panel -- the rail's + New panel, the desk ⋯'s New panel,
  `⌃⌥N` -- makes it in the tab on screen. A link to a panel by its slot (a row
  of Home's floor, a document's "From desk [n]") carries its tab too.
- A panel's brief names its tab: *You are in panel 2 of 3 in the tab "insta"
  of the snyvi desk "ohmydog" (~/Studio)*; on a desk with no tabs the
  sentence is the one it always was.

**A routine (1.50) is the one process the daemon starts on its own** --
at the hour the reader set, their own allowed slash command, skill or
words, in a panel in the back, and only once the reader has pressed Start
it (1.53: until then it is a draft, run only as a try while they watch;
`docs/TERMINAL.md` §9b). 1.63 adds its gate and its watch, commands the
reader allowed beside it, run outside any panel (`src/server/routine_gate.rs`);
the watch keeps running while the routine is live and stops with it. It never restarts a pane the reader
had running, and a run that was under way when the daemon stopped is not
started again: it is ended, and the next hour runs.

**The daemon never respawns a process; the window does.** A daemon that starts
finds every pane stopped and leaves them so. A daemon that respawned eight
shells across three desks at login would be a daemon nobody left running. But
a pane the reader is *looking at* is a pane they want a shell in, so the page
starts it: on its first real size, a pane with no process and no exit code
sends `POST /api/panes/{id}/start` with what it last ran. The old screen stays
above it, greyed, as scrollback, until the shell clears the scrollback.

The distinction the page draws is the exit code. No exit code means nothing
ended — the daemon went away underneath a running shell — and there is nothing
to tell the reader about that. An exit code means the process ended, or the
reader stopped it, and what to do next is theirs to say: that pane keeps the
greyed screen and the `▶ Start` bar with the last command filled in. Panes
behind a tab have no size and start nothing until they are shown, so opening a
desk costs the shells you can see and no more.

**Asking for a pane is asking for a shell.** A new desk opens with one pane
and its shell running, and `+ new pane` starts one too: both send the same
start with an empty command, which is the shell. The first build made every
new pane wait for a Start click, and a new desk opened as a grid of empty
boxes with nothing in them to type into. What runs is still only ever the
reader's shell, or a command the reader typed.

**A desk needs no folder, but it asks for one.** `POST /api/desks` with no
`root` and no `project` makes a desk in the home directory, named `desk` (then
`desk 2`, ...). The home directory is the daemon's to name, so no path from
the page reaches the filesystem on that route. With `project` it is the folder
the store recorded for that project, found by id as the terminal button finds
it. A desk is for a project, so `+ New desk` (the Desks head, the empty Desks
row, the Desks page) asks where first: the Inbox's projects and the open
folders that have no desk yet, then *Another folder…* (the folder dialog),
then *A shell in your home folder*, last. The palette's `New desk…` lists the
same. A project's row has the desk glyph too: lit while the project has a
desk, and a click goes there; otherwise it makes one, named for the project.
A folder on a folder's page gives one on that folder from its menu.

**Four per desk, and no cap across desks.** Four panes per desk keeps each
pane readable, and it is checked inside the transaction that inserts the pane.
There used to be a second cap, eight panes in total, written against the memory
budget (8 × 2 MB of scrollback against 20 MB of headroom). It went in 1.6: a
reader with three projects running wants three desks of panels. What a pane
nobody is watching costs is kept small instead. Its frames run once a second
rather than sixty times (`pane::UNWATCHED_FRAME`), a page that attaches is
caught up at once, and its scrollback is still capped at 2 MB. The test is
`desk::tests::twelve_panes_on_three_desks_all_open`.

**Four more in the back (1.49).** A dev server took a slot and a quarter of
the screen for a log nobody read until it broke. A pane can go **in the
back**: it keeps running out of the grid, as a chip in the desk's head, and a
drawer opens over the bottom of the grid when the reader looks (`⌃⌥B`, a click
on the chip; `⌃⌥B` again shuts it, and so does Esc outside the panel, where
Esc is the program's). The cap is about what a reader can follow, and
nobody follows a dev server's log, so the back holds four more
(`desk::BACK`); a fifth thing to keep running is a second desk.

- **Slots 5 to 8 are the back.** A pane's slot already says where it is, so
  nothing new is stored for it: `⌃⌥1..4`, Move to position N and Zen
  keep meaning the grid. Each side closes up on its own (`desk::send_back`,
  `close_pane`), and what the panes sent is renumbered in the same
  transaction. `panes_closed.back` keeps the side for Undo and for a reopened
  desk. Move to the back and Bring forward are on the panel's menu and
  `⌃⌥⇧B`; a panel's head dropped on the chips sends it back. The route is
  `POST /api/panes/{id}/back`, a page route behind the capability.
- **It starts unseen.** A pane starts on its first real size, and a pane with
  no size never starts. The drawer is always laid out, hidden: every pane in
  the back is mounted in it, stacked in one box, so each has the drawer's size
  from the first layout and starts the way a visible pane does. Opening it only
  flips visibility, so a program's columns never change under it. Shut, its
  panes are framed as unwatched ones are, once a second.
- **Dying is needs you.** A pane in the back that ends on its own, or whose
  shell says a command failed (`OSC 133;D;<exit>` from the prompt, §5), is
  `blocked`, which the chip, the sidebar, the rail, Home and On you already
  read. Not after Stop, not within 2 s of the reader's own keys, and not for
  130, a ctrl-C. The mark is a status: it lights a dot and is never typed
  anywhere. A shell snyvi does not dress only has its own end heard, and the
  drawer says so.
- **Agents only suggest it.** `suggest` panel takes `back: true`; the card
  says Open in the back, and opening it is the reader's click.

**Slots, not splits.** There are two columns and four slots. An odd pane out
spans its row, and the whole layout is two fractions. The grid counts its own
width, not the window's: above 720 px it shows four, above 560 px two, and
below that one. The others stay one key away, as tabs, and a narrow window can
still open all four.

**A close is kept, and the slots close up (1.7.1).** The ✕ on a pane, `⌃⌥W`
or Close panel ends its process at once and asks nothing: its row stays in the
rail for 8 s with Undo, and the daemon keeps it in `panes_closed`, text and
all, until `snyvi prune` -- the same terms as a deleted document. The panes
after it move up a slot, so the numbers on screen are always 1 to n, and what
they sent is renumbered in the same transaction (`Store::close_pane`). Undo
(`POST /api/panes/{id}/restore`) puts it back at the lowest free slot,
stopped, with Start offered; a desk that filled up in the meantime answers
409 and the row says so.

**A pane comes back where its shell was (1.7.1).** On the git tick the daemon
asks the kernel which folder each pane's shell is in (`/proc/<pid>/cwd` on
Linux, `proc_pidinfo` on macOS) and keeps it in `panes.cwd`, once per change
and once more at shutdown, so the next start is there, and the head's branch
is that folder's. Not the terminal's folder report (OSC 7): that is text any
program can print, and this folder decides where the daemon runs `git`, which
runs with `core.fsmonitor=false` for the same reason. On Windows there is no
cheap answer, and a pane comes back in the folder it started in. A folder
that is gone by the next start gives the desk's own.

**A stop brings Claude back (1.7.1).** A planned restart (an update, `snyvi
restart`) marks the panes Claude was in, and the window starts them as
`claude --resume` (1.7.0). Any other stop the daemon hears -- `snyvi stop`, a
signal, a reboot -- marks them to be *offered*: the shell comes back in its
folder and a strip over it says Claude was open, with Resume conversation,
which types `claude --resume <id>` at the prompt without Enter.

**After a crash (1.58).** A crash or a `kill -9` hears nothing, so the mark
is written before it: an agent coming into a running panel sets
`resume_next = 3`, its going clears it, and every exit the daemon runs
rewrites its 3s. A 3 still there at the next start is a daemon that died
with Claude open, and the panel is offered back as one that "closed
unexpectedly" (4). Home's status line says so first, with **Restore all**,
**Choose…** and ✕; a desk with two or more on offer has **↻ All N here** in
each panel's strip. Either queues the panels (`src/server/restore_run.rs`),
this desk first, two at a time -- one, or none, while
`/proc/pressure/memory` says memory is short -- each holding its slot
until its agent reports, its process ends, or two minutes pass. The queue
holds only what a click named, of what this start found on offer; it stops
the shell an offer came back as once that shell is quiet, and leaves
anything else the reader is running alone. An offer lapses at the second
start after a window showed it, so a restore nobody wanted does not ask for
ever; until a window has, an update's restart or a second crash keep it. A
panel whose agent never reported -- `claude` started and gone before its
first hook -- has nothing to bring back.

**The path (1.70, plan 94e0a0f735).** The head is head A from
the audit e6364ec354: `‹ ›`, one **path pill** (`ui/desk/36-path.js`), the
line, ✋, one `+` (New panel, New tab) and ⋯. The pill is Home › desk › tab
› panel-or-view, a part drawn only when its level holds two or more; the
desk part's menu is menu.js's (`pathEntries`), so Home's pill and Ctrl K's
empty box list desks in the same order (`deskOrder`: asking, working, left
off by date, parked folded). The tab part is the shown tab's `.dk-group`,
so its rename and its right-click menu are the tab's own. Keys and Public
page moved to ⋯. The panels keep the 2×2 grid and its `[n]` chips for
the ones out of sight: a stage of one or two with live tiles at its edge
was built for 1.70 and taken out in review, as harder to read than the
grid. ⌃⌥H goes Home; Esc steps out (full → grid, panels → Home; never off a
board, since 2.8) only when no panel or field has the keyboard, and an Esc that took
something down (a menu, a sheet) is spent on it (`app/09-answers.js`). Another desk's open ask takes the head's line (`elseLine` in
10-onyou.js, from the corner's `asks`), with its answers on hover through
the tray's own `cn-tn-pick`. A desk's place -- the tab and the focused
panel -- rides on its history entry (`ui/desk/38-places.js`): a press that
moves the reader (another tab, a panel out of sight brought in) pushes a step, presses within 1.5 s fold into one, Back
reopens the desk at the entry's place, and the title names it for Back's
tip. Another project… is a sheet (menu.js `anotherSheet`) that makes the
desk through `make` with the sentence as its goal; it replaced first-run's
picker-then-page route for a second project.

**Views over a desk (1.58, plan 6ff79c55a7).** A desk has views, not kinds:
Panels, Folder, and a Board for each `design/<board>/` its folder
holds. Since 1.70 they are the first rows of the path's desk menu; from
1.68 to 1.69 (plan d2db60758c) they were a **switcher** in the head,
after the tabs (`ui/desk/33-switch.js`): four segments, always there, always
in this order -- Panels, Folder, Page, Boards ▾. The one on screen says its
name, the others are icons with a tip and their key, and the switcher's
width is fixed (Boards takes what the others leave), so a view opening
moves nothing. Coming back is always the same press, Panels;
⌃⌥F and ⌃⌥D go back too (Esc on a board did until 2.8). (A Page view, the desk's public page, stood beside
Folder from 1.59 to 1.78.) Boards names the board on screen and
opens the boards list (docs/BOARD.md). From 1.60 to 1.67 the views were in
the desk's ⋯ and the head kept only a `Board · Pricing ✕` chip, whose ✕
meant "back" there and "not now" on the next chip; the reader got lost
coming back, and ⋯ grew a row per board. ⋯ now holds the desk's own actions.
Over the folder the tabs' `+` keeps its room, unseen, so the switcher stands
where it stands on the panels.

**Ways to a board (1.67, `ui/desk/32-ways.js`).** A board open
over the desk is in the address, `/desk/<id>#view=board:<name>`, so a
reload, Back and a link land on it. A board with sections drawn since the
reader last had it on screen puts a dot on the switcher's Boards segment,
in any view, and "9 new" on its row in the boards list; a new board an
agent made gets a card under the segment, once (docs/BOARD.md). ⌃⌥D goes to
the board with the most new, else the last one open, and back to the panels
from a board.

Every view **docks one panel** the same way (1.60, views audit a5057fcd18):
the pane's own element moves into the dock, socket, scrollback and keys
untouched, and `layout` leaves it out of the grid until Panels puts it back.
The dock is **below** the view by default -- frames and files get the width,
and a wide, short terminal still holds the prompt and the last reply -- and
beside it on its own button; its edge drags; its fold leaves the panel's head
(below) or a strip with its name (beside), and a click on either brings it
back. The panel's ⛶ and ✕ give way to the dock's controls, and with two or
more panels a picker swaps which one is docked. Each desk keeps its own, per
view, in `localStorage` (`snyvi.dock`); under 900 px of view the dock is below
whatever was asked. A board's frames and tokens are its own bar over the
canvas, not a section of the rail.

A board opens over the grid, inside it. Folder is #214's reader, at
`/b/…`, so a file's place, its lines and Back keep working: the reader draws
each page into the doc whole, so a `MutationObserver` puts the dock back after
every folder page, and the desk's frame is drawn round it -- the desk's head
again at the top of each page (`folderHead`), sticky, where the desk has it,
with its tabs, left-off box, keys, + panel and ⋯; the page's own bar and its
waiting pill step aside; the same 16 px gutters as the desk. Its focus is the
file and the lines marked (`#L4-L9`); inside `design/<board>/` the head offers
**Open as board**. Beside a code file, and only beside, the dock folds by
itself until the reader says. The desk row's folder button opens the same
Folder view, docked, and reads the folder bare only where the desk cannot be
drawn (a browser tab). An agent opens a view with `open_view`
(`POST /api/panes/{id}/view`, token) after the reader said yes: its own desk
only, only while a page shows that desk, and the page waits for the reader to
stop typing. The open view sets the reader's
**focus** (`src/focus.rs`, `POST /api/desks/{id}/focus`): one per desk, in
memory, which the brief says as its second line for half an hour and
`read_desk`'s `focus` reads, so "this one" names a file or the frames selected. It is a
name, never input. The board itself is `docs/BOARD.md`. The studio this
replaces failed for want of the dock, the tools and the focus; if a month in
the board is not opened, the view goes and the folder stays.

## 2. The premises, and the line that enforces each

1. **Panes run only in the desktop window, behind a capability.** A browser
   tab gets 403 on every desk route and on the socket.
   `desk_refusal` (`src/server.rs`) makes three refusals, in order: the
   capability in a query string, a request not from this page (`Origin` /
   `Sec-Fetch-Site`), and a missing or wrong capability. In front of every
   route, desk or not, `host_gate` refuses a request whose `Host` or `Origin`
   is not this daemon's, which is what keeps a rebound DNS name out. The test
   `every_route_answers_to_its_gate_and_to_this_host_only` builds the router
   against a temp store and sends each route four requests: from another
   host, with nothing, with the wrong leave, with the right one; a route
   added to the router and not to its table fails the count.
2. **The capability is never the write token.** It is stripped from the URL
   before anything renders, and it never reaches a page as the token would.
   `src/capability.rs` mints 32 bytes for each window launch and keeps the
   last sixteen in `capabilities` beside the token, mode 0600, so a window
   that was open across a daemon restart or an upgrade keeps its panes. They
   were once held in memory only, and every restart left the open window
   answering "no capability" until it was reopened. What the capability keeps
   out is a browser tab, which cannot read a file. Minting takes the *window
   secret* (`config::window_secret_path`, beside the token, 0600), not the
   token: the token is the agent's, and it can send, tick, name and leave
   off but never start a window, a panel or a process. `snyvi stop`,
   `snyvi restart` and `snyvi update` read the window secret from the
   daemon's own files. The page reads the capability from the URL fragment, keeps it
   in `sessionStorage`, and `replaceState`s it out of the address bar. HTTP
   requests carry it in the `x-snyvi-capability` header. The socket carries it
   in its first frame, because a browser `WebSocket` cannot set headers.
3. **snyvi never makes input from content it received.** There is no fan-out
   and no run-this-block, and nothing derived from a document is ever typed.
   Bytes reach a PTY from two places. Since 1.67 the daemon types the
   reader's own press (`src/server/press.rs`, `pane::Live::press`): the
   answer they chose on a card, or snyvi's fixed words for an Approve, on a
   capability route, into a Claude session at rest at its prompt, wherever
   the press was -- never the agent's question or anything a document or a
   friend said. The other is `input()` in `ui/desk.js`, which
   is called from a key event, a paste event, or the reader's click on a
   control that shows them, whole, exactly what it will type: Send now and
   Send answers (the reader's own answer), and Run (an agent's `run` command,
   or the one step of a `run` in steps whose turn it is, #164, into the
   agent's prompt or into the walk's own shell panel at its prompt). What a click
   types is one line with no control character, refused at the door
   otherwise (`thread::command`, `thread::steps`); one click types one line,
   and nothing that finishes starts the next. The daemon accepts `in` only for
   a pane that socket is watching (`desk_session`). Start next
   (1.67-1.78, the line) was not input from content: a new panel whose
   command was snyvi's own sentence and a note's number, on the reader's
   press. Pipelines, which started stages on their own from 1.40, are gone
   (`docs/TERMINAL.md` §9a).
4. **The query string is refused as a transport for the capability.** A
   request path lands in logs. The fragment never leaves the browser, but it
   is not unlogged either: it arrives as `snyvi-app` argv, where `ps` can see
   it.

5. **An agent in a pane reads its desk's notes and nothing else.**
   `GET /api/panes/{id}/notes` (`pane_notes`) is behind the token, like the
   hook's `pane_agent`, because `snyvi mcp` is a process like the hook: it
   holds the token and never the capability. The pane id it sends is
   `SNYVI_SESSION`, so this is the first thing the session id *reads*;
   before it, the id only labelled what went in. The handler checks the token,
   then that the pane is running, and only then touches the store, to find
   the pane's desk and read that desk's list. A pane id seen in an old
   screen or a log reads nothing once its shell is gone. An agent has one
   write, since 1.6: `mark_desk_note` done (`tick_desk_note` through 1.66) marks an open line done
   (`POST /api/panes/{id}/notes/{note}/tick`), through the same checks, and
   records the agent's name beside it (`desk_notes.done_by`), and, since
   1.7.1, the commit it names (`done_commit`, 7 to 40 hex digits) and a
   document it sent (`done_doc`, a document id); anything else is refused
   with a 400 that says what a hash looks like, so the line stays open. It cannot
   untick, write, add or take a line off; a line the reader ticked stays
   theirs, and the reader's own untick or re-tick clears all three. Since
   1.7.1 it can also name its own panel: `name_panel`
   (`POST /api/panes/{id}/name`), through the same checks, writes only that
   pane's `name`, the one ✎ sets, marked as the agent's (`name_by`). Since
   1.46.2 a new conversation in the pane (its hook reports a session id
   other than the last) drops a name the agent gave; ✎'s stays. The tools
   are offered only when `SNYVI_SESSION` is set. This does not widen what a
   token holder can reach -- the store is a file the reader's processes can
   already open -- it hands an agent one list through the front door.
   `every_desk_route_is_behind_the_gate` holds the order of those checks,
   and that the store is reached for nothing else.

   From 1.58 to 1.78 a note could carry **checks the reader held** on it,
   kept from the agent by construction. They went in 1.79, with their
   routes and `suggest` check; the `note_checks` table stays, unread.

One consequence to know about: **a capability dies with the daemon that
minted it.** After a restart or an upgrade, an open window's socket is
refused, and the desk says so and asks for the window to be reopened.

## 3. The protocol

The socket is `GET /api/desk`. It is inert until its first frame, and it has
two seconds to send it:

```
→ {"capability":"<64 hex>"}
← {"ok":true}                        or {"error":"no capability"} and a close
```

Then the page sends:

| Frame | Meaning |
|---|---|
| `{"t":"watch","panes":[id…],"glance":[id…]}` | The panes this page shows, and those it only looks at: another desk's, at a side of Zen. The lists replace the previous ones. A glance brings the pane's status and its screen, with no scrollback and no old text, then a frame a second at most; it takes no `in` and no `more`. A pane that goes from `glance` to `panes` is attached again, which brings its scrollback. One named in both is watched; past `WATCH_MAX` it is a glance that goes without. `glance` may be left out. |
| `{"t":"in","p":id,"d":"…"}` | Keys or a paste for a pane this socket watches |
| `{"t":"size","p":id,"c":cols,"r":rows}` | The size this page draws the pane at |
| `{"t":"more","p":id,"before":n,"n":max}` | Older scrollback, above line `before`, once the reader has scrolled up to the top of what the page holds |
| `{"t":"more","p":id,"old":g,"before":have,"n":max}` | The same for the previous run's text: the lines above the `have` the page holds, if it is still run `g`'s |

For each pane it starts to watch, the daemon sends a `status`, then an `old`
if the pane has text from a previous run, then a full `frame`. After that it
sends frames as the screen changes, at most one per frame.

Neither the `old` nor the full `frame` carries everything. The `old` carries
the last 64 KB of the previous run's text, with `g` (the run) and `more` (how
many lines are left above). The `frame` carries the last 128 KB of scrollback,
with `sb0` (the number of its first line) and `sbm` (how many lines are left
above). A page asks for the rest with `more` as the reader scrolls up to it.
The answer is an `old` with `have` set, or `{"t":"more","before":n,"sb":[…],
"sb0":…,"sbm":…}`, and it goes on top. A snapshot used to be the whole 2 MB,
and taking it in cost over a second on every desk switch.

| Field of `frame` | Meaning |
|---|---|
| `sz: [cols, rows]` | **Resize and clear.** Blank the grid at this size before anything else. |
| `sbclear` | Empty the scrollback (`ESC [ 3 J`), and the greyed text of the run before it: `clear` clears everything |
| `gap: n` | This many lines scrolled by without being sent |
| `sb: [line…]` | Lines that left the top of the screen, oldest first; `{"w":1,"r":runs}` marks one that wrapped |
| `up: k` | The screen scrolled: move every row up `k`, and blank the `k` at the bottom, before `r`. `shown` moved the same way, so `r` is what came in |
| `r: [[y, x0, runs]…]` | Row `y` from column `x0`, as runs |
| `c: [x, y, visible]` | The cursor |
| `m: [appCursor, bracketedPaste, mouse, alt]` | The modes the page needs to encode keys, pastes, and the wheel: `mouse` is 0 off, 1 X10 reports, 2 SGR reports; `alt` is the alternate screen |

A run is `[text, fg, bg, flags]`, and trailing defaults are dropped, so plain
text is `["text"]`. A colour is 0 for the default, 1–256 for a palette index
plus one, or `0x1000000 | rgb`. Flag 256 marks a run of double-width
characters. Flag 512 marks a run that is one cell: a character and the marks
or emoji parts that join it (a Devanagari vowel sign, a skin tone, a ZWJ
family), which the page never splits. Its width is its first character's, as
Claude Code counts it (`src/screen/cluster.rs`).

### Three rules from the Phase 0 spike

1. **`shown` holds exactly what the page holds.** A diff skips any cell that
   matches the last frame. So a resize must clear both sides, and `sz` is how
   the page learns to clear. Before this rule the spike found 564 desyncs,
   and after it none. `screen::tests` runs the same check on every frame: a
   replica starts blank, applies the frames, and is compared cell for cell
   across 4,000 steps of hostile input with resizes in between.
2. **No scroll op, for the bytes.** It saved 0.1% on the firehose test and
   nothing on the others. It came back as `up` for the drawing. The screen
   is a canvas now, and every row sent is a row drawn, so output that
   scrolled drew the whole canvas again, every frame. `up` is a hint the
   daemon checks against the grid. Both sides move the same rows, and the
   diff corrects anything it got wrong.
3. **The frame is the governor.** A pane is diffed at most every 16 ms, or
   every 33 ms after a frame over 32 KB, so the bytes sent are bounded by
   the screen size, not by how fast a process writes. A page that falls
   behind the broadcast gets a fresh snapshot instead of a backlog. A frame
   also waits for a whole redraw. Output after a quiet spell is framed 4 ms
   after it starts, not at the first read (`pane::SETTLE`). A synchronized
   update (mode 2026, which Claude Code sends around each redraw) is framed
   when it ends, or after 150 ms (`pane::SYNC_AT_MOST`). Before this, one
   redraw could reach the page as a torn half and then the rest: two frames,
   two paints.

`permessage-deflate` would have saved 2–3× on real workloads, but it is **not
used**, because the WebSocket library under axum does not implement it. On
loopback this costs nothing that matters.

## 4. Provenance

A pane's child process gets `SNYVI_SESSION=<pane id>`, along with
`SNYVI_DESK` and `SNYVI_SLOT`. The daemon cannot read the sender's
environment, so the client reads the variable instead: `client::send`, which
every transport goes through, puts it on `Payload.pane`. On arrival the
daemon copies the desk id, desk name and slot onto the document, so the
document's meta reads **From snyvi [1] ▸**. It is a link to the desk with
that pane focused, and it still names the desk after the desk is closed.

The attribution runs the other way too. The desk's rail has a **Documents**
list under its panes: six of what a pane on this desk sent, what waits to
be read first and then the newest read (1.68; 1.67 listed only what
waits, #236, and until then every document, which the Inbox now lists on
the desk's chip, one click from the rail's *All N in the Inbox →*), each
row with the unread mark, the title, the slot it came from and
its age, from `GET /api/desks/{id}/docs`, behind the same gate as every
other desk route. A click opens the document as the page, and the rail
stays the desk's: the panes, and the documents with the open one marked, so
a document read over a desk never takes the desk out of reach. The rail
does not move; the marked row shows its two tools without waiting for the
cursor -- the path to copy, and the way back to the panes -- and is itself
a toggle, so a second click on it goes back too. A pane's row goes back
with that pane focused, and `⌃\`` is the key for all of it. Under the cursor a row offers the path the document was sent
from, to copy -- the thing to hand back to the pane that sent it. The panes
keep their socket meanwhile; a frame lands on a pane that is simply not in
the page, so coming back is a redraw and not a reconnect. Any other page --
the inbox, a folder, another desk -- lets the desk go as before.
The list is asked for again when the page hears a
document arrive, get opened, deleted, restored or pinned -- asked for, not
told, since those events reach tabs too and only the window holds the
capability that answers. Forty is the cap; the library has the rest. Past
twelve, a *Find a document* field heads the list: typing narrows it to every
title that has the text, not only the newest six, Enter opens the first,
and Escape empties it. What is typed, the caret and the focus outlive the
rail's redraws, and its keys never reach the panel's shell.

`SNYVI_SESSION` decides which pane a document is attributed to. The hook's
`cwd → session` map (`src/session.rs`) still decides which workflow a
document joins. A pane id is 16 random bytes, so a process that was not
started in the pane cannot claim to be it.

## 5. The prompt

A pane runs the reader's own login shell, so the prompt used to be whatever
their dotfiles drew: a Powerlevel10k rainbow on one machine, a bare `$` on
the next, and on both a blue nobody chose -- ANSI 4, out of a theme's default
config. A desk should look like snyvi wherever it runs, so snyvi brings its
own prompt (`src/prompt.rs`): the folder in the window's accent, the branch
and a `*` beside it in a muted tone, and a chevron that turns red when the
last command failed.

It is a dressing, not a replacement. The shell still starts the reader's way
and their own rc files are sourced first -- `PATH`, aliases, completions --
and only then is the prompt set, last, so it wins. zsh is pointed at a
`ZDOTDIR` of snyvi's whose files source theirs and hand `ZDOTDIR` back, so a
zsh started *inside* the pane is undressed; bash gets an `--rcfile` that does
what a login bash would have done first; fish gets `-C`. A shell snyvi has no
dressing for starts exactly as it did, with its own prompt.

A prompt framework already installed is taken back off rather than raced:
Powerlevel10k has a teardown of its own, and the others are hooks, removed
from the arrays they were put in. The hook snyvi adds keeps itself last, so a
framework that installs on the first prompt still does not get the last word.

The hook also says how the last command ended, first thing, as the standard
command-finished mark `OSC 133;D;<exit>` (1.49). `src/screen.rs` keeps the
code in `cmd_exit` as it keeps the bell, and a pane in the back takes a
failure as needing the reader (§1). It is read, never acted on.

The accent travels with the request that starts the pane -- the page sends
`#rrggbb` as its CSS resolved it -- and is written into the rc files then.
Only `#rrggbb` is accepted, because it is pasted into a file a shell runs.

A running shell cannot be told a new accent, so it is not asked to be. The
pane's status carries the colour it was dressed in, and the page paints that
exact colour as `var(--accent)` rather than as itself, so changing the swatch
re-tints every prompt already on the screen, scrollback included, without a
shell drawing anything again. Anything else that sends that exact colour
re-tints with it, which is the price of the trick.

The chevron is U+F054 from the symbols font snyvi serves, not `❯`: neither
bundled font has `❯`, and the machine's own fonts may not either.

**Nothing in the prompt runs a process.** The branch is read out of
`.git/HEAD` by walking up from the folder in the shell's own builtins, the
way `project::branch` reads it -- a prompt that forks is a prompt that
stutters in a large repository, and only zsh and fish can draw one late
(bash's readline cannot repaint), so async would have meant a fast prompt on
one shell and a slow one on another. What costs -- whether the tree is
modified -- snyvi works out for itself, off the prompt's path, and shows in
the pane's header. That is also how a pane running `cmd.exe`, or a shell
snyvi has no dressing for, still says which branch it is on.

On Windows the shell is whatever `ComSpec` names. PowerShell is dressed with
`-NoExit -Command` sourcing a generated profile; `cmd.exe` has no rc and no
scripting in its prompt, but it reads `PROMPT` from the environment and `$E`
there is an escape, which is all the accent needs.

## 6. The questions the design left open, answered

**Blocked.** A pane is blocked when its program rings for the reader: a BEL,
or an OSC 9 or OSC 777 notification. The block is cleared by the next input
to that pane. Silence is not a signal, because every idle shell would read as
blocked. The page shows a count beside `Desks`, a `!` on the desk and one
amber rule under the pane. There is no modal, and focus is not moved.

**What a program says of itself (1.67.1).** A program can say what it is
doing with `OSC 7501`, the Program Status Protocol other terminals read too:

    printf '\e]7501;state=working:app=deploy\e\\'

`state` is `working`, `done`, `blocked` (shown as "needs you", and a block
like a bell's) or `error`; `idle` and `clear` take the word back. `app` is a
name for the panel's head, kept to 24 plain characters. Nothing else in the
report is read: no progress, no title, no message, and no record with an
`id`. The word is gone when the command finishes (`OSC 133;D`) or the
process ends.

It is text any program can print, a `cat` of a file too, so it is for
drawing and for nothing else. It is kept in `Status::said`, apart from
`Status::agent`, which only an agent's hook sets with the token. A press
typed into a panel, a routine waiting on its panel, a restore after a crash,
a thread that "runs here" and an account switch all read `agent` and
`agent_in` and never `said` (`src/pane.rs`, `say`; a test holds a press to
it). While a hook's agent is in the pane, a printed word is dropped.

**What an agent is doing.** Claude Code says more than a bell can. Its
hooks run `snyvi hook`, and inside a pane that command knows the pane by
`SNYVI_SESSION`. So a prompt or a tool call marks the pane *working*, a
permission prompt marks it *needs you*, and the end of a turn marks it
*done*. The pane's header says so, and the rail marks it with `●`, `!` or `✓`. *Needs you* counts as blocked, so
the `!` and the count beside `Desks` show it too. The state is held in
memory, like the rest of a pane's status, and it goes with the process. The
hook posts it with the token, never starts a daemon, and waits at most half
a second, so Claude is never slowed down. Outside a pane the hook does
nothing new. Any other program still has only the bell.

**Scrollback at the 2 MB cap mid-line.** Whole lines are dropped from the
front. Nothing is cut in the middle, because a half line misrepresents what
was on screen. One line larger than the whole cap is truncated to half the
cap rather than dropped. The daemon keeps up to the cap. The page keeps 6,000
rows and marks lines that went by unsent with `⋯ n lines went by`.

**Image paste.** A PTY cannot take a bitmap, so a pasted image is kept as a
file, `pastes/<hash>.<ext>` beside the store, and the page types its **path**
as the reader's paste. It is not filed as a document: the reader already has
the picture, and the agent takes its own copy when the prompt is sent (Claude
Code keeps it in the session). Like Claude Code's own paste cache, snyvi
clears the folder itself: on start, at most once a day, pictures older than a
week are removed. An agent opens a file with its own tools and has no reason
to be able to fetch from this daemon, so a path is what it can use. **Still
open:** an agent in a sandbox may not be allowed to read that folder.

**Mouse reporting.** The wheel only. In a pane, the mouse is for selection,
and selection is the browser's own, because the screen is DOM text, so clicks
and drags are never reported. A program that asked for the mouse (modes 1000,
1002, 1003) gets the wheel as button 64/65 reports, SGR-encoded when it asked
for that (1006) -- which is how Claude Code, which draws its transcript on the
alternate screen, scrolls it. A program on the alternate screen that did not
ask gets arrow keys per notch, as xterm's alternateScroll sends them. Anywhere
else, and with Shift held, the wheel scrolls the page's scrollback.

**Screen readers.** Each pane body is a labelled region, not a live region.
A region that repaints sixty times a second would be noise if announced.
Scrollback is plain text and can be read on demand.

**OSC 52 clipboard writes are declined.** A process in a pane does not get
to write to the reader's clipboard. Copy is the reader's: releasing a
selection copies it, and so does Ctrl+Shift+C.

**Reserved keys.** `⌃\`` swaps between the desk and the reading view.
`⌃⌥1`–`⌃⌥4` focus a pane by slot, `⌃⌥]` and `⌃⌥[` the next and the
previous. `⌃⌥N` makes a pane, `⌃⌥W` closes the focused one (with Undo in the
rail), `⌃⌥R` stops it or starts it again, and F2 on its row in the rail names
it. `⌃⌥Z` puts the focused pane in Zen
and back, tmux's `prefix z`: it stands in front, with the sidebar and
the rail folded away and its neighbours at its sides (below). The ⤢
at the right of a pane's head and a double-click on the head do the same.
`⌃⌥Enter` goes to the next pane that asks.
Zen is the view's, not the pane's, so `⌃⌥2` in Zen shows pane 2,
and it is kept per desk by the daemon (`desks.full_slot`, sent as `full` on
`POST /api/desks/{id}/layout`), so a desk comes back as it was left. A pane out of sight that is
waiting on the reader shows `!` on its tab. Esc is not a way out: it belongs
to the program in the pane. `⌃⌥⇧` and an arrow move the focused pane to the
position beside it, trading places with the pane there, and a pane's head
dragged onto another pane (or its tab) does the same. The number goes with
the position -- pane 2 is always the one `⌃⌥2` reaches -- and the documents
each pane sent are renumbered with it, in the same transaction
(`POST /api/desks/{id}/move`). A process already running keeps the
`SNYVI_SLOT` it was started with; an environment cannot be changed from
outside. `⌘` combinations go to the platform.
Ctrl+Shift+C and Ctrl+Shift+V are copy and paste, as in a Linux terminal.
Every other key goes to the pane, including the single-letter keys the
reading view uses.

**Zen (2.9).** Three places, however many panes the ring holds. The middle is a
real pane. Each side is a strip: a canvas of only the columns the window has
room for, drawn by `drawRow` from the same cells. Every other pane is an id.

- **The ring** (`zenRing`, `ui/desk/39-zen.js`) is this desk's grid panes, tab by
  tab, or every desk's in reach, in the sidebar's order. Another desk's pane is
  in it only while it runs or asks.
- **Another desk's pane** (`ui/desk/40-peek.js`) is a *peek* at a side, fed by
  `glance`, and a *guest* in the middle while the reader is still turning: a real
  pane, typed into, on a page whose desk is another one. 710 ms after the last
  turn its desk is opened under it (`zenArrive`), and `open` carries the pane
  through (`zenCarry`) rather than making it again. A desk passed by is not
  opened, visited, or resized.
- **Sizes.** A pane passed in a run of turns keeps its size (`zenHolds`). Once the
  ring rests, the middle is measured and its two neighbours are told the same
  size, so the next turn brings one in already drawn at it.
- **Cells are shared.** The same character in the same style is one object on
  every screen (`cellsIn`, `03-screen.js`), so nothing may write into a cell; with
  `snyvi.paintcheck` set they are frozen and a write throws.
- **The reach** is `snyvi.zen.reach` in the page's own storage: `desk`, `org`, `all`.

**The rail's rows since 1.68.** A panel's row gives its width to the name:
the thread's stage is a 16 px mark at the row's end (a diamond, filled while
the work moves, hollow before it starts or while it is parked, a ✓ once
shipped), with the word in its tip, and the context figure is on the row
only from 60% (`CTX_SHOWN`), as `ctx 72%`; under that it is in the row's
tip, "context 15% full". The head counts `2 of 4`. The foot is one line:
`+ New panel`, then a quieter `in the back…`, whose field takes the line
while it is open. Documents is under Panels by default (`layout::RIGHT`; a
stored layout keeps its order), then Notes. (**Next up**, the line of 1.67
over them, went in 1.79.)

**The routes 1.7.1 added**, all behind the capability: `POST
/api/panes/{id}/restore` (Undo a close), `POST /api/panes/{id}/rename`
`{name}` (80 characters; empty gives the head back to the program's title),
and `full` on `POST /api/desks/{id}/layout`. And one behind the token, beside
the hook's: `POST /api/panes/{id}/agent` takes `model` and `ctx: {pct, size,
input}` from `snyvi statusline` for a running pane, and the pane's status
carries them as `model`, `ctx_pct`, `ctx_size`, `ctx_in`. The `name_panel`
MCP tool writes the same name through `POST /api/panes/{id}/name`, behind the
token and a running pane. `show_card` with `kind: "pin"` (`pin_link` through 1.66) pins a link in the rail's
foot through `POST /api/panes/{id}/links` `{label, url}` (the token and a
running pane; http or https, 32 characters of label, six shown, the same url
relabels it, one the reader hid stays hidden), and the reader's ✕ and Undo are
`POST /api/desks/{id}/links/{link}/hide` and `/show`.

## 7. Gaps, stated

- **No reflow on resize.** A line cut short by a narrower pane stays cut.
- **No charset designation or DCS.** The spike saw 0–4 unhandled sequences
  per run. A combining mark joins the cell before it; one with no cell before
  it is dropped.
- **No IME composition.** Keys arrive as `keydown`, so dead keys and input
  methods that compose do not work yet.
- **A pane is sized by the last window to ask**, as in tmux. Two windows on
  one pane at different sizes take turns, which is why an organization has
  one window (2.7): two of snyvi's windows never show one desk.
