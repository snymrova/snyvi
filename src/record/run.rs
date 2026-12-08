//! An organization's state and an agent's run in it (screens 19 and 46):
//! whether the reader opened the organization on this desk, whether its
//! agents are paused, and how many words a panel has read of each feature
//! since its brief.
//!
//! **Pause** is the reader's one stop. While it is on, an agent reads and
//! nothing else: `propose` and `gap::report` refuse with `PAUSED`, and the
//! brief opens with it. No route behind the token reaches `pause`: an agent
//! cannot resume itself.
//!
//! **The budget** is a row's, in the access table: how many words of a
//! feature's records one panel reads in one run. A run starts with the
//! brief. At the budget a read is refused in words that say what to do:
//! stop, say what was left unread, ask. Zero is no limit.

use super::*;

/// What an agent is told while the reader has paused the organization.
pub const PAUSED: &str = "Paused by the owner. Read only.";
/// A feature's budget when its row was never set.
pub const BUDGET: i64 = 6000;
/// The most a row's budget can be set to.
pub const BUDGET_MOST: i64 = 200_000;

/// The reader opened the organization on this desk: from here its panels
/// are offered the tools and handed the brief.
pub fn open(conn: &Connection, desk: i64, now: i64) -> Result<()> {
    // 1.76: opening one taken out of view brings it back.
    conn.execute(
        "INSERT INTO org_state(desk_id, opened_at) VALUES (?1, ?2)
         ON CONFLICT(desk_id) DO UPDATE SET left_at = 0",
        params![desk, now],
    )?;
    Ok(())
}

/// The reader takes the organization out of view (screen 31): its panels
/// lose the tools and the brief. Nothing is deleted; opening it again is
/// how it comes back.
pub fn leave(conn: &Connection, desk: i64, now: i64) -> Result<()> {
    conn.execute(
        "INSERT INTO org_state(desk_id, opened_at, left_at) VALUES (?1, ?2, ?2)
         ON CONFLICT(desk_id) DO UPDATE SET left_at = ?2",
        params![desk, now],
    )?;
    Ok(())
}

/// When it was taken out of view; 0 when it is in view or was never opened.
pub fn left(conn: &Connection, desk: i64) -> Result<i64> {
    Ok(conn
        .query_row(
            "SELECT left_at FROM org_state WHERE desk_id = ?1",
            params![desk],
            |r| r.get(0),
        )
        .optional()?
        .unwrap_or(0))
}

/// Whether a desk has an organization: it was opened, or it holds a record.
pub fn on(conn: &Connection, desk: i64) -> Result<bool> {
    if left(conn, desk)? > 0 {
        return Ok(false);
    }
    Ok(conn.query_row(
        "SELECT EXISTS (SELECT 1 FROM org_state WHERE desk_id = ?1)
             OR EXISTS (SELECT 1 FROM org_records WHERE desk_id = ?1 AND removed_at = 0)",
        params![desk],
        |r| r.get(0),
    )?)
}

/// When the reader paused this desk's agents; 0 when they are not paused.
pub fn paused(conn: &Connection, desk: i64) -> Result<i64> {
    Ok(conn
        .query_row(
            "SELECT paused_at FROM org_state WHERE desk_id = ?1",
            params![desk],
            |r| r.get(0),
        )
        .optional()?
        .unwrap_or(0))
}

/// The reader pauses or resumes. Whether anything changed.
pub fn pause(conn: &Connection, desk: i64, on: bool, now: i64) -> Result<bool> {
    if (paused(conn, desk)? > 0) == on {
        return Ok(false);
    }
    open(conn, desk, now)?;
    conn.execute(
        "UPDATE org_state SET paused_at = ?2 WHERE desk_id = ?1",
        params![desk, if on { now } else { 0 }],
    )?;
    Ok(true)
}

/// How many words of a feature one panel reads in a run.
pub fn budget(conn: &Connection, desk: i64, feature: &str) -> Result<i64> {
    Ok(conn
        .query_row(
            "SELECT budget FROM org_access WHERE desk_id = ?1 AND feature = ?2",
            params![desk, feature],
            |r| r.get(0),
        )
        .optional()?
        .unwrap_or(BUDGET))
}

/// Every feature's budget, in the access table's order.
pub fn budgets(conn: &Connection, desk: i64) -> Result<Vec<(String, i64)>> {
    access::table(conn, desk)?
        .into_iter()
        .map(|r| Ok((r.feature.clone(), budget(conn, desk, &r.feature)?)))
        .collect()
}

/// The reader sets a feature's budget. What it was; `None` when there is no
/// such feature. The row's level stays what it is.
pub fn set_budget(
    conn: &Connection,
    desk: i64,
    feature: &str,
    words: i64,
    now: i64,
) -> Result<Option<i64>> {
    if !access::table(conn, desk)?
        .iter()
        .any(|r| r.feature == feature)
    {
        return Ok(None);
    }
    let was = budget(conn, desk, feature)?;
    let level = access::level(conn, desk, feature)?;
    conn.execute(
        "INSERT INTO org_access(desk_id, feature, level, budget, set_at) VALUES (?1, ?2, ?3, ?4, ?5)
         ON CONFLICT(desk_id, feature) DO UPDATE SET budget = ?4",
        params![desk, feature, level as i64, words.clamp(0, BUDGET_MOST), now],
    )?;
    Ok(Some(was))
}

/// A panel's run starts over: what it read before its brief is not counted.
pub fn start(conn: &Connection, desk: i64, pane: &str) -> Result<()> {
    conn.execute(
        "DELETE FROM org_reads WHERE desk_id = ?1 AND pane = ?2",
        params![desk, pane],
    )?;
    Ok(())
}

/// What one panel has read of one feature in its run.
#[derive(Serialize, Debug, PartialEq)]
pub struct Read {
    pub pane: String,
    pub feature: String,
    pub words: i64,
    pub records: i64,
    pub budget: i64,
    pub since: i64,
}

fn used(conn: &Connection, desk: i64, pane: &str, feature: &str) -> Result<i64> {
    Ok(conn
        .query_row(
            "SELECT words FROM org_reads WHERE desk_id = ?1 AND pane = ?2 AND feature = ?3",
            params![desk, pane, feature],
            |r| r.get(0),
        )
        .optional()?
        .unwrap_or(0))
}

/// Whether a panel may read another record of a feature; a refusal in
/// words when its run is at the budget.
pub fn room(conn: &Connection, desk: i64, pane: &str, feature: &str) -> Result<()> {
    let (most, read) = (
        budget(conn, desk, feature)?,
        used(conn, desk, pane, feature)?,
    );
    if most > 0 && read >= most {
        return refuse(format!(
            "this run has read {read} of the {most} words the user set for {feature}. Stop reading there: say what you left unread, and ask the user if you need more (they set the budget in Access)"
        ));
    }
    Ok(())
}

/// A record was handed over: its words count toward the run. What the run
/// has read of the feature now, and the budget.
pub fn charge(
    conn: &Connection,
    desk: i64,
    pane: &str,
    feature: &str,
    words: i64,
    now: i64,
) -> Result<(i64, i64)> {
    conn.execute(
        "INSERT INTO org_reads(desk_id, pane, feature, words, records, since) VALUES (?1, ?2, ?3, ?4, 1, ?5)
         ON CONFLICT(desk_id, pane, feature) DO UPDATE SET words = words + ?4, records = records + 1",
        params![desk, pane, feature, words, now],
    )?;
    Ok((
        used(conn, desk, pane, feature)?,
        budget(conn, desk, feature)?,
    ))
}

/// What every panel has read on a desk in its run, the latest run first.
pub fn reads(conn: &Connection, desk: i64) -> Result<Vec<Read>> {
    let mut st = conn.prepare(
        "SELECT pane, feature, words, records, since FROM org_reads WHERE desk_id = ?1
         ORDER BY since DESC, feature LIMIT 40",
    )?;
    let rows: Vec<(String, String, i64, i64, i64)> = st
        .query_map(params![desk], |r| {
            Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?))
        })?
        .collect::<rusqlite::Result<_>>()?;
    rows.into_iter()
        .map(|(pane, feature, words, records, since)| {
            Ok(Read {
                budget: budget(conn, desk, &feature)?,
                pane,
                feature,
                words,
                records,
                since,
            })
        })
        .collect()
}
