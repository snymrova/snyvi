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
    /// `wrote`, `proposed`, `accepted`, `declined`, `level`, `pasted`, and
    /// since 1.73 `gap`, `refused`, `undid`, `paused`, `resumed`.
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
        "INSERT INTO org_log(org_id, at, who, by, act, key, title, why, before, after, proposal)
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
    /// 1.73: the feature its record is in, for a list that filters by one.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub feature: String,
    /// The reader took it back.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub undone: bool,
    /// It can be taken back: a write or a level, not yet undone.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub can_undo: bool,
}

/// The newest lines of a desk's log.
pub fn recent(conn: &Connection, desk: i64, limit: usize) -> Result<Vec<Line>> {
    lines(conn, desk, "", limit)
}

/// What happened to one record, newest first: its history.
pub fn of(conn: &Connection, desk: i64, key: &str, limit: usize) -> Result<Vec<Line>> {
    lines(conn, desk, key, limit)
}

fn lines(conn: &Connection, desk: i64, key: &str, limit: usize) -> Result<Vec<Line>> {
    let mut st = conn.prepare(
        "SELECT id, at, who, by, act, key, title, why, before IS NOT NULL, after IS NOT NULL, undone_at > 0 FROM org_log
         WHERE org_id = ?1 AND (?3 = '' OR key = ?3) ORDER BY id DESC LIMIT ?2",
    )?;
    let rows = st.query_map(params![desk, limit as i64, key], |r| {
        let (act, key): (String, String) = (r.get(4)?, r.get(5)?);
        let (wrote, undone): (bool, bool) = (r.get(9)?, r.get(10)?);
        Ok(Line {
            id: r.get(0)?,
            at: r.get(1)?,
            who: r.get(2)?,
            by: r.get(3)?,
            title: r.get(6)?,
            why: r.get(7)?,
            changed: r.get(8)?,
            feature: parse_key(&key).map_or("", |(k, _)| k.feature).to_string(),
            undone,
            can_undo: !undone
                && (act == "level"
                    || act == "batch"
                    || (wrote && (act == "wrote" || act == "accepted" || act == "closed"))),
            act,
            key,
        })
    })?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

/// The last seven days in five figures (screen 12's top row).
#[derive(Serialize, Debug, Default, PartialEq)]
pub struct Week {
    /// Records an agent's words changed: written at Do, or by a yes.
    pub by_agents: i64,
    /// Proposals the reader answered, and how many they used as written.
    pub answered: i64,
    pub unchanged: i64,
    /// Changes the reader took back.
    pub undone: i64,
    /// Questions agents could not answer.
    pub gaps: i64,
}

pub fn week(conn: &Connection, desk: i64, now: i64) -> Result<Week> {
    let since = now - 7 * 86_400;
    let n =
        |sql: &str| -> Result<i64> { Ok(conn.query_row(sql, params![desk, since], |r| r.get(0))?) };
    Ok(Week {
        by_agents: n("SELECT COUNT(*) FROM org_log WHERE org_id = ?1 AND at > ?2
                      AND ((who = 'agent' AND act = 'wrote') OR act = 'accepted')")?,
        answered: n(
            "SELECT COUNT(*) FROM org_proposals WHERE org_id = ?1 AND answered_at > ?2
                     AND answer IN ('yes', 'no')",
        )?,
        unchanged: n(
            "SELECT COUNT(*) FROM org_proposals WHERE org_id = ?1 AND answered_at > ?2
                      AND answer = 'yes' AND changed = 0",
        )?,
        undone: n(
            "SELECT COUNT(*) FROM org_log WHERE org_id = ?1 AND undone_at > 0 AND undone_at > ?2",
        )?,
        gaps: n("SELECT COUNT(*) FROM org_gaps WHERE org_id = ?1 AND created_at > ?2")?,
    })
}
