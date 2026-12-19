//! 1.77: work that names a desk.
//!
//! An organization has several desks, and an agent sits on one of them. A
//! task, a routine or a conversation may carry the fact `Desk`, with a desk's
//! name: the code it needs is there, or the reader wants it done there. An
//! agent on another desk is not handed it and may not take it.
//!
//! Three things keep a name from holding work for good:
//!
//! - no name means any desk, which is every record made before 1.77,
//! - a name no open desk of the organization has (renamed, closed, moved
//!   out) holds nothing,
//! - a reply the reader pressed Send on waits for its desk `ANY_AFTER`
//!   seconds, then any desk's agent sends it: a customer is not kept waiting
//!   for a panel that is not there.
//!
//! The fact is the reader's to set, like any fact. Nothing here writes it.

use super::task::fact;
use anyhow::Result;
use rusqlite::{params, Connection};

/// The fact's name.
pub const FACT: &str = "Desk";

/// How long a pressed Send waits for its own desk.
pub const ANY_AFTER: i64 = 15 * 60;

/// The desk these facts name, if another than `me` and still an open desk
/// of the organization. `me` empty is a caller with no desk (the reader's
/// own look at a brief): nothing is held from it.
pub fn held(
    conn: &Connection,
    org: i64,
    facts: &[(String, String)],
    me: &str,
) -> Result<Option<String>> {
    let named = fact(facts, FACT).trim();
    if named.is_empty() || me.is_empty() || named.to_lowercase() == me.trim().to_lowercase() {
        return Ok(None);
    }
    let open: i64 = conn.query_row(
        "SELECT COUNT(*) FROM org_desks od JOIN desks d ON d.id = od.desk_id
         WHERE od.org_id = ?1 AND d.closed_at = 0 AND lower(d.name) = lower(?2)",
        params![org, named],
        |r| r.get(0),
    )?;
    Ok((open > 0).then(|| named.to_string()))
}

/// The same for a reply that waits to be sent, pressed at `pressed`.
pub fn held_send(
    conn: &Connection,
    org: i64,
    facts: &[(String, String)],
    me: &str,
    pressed: i64,
    now: i64,
) -> Result<Option<String>> {
    if now - pressed >= ANY_AFTER {
        return Ok(None);
    }
    held(conn, org, facts, me)
}

/// The reader says which desk a task, a routine or a conversation is for;
/// an empty name makes it any desk's again. The name must be an open desk
/// of the organization, so a slip of the hand holds nothing.
pub fn set(
    conn: &Connection,
    root: &str,
    org: i64,
    key: &str,
    name: &str,
    now: i64,
) -> Result<super::Record> {
    let Some(w) = super::read(conn, root, org, key)? else {
        return super::refuse(format!("there is no record {key}"));
    };
    if !matches!(w.record.kind.as_str(), "task" | "routine" | "message") {
        return super::refuse("only a task, a routine or a conversation can be for a desk");
    }
    let name = super::one_line(name, 80);
    let mut facts = w.record.facts.clone();
    if !name.is_empty() {
        let probe = vec![(FACT.to_string(), name.clone())];
        // Any other name than the one asked about: held means it is open here.
        if held(conn, org, &probe, "\u{0}")?.is_none() {
            return super::refuse(format!("{name} is not an open desk of this organization"));
        }
    }
    super::task::set(&mut facts, FACT, &name);
    let d = super::Draft {
        kind: w.record.kind.clone(),
        slug: key.rsplit('/').next().unwrap_or_default().to_string(),
        title: w.record.title.clone(),
        state: w.record.state.clone(),
        body: w.body.clone(),
        facts: Some(facts),
    };
    Ok(super::write(conn, root, org, &d, "you", now)?.record)
}
