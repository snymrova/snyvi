//! The one access table (screen 4): how far an agent may go, a row per
//! feature. Every read and every write an agent makes of a record passes
//! `level`, and nothing an agent can reach calls `set`: only the reader
//! raises or lowers a row.
//!
//! A row not yet set is `DEFAULT`: read everything, propose everything,
//! write nothing without a yes.

use super::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Level {
    None = 0,
    Read = 1,
    Propose = 2,
    Do = 3,
}

impl Level {
    pub fn name(self) -> &'static str {
        match self {
            Level::None => "none",
            Level::Read => "read",
            Level::Propose => "propose",
            Level::Do => "do",
        }
    }

    pub fn named(s: &str) -> Option<Level> {
        [Level::None, Level::Read, Level::Propose, Level::Do]
            .into_iter()
            .find(|l| l.name() == s)
    }

    fn of(n: i64) -> Level {
        match n {
            0 => Level::None,
            1 => Level::Read,
            3 => Level::Do,
            _ => Level::Propose,
        }
    }
}

pub const DEFAULT: Level = Level::Propose;

/// One row of the table, as the page and the brief read it.
#[derive(Serialize, Debug, PartialEq)]
pub struct Row {
    pub feature: String,
    pub level: Level,
}

fn features() -> Vec<&'static str> {
    let mut out: Vec<&'static str> = Vec::new();
    for k in KINDS {
        if !out.contains(&k.feature) {
            out.push(k.feature);
        }
    }
    // 2.4: every kind of the reader's own is under one row.
    out.push(kind::FEATURE);
    out
}

/// How far an agent may go in one feature of a desk.
pub fn level(conn: &Connection, desk: i64, feature: &str) -> Result<Level> {
    let n: Option<i64> = conn
        .query_row(
            "SELECT level FROM org_access WHERE org_id = ?1 AND feature = ?2",
            params![desk, feature],
            |r| r.get(0),
        )
        .optional()?;
    Ok(n.map_or(DEFAULT, Level::of))
}

/// The whole table, a row per feature there is, set or not.
pub fn table(conn: &Connection, desk: i64) -> Result<Vec<Row>> {
    features()
        .into_iter()
        .map(|f| {
            Ok(Row {
                feature: f.to_string(),
                level: level(conn, desk, f)?,
            })
        })
        .collect()
}

/// The reader sets a row. What it was, for the log; `None` when there is no
/// such feature.
pub fn set(
    conn: &Connection,
    desk: i64,
    feature: &str,
    to: Level,
    now: i64,
) -> Result<Option<Level>> {
    if !features().contains(&feature) {
        return Ok(None);
    }
    let was = level(conn, desk, feature)?;
    conn.execute(
        "INSERT INTO org_access(org_id, feature, level, set_at) VALUES (?1, ?2, ?3, ?4)
         ON CONFLICT(org_id, feature) DO UPDATE SET level = ?3, set_at = ?4",
        params![desk, feature, to as i64, now],
    )?;
    Ok(Some(was))
}
