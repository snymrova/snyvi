//! What changed in a routine, said on its own row (2.6). From 1.66 to 2.5
//! this was News: a list in On you of what agents did unasked. 97 of its 99
//! lines in a month were cards an agent took back (audit d027acc933), so the
//! list went, and what mattered in it is where the reader looks for it: a
//! routine whose words, times or model changed says so under its name for a
//! week, with what changed, and Undo where it can be put back.
//!
//! The rows are the `news` table's, which stays as it was, so an older snyvi
//! still reads it. Nothing is deleted: undone is a stamp.

use anyhow::Result;
use rusqlite::{params, Connection, OptionalExtension};
use serde::Serialize;

/// Migration 40 (1.66): News, and when the reader saw a turn there.
pub const SCHEMA_1_66: &str = "
CREATE TABLE IF NOT EXISTS news (
  id INTEGER PRIMARY KEY,
  desk_id INTEGER NOT NULL REFERENCES desks(id) ON DELETE CASCADE,
  kind TEXT NOT NULL,
  text TEXT NOT NULL,
  detail TEXT NOT NULL DEFAULT '',
  undo TEXT NOT NULL DEFAULT '',
  by TEXT NOT NULL DEFAULT '',
  routine_id INTEGER NOT NULL DEFAULT 0,
  turn_id INTEGER NOT NULL DEFAULT 0,
  created_at INTEGER NOT NULL,
  seen_at INTEGER NOT NULL DEFAULT 0,
  undone_at INTEGER NOT NULL DEFAULT 0
);
CREATE INDEX IF NOT EXISTS news_desk ON news(desk_id, created_at);
ALTER TABLE turns ADD COLUMN seen_at INTEGER NOT NULL DEFAULT 0;";

/// How long a change is said on the row: a week, then it is history.
const SHOWN_S: i64 = 7 * 86_400;
/// The longest detail kept: a diff of a command, cut.
const DETAIL_CHARS: usize = 4_000;

/// The last change to a routine, as its row says it.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Change {
    pub id: i64,
    /// `reworded` (its command's words) or `changed` (its times, its model).
    pub kind: String,
    pub text: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub detail: String,
    pub at: i64,
    /// Whether it can be put back.
    pub undo: bool,
    /// How, as JSON: the server's own, never sent to the page.
    #[serde(skip)]
    pub how: String,
}

/// Keep what changed in a routine.
pub fn say(
    conn: &Connection,
    r: &super::Routine,
    kind: &str,
    text: &str,
    detail: &str,
    undo: &str,
    now: i64,
) -> Result<()> {
    conn.execute(
        "INSERT INTO news(desk_id, kind, text, detail, undo, routine_id, created_at)
         VALUES(?1, ?2, ?3, ?4, ?5, ?6, ?7)",
        params![
            r.desk_id,
            kind,
            crate::thread::line(text, 300),
            cut(detail, DETAIL_CHARS),
            undo,
            r.id,
            now
        ],
    )?;
    Ok(())
}

/// The newest change of the last week, unless it was put back or passed.
pub fn last(conn: &Connection, routine: i64, now: i64) -> Result<Option<Change>> {
    Ok(conn
        .prepare_cached(
            "SELECT id, kind, text, detail, created_at, undo FROM news
             WHERE routine_id = ?1 AND kind IN ('reworded', 'changed') AND created_at >= ?2
               AND undone_at = 0 AND seen_at = 0 ORDER BY id DESC LIMIT 1",
        )?
        .query_row(params![routine, now - SHOWN_S], |r| {
            let how: String = r.get(5)?;
            Ok(Change {
                id: r.get(0)?,
                kind: r.get(1)?,
                text: r.get(2)?,
                detail: r.get(3)?,
                at: r.get(4)?,
                undo: !how.is_empty(),
                how,
            })
        })
        .optional()?)
}

/// The reader read it (OK), or put it back: every change up to now is off
/// the row.
pub fn passed(conn: &Connection, routine: i64, undone: Option<i64>, now: i64) -> Result<bool> {
    if let Some(id) = undone {
        conn.execute(
            "UPDATE news SET undone_at = ?2 WHERE id = ?1 AND undone_at = 0",
            params![id, now],
        )?;
    }
    Ok(conn.execute(
        "UPDATE news SET seen_at = ?2 WHERE routine_id = ?1 AND seen_at = 0",
        params![routine, now],
    )? > 0)
}

fn cut(s: &str, max: usize) -> String {
    if s.len() <= max {
        return s.to_string();
    }
    let mut end = max;
    while !s.is_char_boundary(end) {
        end -= 1;
    }
    format!("{}\n…", &s[..end])
}

/// A short line diff of two texts, `-` and `+` lines only, for a reworded
/// command: what was taken out and what came in, in order, at most `max`
/// lines. Not a minimal diff: a command is a page, and the reader needs to
/// see what moved, not a patch.
pub fn diff(was: &str, now: &str, max: usize) -> String {
    let a: Vec<&str> = was.lines().collect();
    let b: Vec<&str> = now.lines().collect();
    // The common head and tail are left out; what is between is the change.
    let head = a.iter().zip(&b).take_while(|(x, y)| x == y).count();
    let tail = a[head..]
        .iter()
        .rev()
        .zip(b[head..].iter().rev())
        .take_while(|(x, y)| x == y)
        .count();
    let gone = &a[head..a.len() - tail];
    let came = &b[head..b.len() - tail];
    let mut out: Vec<String> = Vec::new();
    for l in gone {
        if !came.contains(l) {
            out.push(format!("- {l}"));
        }
    }
    for l in came {
        if !gone.contains(l) {
            out.push(format!("+ {l}"));
        }
    }
    let more = out.len().saturating_sub(max);
    out.truncate(max);
    if more > 0 {
        out.push(format!("… and {more} more lines"));
    }
    out.join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_diff_says_what_went_and_what_came() {
        let was = "# Pro forum\nRead the group.\nDraft replies.\nQueue them.";
        let now = "# Pro forum\nRead the group.\nDraft replies in Sunny's voice.\nQueue them.";
        assert_eq!(
            diff(was, now, 10),
            "- Draft replies.\n+ Draft replies in Sunny's voice."
        );
        assert_eq!(diff("a", "a", 10), "");
        let long: String = (0..30).map(|i| format!("line {i}\n")).collect();
        let d = diff("", &long, 5);
        assert!(d.ends_with("… and 25 more lines"), "{d}");
    }

    #[test]
    fn a_detail_is_cut_on_a_character() {
        let s = "é".repeat(3000);
        let c = cut(&s, 4001);
        assert!(c.ends_with('…'));
        assert!(c.len() < 4010);
    }
}
