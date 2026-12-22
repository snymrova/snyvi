//! A gap (screen 17): a question an agent found no record for.
//!
//! An agent that cannot answer from the records does not guess: it files
//! the question here, says where it looked, and stops. The same question
//! asked again is counted on the gap that is open, not filed twice. The
//! reader answers once, in their own words, and the answer is theirs: a
//! Knowledge page written as they said it, or a handbook line that says
//! these are always handed to them. Either way the agent hears of it once,
//! in its next brief (`tell`).
//!
//! A gap is filed against Knowledge: an agent not shown Knowledge cannot
//! say Knowledge lacks something. Nothing here is reached by an agent
//! except `report`.

use super::*;

/// How many gaps wait on one desk before an agent is told to stop.
pub const OPEN_PER_DESK: i64 = 50;
const QUESTION_CHARS: usize = 300;
const LOOKED_CHARS: usize = 400;

/// A question that waits for the reader.
#[derive(Serialize, Debug, PartialEq)]
pub struct Gap {
    pub id: i64,
    pub question: String,
    /// Where the agent looked, in its words.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub looked: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub by: String,
    pub created_at: i64,
    /// How many times it has been asked.
    pub asked: i64,
    /// The reader said Later: it stays open, below the others.
    pub later: bool,
}

/// A question as two askings of it are compared: its words, lowercased,
/// with nothing but letters and digits between.
fn same(q: &str) -> String {
    q.to_lowercase()
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}

/// An agent files a gap. Its id, and how many times it has now been asked.
pub fn report(
    conn: &Connection,
    desk: i64,
    question: &str,
    looked: &str,
    by: &str,
    pane: &str,
    now: i64,
) -> Result<(i64, i64)> {
    let question = one_line(question, QUESTION_CHARS);
    if same(&question).is_empty() {
        return refuse(
            "a gap needs `question`: what you could not answer, as the user would ask it",
        );
    }
    if run::paused(conn, desk)? > 0 {
        return refuse(format!(
            "{} No gap was filed. Tell the user the question in your answer.",
            run::PAUSED
        ));
    }
    if access::level(conn, desk, "knowledge")? < access::Level::Read {
        return refuse(
            "the access table gives agents no access to knowledge, so no gap can be filed against it; say in your answer that you could not look",
        );
    }
    let open: Vec<(i64, String)> = {
        let mut st = conn
            .prepare("SELECT id, question FROM org_gaps WHERE org_id = ?1 AND answered_at = 0")?;
        let rows = st.query_map(params![desk], |r| Ok((r.get(0)?, r.get(1)?)))?;
        rows.collect::<rusqlite::Result<_>>()?
    };
    if let Some((id, _)) = open.iter().find(|(_, q)| same(q) == same(&question)) {
        conn.execute(
            "UPDATE org_gaps SET asked = asked + 1 WHERE id = ?1",
            params![id],
        )?;
        let asked = conn.query_row(
            "SELECT asked FROM org_gaps WHERE id = ?1",
            params![id],
            |r| r.get(0),
        )?;
        return Ok((*id, asked));
    }
    if open.len() as i64 >= OPEN_PER_DESK {
        return refuse(format!(
            "{OPEN_PER_DESK} gaps already wait for the user on this desk; ask them to answer some first"
        ));
    }
    conn.execute(
        "INSERT INTO org_gaps(org_id, question, looked, by, pane, created_at) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
        params![desk, question, one_line(looked, LOOKED_CHARS), by, pane, now],
    )?;
    let id = conn.last_insert_rowid();
    log::add(
        conn,
        &log::Entry {
            desk,
            who: "agent",
            by,
            act: "gap",
            title: &question,
            why: &one_line(looked, LOOKED_CHARS),
            ..Default::default()
        },
        now,
    )?;
    Ok((id, 1))
}

/// 2.4: a question snyvi files itself on the reader's yes to a batch: a row
/// that could not be read. No table is asked, since the reader is the one
/// who pressed; past `OPEN_PER_DESK` it is not filed, and `false` says so.
pub fn file(
    conn: &Connection,
    desk: i64,
    question: &str,
    looked: &str,
    (by, pane): (&str, &str),
    now: i64,
) -> Result<bool> {
    let open: i64 = conn.query_row(
        "SELECT COUNT(*) FROM org_gaps WHERE org_id = ?1 AND answered_at = 0",
        params![desk],
        |r| r.get(0),
    )?;
    if open >= OPEN_PER_DESK {
        return Ok(false);
    }
    conn.execute(
        "INSERT INTO org_gaps(org_id, question, looked, by, pane, created_at) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
        params![
            desk,
            one_line(question, QUESTION_CHARS),
            one_line(looked, LOOKED_CHARS),
            by,
            pane,
            now
        ],
    )?;
    Ok(true)
}

/// The gaps that wait on a desk: the most asked first, the ones put off last.
pub fn open(conn: &Connection, desk: i64) -> Result<Vec<Gap>> {
    let mut st = conn.prepare(
        "SELECT id, question, looked, by, created_at, asked, later_at > 0 FROM org_gaps
         WHERE org_id = ?1 AND answered_at = 0 ORDER BY later_at > 0, asked DESC, id",
    )?;
    let rows = st.query_map(params![desk], |r| {
        Ok(Gap {
            id: r.get(0)?,
            question: r.get(1)?,
            looked: r.get(2)?,
            by: r.get(3)?,
            created_at: r.get(4)?,
            asked: r.get(5)?,
            later: r.get(6)?,
        })
    })?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

/// How the reader answers a gap.
#[derive(Debug)]
pub enum How<'a> {
    /// Their words become a Knowledge page under this title.
    Page { title: &'a str, text: &'a str },
    /// A handbook line: agents stop on this question and hand it over.
    Handbook { line: &'a str },
    /// Not now. It stays open.
    Later,
}

/// The reader answers. The record written, if one was; `None` when no such
/// gap waits on this desk.
pub fn answer(
    conn: &Connection,
    root: &str,
    desk: i64,
    id: i64,
    how: &How<'_>,
    now: i64,
) -> Result<Option<Option<Record>>> {
    let question: Option<String> = conn
        .query_row(
            "SELECT question FROM org_gaps WHERE id = ?1 AND org_id = ?2 AND answered_at = 0",
            params![id, desk],
            |r| r.get(0),
        )
        .optional()?;
    let Some(question) = question else {
        return Ok(None);
    };
    let (draft, kind) = match how {
        How::Later => {
            conn.execute(
                "UPDATE org_gaps SET later_at = ?2 WHERE id = ?1",
                params![id, now],
            )?;
            return Ok(Some(None));
        }
        How::Page { title, text } => {
            if text.trim().is_empty() {
                return refuse("write the answer first, as you would say it to a new helper");
            }
            let title = if title.trim().is_empty() {
                question.as_str()
            } else {
                title
            };
            let d = Draft {
                kind: "page".into(),
                title: title.to_string(),
                body: format!("{}\n", text.trim()),
                ..Default::default()
            };
            // An answer is a new page; it never lands on one that is there.
            let key = settle(&d)?.key;
            if read(conn, root, desk, &key)?.is_some() {
                return refuse(format!(
                    "there is already a page at {key}; give this one another title, or add your answer to that page"
                ));
            }
            (d, "page")
        }
        How::Handbook { line } => {
            let line = one_line(line, QUESTION_CHARS);
            if line.is_empty() {
                return refuse("a handbook line needs words");
            }
            let was = read(conn, root, desk, "handbook")?;
            let (title, body) = was.map_or(("Handbook".to_string(), String::new()), |w| {
                (w.record.title, w.body)
            });
            let mut body = body.trim_end().to_string();
            if !body.is_empty() {
                body.push('\n');
            }
            body.push_str(&format!("- {line}\n"));
            (
                Draft {
                    kind: "handbook".into(),
                    title,
                    body,
                    ..Default::default()
                },
                "handbook",
            )
        }
    };
    let w = write(conn, root, desk, &draft, "you", now)?;
    log::add(
        conn,
        &log::Entry {
            desk,
            who: "you",
            act: "wrote",
            key: &w.record.key,
            title: &w.record.title,
            why: &format!("answered a gap: {question}"),
            before: w.before.as_deref(),
            after: Some(&w.after),
            ..Default::default()
        },
        now,
    )?;
    conn.execute(
        "UPDATE org_gaps SET answered_at = ?2, answer = ?3, key = ?4 WHERE id = ?1",
        params![id, now, kind, w.record.key],
    )?;
    Ok(Some(Some(w.record)))
}

/// An answered gap an agent has not been told of yet.
#[derive(Debug, PartialEq)]
pub struct Told {
    pub question: String,
    /// `page` or `handbook`.
    pub answer: String,
    pub key: String,
}

impl Told {
    /// What the brief says of it.
    pub fn said(&self) -> String {
        if self.answer == "handbook" {
            "the user takes these themselves: a handbook line says so (org_read handbook)".into()
        } else {
            format!("answered, as {} (org_read it before you answer)", self.key)
        }
    }
}

/// The answers no brief has carried yet, marked told when given a time: an
/// agent hears of each once.
pub fn tell(conn: &Connection, desk: i64, mark: Option<i64>) -> Result<Vec<Told>> {
    let out: Vec<(i64, Told)> = {
        let mut st = conn.prepare(
            "SELECT id, question, answer, key FROM org_gaps
             WHERE org_id = ?1 AND answered_at > 0 AND told_at = 0 ORDER BY answered_at LIMIT 20",
        )?;
        let rows = st.query_map(params![desk], |r| {
            Ok((
                r.get(0)?,
                Told {
                    question: r.get(1)?,
                    answer: r.get(2)?,
                    key: r.get(3)?,
                },
            ))
        })?;
        rows.collect::<rusqlite::Result<_>>()?
    };
    if let Some(now) = mark {
        for (id, _) in &out {
            conn.execute(
                "UPDATE org_gaps SET told_at = ?2 WHERE id = ?1",
                params![id, now],
            )?;
        }
    }
    Ok(out.into_iter().map(|(_, t)| t).collect())
}
