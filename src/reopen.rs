//! A reopen becomes a rule (1.48): two lines reopened on one desk within a
//! week, and snyvi suggests one line of its own, "Before ticking: ...".
//!
//! Home's week was here too, a box on Sunday evening, until 2.6 (plan
//! e7ba646c34). Its row in `home_state` stays, and is read nowhere.

use anyhow::Result;
use rusqlite::{params, Connection, OptionalExtension};

/// 1.48's state for Home's week, one row: the Sunday it was put away for
/// (Not this week, or filed), off for good, and the ship line it filed, which
/// the brief says on that desk. With it the desks' week for the reopen rule
/// (`crate::reopen`). Version 29 of `store::MIGRATIONS`.
pub const COLUMNS_1_48: &str = "CREATE TABLE IF NOT EXISTS home_state (
  id INTEGER PRIMARY KEY CHECK (id = 1),
  week_skip INTEGER NOT NULL DEFAULT 0,
  week_off INTEGER NOT NULL DEFAULT 0,
  week_note INTEGER NOT NULL DEFAULT 0
);
INSERT OR IGNORE INTO home_state(id) VALUES(1);
ALTER TABLE desks ADD COLUMN rule_asked_at INTEGER NOT NULL DEFAULT 0;";

/// Words too common to be what two reopened lines share.
const PLAIN: [&str; 24] = [
    "still", "that", "this", "with", "when", "doesnt", "does", "dont", "there", "they", "from",
    "have", "just", "into", "only", "then", "than", "work", "works", "working", "broken", "again",
    "after", "should",
];

/// Two lines reopened on one desk within a week: snyvi suggests one line of
/// its own, "Before ticking: ...", with the word both reasons share -- once
/// per desk per week, and only a suggestion the reader keeps or not. Called
/// on the reopen; the id written, if one was.
pub fn reopen_rule(conn: &mut Connection, desk_id: i64, now: i64) -> Result<Option<i64>> {
    let asked: i64 = conn
        .query_row(
            "SELECT rule_asked_at FROM desks WHERE id = ?1 AND closed_at = 0",
            params![desk_id],
            |r| r.get(0),
        )
        .optional()?
        .unwrap_or(now);
    if asked > now - 7 * 86_400 {
        return Ok(None);
    }
    let reopened: Vec<(i64, String)> = conn
        .prepare(
            "SELECT id, reply FROM desk_notes WHERE desk_id = ?1 AND stage = 'reopened' AND stage_at >= ?2
               AND removed_at = 0 AND done_at = 0 ORDER BY stage_at DESC LIMIT 2",
        )?
        .query_map(params![desk_id, now - 7 * 86_400], |r| Ok((r.get(0)?, r.get(1)?)))?
        .collect::<rusqlite::Result<_>>()?;
    if reopened.len() < 2 {
        return Ok(None);
    }
    let words = |s: &str| -> Vec<String> {
        s.split(|c: char| !c.is_alphanumeric())
            .map(str::to_lowercase)
            .filter(|w| w.chars().count() >= 4 && !PLAIN.contains(&w.as_str()))
            .collect()
    };
    let b = words(&reopened[1].1);
    let shared = words(&reopened[0].1).into_iter().find(|w| b.contains(w));
    let text = match shared {
        Some(w) => format!(
            "Before ticking: check {w} (#{} and #{} came back for it)",
            reopened[1].0, reopened[0].0
        ),
        None => format!(
            "Before ticking: try it as #{} and #{} were reopened",
            reopened[1].0, reopened[0].0
        ),
    };
    conn.execute(
        "UPDATE desks SET rule_asked_at = ?2 WHERE id = ?1",
        params![desk_id, now],
    )?;
    Ok(
        match crate::desk::suggest_note(conn, desk_id, &text, "snyvi", now)? {
            crate::desk::Suggested::Note(n) => Some(n.id),
            _ => None,
        },
    )
}

#[cfg(test)]
mod tests;
