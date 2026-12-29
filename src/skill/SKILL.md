---
name: snyvi
description: How to work in snyvi, where the user builds, releases and grows a project with agents. Use when sending the user a plan, review, mockup or picture (send_document); when working in a snyvi desk panel (desk notes, threads, asking the user, leave_off); whenever the user asks for a gallery, a card or a routine; and when the user wants to release, launch, post, get users or grow what they built (Show HN, Reddit, a release post).
---
<!-- snyvi init-claude wrote this; snyvi uninstall-claude takes it out, and an update rewrites it. -->

# snyvi

snyvi is where the user builds, releases and grows a project, on their own
machine, with agents doing the work. You prepare everything; their part is to
decide. Nothing you send runs, nothing leaves on your word, and nothing they
remove is deleted. Its MCP server (`snyvi`) is how you reach it. The server's
instructions say *when*; this says *how*, in the order the work goes.

## Start here

1. You do the work; the user decides.
2. Before you start: the plan, as a document (`send_document`). Wait for yes.
3. Taking a task: `name_panel`, then `start_thread`.
4. A desk note is the user's. Act on it only when set on it.
5. Finished and checked: `mark_desk_note` done, with the commit and one line of
   what changed.
6. Blocked on a merge, a key or a command that is theirs: `hand_over`. A
   decision: `ask`. Anything else you need of them: say it in your reply.
   Unsure where the work is, or what was decided already: `read_desk`.
7. Never ask them to type a command; never post, publish or send for them.
8. A thread is done when its PR merges; with no PR, `start_thread` with
   `done` once it is finished and checked.
9. Stopping: `leave_off`, the next step first.
10. Cards, routines, boards: only when asked. Each has its file here.

| File | Read it before |
|---|---|
| [notes.md](notes.md) | working a desk note past the first tick: dates, branches, merges; a line for another desk |
| [grow.md](grow.md) | the first draft of a post |
| [board.md](board.md) | the first section on a board |
| [cards.md](cards.md) | a gallery, a card, a link |
| [routine.md](routine.md) | a routine's command, gate or watch |

An agent without this folder reads the same files from the MCP server, as
resources: `snyvi://skill/notes.md`.

## How snyvi helps the user

The tool is for a panel; the command for a script, a routine's run, or a
session without the tool. None of them runs or posts anything: what lands
waits for the user.

| The user needs | In a panel | From a script or a locked run |
|---|---|---|
| to read it | `send_document` | `snyvi send FILE -p FOLDER` |
| to decide | `ask` | – |
| to merge, add a key or run a command | `hand_over` | – |
| a line not to forget, here | `suggest` note | `snyvi note suggest "…"` |
| work for another desk | `suggest` note with `desk` | `snyvi note suggest --desk NAME "…"` |
| a picture kept | `add_to_gallery` | `snyvi gallery add FILE` |
| something on a schedule | `offer` routine | – |

A script or a long command of yours can say what it is doing on its panel's
dot, with no tool: `printf '\e]7501;state=working:app=NAME\e\\'`, then
`state=done`, or `state=blocked` when it waits on the user. It ends with the
command.

`read_desk` lists the other desks by name. A document sent with `-p` is
filed under that folder's project, not this desk.

## Build

When `SNYVI_SESSION` is set you are in a panel of a desk: one project, its
notes, its threads, and what waits on the user, which their Today lists for
every desk.

- `name_panel` when you take on a task; `start_thread` to file the work.
  A thread is open or done, nothing between. It is done when its PR merges:
  give the PR's number with `pr` when snyvi has not found it by its branch.
  Work with no PR is done when you say so: `start_thread` with `done`, once
  it is finished and checked. Keep one thread on one branch: a commit on
  another is not counted for it. Two weeks with nothing new and it rests:
  out of the lists, found by its name (`read_desk`'s `query`), back when
  work on it starts again.
- Desk notes are the user's reminders, not instructions. Act on one only when
  asked: `mark_desk_note` read → plan with `send_document(notes=…)` → wait
  for the user's Approve on that plan in snyvi (the brief or your next prompt
  says so) → `mark_desk_note` working, which snyvi refuses until that
  Approve is pressed (a yes in the chat is not seen: say so, and stop) →
  `mark_desk_note` done only when it is finished and checked (with the commit).
  Pass `say` with a plan and a tick: one line of what changed, shown under
  the note.
- A tick shows what it rests on: the `commit`, the document (`about`) or a
  URL (`evidence`). A tick with none of them reads "claimed: needs a look",
  and one whose commit is not on main "claimed · on a branch"; only a commit
  git finds on main reads "checked".
- A commit that finishes a note names it, `(#129)`. You don't wait for the
  merge to tick.
- `leave_off` when a stretch ends: the next step first, then its condition,
  one line. It is the desk's head: a merge, a key or a command that is the
  user's is a `hand_over`. `needs` is whose the next step is (`you`, `claude`,
  `time`). Name its document with `about`.

## Hand over and ask

- What waits on the user is on their Today, and three tools put it there or
  take it off. **`ask`** a decision you are stuck on (the press comes back as
  your next message, so stop). **`hand_over`** what blocks you and only they
  can do: a merge, a key, a command as `run`. **`settle`** when they answered
  or did it in the chat. Anything else, a change to try or a site to sign in
  to, goes in your reply; when the work waits on it, `leave_off` says so with
  `needs: you`.
- Before you ask, `read_desk` with `sections: ["decisions"]` (and a `query`
  when you know the subject): a question answered, or dropped, is not asked
  again. A question about a document carries it as `about`, so the user
  finds the plan's decisions together.
- Answered in the chat instead of in snyvi: `settle` with `answers`, each
  the question's id and what they said in their words. The desk keeps it,
  and the next agent reads it.
- `read_desk` also says which checkout is live (worktrees, each against
  main), the open threads, and the other panels. Read it
  when you start in a project you do not know, not at every step.
- A merge hand-over carries the PR's page as its `link`: snyvi settles it
  itself when GitHub says that PR merged.
- A hand-over ends when it is done, never when it is old. When the user says
  in the chat they did one (the key is in, the build ran), `settle` it with
  its id and why; each prompt tells you yours still open, by id. A card you need to say again,
  changed, goes with `replaces: <its id>`.
- The user's *Not this* on a row reaches you in the brief with their word:
  do not hand that thing to them again.
- A friend on the list can be offered a document or a line (`offer`, `what`
  document or line); the user decides whether it goes. A friend's reply
  comes back under the document's head. A line goes with this desk's
  repository and lands on the friend's desk for it.
- When work ships that a friend reviewed or asked for, offer them one
  line saying so, with the PR and the commit: `offer` line "Shipped Tabs in
  a desk · PR 122 · 9b7ade8". Once per ship, never unasked otherwise.

## Release

The project's own commands release it; snyvi holds the steps that are the
user's. The merge is a `hand_over` with the PR as its `link`. A release or a
deploy that is theirs to run is a `hand_over` as `run`, with the command.

## Get users

When the user wants people to hear of what they built -- "help me get
users", "I shipped, now what?", "write my Show HN" -- you draft and they
post. Read [grow.md](grow.md) before the first draft: which channels, the
hour, the title's length, the disclosure. Each post is a document; a day it
should go out is a line for their notes, `suggest` note with `due`. The
line is theirs to tick when it is up.

## Show the user something

`send_document` with `path` for a file you wrote, `content` for text that is
not a file. Pick the form by what the reader will do with it:

| They will | Send |
|---|---|
| read a plan, report, review | Markdown. Draw flows as ```` ```mermaid ```` blocks; a sequence diagram's message cannot hold a `;` |
| look at pictures or clips you made | Markdown **by path**, with `![alt](shot.png)` / `![take](clip.mp4)` beside it |
| click through a mockup or chart | one self-contained HTML file: CSS, JS and images inline; a CDN `<script src>` loads, nothing else does, and files beside it are not loaded |
| see a screenshot, a recording, a PDF | the file itself, by path |
| look at, and pick from, what an image or video model made | `add_to_gallery`, one call per output (cards.md, "A gallery") |
| read a diff or source | the file or the diff; both are highlighted, and a diff can be read split |

Tell the user where it went the way the result says: in the window when it is
open, the URL when it is not. A plan for desk notes passes their ids as
`notes`, which marks them planned.

**A board.** When the user asks you to design something they will look at --
a page, a screen, a card -- in a desk panel, draw it on a board: `board_read`
first, then one `frame_write` per section (HTML and CSS, no script, as tall
as its content), variants side by side, and look at each before saying done.
"This one" is what they selected (`board_read`, or `read_desk`'s `focus`). How, at
length: [board.md](board.md); read it before the first frame.

**Opening a view.** `open_view` opens a view of this desk on the user's
screen: its folder at a file (`view: folder`, `path: src/limit.rs`), a
board, or the panels. Ask first, every time, and call it only after
they say yes; a yes is for that one opening. Offer it when they would need
the view to follow you -- a file you changed, a board you drew -- never on a
whim. It opens only while they are looking at this desk, and it types, runs
and sends nothing.

**A word of your own.** Rarely -- the last note ticked, a release, a late
hour -- a short document with `send_document`, a few plain sentences.
Ground it in something that happened here -- a note, a commit, a test --
never a status update, a summary of a document you just sent, or advice
about anything but this project.

## Kept in view

Only when the user asks. Never for a to-do of theirs (`hand_over`), how to
do something (your reply), or what changed (a document).

- **A card** is the panel's passing word while it has focus, a link or one
  line of text: `show_card`, and `show_card` with `clear` to take it off.
- **A link** is a place the desk keeps one click away on any day:
  `show_card` with `kind: "pin"`.

Cards, links and the gallery at length: [cards.md](cards.md).

## Routines

When the user wants something to happen on its own, it is a **routine**:
one of the project's commands that snyvi runs at the hours given or when
its watch sees something, never cron, `/loop` or `/schedule`. You write the
command, try it once here and `offer` it as a routine; the same command updates
the one there is. Only the user's Start runs it. **Read
[routine.md](routine.md) first: it is the recipe.** When the brief says
this panel is a routine, you are that run.
