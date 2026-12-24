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
    /// The facts it would set; none when it leaves them as they are.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub facts: Option<Vec<(String, String)>>,
    /// 1.78: the one field this sets (`fields::set`); empty for a record whole.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub field: String,
    /// What the agent read the field's value in.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub source: String,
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
    /// It waits for the reader whatever the table says: a handbook line
    /// learned from their corrections is never added without a yes.
    pub wait: bool,
}

pub fn propose(
    conn: &Connection,
    root: &str,
    desk: i64,
    d: &Draft,
    from: &Asker<'_>,
    now: i64,
) -> Result<Outcome> {
    let mut settled = settle(d)?;
    let (k, key, title) = (settled.k, settled.key.clone(), settled.title.clone());
    // A routine or a skill is never an agent's to switch on: a new one is
    // written off, a change keeps the switch where the reader left it, and
    // both wait for a yes at any level.
    let switched = matches!(k.name, "routine" | "skill");
    if switched {
        settled.state = read(conn, root, desk, &key)?
            .map(|w| w.record.state)
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| routine::OFF.to_string());
    }
    // 2.4: what holds a change for the reader whatever the table says.
    let hold = holds(conn, root, desk, &mut settled, from.pane, now)?;
    if run::paused(conn, desk)? > 0 {
        // Said in the log, so the reader sees on resume what was turned away.
        let turned: i64 = conn.query_row(
            "SELECT COUNT(*) FROM org_log WHERE org_id = ?1 AND act = 'refused' AND at > ?2",
            params![desk, now - 3600],
            |r| r.get(0),
        )?;
        if turned < DO_PER_HOUR {
            log::add(
                conn,
                &log::Entry {
                    desk,
                    who: "agent",
                    by: from.by,
                    act: "refused",
                    key: &key,
                    title: &title,
                    why: "agents are paused",
                    ..Default::default()
                },
                now,
            )?;
        }
        return refuse(format!(
            "{} Nothing was proposed or written. Tell the user what you would have changed; only they resume.",
            run::PAUSED
        ));
    }
    if !k.agent {
        return refuse(format!(
            "a {} is the user's own and no agent writes one; propose what it says as other records and name it in `read`",
            k.name
        ));
    }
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
    // 2.2: a dashboard that would not draw is turned back here, with the
    // kinds there are, and never reaches the reader.
    if k.name == "dashboard" {
        let unfit = dashboard::unfit(conn, desk, &settled.body)?;
        if !unfit.is_empty() {
            return refuse(unfit);
        }
    }
    if may == access::Level::Do && !from.wait && !switched && !hold {
        let wrote: i64 = conn.query_row(
            "SELECT COUNT(*) FROM org_log WHERE org_id = ?1 AND who = 'agent' AND act = 'wrote' AND at > ?2",
            params![desk, now - 3600],
            |r| r.get(0),
        )?;
        if wrote < DO_PER_HOUR {
            // Kept beside the proposals that waited, already answered and
            // already told: what an agent read to write it stays findable.
            let w = write(conn, root, desk, &settled.clone().draft(), from.by, now)?;
            let id = keep(conn, desk, &settled, &why, from, now, "do")?;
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
                    proposal: id,
                },
                now,
            )?;
            return Ok(Outcome::Written(w.record));
        }
    }
    let waiting: i64 = conn.query_row(
        "SELECT COUNT(*) FROM org_proposals WHERE org_id = ?1 AND answered_at = 0",
        params![desk],
        |r| r.get(0),
    )?;
    if waiting >= WAITING_PER_DESK {
        return refuse(format!(
            "{WAITING_PER_DESK} proposals already wait for the user on this desk; ask them to answer some first"
        ));
    }
    let id = keep(conn, desk, &settled, &why, from, now, "")?;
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

/// 2.4: whether a draft waits for the reader at any level, with its state
/// set to the stage it will have. Three things hold one:
///
/// - It is the list of fields of a kind of the reader's own. That list is
///   never an agent's to write: its stages say what waits from then on.
/// - It moves a record into a stage of the reader's (`kind::gate`). A state
///   that is no stage of its kind is refused here.
/// - The panel holds a routine's first run (`routine::first_run`).
///
/// A record of a kind this organization does not have is refused.
fn holds(
    conn: &Connection,
    root: &str,
    desk: i64,
    settled: &mut Settled,
    pane: &str,
    now: i64,
) -> Result<bool> {
    let k = settled.k;
    let defines = k.name == "collection" && {
        let name = settled.key.rsplit('/').next().unwrap_or("");
        kind::may_define(root, name)?;
        kind::known(name).is_some()
    };
    if !kind::has(root, k) {
        return refuse(format!(
            "this organization has no kind \"{}\" yet; propose its list of fields first (kind collection, key collections/{}), and its records after the user's yes",
            k.name, k.name
        ));
    }
    let g = kind::gate(conn, root, desk, settled)?;
    settled.state = g.state;
    Ok(defines || g.yours || routine::first_run(conn, desk, pane, now)?)
}

/// A proposal's row: waiting when `answer` is empty, or one the table let
/// through at once (`do`), which no brief needs to tell.
fn keep(
    conn: &Connection,
    desk: i64,
    d: &Settled,
    why: &str,
    from: &Asker<'_>,
    now: i64,
    answer: &str,
) -> Result<i64> {
    let read: Vec<&String> = from
        .read
        .iter()
        .filter(|k| parse_key(k).is_some())
        .take(READ_KEYS)
        .collect();
    let at = if answer.is_empty() { 0 } else { now };
    conn.execute(
        "INSERT INTO org_proposals(org_id, key, kind, title, state, body, why, read, by, pane, created_at,
           facts, answered_at, answer, told_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?13)",
        params![
            desk,
            d.key,
            d.k.name,
            d.title,
            d.state,
            d.body,
            why,
            serde_json::to_string(&read)?,
            from.by,
            from.pane,
            now,
            d.facts.as_ref().map(serde_json::to_string).transpose()?,
            at,
            answer
        ],
    )?;
    Ok(conn.last_insert_rowid())
}

/// What came of a record an agent read (screen 22, a paste): every
/// proposal that names it, answered or not, oldest first.
#[derive(Serialize, Debug, PartialEq)]
pub struct Came {
    pub id: i64,
    pub key: String,
    pub kind: String,
    pub title: String,
    pub why: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub by: String,
    /// Empty while it waits; `yes`, `no`, or `do` for one written at once.
    pub answer: String,
}

pub fn came_of(conn: &Connection, desk: i64, key: &str) -> Result<Vec<Came>> {
    let mut st = conn.prepare(
        "SELECT p.id, p.key, p.kind, p.title, p.why, p.by, p.answer FROM org_proposals p, json_each(p.read) j
         WHERE p.org_id = ?1 AND j.value = ?2 ORDER BY p.id LIMIT 200",
    )?;
    let rows = st.query_map(params![desk, key], |r| {
        Ok(Came {
            id: r.get(0)?,
            key: r.get(1)?,
            kind: r.get(2)?,
            title: r.get(3)?,
            why: r.get(4)?,
            by: r.get(5)?,
            answer: r.get(6)?,
        })
    })?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

/// The pastes no proposal has read yet, oldest first: key and title.
pub fn unfiled(conn: &Connection, desk: i64, limit: usize) -> Result<Vec<(String, String)>> {
    let mut st = conn.prepare(
        "SELECT r.key, r.title FROM org_records r
         WHERE r.org_id = ?1 AND r.kind = 'paste' AND r.removed_at = 0
           AND NOT EXISTS (SELECT 1 FROM org_proposals p, json_each(p.read) j
                           WHERE p.org_id = r.org_id AND j.value = r.key)
         ORDER BY r.id LIMIT ?2",
    )?;
    let rows = st.query_map(params![desk, limit as i64], |r| Ok((r.get(0)?, r.get(1)?)))?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

/// What waits for the reader on a desk, oldest first.
pub fn waiting(conn: &Connection, desk: i64) -> Result<Vec<Proposal>> {
    let mut st = conn.prepare(
        "SELECT p.id, p.key, p.kind, p.title, p.state, p.body, p.why, p.read, p.by, p.created_at,
                NOT EXISTS (SELECT 1 FROM org_records r WHERE r.org_id = p.org_id AND r.key = p.key AND r.removed_at = 0),
                p.facts, p.field, p.source
         FROM org_proposals p WHERE p.org_id = ?1 AND p.answered_at = 0 ORDER BY p.id",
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
            facts: r
                .get::<_, Option<String>>(11)?
                .and_then(|f| serde_json::from_str(&f).ok()),
            field: r.get(12)?,
            source: r.get(13)?,
        })
    })?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

/// The reader answers a proposal: yes writes it, no leaves the record as it
/// is, and either way what they said goes back to the agent. `None` when
/// there is no such proposal waiting on this desk.
#[cfg(test)]
pub fn answer(
    conn: &Connection,
    root: &str,
    desk: i64,
    id: i64,
    yes: bool,
    said: &str,
    now: i64,
) -> Result<Option<Option<Record>>> {
    answer_with(conn, root, desk, id, yes, said, None, now)
}

/// `answer`, and with `edit` a yes writes the reader's text in place of the
/// agent's ("Change it", screen 16). The proposal is then counted as changed
/// in the feature's record (screen 4).
#[allow(clippy::too_many_arguments)]
pub fn answer_with(
    conn: &Connection,
    root: &str,
    desk: i64,
    id: i64,
    yes: bool,
    said: &str,
    edit: Option<&str>,
    now: i64,
) -> Result<Option<Option<Record>>> {
    let row = conn
        .query_row(
            "SELECT kind, key, title, state, body, why, by, facts FROM org_proposals
             WHERE id = ?1 AND org_id = ?2 AND answered_at = 0",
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
                    r.get::<_, Option<String>>(7)?,
                ))
            },
        )
        .optional()?;
    let Some((kind, key, title, state, body, why, by, facts)) = row else {
        return Ok(None);
    };
    let said = one_line(said, WHY_CHARS);
    let changed = yes && edit.is_some_and(|e| e.trim() != body.trim());
    let body = match edit {
        Some(e) if changed => e.to_string(),
        _ => body,
    };
    // A rule the reader reworded on the way in is theirs from here on: the
    // rule's own row says the line the handbook now holds.
    if changed && kind == "handbook" {
        if let Some(line) = body.lines().rev().find_map(|l| l.trim().strip_prefix("- ")) {
            conn.execute(
                "UPDATE org_rules SET line = ?3 WHERE org_id = ?1 AND proposal = ?2",
                params![desk, id, one_line(line, 400)],
            )?;
        }
    }
    let written = if yes {
        // 1.78: a proposal that is one field's sets that field on the record
        // as it is now, and says where the value came from.
        let one = fields::one_field(conn, root, desk, id, &key, facts.as_deref())?;
        let d = match &one {
            Some((d, ..)) => d.clone(),
            None => Draft {
                kind,
                slug: key.rsplit('/').next().unwrap_or("").to_string(),
                title: title.clone(),
                state,
                body,
                facts: facts.and_then(|f| serde_json::from_str(&f).ok()),
            },
        };
        if let Some((_, field, value, source)) = &one {
            let src = fields::Source {
                by: &by,
                source,
                confirmed: true,
            };
            fields::note(conn, desk, &key, (field, value), &src, now)?;
        }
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
        "UPDATE org_proposals SET answered_at = ?2, answer = ?3, said = ?4, changed = ?5 WHERE id = ?1",
        params![id, now, if yes { "yes" } else { "no" }, said, changed],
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
#[cfg(test)]
pub fn tell(conn: &Connection, desk: i64, now: i64) -> Result<Vec<Answer>> {
    told(conn, desk, Some(now))
}

/// `tell`, marking only when given a time to mark with.
pub fn told(conn: &Connection, desk: i64, mark: Option<i64>) -> Result<Vec<Answer>> {
    let out: Vec<Answer> = {
        let mut st = conn.prepare(
            "SELECT id, key, answer, said FROM org_proposals
             WHERE org_id = ?1 AND answered_at > 0 AND told_at = 0 ORDER BY answered_at LIMIT 20",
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
    if let Some(now) = mark {
        for a in &out {
            conn.execute(
                "UPDATE org_proposals SET told_at = ?2 WHERE id = ?1",
                params![a.id, now],
            )?;
        }
    }
    Ok(out)
}

/// What a feature's agents have earned in the last 30 days (screen 4): how
/// many proposals the reader answered and how many of those they used as
/// written, and how many changes were written at Do and how many of those
/// the reader undid. The evidence for raising a row, or lowering one.
#[derive(Serialize, Debug, Default, PartialEq)]
pub struct Earned {
    pub feature: String,
    pub answered: i64,
    pub unchanged: i64,
    pub written: i64,
    pub undone: i64,
}

pub fn earned(conn: &Connection, desk: i64, now: i64) -> Result<Vec<Earned>> {
    let since = now - 30 * 86_400;
    let mut out: Vec<Earned> = Vec::new();
    let mut at = |kind: &str| -> Option<usize> {
        let feature = super::kind(kind)?.feature;
        Some(match out.iter().position(|e| e.feature == feature) {
            Some(i) => i,
            None => {
                out.push(Earned {
                    feature: feature.to_string(),
                    ..Default::default()
                });
                out.len() - 1
            }
        })
    };
    let mut rows: Vec<(String, String, bool, i64)> = Vec::new();
    {
        let mut st = conn.prepare(
            "SELECT kind, answer, changed, COUNT(*) FROM org_proposals
             WHERE org_id = ?1 AND answered_at > ?2 GROUP BY kind, answer, changed",
        )?;
        for r in st.query_map(params![desk, since], |r| {
            Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?))
        })? {
            rows.push(r?);
        }
    }
    let mut undone: Vec<(String, i64)> = Vec::new();
    {
        let mut st = conn.prepare(
            "SELECT p.kind, COUNT(*) FROM org_log l JOIN org_proposals p ON p.id = l.proposal
             WHERE l.org_id = ?1 AND l.undone_at > 0 AND l.at > ?2 AND p.answer = 'do' GROUP BY p.kind",
        )?;
        for r in st.query_map(params![desk, since], |r| Ok((r.get(0)?, r.get(1)?)))? {
            undone.push(r?);
        }
    }
    let mut tally: Vec<(usize, i64, i64, i64, i64)> = Vec::new();
    for (kind, answer, changed, n) in rows {
        let Some(i) = at(&kind) else { continue };
        match answer.as_str() {
            "do" => tally.push((i, 0, 0, n, 0)),
            "yes" if !changed => tally.push((i, n, n, 0, 0)),
            _ => tally.push((i, n, 0, 0, 0)),
        }
    }
    for (kind, n) in undone {
        if let Some(i) = at(&kind) {
            tally.push((i, 0, 0, 0, n));
        }
    }
    for (i, a, u, w, x) in tally {
        let e = &mut out[i];
        e.answered += a;
        e.unchanged += u;
        e.written += w;
        e.undone += x;
    }
    Ok(out)
}

/// A proposal the reader answered, as Replay sets it beside what they did
/// (screen 27): what would have been written had the agent not waited.
#[derive(Serialize, Debug, PartialEq)]
pub struct Replayed {
    pub id: i64,
    pub key: String,
    pub kind: String,
    pub title: String,
    pub why: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub by: String,
    pub answered_at: i64,
    /// `yes` or `no`.
    pub answer: String,
    /// The reader changed the words before saying yes.
    pub changed: bool,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub said: String,
    /// The reader took the change back afterwards.
    pub undone: bool,
}

/// The last answered proposals of one feature, newest first, `skip` of
/// them passed over. It only reads: nothing runs and nothing is written.
pub fn replay(
    conn: &Connection,
    desk: i64,
    feature: &str,
    limit: usize,
    skip: usize,
) -> Result<Vec<Replayed>> {
    let kinds: Vec<&str> = KINDS
        .iter()
        .filter(|k| k.feature == feature)
        .map(|k| k.name)
        .collect();
    if kinds.is_empty() {
        return Ok(Vec::new());
    }
    let marks = vec!["?"; kinds.len()].join(", ");
    let mut st = conn.prepare(&format!(
        "SELECT p.id, p.key, p.kind, p.title, p.why, p.by, p.answered_at, p.answer, p.changed, p.said,
                EXISTS (SELECT 1 FROM org_log l WHERE l.proposal = p.id AND l.undone_at > 0)
         FROM org_proposals p
         WHERE p.org_id = ? AND p.answer IN ('yes', 'no') AND p.kind IN ({marks})
         ORDER BY p.answered_at DESC, p.id DESC LIMIT ? OFFSET ?"
    ))?;
    let mut args: Vec<rusqlite::types::Value> = vec![desk.into()];
    args.extend(kinds.iter().map(|k| k.to_string().into()));
    args.push((limit as i64).into());
    args.push((skip as i64).into());
    let rows = st.query_map(rusqlite::params_from_iter(args), |r| {
        Ok(Replayed {
            id: r.get(0)?,
            key: r.get(1)?,
            kind: r.get(2)?,
            title: r.get(3)?,
            why: r.get(4)?,
            by: r.get(5)?,
            answered_at: r.get(6)?,
            answer: r.get(7)?,
            changed: r.get(8)?,
            said: r.get(9)?,
            undone: r.get(10)?,
        })
    })?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}
