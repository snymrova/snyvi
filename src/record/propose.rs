//! An agent's change to a record (screen 16): proposed, and written when
//! the access table or the reader says so.
//!
//! `propose` is the only way an agent's words become a record. It asks the
//! table first. Below Propose it is refused. At Propose the change waits,
//! whole, for the reader's yes (`answer`). At Do it is written at once, and
//! logged the same way, up to `DO_PER_HOUR`: past that an agent's writes
//! wait like any proposal, so one bad run cannot rewrite the books.
//!
//! An agent is told what became of its proposals once, in its next brief
//! (`tell`).

use super::*;

/// How many proposals wait on one desk before an agent is told to stop.
pub const WAITING_PER_DESK: i64 = 50;
/// How many records an agent's Do writes on one desk in an hour.
pub const DO_PER_HOUR: i64 = 20;
/// How long a reason is, at most.
pub const WHY_CHARS: usize = 300;
/// How many keys a proposal names as read.
const READ_KEYS: usize = 30;

/// A change that waits for the reader.
#[derive(Serialize, Debug, PartialEq)]
pub struct Proposal {
    pub id: i64,
    pub key: String,
    pub kind: String,
    pub title: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub state: String,
    pub body: String,
    pub why: String,
    /// The keys the agent says it read to write this.
    pub read: Vec<String>,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub by: String,
    pub created_at: i64,
    /// Whether there is no such record yet.
    pub new: bool,
}

/// What came of a `propose`.
#[derive(Debug)]
pub enum Outcome {
    /// It waits for the reader, under this id.
    Waiting(i64),
    /// The table said Do: it is written.
    Written(Record),
}

/// Who proposes, and why.
#[derive(Debug, Default)]
pub struct Asker<'a> {
    pub why: &'a str,
    pub read: &'a [String],
    pub by: &'a str,
    pub pane: &'a str,
}

pub fn propose(
    conn: &Connection,
    root: &str,
    desk: i64,
    d: &Draft,
    from: &Asker<'_>,
    now: i64,
) -> Result<Outcome> {
    let (k, key, title, state, body) = settle(d)?;
    let why = one_line(from.why, WHY_CHARS);
    if why.is_empty() {
        return refuse("a proposal needs `why`: one line the user reads before saying yes");
    }
    let may = access::level(conn, desk, k.feature)?;
    if may < access::Level::Propose {
        return refuse(format!(
            "the access table has {} at \"{}\" for agents, so this cannot be proposed; only the user changes a level",
            k.feature,
            may.name()
        ));
    }
    if may == access::Level::Do {
        let wrote: i64 = conn.query_row(
            "SELECT COUNT(*) FROM org_log WHERE desk_id = ?1 AND who = 'agent' AND act = 'wrote' AND at > ?2",
            params![desk, now - 3600],
            |r| r.get(0),
        )?;
        if wrote < DO_PER_HOUR {
            let fixed = Draft {
                kind: k.name.to_string(),
                slug: key.rsplit('/').next().unwrap_or("").to_string(),
                title,
                state,
                body,
            };
            let w = write(conn, root, desk, &fixed, from.by, now)?;
            log::add(
                conn,
                &log::Entry {
                    desk,
                    who: "agent",
                    by: from.by,
                    act: "wrote",
                    key: &w.record.key,
                    title: &w.record.title,
                    why: &why,
                    before: w.before.as_deref(),
                    after: Some(&w.after),
                    proposal: 0,
                },
                now,
            )?;
            return Ok(Outcome::Written(w.record));
        }
    }
    let waiting: i64 = conn.query_row(
        "SELECT COUNT(*) FROM org_proposals WHERE desk_id = ?1 AND answered_at = 0",
        params![desk],
        |r| r.get(0),
    )?;
    if waiting >= WAITING_PER_DESK {
        return refuse(format!(
            "{WAITING_PER_DESK} proposals already wait for the user on this desk; ask them to answer some first"
        ));
    }
    let read: Vec<&String> = from
        .read
        .iter()
        .filter(|k| parse_key(k).is_some())
        .take(READ_KEYS)
        .collect();
    conn.execute(
        "INSERT INTO org_proposals(desk_id, key, kind, title, state, body, why, read, by, pane, created_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
        params![
            desk,
            key,
            k.name,
            title,
            state,
            body,
            why,
            serde_json::to_string(&read)?,
            from.by,
            from.pane,
            now
        ],
    )?;
    let id = conn.last_insert_rowid();
    log::add(
        conn,
        &log::Entry {
            desk,
            who: "agent",
            by: from.by,
            act: "proposed",
            key: &key,
            title: &title,
            why: &why,
            proposal: id,
            ..Default::default()
        },
        now,
    )?;
    Ok(Outcome::Waiting(id))
}

/// What waits for the reader on a desk, oldest first.
pub fn waiting(conn: &Connection, desk: i64) -> Result<Vec<Proposal>> {
    let mut st = conn.prepare(
        "SELECT p.id, p.key, p.kind, p.title, p.state, p.body, p.why, p.read, p.by, p.created_at,
                NOT EXISTS (SELECT 1 FROM org_records r WHERE r.desk_id = p.desk_id AND r.key = p.key AND r.removed_at = 0)
         FROM org_proposals p WHERE p.desk_id = ?1 AND p.answered_at = 0 ORDER BY p.id",
    )?;
    let rows = st.query_map(params![desk], |r| {
        Ok(Proposal {
            id: r.get(0)?,
            key: r.get(1)?,
            kind: r.get(2)?,
            title: r.get(3)?,
            state: r.get(4)?,
            body: r.get(5)?,
            why: r.get(6)?,
            read: serde_json::from_str(&r.get::<_, String>(7)?).unwrap_or_default(),
            by: r.get(8)?,
            created_at: r.get(9)?,
            new: r.get(10)?,
        })
    })?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

/// The reader answers a proposal: yes writes it, no leaves the record as it
/// is, and either way what they said goes back to the agent. `None` when
/// there is no such proposal waiting on this desk.
pub fn answer(
    conn: &Connection,
    root: &str,
    desk: i64,
    id: i64,
    yes: bool,
    said: &str,
    now: i64,
) -> Result<Option<Option<Record>>> {
    let row = conn
        .query_row(
            "SELECT kind, key, title, state, body, why, by FROM org_proposals
             WHERE id = ?1 AND desk_id = ?2 AND answered_at = 0",
            params![id, desk],
            |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, String>(2)?,
                    r.get::<_, String>(3)?,
                    r.get::<_, String>(4)?,
                    r.get::<_, String>(5)?,
                    r.get::<_, String>(6)?,
                ))
            },
        )
        .optional()?;
    let Some((kind, key, title, state, body, why, by)) = row else {
        return Ok(None);
    };
    let said = one_line(said, WHY_CHARS);
    let written = if yes {
        let d = Draft {
            kind,
            slug: key.rsplit('/').next().unwrap_or("").to_string(),
            title: title.clone(),
            state,
            body,
        };
        // The record is the agent's words and the reader's yes: the row
        // names the agent, and the log names both.
        let w = write(conn, root, desk, &d, &by, now)?;
        log::add(
            conn,
            &log::Entry {
                desk,
                who: "you",
                by: &by,
                act: "accepted",
                key: &w.record.key,
                title: &w.record.title,
                why: &why,
                before: w.before.as_deref(),
                after: Some(&w.after),
                proposal: id,
            },
            now,
        )?;
        Some(w.record)
    } else {
        log::add(
            conn,
            &log::Entry {
                desk,
                who: "you",
                by: &by,
                act: "declined",
                key: &key,
                title: &title,
                why: &said,
                proposal: id,
                ..Default::default()
            },
            now,
        )?;
        None
    };
    conn.execute(
        "UPDATE org_proposals SET answered_at = ?2, answer = ?3, said = ?4 WHERE id = ?1",
        params![id, now, if yes { "yes" } else { "no" }, said],
    )?;
    Ok(Some(written))
}

/// An answer an agent has not been told yet.
#[derive(Debug, PartialEq)]
pub struct Answer {
    pub id: i64,
    pub key: String,
    pub answer: String,
    pub said: String,
}

/// The answers no brief has carried yet, marked told as they are read: an
/// agent hears of each once.
pub fn tell(conn: &Connection, desk: i64, now: i64) -> Result<Vec<Answer>> {
    let out: Vec<Answer> = {
        let mut st = conn.prepare(
            "SELECT id, key, answer, said FROM org_proposals
             WHERE desk_id = ?1 AND answered_at > 0 AND told_at = 0 ORDER BY answered_at LIMIT 20",
        )?;
        let rows = st.query_map(params![desk], |r| {
            Ok(Answer {
                id: r.get(0)?,
                key: r.get(1)?,
                answer: r.get(2)?,
                said: r.get(3)?,
            })
        })?;
        rows.collect::<rusqlite::Result<_>>()?
    };
    for a in &out {
        conn.execute(
            "UPDATE org_proposals SET told_at = ?2 WHERE id = ?1",
            params![a.id, now],
        )?;
    }
    Ok(out)
}
