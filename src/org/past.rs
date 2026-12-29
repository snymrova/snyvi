//! What an organization kept between 1.71 and 2.5, and no longer does (2.6,
//! plan e7ba646c34): records, proposals, gaps, conversations, figures,
//! batches and runs. An organization is its name, its desks, its keys and
//! its About now (`crate::org`).
//!
//! Nothing was taken away with them. The tables are made here still, since
//! a migration is never rewritten (`store::MIGRATIONS`), their rows stay as
//! they were, and every record is a Markdown file in the organization's
//! folder. No code reads or writes them but a reset (`clear`).

use anyhow::Result;
use rusqlite::Connection;

/// Version 43 of `store::MIGRATIONS`. No table here points at `desks` by a
/// foreign key: a reset empties them by name (`clear`).
pub const SCHEMA_1_71: &str = "
CREATE TABLE org_records (
  id INTEGER PRIMARY KEY,
  desk_id INTEGER NOT NULL,
  key TEXT NOT NULL,
  kind TEXT NOT NULL,
  title TEXT NOT NULL,
  state TEXT NOT NULL DEFAULT '',
  updated_at INTEGER NOT NULL,
  updated_by TEXT NOT NULL DEFAULT '',
  mtime INTEGER NOT NULL DEFAULT 0,
  size INTEGER NOT NULL DEFAULT 0,
  removed_at INTEGER NOT NULL DEFAULT 0,
  UNIQUE(desk_id, key)
);
CREATE INDEX org_records_changed ON org_records(desk_id, updated_at);
CREATE TABLE org_links (
  from_id INTEGER NOT NULL,
  to_key TEXT NOT NULL,
  UNIQUE(from_id, to_key)
);
CREATE VIRTUAL TABLE org_fts USING fts5(title, body, tokenize='unicode61');
CREATE TABLE org_access (
  desk_id INTEGER NOT NULL,
  feature TEXT NOT NULL,
  level INTEGER NOT NULL,
  budget INTEGER NOT NULL DEFAULT 6000,
  set_at INTEGER NOT NULL DEFAULT 0,
  PRIMARY KEY(desk_id, feature)
);
CREATE TABLE org_log (
  id INTEGER PRIMARY KEY,
  desk_id INTEGER NOT NULL,
  at INTEGER NOT NULL,
  who TEXT NOT NULL,
  by TEXT NOT NULL DEFAULT '',
  act TEXT NOT NULL,
  key TEXT NOT NULL DEFAULT '',
  title TEXT NOT NULL DEFAULT '',
  why TEXT NOT NULL DEFAULT '',
  before TEXT,
  after TEXT,
  proposal INTEGER NOT NULL DEFAULT 0
);
CREATE INDEX org_log_desk ON org_log(desk_id, at);
CREATE TABLE org_proposals (
  id INTEGER PRIMARY KEY,
  desk_id INTEGER NOT NULL,
  key TEXT NOT NULL,
  kind TEXT NOT NULL,
  title TEXT NOT NULL,
  state TEXT NOT NULL DEFAULT '',
  body TEXT NOT NULL,
  why TEXT NOT NULL,
  read TEXT NOT NULL DEFAULT '[]',
  by TEXT NOT NULL DEFAULT '',
  pane TEXT NOT NULL DEFAULT '',
  created_at INTEGER NOT NULL,
  answered_at INTEGER NOT NULL DEFAULT 0,
  answer TEXT NOT NULL DEFAULT '',
  said TEXT NOT NULL DEFAULT '',
  told_at INTEGER NOT NULL DEFAULT 0
);
CREATE INDEX org_proposals_desk ON org_proposals(desk_id, answered_at);
";

/// Version 44 (1.72, release 2): the facts a record's head carries besides
/// its kind, title and state, as a JSON list of pairs; how many of its lines
/// are still a guess; and the facts a proposal would set (NULL: as they are).
pub const SCHEMA_1_72: &str = "
ALTER TABLE org_records ADD COLUMN facts TEXT NOT NULL DEFAULT '';
ALTER TABLE org_records ADD COLUMN guesses INTEGER NOT NULL DEFAULT 0;
ALTER TABLE org_proposals ADD COLUMN facts TEXT;
";

/// Version 45 (1.73, release 3, the agent's loop): whether a desk's
/// organization was opened and whether its agents are paused; the questions
/// an agent could not answer (gaps); how many words a panel has read of each
/// feature in its run; a log line that was undone; and whether the reader
/// changed a proposal before saying yes.
pub const SCHEMA_1_73: &str = "
CREATE TABLE org_state (
  desk_id INTEGER PRIMARY KEY,
  opened_at INTEGER NOT NULL DEFAULT 0,
  paused_at INTEGER NOT NULL DEFAULT 0
);
CREATE TABLE org_gaps (
  id INTEGER PRIMARY KEY,
  desk_id INTEGER NOT NULL,
  question TEXT NOT NULL,
  looked TEXT NOT NULL DEFAULT '',
  by TEXT NOT NULL DEFAULT '',
  pane TEXT NOT NULL DEFAULT '',
  created_at INTEGER NOT NULL,
  asked INTEGER NOT NULL DEFAULT 1,
  later_at INTEGER NOT NULL DEFAULT 0,
  answered_at INTEGER NOT NULL DEFAULT 0,
  answer TEXT NOT NULL DEFAULT '',
  key TEXT NOT NULL DEFAULT '',
  told_at INTEGER NOT NULL DEFAULT 0
);
CREATE INDEX org_gaps_desk ON org_gaps(desk_id, answered_at);
CREATE TABLE org_reads (
  desk_id INTEGER NOT NULL,
  pane TEXT NOT NULL,
  feature TEXT NOT NULL,
  words INTEGER NOT NULL DEFAULT 0,
  records INTEGER NOT NULL DEFAULT 0,
  since INTEGER NOT NULL DEFAULT 0,
  PRIMARY KEY(desk_id, pane, feature)
);
ALTER TABLE org_log ADD COLUMN undone_at INTEGER NOT NULL DEFAULT 0;
ALTER TABLE org_proposals ADD COLUMN changed INTEGER NOT NULL DEFAULT 0;
";

/// Version 46 (1.75, release 5, conversations and sending): how far a reply
/// may go through each service, with the limits of "on its own"
///. The services and the conversations themselves are
/// records, so they need no table.
pub const SCHEMA_1_75: &str = "
CREATE TABLE org_out (
  desk_id INTEGER NOT NULL,
  service TEXT NOT NULL,
  level INTEGER NOT NULL DEFAULT 1,
  per_day INTEGER NOT NULL DEFAULT 20,
  from_hour INTEGER NOT NULL DEFAULT 8,
  to_hour INTEGER NOT NULL DEFAULT 21,
  back_after INTEGER NOT NULL DEFAULT 1,
  until INTEGER NOT NULL DEFAULT 0,
  regrets INTEGER NOT NULL DEFAULT 0,
  set_at INTEGER NOT NULL DEFAULT 0,
  PRIMARY KEY(desk_id, service)
);
";

/// Version 47 (1.76, release 6, routines, skills and rules): when a routine
/// is next due and how each run went, how often a skill
/// was loaded, the handbook lines proposed from the reader's corrections
/// , and an organization taken out of view. The routines,
/// skills and reviews themselves are records.
pub const SCHEMA_1_76: &str = "
CREATE TABLE org_next (
  desk_id INTEGER NOT NULL,
  key TEXT NOT NULL,
  next_at INTEGER NOT NULL DEFAULT 0,
  asked_at INTEGER NOT NULL DEFAULT 0,
  PRIMARY KEY(desk_id, key)
);
CREATE TABLE org_runs (
  id INTEGER PRIMARY KEY,
  desk_id INTEGER NOT NULL,
  key TEXT NOT NULL,
  due_at INTEGER NOT NULL DEFAULT 0,
  started_at INTEGER NOT NULL,
  ended_at INTEGER NOT NULL DEFAULT 0,
  state TEXT NOT NULL DEFAULT '',
  line TEXT NOT NULL DEFAULT '',
  by TEXT NOT NULL DEFAULT '',
  pane TEXT NOT NULL DEFAULT ''
);
CREATE INDEX org_runs_desk ON org_runs(desk_id, key, started_at);
CREATE TABLE org_used (
  desk_id INTEGER NOT NULL,
  key TEXT NOT NULL,
  n INTEGER NOT NULL DEFAULT 0,
  last_at INTEGER NOT NULL DEFAULT 0,
  PRIMARY KEY(desk_id, key)
);
CREATE TABLE org_rules (
  id INTEGER PRIMARY KEY,
  desk_id INTEGER NOT NULL,
  line TEXT NOT NULL,
  from_keys TEXT NOT NULL DEFAULT '[]',
  why TEXT NOT NULL DEFAULT '',
  by TEXT NOT NULL DEFAULT '',
  proposal INTEGER NOT NULL DEFAULT 0,
  created_at INTEGER NOT NULL
);
CREATE INDEX org_rules_desk ON org_rules(desk_id);
ALTER TABLE org_state ADD COLUMN left_at INTEGER NOT NULL DEFAULT 0;
";

/// Version 49 of `store::MIGRATIONS`.
pub const SCHEMA_1_78: &str = "
CREATE TABLE org_fields (
  org_id INTEGER NOT NULL,
  key TEXT NOT NULL,
  field TEXT NOT NULL,
  value TEXT NOT NULL DEFAULT '',
  by TEXT NOT NULL DEFAULT '',
  source TEXT NOT NULL DEFAULT '',
  at INTEGER NOT NULL DEFAULT 0,
  confirmed INTEGER NOT NULL DEFAULT 0,
  PRIMARY KEY(org_id, key, field)
);
ALTER TABLE org_proposals ADD COLUMN field TEXT NOT NULL DEFAULT '';
ALTER TABLE org_proposals ADD COLUMN source TEXT NOT NULL DEFAULT '';
ALTER TABLE org_gaps ADD COLUMN about TEXT NOT NULL DEFAULT '';
ALTER TABLE org_gaps ADD COLUMN field TEXT NOT NULL DEFAULT '';
";

/// Version 50 of `store::MIGRATIONS`.
pub const SCHEMA_1_78_NUMBERS: &str = "
CREATE TABLE org_values (
  org_id INTEGER NOT NULL,
  key TEXT NOT NULL,
  date TEXT NOT NULL,
  value REAL NOT NULL,
  source TEXT NOT NULL DEFAULT '',
  at INTEGER NOT NULL DEFAULT 0,
  PRIMARY KEY(org_id, key, date)
);
CREATE TABLE org_value_files (
  org_id INTEGER NOT NULL,
  key TEXT NOT NULL,
  mtime INTEGER NOT NULL DEFAULT 0,
  size INTEGER NOT NULL DEFAULT 0,
  PRIMARY KEY(org_id, key)
);
CREATE TABLE org_crossings (
  id INTEGER PRIMARY KEY,
  org_id INTEGER NOT NULL,
  key TEXT NOT NULL,
  watch TEXT NOT NULL,
  line TEXT NOT NULL DEFAULT '',
  at INTEGER NOT NULL,
  cleared_at INTEGER NOT NULL DEFAULT 0
);
CREATE INDEX org_crossings_open ON org_crossings(org_id, key, watch, cleared_at);
CREATE TABLE org_scripts (
  org_id INTEGER NOT NULL,
  key TEXT NOT NULL,
  path TEXT NOT NULL DEFAULT '',
  hash TEXT NOT NULL DEFAULT '',
  allowed_at INTEGER NOT NULL DEFAULT 0,
  seen_hash TEXT NOT NULL DEFAULT '',
  PRIMARY KEY(org_id, key)
);
";

/// Version 52 of `store::MIGRATIONS`.
pub const SCHEMA_2_4: &str = "
CREATE TABLE org_batches (
  id INTEGER PRIMARY KEY,
  org_id INTEGER NOT NULL,
  title TEXT NOT NULL,
  kind TEXT NOT NULL DEFAULT '',
  source TEXT NOT NULL DEFAULT '',
  matched TEXT NOT NULL DEFAULT '',
  why TEXT NOT NULL,
  by TEXT NOT NULL DEFAULT '',
  pane TEXT NOT NULL DEFAULT '',
  created_at INTEGER NOT NULL,
  sampled_at INTEGER NOT NULL DEFAULT 0,
  answered_at INTEGER NOT NULL DEFAULT 0,
  answer TEXT NOT NULL DEFAULT '',
  said TEXT NOT NULL DEFAULT '',
  told_at INTEGER NOT NULL DEFAULT 0,
  log_id INTEGER NOT NULL DEFAULT 0
);
CREATE INDEX org_batches_org ON org_batches(org_id, answered_at);
CREATE TABLE org_batch_rows (
  batch_id INTEGER NOT NULL,
  n INTEGER NOT NULL,
  row TEXT NOT NULL DEFAULT '',
  kind TEXT NOT NULL DEFAULT '',
  key TEXT NOT NULL DEFAULT '',
  title TEXT NOT NULL DEFAULT '',
  state TEXT NOT NULL DEFAULT '',
  body TEXT NOT NULL DEFAULT '',
  facts TEXT,
  unreadable TEXT NOT NULL DEFAULT '',
  written_at INTEGER NOT NULL DEFAULT 0,
  before TEXT,
  after TEXT,
  PRIMARY KEY(batch_id, n)
);
";

/// Every row of them, gone: a reset's part. The files stay where they are.
pub fn clear(conn: &Connection) -> Result<()> {
    conn.execute_batch(
        "DELETE FROM org_fts; DELETE FROM org_links; DELETE FROM org_records; DELETE FROM org_access;
         DELETE FROM org_log; DELETE FROM org_proposals; DELETE FROM org_state; DELETE FROM org_gaps;
         DELETE FROM org_reads; DELETE FROM org_out; DELETE FROM org_next; DELETE FROM org_runs;
         DELETE FROM org_used; DELETE FROM org_rules; DELETE FROM org_fields;
         DELETE FROM org_values; DELETE FROM org_value_files; DELETE FROM org_crossings; DELETE FROM org_scripts;
         DELETE FROM org_batch_rows; DELETE FROM org_batches;",
    )?;
    Ok(())
}
