//! The log (screen 12): who changed what, why, and what it said before.
//!
//! One line a change, written in the same lock as the change. A record's
//! file holds only what it says now; what it said is here, whole, which is
//! what an Undo will write back. Nothing removes a line.

use super::*;

/// One thing that happened, as it is written down.
#[derive(Debug, Default)]
pub struct Entry<'a> {
    pub desk: i64,
    /// `you`, `agent`, or `file` for an edit made outside snyvi.
    pub who: &'a str,
    /// An agent's name, when `who` is one.
    pub by: &'a str,
    /// `wrote`, `proposed`, `accepted`, `declined`, `level`.
    pub act: &'a str,
    pub key: &'a str,
    pub title: &'a str,
    pub why: &'a str,
    pub before: Option<&'a str>,
    pub after: Option<&'a str>,
    /// The proposal this came of, or 0.
    pub proposal: i64,
}

pub fn add(conn: &Connection, e: &Entry<'_>, now: i64) -> Result<i64> {
    conn.execute(
        "INSERT INTO org_log(desk_id, at, who, by, act, key, title, why, before, after, proposal)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
        params![
            e.desk, now, e.who, e.by, e.act, e.key, e.title, e.why, e.before, e.after, e.proposal
        ],
    )?;
    Ok(conn.last_insert_rowid())
}

/// A line of the log as a list shows it: not the two texts, only whether
/// there was a before, which is whether it was a change or a new record.
#[derive(Serialize, Debug, PartialEq)]
pub struct Line {
    pub id: i64,
    pub at: i64,
    pub who: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub by: String,
    pub act: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub key: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub title: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub why: String,
    pub changed: bool,
}

/// The newest lines of a desk's log.
pub fn recent(conn: &Connection, desk: i64, limit: usize) -> Result<Vec<Line>> {
    let mut st = conn.prepare(
        "SELECT id, at, who, by, act, key, title, why, before IS NOT NULL FROM org_log
         WHERE desk_id = ?1 ORDER BY id DESC LIMIT ?2",
    )?;
    let rows = st.query_map(params![desk, limit as i64], |r| {
        Ok(Line {
            id: r.get(0)?,
            at: r.get(1)?,
            who: r.get(2)?,
            by: r.get(3)?,
            act: r.get(4)?,
            key: r.get(5)?,
            title: r.get(6)?,
            why: r.get(7)?,
            changed: r.get(8)?,
        })
    })?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}
