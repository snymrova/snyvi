# The organization: records first

Plan 9a256f6332. Release 1 (1.71.0) is the records and the door; release 2
(1.72.0) is the shell, setup and Know; release 3 (1.73.0) is the agent's
loop: proposals and gaps opened, Access, Pause, the Log with Undo, the
brief by itself and its budget; release 4 (1.74.0) is Do: Work, Notes,
Documents and Agents. The screens are on board `org`
(`design/org/`); this file is what the code holds to.

## What it is

An organization is a desk. What it knows is kept as **records**: one
Markdown file each, under `org/` in the desk's folder.

```
org/
  about.md                      kind: about     feature: about
  handbook.md                   kind: handbook  feature: knowledge
  people/meera-shah.md          kind: person    feature: people
  knowledge/night-routine.md    kind: page      feature: knowledge
  pastes/20261205-110233.md     kind: paste     feature: conversations
  goals/ten-new-shops.md        kind: goal      feature: work
  work/call-the-warm-leads.md   kind: task      feature: work
```

A file opens with a short head and is otherwise plain Markdown:

```
---
kind: person
title: Meera Shah
state: member
Plan: Group, since March
Dog: Kulfi, indie, 2 years
---
Joined in March. See [[knowledge/night-routine]].
Asked twice about Pro. [guess]
```

What the head says besides `kind`, `title` and `state` is the record's
**facts**, shown on top of its page. A write that names no facts keeps the
ones there; a write that names some sets them whole. A line that ends in
`[guess]` is one an agent worked out and was not told: the page tints it
until the reader says it is right, which takes the mark off.

A record's **key** is its path under `org/` without `.md`. `[[key]]` in a
body is a link, read both ways.

## The rules

- **The files are the truth.** SQLite holds an index (`org_records`), search
  text (`org_fts`) and links (`org_links`). `record::reindex` rebuilds a row
  from its file, never the other way. A file edited by hand is the record; a
  file taken away is off the list and back when the file is.
- **One door.** Every write is `record::write`, called from the reader's own
  save and from `record::propose`. Nothing else writes under `org/`.
- **The access table decides.** A row per feature: `none`, `read`, `propose`
  or `do`. Unset is `propose`. An agent's read is refused below `read`; its
  change is refused below `propose`, waits for the reader's yes at `propose`,
  and is written at `do`, up to 20 an hour on a desk. Only the reader sets a
  row: no route behind the token reaches `access::set`.
- **A record changes; its history does not.** Every write adds a line to
  `org_log` with what the file said before and after.
- **A key is never a caller's path.** `parse_key` takes a kind's folder and
  a slug this code could have cut; anything else is not a key.
- **A feature not shown is said to be not shown.** An agent's answer lists
  the features left out, so a draft written without one can say so.

- **A paste is the reader's.** What they paste on Today is kept whole under
  when it came (`record::paste`), and no agent's proposal writes one. A
  brief names the pastes no proposal has read; what came of one is found by
  what proposals said they read (`propose::came_of`). A change written at
  once, at `do`, leaves a row beside the proposals that waited, so what an
  agent read stays findable either way.

- **No record, no answer.** An agent that finds no record files the
  question as a gap (`gap::report`) and stops. The same question again is
  counted on the open gap. The reader answers once: their words become a
  Knowledge page (never over a page that is there), or a handbook line that
  keeps these theirs. The next brief tells the agent, once.
- **Pause is the reader's one stop.** While `org_state.paused_at` is set,
  `propose` and `gap::report` refuse with "Paused by the owner. Read only."
  and the brief opens with it. Reads go on. What was turned away is a line
  of the log. No route behind the token pauses or resumes.
- **Undo is a new line, never a line removed.** `undo::undo` writes the
  file back to what a line's `before` holds and marks the line undone. A
  record the line made is put away under `org/.away/`, off the list and
  kept. Only while the file still says what the line wrote; after that the
  reader edits. A level the reader set is put back the same way.
- **A run has a budget.** A row of the access table also holds how many
  words of the feature one panel reads in one run (6000 unless set; 0 is no
  limit). A run starts with the brief. `org_read` counts, says where the
  run stands, and at the budget refuses in words: stop, say what was left
  unread, ask. Only the reader sets a budget.
- **One place words an agent's answer.** `record::say` writes what every
  tool prints. The reader's "You · Agent" switch asks for the same text by
  the same functions (`api_org_agent::org_seen_text`), marks nothing told
  and charges no run.
- **What a row earned is counted, not judged.** A yes the reader changed
  first ("Change it") is a changed proposal. Access shows, per feature and
  for 30 days, proposals used unchanged of those answered, changes written
  at Do, and how many of those were undone.

- **A task has one holder, and done is the reader's.** A task's facts say
  who holds it (`Holder`, and for an agent the `Panel` it works in); its
  body says what done means, a checkbox a line, with proof after ` :: `.
  `task::act` is an agent's: take (refused while another panel that is
  still there holds it), check a line, done (every line met, and it goes
  to the reader as `to check`), hand back with why. `task::mine` is the
  reader's: accept (logged with the lines not met), take over, give up,
  send back with a word. Work at propose or above, and not while paused.
  Each is a write through the door, with its line in the log.

## Where an organization is on

The palette offers `> Organization` on any desk. The first time the reader
opens it there, the desk has an organization (`run::open`), and so does a
desk that holds a record. From then a panel started on that desk is
offered the `org_` tools (`tools/list` asks the daemon, `org/on`) and is
handed the organization's brief after the desk's at SessionStart. A desk
whose organization was never opened is told nothing of any of it.
Since 1.77 an organization is above desks (`src/org.rs`, `orgs` and
`org_desks`): every desk is in one, the records folder is the
organization's own (`<data>/orgs/<id>/`; one carried over from 1.76 keeps
`<desk>/org`), and every `org_*` table is keyed by the organization. A
panel is offered the `org_` tools when its desk is in a named organization;
Personal, until it is named, has Today only. `SNYVI_ORG` is gone. A
database a 1.77 daemon has opened cannot be read by a 1.76 binary.

Work may name a desk (`src/record/route.rs`): the fact `Desk` on a task, a
routine or a conversation, set by the reader (`POST
/api/desks/{id}/org/for`). An agent on another open desk of the
organization is not handed it and may not take it; a reply whose Send was
pressed goes to any desk after 15 minutes. A name no open desk has holds
nothing. Work's Notes are every desk's, each tagged with its desk.

## The screens (release 2)

`ui/org.js`, a lazy chunk the palette fetches for `> Organization`, drawn
over the page: a left side (Know, Do, Run), Today with its paste box and
three shelves, About, People, Knowledge with the handbook, a record's page
and what a paste became. `ui/org-setup.js` is Setup: the six steps as a
form, or as an interview. Rows of the left side whose screens are later
releases say so and do nothing; "Agents" closes the organization and the
desk is there.

snyvi starts no agent and types into no panel. The interview and the
filing of a paste are an agent's, in a panel the reader opened: the page
gives the sentence to say and shows what was written (the skill's `org.md`
is the recipe). The page hears `org` on the events stream and reads again.

## The screens (release 3)

`ui/org-loop.js`, fetched as the shell opens. A proposal opened (16):
before and after side by side, why, what it read, what a yes does; Yes,
Change it, Say what is wrong, No. A gap being answered (17). Access (4): a
level and a budget per feature, beside what the row earned. The Log (12):
the week in four figures, filters, Undo on a line. Pause (19): a quiet
control in Today's head, and while paused a banner with what was turned
away. The box (24): Ctrl K finds records by their words; for an answer in
words it gives the sentence to say in a panel. "You · Agent" (30, 46): the
switch at the foot of the left side turns the screen into the text an
agent is handed for it, with the brief's words counted by part and what
each panel has read in its run.

Open gaps are Today's "Handed back" shelf: a gap is an agent stopping and
saying why.

## The screens (release 4)

`ui/org-do.js`, fetched as the shell opens. Work (8): goals, and under
each its tasks with who holds them and the first done-means line; a task
an agent proposed waits there for a yes. A task opened (23): its lines
with proof, what was handed back, and the reader's four presses. Notes
(41) is a tab inside Work: the desk's own notes, by the desk's routes, with
Task to file one as a task. Documents (40): the desk's documents, read in
place, and Approve where one is a plan.

Agents (29, 38) is the desk itself. The shell shrinks to its left side
over the page's sidebar, and the page's right rail folds to a 38px edge
(`enter` sets `--side-c` and `--rail-w` on the root; `leave` puts back
what was there). Notes and Documents peek from the edge over the panels
(42 to 44), and a document a panel sends rises as a card for a few
seconds. Nothing that comes and goes there moves a panel.

Today's shelves carry Work too: a task an agent says is finished waits
for the reader's check, and one handed back sits with the gaps.

## Conversations and sending (release 5)

snyvi sends nothing and calls nothing outside. Both stay true: what goes
out is sent by an agent in a panel, with its own tool, and only the words
the reader pressed Send on.

A **conversation** is a record (`conversations/<when>-<who>.md`, kind
`message`, `src/record/talk.rs`): the message quoted as it came, the reply
under `## Reply`, and what the draft was written from under `## It read`.
The reader pastes one in, or an agent brings it in. Its state is where the
reply stands:

| State | Means | Who moves it on |
|---|---|---|
| new | no draft yet, or sent back with a line | an agent drafts |
| drafted | a reply waits for the reader | the reader presses Send, changes it, or sends it back |
| gap | drafted on a question no record answers; cannot be sent | the reader answers the gap or changes the reply |
| handed back | the agent left it to the reader, with why | the reader |
| waiting | Send was pressed; no agent has picked it up | an agent (`org_send next`); the reader may take it back |
| sending | an agent has it | that agent: sent, or failed with why |
| sent / send failed | it went, with a receipt, or it did not, with the reason | a failure is the reader's to press again |
| answered / no reply | the reader sent it by hand, or it needs none | the reader may open it again |

A draft is locked from the press until it has gone or is taken back, so
what goes out is what was read. A press nobody picked up within a day is
not sent: the conversation goes back to drafted and Today asks again.
While paused, what waits is held.

A **service** is a record too (`services/telegram.md`, kind `service`,
feature `integrations`, `src/record/out.rs`): what an agent brings in
through it, what it may send, the *name* of its key, and when it last
worked. An agent may propose one ("asked for"); the reader types the key's
value on the service's sheet, which goes to the desk's key store by the
desk's own route and into no record. An agent then tests it with its own
tool and reports (`org_send test`); a service that is asked for or not
working brings in and sends nothing.

A service that sends has a row in `org_out` (migration 46), set only by
the reader: **nothing**, **when I ask** (the default: the press on Send),
or **on its own** with limits (a day's count, hours, a week's trial, and
how many "this should not have gone" send it back to asking). On its own,
a draft goes out without a press only when the daemon can see all of it:
the sender is in People, a Knowledge page was read, no gap, no guess,
inside the hours and the count. Everything else waits as before.

`ui/org-talk.js`, fetched as the shell opens. Conversations (9, 21): the
list with a paste box and ticks to send several, and beside it the open
one with where its reply stands. Integrations (11) and a service's sheet
(25). In Access, "What leaves the organization" with the sheet for "on its
own" (26), and Replay (27): the last ten answered proposals of a feature
beside what Do would have written. Replay only reads.

## Routines, skills and rules (release 6)

A routine and a skill are records (`routines/…`, `skills/…`, feature
`routines`, `src/record/routine.rs`). A routine is a job with a time: its
steps, how far it goes, what done means and what it tells the reader are
the file's words, and its `When` is one of `every N min` (5 to 720),
`daily HH:MM`, `weekdays HH:MM`, `weekly <day> HH:MM`, `monthly <1-28>
HH:MM`, `on message`, or nothing for by hand. Its state is `off`, `on` or
`paused`.

From 2.5 snyvi starts what is due, on the one clock a desk's own routines
run on (`src/routine/org.rs`, `src/server/script_run.rs`,
`src/server/routine_run.rs`). Every half minute each routine record is
mirrored onto a row of `routines` (`org_id`, `kind` `record` or `script`,
`cmd` the record's key): the desk it runs on (its `Desk` fact, else the
organization's first open desk), whether it is on, and since when it is
due, which is still the record's own answer (`record::routine::standing`).
The row is written from the record and never the other way. When it rings,
a record with steps gets a session in a panel of that desk, started with
snyvi's own sentence around the record's key and nothing else of the
record; the run is written for that panel (`record::routine::begin`), so
its `org_routine start` is handed the steps and `org_routine done` is its
report, which the reader sees on Today under Watched, on the routine's
page and on the desk's rail. A record that names a `Script` is run by
snyvi with no session. One routine runs at a time on a desk, the account's
limit holds a start until the window opens, and a time that could not
start runs once, late, and says so: nothing queues. Paused agents start
nothing. An agent starts none itself; the reader's "Run now" makes one
due. An agent may pause a routine with why.

Until 2.5 snyvi started no agent: a routine that was due was named in
every panel's brief (DUE NOW) and the first agent to ask took it, and
scripts had a clock of their own.

Two things are still the organization's own and not the desk engine's:
the forms of `When` (`every N min` and `on message` have no desk
equivalent, so the record stays the reader of its own time), and
`org_runs`, which the agent's start and done, the first-run rule and
Today read; a script's run is kept on its row too.

Only the reader switches one on. An agent's proposal of a routine or a
skill waits for a yes at any level, Do included; a new one is written
`off`, and a change keeps the state it had.

A skill is one page of steps and checks with the sentence that says when
it loads (`Loads when`). That sentence is all the brief carries; the page
is read with `org_read`, and each read is counted (`org_used`).

A rule comes from corrections (`src/record/review.rs`). A correction is a
reply the reader changed before it went out, in the last 30 days, that no
rule has named. `org_review rule` with two or more of them proposes one
handbook line; it always waits, and the replies it named are never
offered again, which is how "Not a rule" is remembered. The reader may
reword the line on the way in; Undo takes it out of the handbook.

The weekly review is a record of kind `review` that only the daemon's
door writes: `org_review week` hands an agent the week's figures, counted
by snyvi, and `org_review write` keeps what went well and wrong beside
them. A review changes nothing: what should follow is a proposal that
names the review in `read`.

`ui/org-run.js`: Routines and Skills (39, 45), a correction becomes a rule
(47), the weekly review (18), Settings (31) with "Remove from view" (the
folder stays, opening Organization on the desk brings it back), Features
(14, the five later ones drawn as later). All organizations (15) left in
2.2: the Nav's switcher is the list.

## Kinds of the business's own, and a sheet brought in (2.4)

Until 2.4 every kind was in `record::KINDS`. A kind the business names
itself is one file, `collections/<name>.md` (`src/record/kind.rs`): the name
is the file's, its records are in the folder of that name
(`orders/christmas-box.md`), its fields are the lines `fields::parse` reads
(which now stop at the first `## `), and under `## Stages` its stages, a
line each; `- Confirmed: you` is a stage only the reader moves a record
into. A record's stage is its `state`. All of these kinds are under one row
of the access table, `records`.

The crate takes a kind as `&'static Kind`, so a name first seen is kept for
the life of the daemon (`kind::intern`, at most 256). The names are
process-wide; whether an organization has a kind is its file's to say
(`kind::has`), asked at every `write`. `reindex` reads the folder's
`collections/` first, so a file dropped in by hand is a kind at the next
look. The tool's own process (`snyvi mcp`) knows none of this: `org_propose`
sends a `key` as it is and the daemon reads it.

`propose` holds an agent to the stages (`kind::gate`): a state that is no
stage is refused with the ones there are, a new record starts at the first,
and a move into a stage of the reader's waits whatever the table says. A
change to a kind's own file always waits. `org_set` with the field Stage
moves a record (`kind::move_to`): a stage of the agent's is written and
logged as `set`; one of the reader's becomes a proposal.

A **batch** (`src/record/batch.rs`, tables `org_batches` and
`org_batch_rows`, migration 52) is many records under one yes: `org_propose`
with `rows`. It always waits. The reader's first yes writes what it defines
(kinds, routines, a dashboard) and ten records; their second writes the
rest. Each field a row sets is noted in `org_fields` as from
`<file> row N`. A row sent as `unreadable` becomes a gap at the end, twenty
at most and one more for the remainder. The batch is one `batch` line of
the Log; its Undo (`batch::undo`) puts back or puts away every record that
still says what the batch wrote, and counts the ones changed since. snyvi
opens no file: the agent read the sheet.

A routine's steps may end `(lookup)`, `(rule)` or `(your yes)`
(`routine::MARKS`); the start text says what each means. Its fact `Needs`
names the kinds and fields the steps read (`routine::missing`), and it
cannot be switched on while one is missing or while a line of it is still
a `[guess]`. What a panel proposes while it holds a routine's first run
(no run of it ever ended `done`) waits for the reader (`routine::first_run`).

The page: `ui/org-kind.js` (lazy): the Records tab (table, board), Settings
› Kinds, the stage row above a record, and a batch's card on Today.
`GET …/org` carries `kinds` and `batches`; `POST …/org/batches/{id}` takes
`say`: `sample`, `rest` or `no`.

## Fields (1.78)

A kind has fields: the facts every record of it should carry (`src/record/fields.rs`).
The list is a record, `collections/<kind>.md`, one line each (`- Renewal:
date, decided`); with no file the defaults in code stand. A field is
**observed** (what happened; an agent's `org_set` writes it at once, logged
as `set`, undoable) or **decided** (the business's choice; `org_set` leaves
a one-field proposal, and its yes moves that field alone on the record as
it is then). Each value's source is a row in `org_fields`, believed only
while its value matches the file. A desk has a record, `desks/<slug>.md`;
snyvi fills only its Repo, from the checkout's git config, and agents fill
the rest (Last release included). A gap may name a `key` and a `field`: the
field shows "asked" until the reader sets it. The reader sets or confirms a
field at `POST /api/desks/{id}/org/field`.

Keys are the organization's from 1.78 (`src/org/keys.rs`): at daemon start
each desk's own key is copied to its organization, read back, then moved.
One that differs from the organization's stays on its desk, wins there, and
has "Use for all" in the desk's Keys sheet (`/keys/{name}/share`).

## Numbers (1.78)

A figure is a record, `numbers/<slug>.md` (kind `number`, feature
`numbers`), with fields Unit, Goal, Plan (a plan figure's key), Source,
Watch and Pin. Its values are `numbers/<slug>.csv`, `date,value,source,at`,
only ever added to: the newest line of a date wins, and an undo is a line
`date,,undo,at` (`src/record/number.rs`). One door, `number::measure`,
appends, refreshes `org_values` from the file, logs one `measured` line,
fills the Progress of any goal whose Measure names the figure, and checks
its watches. Its ways in: `snyvi measure <name> <value> [--date] [--source]`
or `--csv` (token, `POST /api/org/measure`, the figure made if new), and an
agent's `org_set numbers/<slug> Value 1234 [on 2026-12-12]` (at propose or
above, 60 an hour). Undo of a `measured` line appends undo lines, refused
once the date was measured again.

A watch (`src/record/watch.rs`) is `below goal`, `behind plan`, `falls 20%`,
`stale 36h`; a dashboard's funnel may carry `watch: weakest`. A crossing is
a row in `org_crossings`, one line under Watched once per crossing, cleared
when it holds no more; the brief's NUMBERS block carries at most two from
the last 14 days, and tells the agent to answer with a proposed task.

A dashboard is a record, `dashboards/<name>.md`: prose with ```panel blocks
(`src/record/dashboard.rs`). A panel's first line is its kind and what it
names (`tile`, `line`, `bars`, `funnel`, `table`, `text`), then `title`,
`plan`, `events`, `days`, `by`, `how`, `watch`. A name that is no figure
draws the panel as waiting; so does a figure with no value.

A collector is an org routine with fact `Script` (a full path) in place of
steps (`src/record/script.rs`, `src/server/script_run.rs`). snyvi runs it at
its When, with no agent, on the routine gate's ground: a cleared
environment, only the org keys whose names appear in the script or the
files beside it, `SNYVI_STATE`, `SNYVI_ORG`, `SNYVI_ROUTINE`, its own
process group, 5 minutes, 4 KB of output read. It runs only as the reader
allowed it (blake3 of the file, `act: allow`); a changed or missing file is
held once and waits. Its last line is the run's line under Watched; three
failures in a row go to Handed back.

The page: Organization → Numbers (`ui/org-num.js`, lazy): every figure, and
each dashboard as a tab; every number is a button that says its source and
age. Pinned figures are a row of fixed height on Today, there only when one
is pinned; a new value counts up once and its line draws its last point,
both still under `prefers-reduced-motion`. `GET /api/desks/{id}/org/numbers`
(capability) serves it.

## The tabs put right (2.2)

One shape for every tab (`ui/app/02a-nav.js`, `ui/app/11-orgs.js`,
`ui/org.js draw`):

- **Width.** Today keeps its reading column. Every other tab uses the
  Stage, to 1,088 px (`.td-org.wide`), so a table and a two-pane view fit.
- **The Head.** The organization's name opens About (`?v=about`, no tab
  lit). A tab counts what waits on its own page (`counts()` in `org.js`,
  handed to the Nav as `state.orgN`): Today has no count, the Nav's On you
  is that. After the tabs stand Find (`/`) and the agent's view of the
  screen that is open. The tabs scroll inside the Head where they do not fit.
- **Addresses.** A record's is `?v=<tab>&k=<key>`, a proposal's `k=p:<id>`,
  a gap's `k=g:<id>`. A reload lands on it, and Back is the list it was
  opened from.
- **What waits opens over the page.** A proposal, a gap and a paste draw
  into Peep (`kind: "node"`), over the tab they were pressed on (`S.under`),
  and closing is that tab again. The weekly review is a page of its own.
- **Settings is one row**: Routines, Integrations, Keys, Access, Log, Folder
  and review, Features, Setup. Documents is a part of Work.
- **A body is drawn by the daemon** as a document is (`org_record` returns
  `html`, from `render.rs` and its sanitizer; `api_org::linked` makes
  `[[key]]` a link the page turns into a button, `dress` in `org.js`). The
  page's own five-mark reader stays for text that is not a record's body.
- **A proposed dashboard is checked and drawn.** `dashboard::unfit` refuses
  one with a panel kind there is not, or a figure that is neither there nor
  waiting, and says the six kinds. The proposal's screen draws it under
  "As it would be drawn" (`/numbers?proposal=<id>`).
- **The brief** names what can be built (BUILD, where Numbers, Knowledge or
  Routines is at propose), counts in words that agree, and lists four skills
  and how to find the rest.
- **About** keeps its body's headings. The fields What we do, Customers and
  Tone, which said the same thing twice, are no longer defaults, and a list
  seeded with one loses the line unless a value was set (`fields::retire`).

## An agent's twelve tools

`org_brief`, `org_find`, `org_read`, `org_changed`, `org_propose`, `org_set`, `org_gap`,
`org_task`, `org_reply`, `org_send`, `org_routine`, `org_review` (`src/mcp/org.rs`). The brief is a few hundred words: About, the handbook's
first lines, the levels, counts, what the reader answered since the agent
last asked (told once), what waits on them, and what it was not shown.
`org_find` with a `kind` and no words is that kind's index.

## What is not here yet

A merge of two people as one proposal, "what you said before" on a gap and the drafts
that wait on one, cost in the Log, an agent lowering its own level, and an
answer in words from the box without a panel: snyvi starts no agent.
Opening on Today in place of the desk. From release 4: "this agent" beside
a panel (what it holds, read and cost), an answer to a document by the
line, a document's versions side by side, and Undo of everything a task
changed. From release 5: a thread of several messages as one conversation, a
post as something to send, and Replay of replies as a table. From release
6: a timer that starts an agent for a due routine when no panel is open
(a routine waits for the next agent that reads its brief), a skill as a
folder with files beside it, a routine's first run after a change coming
as proposals, "this rule would have changed 3 of 21" and how often a rule
was followed, an agent asking for a higher level or for a feature to be
switched on, the five later features (Offers, Content, Calendar, Money,
Numbers), and labels, language, money and a spending cap in Settings.
