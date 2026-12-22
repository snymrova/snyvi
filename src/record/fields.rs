//! 1.78: the fields of a record, and who filled each (plan 2c25de63f7).
//!
//! A record's head already held facts (`Plan: Group`). A **field** is a fact
//! its kind is known to have: a name, a type, and how it is filled. An
//! **observed** field says something that happened (a last talk, a release)
//! and an agent writes it at once, logged with what it read. A **decided**
//! field is the business's own choice (a plan, a price, an owner) and waits
//! for the reader's yes, one field at a time.
//!
//! The list of a kind's fields is a record itself, `collections/<kind>.md`,
//! a line a field (`- Plan: text, decided`), so the reader edits it and an
//! agent proposes a change to it like any other. With no such file the
//! defaults below stand; `ensure` writes them out when an organization is
//! first read, so what the list is can always be seen.
//!
//! The value is in the file, where it always was. Where it came from is
//! here (`org_fields`): who set it, from what, when, and whether the reader
//! has said it is right. A row is believed only while the file still says
//! the value it was written for: a head edited by hand has no source, and
//! says so.

use super::task::{fact, set as put};
use super::*;

/// Version 49 of `store::MIGRATIONS`.
pub const SCHEMA_1_78: &str = "
CREATE TABLE org_fields (
  org_id INTEGER NOT NULL,
  key TEXT NOT NULL,
  field TEXT NOT NULL,
  value TEXT NOT NULL DEFAULT '',
  by TEXT NOT NULL DEFAULT '',
  source TEXT NOT NULL DEFAULT '',
  at INTEGER NOT NULL DEFAULT 0,
  confirmed INTEGER NOT NULL DEFAULT 0,
  PRIMARY KEY(org_id, key, field)
);
ALTER TABLE org_proposals ADD COLUMN field TEXT NOT NULL DEFAULT '';
ALTER TABLE org_proposals ADD COLUMN source TEXT NOT NULL DEFAULT '';
ALTER TABLE org_gaps ADD COLUMN about TEXT NOT NULL DEFAULT '';
ALTER TABLE org_gaps ADD COLUMN field TEXT NOT NULL DEFAULT '';
";

/// How many fields an agent sets in one organization in an hour.
pub const SETS_PER_HOUR: i64 = 120;
/// How old what an observed value was read from may be before it is asked
/// to be looked at again.
pub const STALE_SECS: i64 = 30 * 86_400;
const SOURCE_CHARS: usize = 200;
/// How many fields one kind has, at most.
const FIELDS: usize = 24;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Fill {
    Observed,
    Decided,
}

impl Fill {
    pub fn name(self) -> &'static str {
        match self {
            Fill::Observed => "observed",
            Fill::Decided => "decided",
        }
    }
}

/// The types a field has. A value an agent sets is checked against its
/// type; the reader's own typing is theirs.
pub const TYPES: &[&str] = &["text", "choice", "date", "money", "number", "link", "url"];

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Field {
    pub name: String,
    pub ty: String,
    pub fill: Fill,
}

/// A field as the defaults write it: its name, its type, who fills it.
type Preset = (&'static str, &'static str, Fill);

use Fill::{Decided as D, Observed as O};

/// What each kind has until its own list says otherwise. A kind that is
/// not here has no fields: its facts are the code's own (a task's holder,
/// a message's channel) and are shown as they were.
const DEFAULTS: &[(&str, &[Preset])] = &[
    (
        "about",
        &[
            ("Currency", "text", D),
            ("Timezone", "text", D),
            ("Website", "url", O),
        ],
    ),
    (
        "person",
        &[
            ("Role", "text", D),
            ("Company", "text", O),
            ("Plan", "text", D),
            ("Owner", "text", D),
            ("Renewal", "date", D),
            ("Reached on", "text", O),
            ("Last talk", "date", O),
        ],
    ),
    ("page", &[("Owner", "text", D), ("Checked", "date", O)]),
    (
        "goal",
        &[
            ("Target", "text", D),
            ("By when", "date", D),
            ("Measure", "text", D),
            ("Progress", "text", O),
        ],
    ),
    ("task", &[("Due", "date", D), ("Goal", "link", D)]),
    (
        "number",
        &[
            ("Unit", "text", D),
            ("Goal", "number", D),
            ("Plan", "link", D),
            ("Source", "text", O),
            ("Watch", "text", D),
            ("Pin", "text", D),
        ],
    ),
    (
        "service",
        &[
            ("Brings in", "text", D),
            ("Into", "text", D),
            ("Sends", "text", D),
            ("Reached by", "text", D),
            ("Key", "text", D),
        ],
    ),
    (
        "desk",
        &[
            ("Ships", "text", D),
            ("Live URL", "url", D),
            ("Owner", "text", D),
            ("Repo", "url", O),
            ("Stage", "text", O),
            ("Last release", "text", O),
        ],
    ),
];

fn defaults(kind: &str) -> Vec<Field> {
    DEFAULTS
        .iter()
        .find(|(k, _)| *k == kind)
        .map(|(_, f)| {
            f.iter()
                .map(|(n, t, fill)| Field {
                    name: (*n).to_string(),
                    ty: (*t).to_string(),
                    fill: *fill,
                })
                .collect()
        })
        .unwrap_or_default()
}

/// A list as its file's body says it: `- Plan: text, decided` a line. A
/// line that is not one is prose and is left alone; an unknown type is
/// text, and a field with no fill named waits for the reader.
pub fn parse(body: &str) -> Vec<Field> {
    let mut out: Vec<Field> = Vec::new();
    for l in body.lines() {
        // 2.4: the fields end where a heading starts: `## Stages` and what
        // comes after are the kind's own (`kind::stages`).
        if l.trim_start().starts_with("## ") {
            break;
        }
        let Some((name, rest)) = l.trim().strip_prefix("- ").and_then(|l| l.split_once(':')) else {
            continue;
        };
        let name = one_line(name, 40);
        if name.is_empty()
            || ["kind", "title", "state"].contains(&name.to_lowercase().as_str())
            || out.iter().any(|f| f.name.eq_ignore_ascii_case(&name))
        {
            continue;
        }
        let mut parts = rest.split(',').map(|p| p.trim().to_lowercase());
        let ty = parts
            .next()
            .filter(|t| TYPES.contains(&t.as_str()))
            .unwrap_or_else(|| "text".into());
        let fill = if parts.any(|p| p == "observed") {
            Fill::Observed
        } else {
            Fill::Decided
        };
        out.push(Field { name, ty, fill });
        if out.len() == FIELDS {
            break;
        }
    }
    out
}

fn body_of(fields: &[Field]) -> String {
    let mut s = String::from(
        "A line a field: its name, its type, and whether agents fill it from what they see (observed) or it waits for your yes (decided).\n\n",
    );
    for f in fields {
        s.push_str(&format!("- {}: {}, {}\n", f.name, f.ty, f.fill.name()));
    }
    s
}

/// The fields of one kind in an organization: its own list, else the
/// defaults.
pub fn of(conn: &Connection, root: &str, org: i64, kind: &str) -> Result<Vec<Field>> {
    if let Some(w) = read(conn, root, org, &format!("collections/{kind}"))? {
        return Ok(parse(&w.body));
    }
    Ok(defaults(kind))
}

/// Write out each kind's list that has no file yet, and a record for each
/// desk that has none (`desks`: a name and its folder). Quiet: what snyvi
/// lays down is not a change anyone made, so it is not in the log.
/// 2.2: About's own headings say what the business does, who for and how
/// it sounds, and the first run writes them there. These three fields asked
/// for the same again, so a finished About read "0 of 6 fields". They are
/// no longer defaults, and a list that still has one as it was seeded loses
/// the line, unless a value was ever set for it: that one stays.
const RETIRED: &[&str] = &["What we do", "Customers", "Tone"];

fn retire(conn: &Connection, root: &str, org: i64, now: i64) -> Result<()> {
    let Some(list) = read(conn, root, org, "collections/about")? else {
        return Ok(());
    };
    let about = read(conn, root, org, "about")?;
    let set = |name: &str| {
        about.as_ref().is_some_and(|a| {
            a.record
                .facts
                .iter()
                .any(|(k, v)| k.eq_ignore_ascii_case(name) && !v.trim().is_empty())
        })
    };
    let gone = |l: &str| {
        RETIRED
            .iter()
            .any(|r| l.trim() == format!("- {r}: text, decided") && !set(r))
    };
    if !list.body.lines().any(gone) {
        return Ok(());
    }
    let body: Vec<&str> = list.body.lines().filter(|l| !gone(l)).collect();
    let d = Draft {
        kind: "collection".into(),
        slug: "about".into(),
        title: list.record.title.clone(),
        body: body.join("\n"),
        ..Default::default()
    };
    write(conn, root, org, &d, "snyvi", now)?;
    Ok(())
}

pub fn ensure(
    conn: &Connection,
    root: &str,
    org: i64,
    desks: &[(String, String)],
    now: i64,
) -> Result<()> {
    for (kind, _) in DEFAULTS {
        let key = format!("collections/{kind}");
        if key_path(root, &key).exists() {
            continue;
        }
        let d = Draft {
            kind: "collection".into(),
            slug: (*kind).to_string(),
            title: format!("{kind}: fields"),
            body: body_of(&defaults(kind)),
            ..Default::default()
        };
        write(conn, root, org, &d, "snyvi", now)?;
    }
    retire(conn, root, org, now)?;
    for (name, folder) in desks {
        let s = slug(name);
        if s.is_empty() || key_path(root, &format!("desks/{s}")).exists() {
            continue;
        }
        let repo = repo_of(Path::new(folder));
        let d = Draft {
            kind: "desk".into(),
            slug: s.clone(),
            title: name.clone(),
            body: String::new(),
            facts: Some(
                repo.iter()
                    .map(|r| ("Repo".to_string(), r.clone()))
                    .collect(),
            ),
            ..Default::default()
        };
        let w = write(conn, root, org, &d, "snyvi", now)?;
        if let Some(r) = repo {
            let from = Source {
                by: "snyvi",
                source: "the folder's git remote",
                confirmed: true,
            };
            note(conn, org, &w.record.key, ("Repo", &r), &from, now)?;
        }
    }
    Ok(())
}

/// A checkout's first remote, read from its config: no program is run.
fn repo_of(folder: &Path) -> Option<String> {
    let text = fs::read_to_string(folder.join(".git").join("config")).ok()?;
    let url = text
        .lines()
        .filter_map(|l| l.trim().strip_prefix("url"))
        .filter_map(|l| l.trim_start().strip_prefix('='))
        .map(str::trim)
        .next()?;
    // A remote can carry a token (`https://user:secret@host/…`): never kept.
    let clean = match url.split_once("://") {
        Some((scheme, rest)) => match rest.split_once('@') {
            Some((_, host)) => format!("{scheme}://{host}"),
            None => url.to_string(),
        },
        None => url.to_string(),
    };
    let clean = one_line(&clean, FACT_CHARS);
    (!clean.is_empty()).then_some(clean)
}

/// Who a value is from.
#[derive(Debug, Default)]
pub struct Source<'a> {
    pub by: &'a str,
    pub source: &'a str,
    pub confirmed: bool,
}

/// Say where a field's value came from. The row is for this value: a later
/// value written some other way leaves it behind, and `shown` drops it.
pub fn note(
    conn: &Connection,
    org: i64,
    key: &str,
    (field, value): (&str, &str),
    from: &Source<'_>,
    now: i64,
) -> Result<()> {
    conn.execute(
        "INSERT INTO org_fields(org_id, key, field, value, by, source, at, confirmed)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)
         ON CONFLICT(org_id, key, field) DO UPDATE SET value = ?4, by = ?5, source = ?6, at = ?7, confirmed = ?8",
        params![
            org,
            key,
            field.to_lowercase(),
            value,
            from.by,
            one_line(from.source, SOURCE_CHARS),
            now,
            from.confirmed
        ],
    )?;
    Ok(())
}

/// One field of one record, as the page and an agent read it.
#[derive(Serialize, Debug, PartialEq)]
pub struct Shown {
    pub name: String,
    pub ty: String,
    pub fill: Fill,
    /// Empty when nothing is known yet.
    pub value: String,
    /// `you`, an agent's name, `snyvi`, or empty for a value with no
    /// source (typed into the file, or older than 1.78).
    #[serde(skip_serializing_if = "String::is_empty")]
    pub by: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub source: String,
    pub at: i64,
    /// An agent's value the reader has not said is right.
    pub guess: bool,
    /// Observed long enough ago to be looked at again.
    pub stale: bool,
    /// A question about it waits for the reader.
    pub asked: bool,
}

/// A record's fields in its kind's order, filled or not. Facts that are no
/// field stay where they were, in `Record::facts`.
pub fn shown(conn: &Connection, root: &str, org: i64, r: &Record, now: i64) -> Result<Vec<Shown>> {
    let fields = of(conn, root, org, &r.kind)?;
    if fields.is_empty() {
        return Ok(Vec::new());
    }
    #[allow(clippy::type_complexity)]
    let rows: Vec<(String, String, String, String, i64, bool)> = {
        let mut st = conn.prepare(
            "SELECT field, value, by, source, at, confirmed FROM org_fields WHERE org_id = ?1 AND key = ?2",
        )?;
        let rows = st.query_map(params![org, r.key], |r| {
            Ok((
                r.get(0)?,
                r.get(1)?,
                r.get(2)?,
                r.get(3)?,
                r.get(4)?,
                r.get(5)?,
            ))
        })?;
        rows.collect::<rusqlite::Result<_>>()?
    };
    let asked: Vec<String> = {
        let mut st = conn.prepare(
            "SELECT field FROM org_gaps WHERE org_id = ?1 AND about = ?2 AND answered_at = 0",
        )?;
        let rows = st.query_map(params![org, r.key], |r| r.get(0))?;
        rows.collect::<rusqlite::Result<_>>()?
    };
    Ok(fields
        .into_iter()
        .map(|f| {
            let value = fact(&r.facts, &f.name).to_string();
            let low = f.name.to_lowercase();
            let row = rows
                .iter()
                .find(|(n, v, ..)| *n == low && *v == value && !value.is_empty());
            let (by, source, at, confirmed) = match row {
                Some((_, _, by, source, at, ok)) => (by.clone(), source.clone(), *at, *ok),
                None => (String::new(), String::new(), 0, true),
            };
            Shown {
                guess: !confirmed,
                stale: f.fill == Fill::Observed && at > 0 && by != "you" && now - at > STALE_SECS,
                asked: asked.contains(&low),
                name: f.name,
                ty: f.ty,
                fill: f.fill,
                value,
                by,
                source,
                at,
            }
        })
        .collect())
}

/// What an agent is told of a record's fields, under the record: which are
/// empty and whose each is to fill, and which want another look.
pub fn say(shown: &[Shown]) -> String {
    if shown.is_empty() {
        return String::new();
    }
    let filled = shown.iter().filter(|s| !s.value.is_empty()).count();
    let mut out = format!("\n\nfields: {filled} of {} filled", shown.len());
    let names = |want: &dyn Fn(&&Shown) -> bool| -> Vec<String> {
        shown
            .iter()
            .filter(want)
            .map(|s| format!("{} ({}, {})", s.name, s.ty, s.fill.name()))
            .collect()
    };
    let empty = names(&|s| s.value.is_empty() && !s.asked);
    if !empty.is_empty() {
        out.push_str(&format!(
            "\nempty: {}. Fill one with org_set when you have read what it is; never guess. With nothing to read, org_gap with this key and the field.",
            empty.join(", ")
        ));
    }
    let asked = names(&|s| s.asked);
    if !asked.is_empty() {
        out.push_str(&format!(
            "\nasked, waiting on the user: {}",
            asked.join(", ")
        ));
    }
    let stale = names(&|s| s.stale);
    if !stale.is_empty() {
        out.push_str(&format!(
            "\nold, look again when you pass: {}",
            stale.join(", ")
        ));
    }
    let guesses = names(&|s| s.guess && !s.value.is_empty());
    if !guesses.is_empty() {
        out.push_str(&format!(
            "\nnot confirmed by the user yet: {}",
            guesses.join(", ")
        ));
    }
    out
}

/// A value an agent sends, held to its field's type. What it is, as it
/// will be written.
fn checked(f: &Field, value: &str) -> Result<String> {
    let v = one_line(value, FACT_CHARS);
    if v.is_empty() {
        return refuse(format!(
            "org_set needs `value`; a field is emptied only by the user. With nothing to read for {}, file an org_gap",
            f.name
        ));
    }
    if v.contains(GUESS) {
        return refuse("a field is never a guess: set it from what you read, or file an org_gap");
    }
    let ok = match f.ty.as_str() {
        "date" => {
            let b = v.as_bytes();
            b.len() == 10
                && b[4] == b'-'
                && b[7] == b'-'
                && b.iter()
                    .enumerate()
                    .all(|(i, c)| i == 4 || i == 7 || c.is_ascii_digit())
        }
        "number" => v.parse::<f64>().is_ok(),
        "url" => v.starts_with("https://") || v.starts_with("http://"),
        "link" => parse_key(&v).is_some(),
        _ => true,
    };
    if !ok {
        let want = match f.ty.as_str() {
            "date" => "a date as 2026-12-31",
            "number" => "a number alone, like 12 or 4.5",
            "url" => "an address starting https://",
            _ => "a record's key, like people/meera-shah",
        };
        return refuse(format!("{} is a {}: {want}", f.name, f.ty));
    }
    Ok(v)
}

/// Who sets a field, and on what ground.
#[derive(Debug, Default)]
pub struct Setter<'a> {
    /// What was read: a record's key, a file, a commit, an address.
    pub source: &'a str,
    pub why: &'a str,
    pub by: &'a str,
    pub pane: &'a str,
}

/// What came of a `set`.
#[derive(Debug)]
pub enum Set {
    /// It is written, and logged.
    Written(Record),
    /// It waits for the reader's yes, under this id.
    Waiting(i64),
}

/// An agent sets one field of one record. Observed, it is written now;
/// decided, it goes the way of a proposal (`propose`), which the access
/// table and the reader settle. Nothing else of the record moves.
pub fn set(
    conn: &Connection,
    root: &str,
    org: i64,
    key: &str,
    (field, value): (&str, &str),
    from: &Setter<'_>,
    now: i64,
) -> Result<Set> {
    let Some((k, s)) = parse_key(key) else {
        return refuse(format!(
            "\"{key}\" is not a record's key; org_find gives keys, like people/meera-shah"
        ));
    };
    if access::level(conn, org, k.feature)? < access::Level::Read {
        return refuse(format!(
            "the access table gives agents no access to {}; only the user changes a level",
            k.feature
        ));
    }
    // 1.78: a figure's Value is no fact of its head but a line of its values
    // file, through the one door there is for those.
    // 2.4: a record of one of the reader's kinds moves through its stages
    // by the same call, and the stage's own mark says whether it waits.
    if field.trim().eq_ignore_ascii_case("stage") {
        if let Some(moved) = kind::move_to(conn, root, org, key, value, from, now)? {
            return Ok(moved);
        }
    }
    if k.name == "number" && field.trim().eq_ignore_ascii_case("value") {
        let rec = number::set_value(conn, root, org, key, value, from.source, from.by, now)?;
        return Ok(Set::Written(rec));
    }
    let Some(w) = read(conn, root, org, key)? else {
        return refuse(format!(
            "there is no record {key}; org_propose makes one, then its fields can be set"
        ));
    };
    let fields = of(conn, root, org, k.name)?;
    let Some(f) = fields
        .iter()
        .find(|f| f.name.eq_ignore_ascii_case(field.trim()))
    else {
        let names: Vec<&str> = fields.iter().map(|f| f.name.as_str()).collect();
        return refuse(if names.is_empty() {
            format!(
                "a {} has no fields to set; org_propose changes its text",
                k.name
            )
        } else {
            format!(
                "a {} has no field \"{}\"; its fields are {}. To add one, propose a line in collections/{} (org_read it first)",
                k.name,
                field.trim(),
                names.join(", "),
                k.name
            )
        });
    };
    let value = checked(f, value)?;
    let source = one_line(from.source, SOURCE_CHARS);
    if source.is_empty() {
        return refuse(
            "org_set needs `source`: what you read this in (a record's key, a file, a commit, an address)",
        );
    }
    if fact(&w.record.facts, &f.name) == value {
        return refuse(format!("{} already says {value}", f.name));
    }
    let mut facts = w.record.facts.clone();
    put(&mut facts, &f.name, &value);
    let d = Draft {
        kind: k.name.to_string(),
        slug: s.to_string(),
        title: w.record.title.clone(),
        state: w.record.state.clone(),
        body: w.body.clone(),
        facts: Some(facts),
    };
    let why = if from.why.trim().is_empty() {
        format!("{}: {value} · from {source}", f.name)
    } else {
        format!(
            "{}: {value} · {} · from {source}",
            f.name,
            one_line(from.why, 160)
        )
    };
    if f.fill == Fill::Decided {
        let read: Vec<String> = parse_key(&source)
            .map(|_| source.clone())
            .into_iter()
            .collect();
        let asker = propose::Asker {
            why: &why,
            read: &read,
            by: from.by,
            pane: from.pane,
            wait: false,
        };
        return Ok(match propose::propose(conn, root, org, &d, &asker, now)? {
            propose::Outcome::Waiting(id) => {
                conn.execute(
                    "UPDATE org_proposals SET field = ?2, source = ?3 WHERE id = ?1",
                    params![id, f.name, source],
                )?;
                Set::Waiting(id)
            }
            // The table said Do: it is written, and still the agent's word
            // until the reader says it is right.
            propose::Outcome::Written(rec) => {
                let src = Source {
                    by: from.by,
                    source: &source,
                    confirmed: false,
                };
                note(conn, org, key, (&f.name, &value), &src, now)?;
                Set::Written(rec)
            }
        });
    }
    if run::paused(conn, org)? > 0 {
        return refuse(format!(
            "{} Nothing was written. Tell the user what you would have set; only they resume.",
            run::PAUSED
        ));
    }
    if access::level(conn, org, k.feature)? < access::Level::Propose {
        return refuse(format!(
            "the access table has {} at \"read\" for agents, so no field is set here; only the user changes a level",
            k.feature
        ));
    }
    let sets: i64 = conn.query_row(
        "SELECT COUNT(*) FROM org_log WHERE org_id = ?1 AND who = 'agent' AND act = 'set' AND at > ?2",
        params![org, now - 3600],
        |r| r.get(0),
    )?;
    if sets >= SETS_PER_HOUR {
        return refuse(format!(
            "{SETS_PER_HOUR} fields were set here in the last hour; stop, and tell the user what is left"
        ));
    }
    let wr = write(conn, root, org, &d, from.by, now)?;
    let src = Source {
        by: from.by,
        source: &source,
        confirmed: true,
    };
    note(conn, org, key, (&f.name, &value), &src, now)?;
    log::add(
        conn,
        &log::Entry {
            desk: org,
            who: "agent",
            by: from.by,
            act: "set",
            key: &wr.record.key,
            title: &wr.record.title,
            why: &why,
            before: wr.before.as_deref(),
            after: Some(&wr.after),
            ..Default::default()
        },
        now,
    )?;
    Ok(Set::Written(wr.record))
}

/// The reader's own hand on one field: a value typed (`Some`), or with
/// `None` their word that what an agent set is right. The record as it now
/// is; `None` when there is no such record or field.
pub fn mine(
    conn: &Connection,
    root: &str,
    org: i64,
    key: &str,
    field: &str,
    value: Option<&str>,
    now: i64,
) -> Result<Option<Record>> {
    let Some((k, s)) = parse_key(key) else {
        return Ok(None);
    };
    let Some(w) = read(conn, root, org, key)? else {
        return Ok(None);
    };
    let fields = of(conn, root, org, k.name)?;
    let Some(f) = fields
        .iter()
        .find(|f| f.name.eq_ignore_ascii_case(field.trim()))
    else {
        return Ok(None);
    };
    let low = f.name.to_lowercase();
    let Some(value) = value else {
        conn.execute(
            "UPDATE org_fields SET confirmed = 1 WHERE org_id = ?1 AND key = ?2 AND field = ?3",
            params![org, key, low],
        )?;
        return Ok(Some(w.record));
    };
    let value = one_line(value, FACT_CHARS);
    let mut facts = w.record.facts.clone();
    put(&mut facts, &f.name, &value);
    let d = Draft {
        kind: k.name.to_string(),
        slug: s.to_string(),
        title: w.record.title.clone(),
        state: w.record.state.clone(),
        body: w.body.clone(),
        facts: Some(facts),
    };
    let wr = write(conn, root, org, &d, "you", now)?;
    let src = Source {
        by: "you",
        source: "",
        confirmed: true,
    };
    note(conn, org, key, (&f.name, &value), &src, now)?;
    log::add(
        conn,
        &log::Entry {
            desk: org,
            who: "you",
            act: "wrote",
            key: &wr.record.key,
            title: &wr.record.title,
            why: &format!("{}: {value}", f.name),
            before: wr.before.as_deref(),
            after: Some(&wr.after),
            ..Default::default()
        },
        now,
    )?;
    // A question about this field is answered by the value.
    if !value.is_empty() {
        conn.execute(
            "UPDATE org_gaps SET answered_at = ?4, answer = 'field', key = ?2
             WHERE org_id = ?1 AND about = ?2 AND field = ?3 AND answered_at = 0",
            params![org, key, low, now],
        )?;
    }
    Ok(Some(wr.record))
}

/// The reader saved a record whole: each field whose value moved is theirs
/// from here on.
pub fn saved(
    conn: &Connection,
    root: &str,
    org: i64,
    before: &[(String, String)],
    after: &Record,
    now: i64,
) -> Result<()> {
    for f in of(conn, root, org, &after.kind)? {
        let (was, is) = (fact(before, &f.name), fact(&after.facts, &f.name));
        if was != is && !is.is_empty() {
            let src = Source {
                by: "you",
                source: "",
                confirmed: true,
            };
            note(conn, org, &after.key, (&f.name, is), &src, now)?;
        }
    }
    Ok(())
}

/// A waiting proposal that is one field's: the record as it is now with
/// that field set, so two fields proposed apart do not undo each other.
/// `None` when the proposal is a whole record's, or its record is gone.
pub(super) fn one_field(
    conn: &Connection,
    root: &str,
    org: i64,
    proposal: i64,
    key: &str,
    facts: Option<&str>,
) -> Result<Option<(Draft, String, String, String)>> {
    let (field, source): (String, String) = conn.query_row(
        "SELECT field, source FROM org_proposals WHERE id = ?1",
        params![proposal],
        |r| Ok((r.get(0)?, r.get(1)?)),
    )?;
    if field.is_empty() {
        return Ok(None);
    }
    let (Some((k, s)), Some(w)) = (parse_key(key), read(conn, root, org, key)?) else {
        return Ok(None);
    };
    let theirs: Vec<(String, String)> = facts
        .and_then(|f| serde_json::from_str(f).ok())
        .unwrap_or_default();
    let value = fact(&theirs, &field).to_string();
    let mut now_facts = w.record.facts.clone();
    put(&mut now_facts, &field, &value);
    Ok(Some((
        Draft {
            kind: k.name.to_string(),
            slug: s.to_string(),
            title: w.record.title.clone(),
            state: w.record.state.clone(),
            body: w.body.clone(),
            facts: Some(now_facts),
        },
        field,
        value,
        source,
    )))
}

/// A gap that is about one field of one record: the field says so until it
/// is answered.
pub fn asked(conn: &Connection, gap: i64, key: &str, field: &str) -> Result<()> {
    if parse_key(key).is_none() || field.trim().is_empty() {
        return Ok(());
    }
    conn.execute(
        "UPDATE org_gaps SET about = ?2, field = ?3 WHERE id = ?1",
        params![gap, key, one_line(field, 40).to_lowercase()],
    )?;
    Ok(())
}
