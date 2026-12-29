# Organizations

An organization is a name over some of your desks, the keys those desks
share, and a page that says what it is. Nothing else (2.6, plan
e7ba646c34).

| Part | Where | Who changes it |
|---|---|---|
| its name, and which desks are in it | `orgs`, `org_desks` (`src/org.rs`) | the reader, in the window |
| its keys | the vault, by grant (`src/vault.rs`); values in the keychain | the reader, in its Keys sheet |
| its About | `about.md` in its folder (`src/org/about.rs`) | the reader, in the sheet or an editor |

## The rules

- **Capability only.** Every route is in `src/server/api_orgs.rs` or
  `api_vault.rs`, behind `refuse_desk`. A token makes no organization, moves
  no desk, grants no key and writes no About.
- **Every desk is in one.** A desk nobody placed is in *Personal*, which is
  one like any other once it is named. snyvi never guesses which desks
  belong together.
- **A move says what it hands over**, before the press: which keys the
  desk's agents get and lose, and the About they will read. The desk's own
  files stay where they are.
- **About is a plain file.** A save sends what the reader was shown (`was`);
  a file changed since is not written over, and the sheet says so. A head
  (`---`) from before 2.6 is kept as it was and not shown.
- **A session is told little.** A new session on one of its desks is handed
  the first 120 words of About and where the file is (`about::brief`). It
  has no tool for any of this.
- **Only an empty one can be removed**, closed desks counted, and its folder
  stays on disk.

## What went in 2.6

From 1.71 to 2.5 an organization kept records -- people, knowledge,
conversations, tasks, numbers, dashboards, kinds of its own -- that agents
proposed changes to through thirteen tools. On the maker's own
machine its proposals, batches, gaps and runs were all empty. The code is
gone; the data is not:

- The files stay in the organization's folder, as the Markdown and CSV they
  always were. snyvi does not read them, except `about.md`.
- The tables stay in the database, with their rows (`src/org/past.rs` keeps
  the migrations that made them), and only a reset clears them.
- A routine that was an organization's record is on no list. A desk's own
  routines are as they were.
