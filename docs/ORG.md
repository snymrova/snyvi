# The organization: records first

Plan 9a256f6332, release 1 of 6 (1.71.0). The screens are on board `org`
(`design/org/`); this file is what the code holds to.

## What it is

An organization is a desk. What it knows is kept as **records**: one
Markdown file each, under `org/` in the desk's folder.

```
org/
  about.md                  kind: about    feature: about
  people/meera-shah.md      kind: person   feature: people
  knowledge/night-routine.md  kind: page   feature: knowledge
```

A file opens with a short head and is otherwise plain Markdown:

```
---
kind: person
title: Meera Shah
state: member
---
Joined in March. See [[knowledge/night-routine]].
```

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

## An agent's five tools

`org_brief`, `org_find`, `org_read`, `org_changed`, `org_propose`
(`src/mcp/org.rs`), listed in a panel where `SNYVI_ORG` is set. The brief is
about 300 words: About, the levels, counts, what the reader answered since
the agent last asked (told once), and what it was not shown.

## What release 1 does not have

The screens (release 2 on). The brief arriving by itself when a panel
starts, the word budget, gaps, Pause and Undo from the log (release 3).
Work, Conversations and sending (4, 5). Routines as records, skills and
learned rules (6). The page's part is a plain list to check by: `> Organization
records` in the palette, where the daemon was started with `SNYVI_ORG` set
(or `localStorage["snyvi.org"]` is `1`).
