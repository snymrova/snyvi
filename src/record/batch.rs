//! 2.4: many records under one yes (plan 990dd29c46, part 2): a whole sheet
//! brought in, or everything a pack makes.
//!
//! An agent reads the file with its own tools and sends what it read here:
//! the rows as records, the row of the file each came from, and a line for
//! each row it could not read. snyvi opens no file. A batch always waits,
//! whatever the access table says, and it is written in two steps so a
//! wrong match costs ten records and not three hundred: the reader's first
//! yes writes the kinds it defines and a sample of `SAMPLE`; their second
//! writes the rest.
//!
//! Each field a row sets says where it came from (`orders-2026.csv row 12`,
//! in `org_fields`). A row that could not be read is asked as a gap and is
//! never guessed. The whole batch is one line of the Log with one Undo
//! (`undo`): every record it wrote that still says what it wrote is put
//! back or put away, and one changed since is left alone and counted.

use super::task::fact;
use super::*;

/// Version 52 of `store::MIGRATIONS`.
pub const SCHEMA_2_4: &str = "
CREATE TABLE org_batches (
  id INTEGER PRIMARY KEY,
  org_id INTEGER NOT NULL,
  title TEXT NOT NULL,
  kind TEXT NOT NULL DEFAULT '',
  source TEXT NOT NULL DEFAULT '',
  matched TEXT NOT NULL DEFAULT '',
  why TEXT NOT NULL,
  by TEXT NOT NULL DEFAULT '',
  pane TEXT NOT NULL DEFAULT '',
  created_at INTEGER NOT NULL,
  sampled_at INTEGER NOT NULL DEFAULT 0,
  answered_at INTEGER NOT NULL DEFAULT 0,
  answer TEXT NOT NULL DEFAULT '',
  said TEXT NOT NULL DEFAULT '',
  told_at INTEGER NOT NULL DEFAULT 0,
  log_id INTEGER NOT NULL DEFAULT 0
);
CREATE INDEX org_batches_org ON org_batches(org_id, answered_at);
CREATE TABLE org_batch_rows (
  batch_id INTEGER NOT NULL,
  n INTEGER NOT NULL,
  row TEXT NOT NULL DEFAULT '',
  kind TEXT NOT NULL DEFAULT '',
  key TEXT NOT NULL DEFAULT '',
  title TEXT NOT NULL DEFAULT '',
  state TEXT NOT NULL DEFAULT '',
  body TEXT NOT NULL DEFAULT '',
  facts TEXT,
  unreadable TEXT NOT NULL DEFAULT '',
  written_at INTEGER NOT NULL DEFAULT 0,
  before TEXT,
  after TEXT,
  PRIMARY KEY(batch_id, n)
);
";

/// How many rows one batch holds.
pub const ROWS: usize = 2000;
/// How many bytes of text one batch holds.
pub const BYTES: usize = 2 * 1024 * 1024;
/// How many batches wait in one organization.
pub const WAITING: i64 = 5;
/// How many records the first yes writes.
pub const SAMPLE: usize = 10;
/// How many unreadable rows are asked one by one; the rest are one question.
const GAPS: usize = 20;
const MATCH_CHARS: usize = 2000;

/// One row as an agent sends it.
#[derive(Debug, Default, Clone)]
pub struct RowIn {
    /// Where in the source it is: a row's number, a line.
    pub row: String,
    /// Its kind, when it is not the batch's.
    pub kind: String,
    pub slug: String,
    pub title: String,
    pub state: String,
    pub body: String,
    pub facts: Option<Vec<(String, String)>>,
    /// Why it could not be read. A row with this set is no record.
    pub unreadable: String,
}

/// A batch as an agent sends it.
#[derive(Debug, Default)]
pub struct Incoming {
    /// The kind of every row that names none.
    pub kind: String,
    /// The file's name, as the reader knows it.
    pub source: String,
    /// The column match, a line a column: `Total → Price`.
    pub matched: String,
    pub rows: Vec<RowIn>,
}

/// A row checked and given its key.
struct Ready {
    row: String,
    kind: String,
    key: String,
    title: String,
    state: String,
    body: String,
    facts: Option<Vec<(String, String)>>,
    unreadable: String,
}

/// Whether a kind defines things rather than holds the business's items:
/// what a batch writes first, outside the sample.
fn defining(kind: &str) -> bool {
    matches!(
        kind,
        "collection" | "routine" | "skill" | "dashboard" | "number" | "page" | "handbook" | "about"
    )
}

/// An agent proposes a batch. It always waits; its id.
pub fn propose(
    conn: &Connection,
    root: &str,
    org: i64,
    inc: &Incoming,
    from: &propose::Asker<'_>,
    now: i64,
) -> Result<i64> {
    let why = limits(conn, org, inc, from)?;
    let made = made_by(root, inc)?;
    let mut ready: Vec<Ready> = Vec::new();
    for (i, r) in inc.rows.iter().enumerate() {
        let at = if r.row.trim().is_empty() {
            (i + 1).to_string()
        } else {
            one_line(&r.row, 40)
        };
        let unreadable = one_line(&r.unreadable, 200);
        if !unreadable.is_empty() {
            ready.push(Ready {
                row: at,
                kind: String::new(),
                key: String::new(),
                title: one_line(&r.title, TITLE_CHARS),
                state: String::new(),
                body: String::new(),
                facts: None,
                unreadable,
            });
            continue;
        }
        let s = fit(conn, root, org, (inc, &made), &at, r)?;
        // Two rows of one name are two records: the later ones are numbered.
        let mut key = s.key.clone();
        let mut n = 1;
        while ready.iter().any(|x| x.key == key) {
            n += 1;
            key = format!("{}-{n}", s.key);
        }
        ready.push(Ready {
            row: at,
            kind: s.k.name.to_string(),
            key,
            title: s.title,
            state: s.state,
            body: s.body,
            facts: s.facts,
            unreadable: String::new(),
        });
    }
    keep(conn, org, inc, &ready, (&why, from), now)
}

/// What every batch is held to before a row is looked at: the pause, a
/// reason, how many rows and bytes, how many already wait. The reason, as
/// it will be kept.
fn limits(
    conn: &Connection,
    org: i64,
    inc: &Incoming,
    from: &propose::Asker<'_>,
) -> Result<String> {
    if run::paused(conn, org)? > 0 {
        return refuse(format!(
            "{} Nothing was proposed. Tell the user what you would have brought in; only they resume.",
            run::PAUSED
        ));
    }
    let why = one_line(from.why, propose::WHY_CHARS);
    if why.is_empty() {
        return refuse("a batch needs `why`: one line the user reads before saying yes");
    }
    if inc.rows.is_empty() {
        return refuse("a batch needs `rows`: the records it would write");
    }
    if inc.rows.len() > ROWS {
        return refuse(format!(
            "a batch holds at most {ROWS} rows and this has {}; send it in parts, each from where the last ended",
            inc.rows.len()
        ));
    }
    let bytes: usize = inc.rows.iter().map(|r| r.body.len() + r.title.len()).sum();
    if bytes > BYTES {
        return refuse(format!(
            "a batch holds at most {} MB of text; send it in parts",
            BYTES / 1024 / 1024
        ));
    }
    let waiting: i64 = conn.query_row(
        "SELECT COUNT(*) FROM org_batches WHERE org_id = ?1 AND answered_at = 0",
        params![org],
        |r| r.get(0),
    )?;
    if waiting >= WAITING {
        return refuse(format!(
            "{WAITING} batches already wait for the user here; ask them to answer one first"
        ));
    }
    Ok(why)
}

/// The kinds a batch itself defines, each with its stages: their records
/// may follow in the same batch.
fn made_by(root: &str, inc: &Incoming) -> Result<Vec<(String, Vec<kind::Stage>)>> {
    let mut made: Vec<(String, Vec<kind::Stage>)> = Vec::new();
    for r in inc.rows.iter().filter(|r| r.unreadable.trim().is_empty()) {
        let k = if r.kind.trim().is_empty() {
            inc.kind.trim()
        } else {
            r.kind.trim()
        };
        if k == "collection" {
            let name = if r.slug.trim().is_empty() {
                slug(&r.title)
            } else {
                slug(&r.slug)
            };
            kind::may_define(root, &name)?;
            made.push((name, kind::stages(&r.body)));
        }
    }
    Ok(made)
}

/// One readable row held to what a single proposal is held to: a kind an
/// agent may write, a level that lets it propose, a kind this organization
/// has or this batch makes, and for a kind of the reader's a stage that is
/// one. `at` is the row's place, for the refusal.
fn fit(
    conn: &Connection,
    root: &str,
    org: i64,
    (inc, made): (&Incoming, &[(String, Vec<kind::Stage>)]),
    at: &str,
    r: &RowIn,
) -> Result<Settled> {
    let d = Draft {
        kind: if r.kind.trim().is_empty() {
            inc.kind.trim().to_string()
        } else {
            r.kind.trim().to_string()
        },
        slug: r.slug.clone(),
        title: r.title.clone(),
        state: r.state.clone(),
        body: r.body.clone(),
        facts: r.facts.clone(),
    };
    let mut s = settle(&d).map_err(|e| match e.downcast::<Refused>() {
        Ok(Refused(w)) => Refused(format!("row {at}: {w}")).into(),
        Err(e) => e,
    })?;
    if !s.k.agent {
        return refuse(format!(
            "row {at}: a {} is the user's own and no batch writes one",
            s.k.name
        ));
    }
    if access::level(conn, org, s.k.feature)? < access::Level::Propose {
        return refuse(format!(
                "row {at}: the access table has {} below \"propose\" for agents, so this batch cannot be proposed",
                s.k.feature
            ));
    }
    let here = made.iter().find(|(n, _)| n == s.k.name);
    if !kind::has(root, s.k) && here.is_none() {
        return refuse(format!(
                "row {at}: this organization has no kind \"{}\"; put its list of fields in the batch (a row of kind collection, slug {}) or propose it first",
                s.k.name, s.k.name
            ));
    }
    // A routine or a skill arrives off, as any an agent proposes does.
    if matches!(s.k.name, "routine" | "skill") {
        s.state = routine::OFF.to_string();
    }
    // A record of the reader's kind is at one of its stages: the first
    // when none is named. A batch never lands one past a stage of the
    // reader's without their eyes on it: they see the sample.
    if kind::is_own(s.k) {
        let stages = match here {
            Some((_, st)) => st.clone(),
            None => kind::stages_of(conn, root, org, s.k.name)?,
        };
        if !stages.is_empty() {
            let want = if s.state.is_empty() {
                stages[0].name.clone()
            } else {
                s.state.clone()
            };
            let Some(to) = stages.iter().find(|x| x.name.eq_ignore_ascii_case(&want)) else {
                let names: Vec<&str> = stages.iter().map(|x| x.name.as_str()).collect();
                return refuse(format!(
                    "row {at}: \"{want}\" is no stage of {}; its stages are {}",
                    s.k.name,
                    names.join(", ")
                ));
            };
            s.state = to.name.clone();
        }
    }
    Ok(s)
}

/// A checked batch written down to wait: its head, its rows, and the line
/// in the Log that says it was proposed. Its id.
fn keep(
    conn: &Connection,
    org: i64,
    inc: &Incoming,
    ready: &[Ready],
    (why, from): (&str, &propose::Asker<'_>),
    now: i64,
) -> Result<i64> {
    let good = ready.iter().filter(|r| r.unreadable.is_empty()).count();
    if good == 0 {
        return refuse(
            "no row of this batch could be read, so there is nothing to write; say so to the user",
        );
    }
    let main = if inc.kind.trim().is_empty() {
        ready
            .iter()
            .rev()
            .find(|r| !r.kind.is_empty())
            .map(|r| r.kind.clone())
            .unwrap_or_default()
    } else {
        inc.kind.trim().to_string()
    };
    let source = one_line(&inc.source, 120);
    let items = ready
        .iter()
        .filter(|r| r.unreadable.is_empty() && !defining(&r.kind))
        .count();
    let title = match (items, source.is_empty()) {
        (0, _) => format!("{good} records"),
        (n, true) => format!("{n} {main}"),
        (n, false) => format!("{n} {main} from {source}"),
    };
    conn.execute(
        "INSERT INTO org_batches(org_id, title, kind, source, matched, why, by, pane, created_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
        params![
            org,
            title,
            main,
            source,
            inc.matched
                .lines()
                .map(|l| one_line(l, 120))
                .filter(|l| !l.is_empty())
                .take(40)
                .collect::<Vec<_>>()
                .join("\n")
                .chars()
                .take(MATCH_CHARS)
                .collect::<String>(),
            why,
            from.by,
            from.pane,
            now
        ],
    )?;
    let id = conn.last_insert_rowid();
    for (n, r) in ready.iter().enumerate() {
        conn.execute(
            "INSERT INTO org_batch_rows(batch_id, n, row, kind, key, title, state, body, facts, unreadable)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
            params![
                id,
                n as i64,
                r.row,
                r.kind,
                r.key,
                r.title,
                r.state,
                r.body,
                r.facts.as_ref().map(serde_json::to_string).transpose()?,
                r.unreadable
            ],
        )?;
    }
    log::add(
        conn,
        &log::Entry {
            desk: org,
            who: "agent",
            by: from.by,
            act: "proposed",
            title: &title,
            why,
            ..Default::default()
        },
        now,
    )?;
    Ok(id)
}

/// One row of a waiting batch, as the page shows it.
#[derive(Serialize, Debug)]
pub struct Row {
    pub row: String,
    pub kind: String,
    pub key: String,
    pub title: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub state: String,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub facts: Vec<(String, String)>,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub body: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub unreadable: String,
    pub written: bool,
    /// There is such a record already: a yes changes it.
    pub changes: bool,
}

/// A batch that waits for the reader.
#[derive(Serialize, Debug)]
pub struct Batch {
    pub id: i64,
    pub title: String,
    pub kind: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub source: String,
    /// The column match, a line a column.
    pub matched: Vec<String>,
    pub why: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub by: String,
    pub created_at: i64,
    /// The first yes was given: the sample is written.
    pub sampled: bool,
    pub total: i64,
    pub written: i64,
    pub unreadable: i64,
    /// How many rows would change a record that is there.
    pub changes: i64,
    /// What it defines: kinds, routines, a dashboard. All of them.
    pub makes: Vec<Row>,
    /// The first `SAMPLE` records it holds.
    pub sample: Vec<Row>,
    /// The rows that could not be read, the first `GAPS`.
    pub unread: Vec<Row>,
}

fn rows_of(conn: &Connection, org: i64, id: i64) -> Result<Vec<(i64, Row)>> {
    let mut st = conn.prepare(
        "SELECT b.n, b.row, b.kind, b.key, b.title, b.state, b.facts, b.body, b.unreadable, b.written_at > 0,
                b.key != '' AND EXISTS (SELECT 1 FROM org_records r WHERE r.org_id = ?2 AND r.key = b.key AND r.removed_at = 0)
         FROM org_batch_rows b WHERE b.batch_id = ?1 ORDER BY b.n",
    )?;
    let rows = st.query_map(params![id, org], |r| {
        Ok((
            r.get::<_, i64>(0)?,
            Row {
                row: r.get(1)?,
                kind: r.get(2)?,
                key: r.get(3)?,
                title: r.get(4)?,
                state: r.get(5)?,
                facts: r
                    .get::<_, Option<String>>(6)?
                    .and_then(|f| serde_json::from_str(&f).ok())
                    .unwrap_or_default(),
                body: r.get(7)?,
                unreadable: r.get(8)?,
                written: r.get(9)?,
                changes: r.get(10)?,
            },
        ))
    })?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

/// What waits for the reader, oldest first. A row's body is cut to its
/// first lines: the page shows a sample, not the sheet.
pub fn waiting(conn: &Connection, org: i64) -> Result<Vec<Batch>> {
    #[allow(clippy::type_complexity)]
    let heads: Vec<(
        i64,
        String,
        String,
        String,
        String,
        String,
        String,
        i64,
        i64,
    )> = {
        let mut st = conn.prepare(
            "SELECT id, title, kind, source, matched, why, by, created_at, sampled_at FROM org_batches
             WHERE org_id = ?1 AND answered_at = 0 ORDER BY id",
        )?;
        let rows = st.query_map(params![org], |r| {
            Ok((
                r.get(0)?,
                r.get(1)?,
                r.get(2)?,
                r.get(3)?,
                r.get(4)?,
                r.get(5)?,
                r.get(6)?,
                r.get(7)?,
                r.get(8)?,
            ))
        })?;
        rows.collect::<rusqlite::Result<_>>()?
    };
    let mut out = Vec::new();
    for (id, title, kind, source, matched, why, by, created_at, sampled_at) in heads {
        let rows = rows_of(conn, org, id)?;
        let short = |mut r: Row| {
            r.body = r.body.lines().take(6).collect::<Vec<_>>().join("\n");
            r
        };
        let (mut makes, mut sample, mut unread) = (Vec::new(), Vec::new(), Vec::new());
        let (mut written, mut unreadable, mut changes) = (0, 0, 0);
        let total = rows.len() as i64;
        for (_, r) in rows {
            written += i64::from(r.written);
            changes += i64::from(r.changes && !r.written);
            if !r.unreadable.is_empty() {
                unreadable += 1;
                if unread.len() < GAPS {
                    unread.push(r);
                }
            } else if defining(&r.kind) {
                makes.push(short(r));
            } else if sample.len() < SAMPLE {
                sample.push(short(r));
            }
        }
        out.push(Batch {
            id,
            title,
            kind,
            source,
            matched: matched.lines().map(str::to_string).collect(),
            why,
            by,
            created_at,
            sampled: sampled_at > 0,
            total,
            written,
            unreadable,
            changes,
            makes,
            sample,
            unread,
        });
    }
    Ok(out)
}

/// What the reader says to a batch.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Say {
    /// Write what it defines and the first `SAMPLE` records.
    Sample,
    /// Write everything that is left.
    Rest,
    /// Write no more. What the sample wrote stays, under the Log's Undo.
    No,
}

/// Write one row, and say where each of its fields came from.
fn land(
    conn: &Connection,
    root: &str,
    org: i64,
    (id, n, r): (i64, i64, &Row),
    (by, source): (&str, &str),
    now: i64,
) -> Result<()> {
    let d = Draft {
        kind: r.kind.clone(),
        slug: r.key.rsplit('/').next().unwrap_or("").to_string(),
        title: r.title.clone(),
        state: r.state.clone(),
        body: r.body.clone(),
        facts: (!r.facts.is_empty()).then(|| r.facts.clone()),
    };
    let w = write(conn, root, org, &d, by, now)?;
    let from = if source.is_empty() {
        format!("row {}", r.row)
    } else {
        format!("{source} row {}", r.row)
    };
    for f in fields::of(conn, root, org, &r.kind)? {
        let v = fact(&w.record.facts, &f.name);
        if !v.is_empty() {
            let src = fields::Source {
                by,
                source: &from,
                confirmed: true,
            };
            fields::note(conn, org, &w.record.key, (&f.name, v), &src, now)?;
        }
    }
    conn.execute(
        "UPDATE org_batch_rows SET written_at = ?3, before = ?4, after = ?5 WHERE batch_id = ?1 AND n = ?2",
        params![id, n, now, w.before, w.after],
    )?;
    Ok(())
}

/// The reader answers a batch. What was done, in a line; `None` when no
/// such batch waits here.
pub fn answer(
    conn: &Connection,
    root: &str,
    org: i64,
    id: i64,
    say: Say,
    said: &str,
    now: i64,
) -> Result<Option<String>> {
    let head: Option<(String, String, String, String, String, i64, i64)> = conn
        .query_row(
            "SELECT title, source, why, by, pane, sampled_at, log_id FROM org_batches
             WHERE id = ?1 AND org_id = ?2 AND answered_at = 0",
            params![id, org],
            |r| {
                Ok((
                    r.get(0)?,
                    r.get(1)?,
                    r.get(2)?,
                    r.get(3)?,
                    r.get(4)?,
                    r.get(5)?,
                    r.get(6)?,
                ))
            },
        )
        .optional()?;
    let Some((title, source, why, by, pane, sampled_at, log_id)) = head else {
        return Ok(None);
    };
    let said = one_line(said, propose::WHY_CHARS);
    let close = |answer: &str| {
        conn.execute(
            "UPDATE org_batches SET answered_at = ?2, answer = ?3, said = ?4 WHERE id = ?1",
            params![id, now, answer, said],
        )
    };
    if say == Say::No {
        close("no")?;
        log::add(
            conn,
            &log::Entry {
                desk: org,
                who: "you",
                by: &by,
                act: "declined",
                title: &title,
                why: &said,
                ..Default::default()
            },
            now,
        )?;
        return Ok(Some(if sampled_at > 0 {
            "No more of it is written. The sample stays; the Log's Undo takes it back.".into()
        } else {
            "Nothing of it was written.".into()
        }));
    }
    let rows = rows_of(conn, org, id)?;
    let done = write_some(conn, root, org, (id, &rows), say, (&by, &source), now)?;
    let written: i64 = conn.query_row(
        "SELECT COUNT(*) FROM org_batch_rows WHERE batch_id = ?1 AND written_at > 0",
        params![id],
        |r| r.get(0),
    )?;
    let unread: Vec<&Row> = rows
        .iter()
        .map(|(_, r)| r)
        .filter(|r| !r.unreadable.is_empty())
        .collect();
    let line = if done {
        match unread.len() {
            0 => format!("{written} written"),
            n => format!("{written} written · {n} could not be read and are asked"),
        }
    } else {
        format!(
            "{written} of {} written as a sample",
            rows.len() - unread.len()
        )
    };
    logged(
        conn,
        org,
        (id, log_id),
        (&title, &by),
        &format!("{line} · {why}"),
        now,
    )?;
    if done {
        ask_unread(conn, org, &unread, &source, (&by, &pane), now)?;
        close("yes")?;
    }
    Ok(Some(line))
}

/// Write what a yes covers: everything the batch defines, a list of fields
/// before all (a record's kind must be there when the record is), then the
/// first `SAMPLE` records or every one left. Whether nothing is left.
fn write_some(
    conn: &Connection,
    root: &str,
    org: i64,
    (id, rows): (i64, &[(i64, Row)]),
    say: Say,
    (by, source): (&str, &str),
    now: i64,
) -> Result<bool> {
    let left: Vec<&(i64, Row)> = rows
        .iter()
        .filter(|(_, r)| !r.written && r.unreadable.is_empty())
        .collect();
    let mut order: Vec<&(i64, Row)> = left
        .iter()
        .filter(|(_, r)| r.kind == "collection")
        .copied()
        .collect();
    order.extend(
        left.iter()
            .filter(|(_, r)| defining(&r.kind) && r.kind != "collection")
            .copied(),
    );
    let items: Vec<&(i64, Row)> = left
        .iter()
        .filter(|(_, r)| !defining(&r.kind))
        .copied()
        .collect();
    let take = if say == Say::Sample {
        SAMPLE.min(items.len())
    } else {
        items.len()
    };
    order.extend(items.iter().take(take).copied());
    for (n, r) in &order {
        land(conn, root, org, (id, *n, r), (by, source), now)?;
    }
    Ok(say == Say::Rest || take == items.len())
}

/// The batch's one line of the Log: made at the first write, and made to
/// say how far it got at each one after.
fn logged(
    conn: &Connection,
    org: i64,
    (id, log_id): (i64, i64),
    (title, by): (&str, &str),
    text: &str,
    now: i64,
) -> Result<()> {
    if log_id > 0 {
        conn.execute(
            "UPDATE org_log SET why = ?2 WHERE id = ?1",
            params![log_id, text],
        )?;
    } else {
        let l = log::add(
            conn,
            &log::Entry {
                desk: org,
                who: "you",
                by,
                act: "batch",
                title,
                why: text,
                ..Default::default()
            },
            now,
        )?;
        conn.execute(
            "UPDATE org_batches SET log_id = ?2, sampled_at = ?3 WHERE id = ?1",
            params![id, l, now],
        )?;
    }
    Ok(())
}

/// What could not be read is asked, never guessed: a question a row, and
/// past `GAPS` of them one question for the rest.
fn ask_unread(
    conn: &Connection,
    org: i64,
    unread: &[&Row],
    source: &str,
    (by, pane): (&str, &str),
    now: i64,
) -> Result<()> {
    let from = if source.is_empty() {
        "the batch".to_string()
    } else {
        source.to_string()
    };
    for r in unread.iter().take(GAPS) {
        gap::file(
            conn,
            org,
            &format!(
                "Row {} of {from} could not be read: {}. What should it say?",
                r.row, r.unreadable
            ),
            &format!(
                "{from}, row {}{}",
                r.row,
                if r.title.is_empty() {
                    String::new()
                } else {
                    format!(": {}", r.title)
                }
            ),
            (by, pane),
            now,
        )?;
    }
    if unread.len() > GAPS {
        gap::file(
                conn,
                org,
                &format!("{} more rows of {from} could not be read. Should an agent go through them with you?", unread.len() - GAPS),
                &from,
                (by, pane),
                now,
            )?;
    }
    Ok(())
}

/// Take a batch back, from its line of the Log: each record it wrote that
/// still says what it wrote is put back as it was, or put away when the
/// batch made it. One changed since stays, and is counted, and so does a
/// kind it made while a record of that kind is left.
pub(super) fn undo(
    conn: &Connection,
    root: &str,
    org: i64,
    log_id: i64,
    now: i64,
) -> Result<String> {
    let id: Option<i64> = conn
        .query_row(
            "SELECT id FROM org_batches WHERE org_id = ?1 AND log_id = ?2",
            params![org, log_id],
            |r| r.get(0),
        )
        .optional()?;
    let Some(id) = id else {
        return refuse("that line's batch is gone");
    };
    #[allow(clippy::type_complexity)]
    let rows: Vec<(String, Option<String>, Option<String>)> = {
        let mut st = conn.prepare(
            "SELECT key, before, after FROM org_batch_rows WHERE batch_id = ?1 AND written_at > 0 ORDER BY n DESC",
        )?;
        let rows = st.query_map(params![id], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?;
        rows.collect::<rusqlite::Result<_>>()?
    };
    let (mut back, mut kept) = (0, 0);
    for (key, before, after) in rows {
        if fs::read_to_string(key_path(root, &key)).ok() != after {
            kept += 1;
            continue;
        }
        // A kind this batch made stays while a record of it does: its file
        // is what makes that record one.
        if let Some(name) = key
            .strip_prefix("collections/")
            .filter(|_| before.is_none())
        {
            let used: i64 = conn.query_row(
                "SELECT COUNT(*) FROM org_records WHERE org_id = ?1 AND kind = ?2 AND removed_at = 0",
                params![org, name],
                |r| r.get(0),
            )?;
            if used > 0 {
                kept += 1;
                continue;
            }
        }
        match before {
            Some(text) => {
                undo::restore(conn, root, org, &key, &text, now)?;
            }
            None => undo::put_away(conn, root, org, &key, now)?,
        }
        back += 1;
    }
    // A batch half written is over: nothing more of it lands.
    conn.execute(
        "UPDATE org_batches SET answered_at = ?2, answer = 'no', said = 'undone' WHERE id = ?1 AND answered_at = 0",
        params![id, now],
    )?;
    conn.execute(
        "UPDATE org_batch_rows SET written_at = 0 WHERE batch_id = ?1",
        params![id],
    )?;
    Ok(match kept {
        0 => format!("{back} records are taken back, and kept"),
        n => format!("{back} records are taken back, and kept; {n} changed since, or still in use, and stay as they are"),
    })
}

/// The batches answered since an agent last asked, a line each, marked told
/// when given a time to mark with.
pub fn told(conn: &Connection, org: i64, mark: Option<i64>) -> Result<Vec<String>> {
    let out: Vec<(i64, String)> = {
        let mut st = conn.prepare(
            "SELECT id, title, answer, said,
                    (SELECT COUNT(*) FROM org_batch_rows r WHERE r.batch_id = b.id AND r.written_at > 0),
                    (SELECT COUNT(*) FROM org_batch_rows r WHERE r.batch_id = b.id AND r.unreadable != '')
             FROM org_batches b WHERE org_id = ?1 AND answered_at > 0 AND told_at = 0 ORDER BY answered_at LIMIT 10",
        )?;
        let rows = st.query_map(params![org], |r| {
            let (id, title, answer, said, written, unread): (
                i64,
                String,
                String,
                String,
                i64,
                i64,
            ) = (
                r.get(0)?,
                r.get(1)?,
                r.get(2)?,
                r.get(3)?,
                r.get(4)?,
                r.get(5)?,
            );
            let mut line = format!("batch #{id} {title} · {answer} · {written} written");
            if unread > 0 && answer == "yes" {
                line.push_str(&format!(" · {unread} unreadable rows are gaps now"));
            }
            if !said.is_empty() {
                line.push_str(&format!(": \"{said}\""));
            }
            Ok((id, line))
        })?;
        rows.collect::<rusqlite::Result<_>>()?
    };
    if let Some(now) = mark {
        for (id, _) in &out {
            conn.execute(
                "UPDATE org_batches SET told_at = ?2 WHERE id = ?1",
                params![id, now],
            )?;
        }
    }
    Ok(out.into_iter().map(|(_, l)| l).collect())
}

/// How many batches wait for the reader.
pub fn count(conn: &Connection, org: i64) -> Result<i64> {
    Ok(conn.query_row(
        "SELECT COUNT(*) FROM org_batches WHERE org_id = ?1 AND answered_at = 0",
        params![org],
        |r| r.get(0),
    )?)
}
