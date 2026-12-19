//! The sidebars as sections the reader arranges (`/sidebars`).
//!
//! **The layout** is one for every page: which sections each side has, in
//! which order, and which are hidden. The sides are fixed -- the left is
//! global and the right is the desk on the page -- so a section never
//! changes side (`Layout::normalize`). The reader's folds are not here:
//! they are the page's, per reader (`snyvi.fold`).
//!
//! This was `widget.rs` until 1.79, when widgets went in favour of the
//! organization's dashboards. Their tables stay, as nothing is deleted:
//! `SCHEMA` still makes them, and the migrations that grew them keep their
//! constants here, for `store::MIGRATIONS`. Only `ui_layout` and the
//! gallery's `gallery_items` are read now.

use anyhow::Result;
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};

#[cfg(test)]
mod tests;

pub const SCHEMA: &str = r#"
CREATE TABLE IF NOT EXISTS ui_layout (
  id INTEGER PRIMARY KEY CHECK (id = 1),
  json TEXT NOT NULL,
  updated_at INTEGER NOT NULL
);
CREATE TABLE IF NOT EXISTS widget_prefs (
  name TEXT PRIMARY KEY,
  hidden INTEGER NOT NULL DEFAULT 0,
  settings TEXT NOT NULL DEFAULT '{}',
  trusted_hash TEXT NOT NULL DEFAULT '',
  rerun_edits INTEGER NOT NULL DEFAULT 0,
  updated_at INTEGER NOT NULL
);
CREATE TABLE IF NOT EXISTS widget_bodies (
  desk_id INTEGER NOT NULL,
  name TEXT NOT NULL,
  source TEXT NOT NULL,
  body_md TEXT NOT NULL,
  body_html TEXT NOT NULL,
  tone TEXT NOT NULL DEFAULT 'none',
  count TEXT NOT NULL DEFAULT '',
  lines INTEGER NOT NULL DEFAULT 3,
  stale_after INTEGER NOT NULL DEFAULT 1800,
  writer TEXT NOT NULL DEFAULT '',
  pane TEXT NOT NULL DEFAULT '',
  error TEXT NOT NULL DEFAULT '',
  updated_at INTEGER NOT NULL,
  PRIMARY KEY (desk_id, name)
);
CREATE TABLE IF NOT EXISTS widget_asks (
  desk_id INTEGER NOT NULL,
  name TEXT NOT NULL,
  answer TEXT NOT NULL DEFAULT '',
  pane TEXT NOT NULL DEFAULT '',
  writer TEXT NOT NULL DEFAULT '',
  body TEXT NOT NULL DEFAULT '',
  until INTEGER NOT NULL DEFAULT 0,
  until_pane TEXT NOT NULL DEFAULT '',
  updated_at INTEGER NOT NULL,
  PRIMARY KEY (desk_id, name)
);
-- A gallery's outputs (`gallery`): every one kept, its file in data/gallery.
CREATE TABLE IF NOT EXISTS gallery_items (
  id INTEGER PRIMARY KEY,
  desk_id INTEGER NOT NULL,
  name TEXT NOT NULL,
  job TEXT NOT NULL DEFAULT '',
  file TEXT NOT NULL DEFAULT '',
  kind TEXT NOT NULL DEFAULT '',
  source TEXT NOT NULL DEFAULT '',
  caption TEXT NOT NULL DEFAULT '',
  model TEXT NOT NULL DEFAULT '',
  prompt TEXT NOT NULL DEFAULT '',
  cost_micros INTEGER NOT NULL DEFAULT 0,
  poster TEXT NOT NULL DEFAULT '',
  failed TEXT NOT NULL DEFAULT '',
  width INTEGER NOT NULL DEFAULT 0,
  height INTEGER NOT NULL DEFAULT 0,
  pane TEXT NOT NULL DEFAULT '',
  writer TEXT NOT NULL DEFAULT '',
  made_at INTEGER NOT NULL,
  updated_at INTEGER NOT NULL
);
CREATE INDEX IF NOT EXISTS gallery_items_box ON gallery_items(desk_id, name, id);
"#;

/// 1.30: the desks a widget file is on (ids, comma-separated; none is every
/// desk), and until when it is on: a time (0 is until the reader turns it
/// off) or a panel's life. Version 16 of `store::MIGRATIONS`, never in
/// `SCHEMA`.
pub const PREFS_COLUMNS_1_30: [&str; 3] = [
    "ALTER TABLE widget_prefs ADD COLUMN desks TEXT NOT NULL DEFAULT ''",
    "ALTER TABLE widget_prefs ADD COLUMN until INTEGER NOT NULL DEFAULT 0",
    "ALTER TABLE widget_prefs ADD COLUMN until_pane TEXT NOT NULL DEFAULT ''",
];

/// 1.31: a widget file's own title for its seat's head, which the name only
/// stands in for (#112). Version 17 of `store::MIGRATIONS`, never in
/// `SCHEMA`.
pub const TITLE_COLUMN_1_31: &str =
    "ALTER TABLE widget_bodies ADD COLUMN title TEXT NOT NULL DEFAULT ''";

/// 1.32: a widget file's owner, the desk it belongs to (0: shared, or
/// global). `widget_prefs` is keyed by owner and name, which SQLite cannot
/// change in place, so it is built again. A widget on exactly one desk is
/// marked to be that desk's -- its owner the desk's id, negative -- and
/// `adopt` moves its folder at the next start, once. A seat says whose it
/// is. Version 18 of `store::MIGRATIONS`, never in `SCHEMA`.
pub const OWNER_1_32: [&str; 5] = [
    "CREATE TABLE widget_prefs_1_32 (
       owner INTEGER NOT NULL DEFAULT 0,
       name TEXT NOT NULL,
       hidden INTEGER NOT NULL DEFAULT 0,
       settings TEXT NOT NULL DEFAULT '{}',
       trusted_hash TEXT NOT NULL DEFAULT '',
       rerun_edits INTEGER NOT NULL DEFAULT 0,
       updated_at INTEGER NOT NULL,
       desks TEXT NOT NULL DEFAULT '',
       until INTEGER NOT NULL DEFAULT 0,
       until_pane TEXT NOT NULL DEFAULT '',
       PRIMARY KEY (owner, name)
     )",
    "INSERT INTO widget_prefs_1_32 (owner, name, hidden, settings, trusted_hash, rerun_edits, updated_at, desks, until, until_pane)
     SELECT CASE WHEN desks GLOB '[0-9]*' AND desks NOT GLOB '*[^0-9]*' THEN -CAST(desks AS INTEGER) ELSE 0 END,
            name, hidden, settings, trusted_hash, rerun_edits, updated_at, desks, until, until_pane
     FROM widget_prefs",
    "DROP TABLE widget_prefs",
    "ALTER TABLE widget_prefs_1_32 RENAME TO widget_prefs",
    "ALTER TABLE widget_bodies ADD COLUMN owner INTEGER NOT NULL DEFAULT 0",
];

/// 1.46: which pane proposed a widget file, for `read_widgets`. Version 26
/// of `store::MIGRATIONS`.
pub const PROPOSED_BY_1_46: &str =
    "ALTER TABLE widget_prefs ADD COLUMN proposed_by TEXT NOT NULL DEFAULT ''";

// --- the layout -----------------------------------------------------------

/// The left's sections, in the order a new reader has them: today's.
/// Folders was one until 1.56 -- a folder opens through its desk now
/// (#214) -- and the global widgets' slot, `widgets`, until 1.79: a stored
/// layout that names either, shown or hidden, loses it here (`order` drops
/// an id it does not know).
pub const LEFT: [&str; 2] = ["inbox", "desks"];
/// The right's, on a desk. Your turn was `turn`, fixed first, until 1.32:
/// it waits in the desk's corner now. The desk's widgets' slot was
/// `widgets` until 1.79. A stored layout that names either loses it here.
/// 1.56 put the notes before the documents (the builder's audit, B6); since
/// 1.68 the documents are under the panels that sent them, then the notes,
/// then Points: a reader who arranged the rail keeps theirs. The desk's
/// Gallery is no section the reader moves: it sits under them, when the
/// desk has one.
pub const RIGHT: [&str; 4] = ["panels", "docs", "notes", "points"];

/// Which sections each side has, in order, and which of them are hidden. A
/// section's id is unique across both sides.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Layout {
    #[serde(default)]
    pub left: Vec<String>,
    #[serde(default)]
    pub right: Vec<String>,
    #[serde(default)]
    pub hidden: Vec<String>,
}

impl Default for Layout {
    fn default() -> Layout {
        Layout {
            left: LEFT.iter().map(|s| s.to_string()).collect(),
            right: RIGHT.iter().map(|s| s.to_string()).collect(),
            hidden: Vec::new(),
        }
    }
}

/// `ids` in the reader's order: unknown ones and repeats dropped, and each
/// known one that is missing put back where it is by default -- after the
/// last section that comes before it there, or first -- so a section added
/// in a later version arrives in its place and nothing the reader moved
/// moves.
fn order(ids: &[String], known: &[&str]) -> Vec<String> {
    let mut out: Vec<String> = Vec::with_capacity(known.len());
    for id in ids {
        if known.contains(&id.as_str()) && !out.contains(id) {
            out.push(id.clone());
        }
    }
    for (i, k) in known.iter().enumerate() {
        if out.iter().any(|x| x == k) {
            continue;
        }
        let at = known[..i]
            .iter()
            .rev()
            .find_map(|before| out.iter().position(|x| x == before))
            .map_or(0, |p| p + 1);
        out.insert(at, k.to_string());
    }
    out
}

impl Layout {
    /// The layout as it may be stored and drawn: every known section on its
    /// own side exactly once, and hidden only what is one. Whatever a page sends goes through this first.
    pub fn normalize(&self) -> Layout {
        let left = order(&self.left, &LEFT);
        let right = order(&self.right, &RIGHT);
        // A side's slot was hidden by its side's name (`left:widgets`)
        // until 1.79: no section is named so now, and it goes with the rest.
        let can_hide = |h: &str| -> bool { LEFT.contains(&h) || RIGHT.contains(&h) };
        let mut hidden: Vec<String> = Vec::new();
        for h in &self.hidden {
            if can_hide(h) && !hidden.contains(h) {
                hidden.push(h.clone());
            }
        }
        Layout {
            left,
            right,
            hidden,
        }
    }
}

/// The stored layout, or the default when there is none or it does not read.
pub fn layout(conn: &Connection) -> Result<Layout> {
    let json: Option<String> = conn
        .query_row("SELECT json FROM ui_layout WHERE id = 1", [], |r| r.get(0))
        .optional()?;
    Ok(json
        .and_then(|j| serde_json::from_str::<Layout>(&j).ok())
        .unwrap_or_default()
        .normalize())
}

/// Keep `l`, normalized, and give back what was kept.
pub fn set_layout(conn: &Connection, l: &Layout, now: i64) -> Result<Layout> {
    let l = l.normalize();
    conn.execute(
        "INSERT INTO ui_layout (id, json, updated_at) VALUES (1, ?1, ?2)
         ON CONFLICT(id) DO UPDATE SET json = excluded.json, updated_at = excluded.updated_at",
        params![serde_json::to_string(&l)?, now],
    )?;
    Ok(l)
}
