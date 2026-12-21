//! 1.78: figures (plan f25cf31d68, parts 2 and 3).
//!
//! A **figure** is a record, `numbers/<slug>.md`, kind `number`, feature
//! `numbers`: its title, and fields for its unit, its goal, the plan figure
//! it is held against, where its values come from and what to watch.
//!
//! Its **values** are a second file beside it, `numbers/<slug>.csv`, one
//! line a value (`date,value,source,at`), and only ever added to. A second
//! value for the same date wins, and both lines stay. Undo is a line too:
//! `date,,undo,at` takes back the newest value of that date. The files are
//! the truth here as everywhere: `org_values` is an index of what the file
//! says, rebuilt from it whenever the file moved (`reindex_values`).
//!
//! There is one way in, `measure`, which the CLI (`snyvi measure`), the
//! token route behind it and an agent's `org_set numbers/<slug> Value` all
//! call. It appends, indexes, and logs one `measured` line holding the lines
//! it added, never a before-and-after copy of a file that only grows.
//!
//! A goal whose `Measure` names a figure has its `Progress` written from the
//! figure's newest value, with the figure as its source (`fill_goals`).

use super::task::{fact, set as put};
use super::*;
use std::collections::BTreeMap;

/// Version 50 of `store::MIGRATIONS`.
pub const SCHEMA_1_78_NUMBERS: &str = "
CREATE TABLE org_values (
  org_id INTEGER NOT NULL,
  key TEXT NOT NULL,
  date TEXT NOT NULL,
  value REAL NOT NULL,
  source TEXT NOT NULL DEFAULT '',
  at INTEGER NOT NULL DEFAULT 0,
  PRIMARY KEY(org_id, key, date)
);
CREATE TABLE org_value_files (
  org_id INTEGER NOT NULL,
  key TEXT NOT NULL,
  mtime INTEGER NOT NULL DEFAULT 0,
  size INTEGER NOT NULL DEFAULT 0,
  PRIMARY KEY(org_id, key)
);
CREATE TABLE org_crossings (
  id INTEGER PRIMARY KEY,
  org_id INTEGER NOT NULL,
  key TEXT NOT NULL,
  watch TEXT NOT NULL,
  line TEXT NOT NULL DEFAULT '',
  at INTEGER NOT NULL,
  cleared_at INTEGER NOT NULL DEFAULT 0
);
CREATE INDEX org_crossings_open ON org_crossings(org_id, key, watch, cleared_at);
CREATE TABLE org_scripts (
  org_id INTEGER NOT NULL,
  key TEXT NOT NULL,
  path TEXT NOT NULL DEFAULT '',
  hash TEXT NOT NULL DEFAULT '',
  allowed_at INTEGER NOT NULL DEFAULT 0,
  seen_hash TEXT NOT NULL DEFAULT '',
  PRIMARY KEY(org_id, key)
);
";

/// The folder figures are in.
pub const DIR: &str = "numbers";
/// How many values one call adds, at most: a history goes in once.
pub const VALUES_PER_CALL: usize = 20_000;
/// How many `measured` lines an agent writes in an organization in an hour.
pub const MEASURES_PER_HOUR: i64 = 60;
const SOURCE_CHARS: usize = 120;
const CSV_HEAD: &str = "date,value,source,at\n";

/// A figure's key from what a caller names it: `app-mau` or
/// `numbers/app-mau`. `None` when it is neither.
pub fn key_of_figure(name: &str) -> Option<String> {
    let n = name.trim();
    let n = n
        .strip_prefix("[[")
        .and_then(|n| n.strip_suffix("]]"))
        .unwrap_or(n)
        .trim();
    let slug_part = n.strip_prefix("numbers/").unwrap_or(n);
    let key = format!("{DIR}/{slug_part}");
    matches!(parse_key(&key), Some((k, _)) if k.name == "number").then_some(key)
}

fn csv_path(root: &str, key: &str) -> PathBuf {
    key_path(root, key).with_extension("csv")
}

// ---------- dates ----------

/// Whether `s` is a date as `2026-12-31` that a calendar has.
pub fn date_ok(s: &str) -> bool {
    days_of(s).is_some_and(|d| date_of(d) == s)
}

/// Days since 1970 of a date as `2026-12-31` (Howard Hinnant's inverse of
/// `routine::civil`).
pub fn days_of(s: &str) -> Option<i64> {
    let b = s.as_bytes();
    if b.len() != 10 || b[4] != b'-' || b[7] != b'-' {
        return None;
    }
    let (y, m, d): (i64, i64, i64) = (
        s[..4].parse().ok()?,
        s[5..7].parse().ok()?,
        s[8..].parse().ok()?,
    );
    if !(1..=12).contains(&m) || !(1..=31).contains(&d) {
        return None;
    }
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let mp = (m + 9) % 12;
    let doy = (153 * mp + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    Some(era * 146_097 + doe - 719_468)
}

pub fn date_of(days: i64) -> String {
    let (y, m, d) = routine::civil(days);
    format!("{y:04}-{m:02}-{d:02}")
}

/// The reader's date at `now`.
pub fn today(now: i64) -> String {
    let off = i64::from(crate::due::offset().whole_seconds());
    date_of((now + off).div_euclid(86_400))
}

/// A date `n` days before `date`.
pub fn days_before(date: &str, n: i64) -> String {
    days_of(date).map(|d| date_of(d - n)).unwrap_or_default()
}

// ---------- the file ----------

/// One line of a values file. `value` is `None` for an undo line.
#[derive(Debug, Clone, PartialEq)]
struct Line {
    date: String,
    value: Option<f64>,
    source: String,
    at: i64,
}

fn parse_csv(text: &str) -> Vec<Line> {
    let mut out = Vec::new();
    for l in text.lines() {
        let mut parts = l.splitn(4, ',');
        let (Some(date), Some(value)) = (parts.next(), parts.next()) else {
            continue;
        };
        let date = date.trim();
        if !date_ok(date) {
            continue;
        }
        let source = parts.next().unwrap_or("").trim().to_string();
        let at = parts
            .next()
            .and_then(|a| a.trim().parse().ok())
            .unwrap_or(0);
        let value = value.trim();
        let value = if value.is_empty() && source == "undo" {
            None
        } else {
            match value.parse::<f64>() {
                Ok(v) if v.is_finite() => Some(v),
                _ => continue,
            }
        };
        out.push(Line {
            date: date.to_string(),
            value,
            source,
            at,
        });
    }
    out
}

/// What a file's lines come to, a value a date: the newest line of a date
/// wins, and an undo line takes the newest one of its date back.
fn fold(lines: &[Line]) -> BTreeMap<String, (f64, String, i64)> {
    let mut stacks: BTreeMap<String, Vec<(f64, String, i64)>> = BTreeMap::new();
    for l in lines {
        let s = stacks.entry(l.date.clone()).or_default();
        match l.value {
            Some(v) => s.push((v, l.source.clone(), l.at)),
            None => {
                s.pop();
            }
        }
    }
    stacks
        .into_iter()
        .filter_map(|(d, mut s)| s.pop().map(|v| (d, v)))
        .collect()
}

fn csv_line(date: &str, value: Option<f64>, source: &str, at: i64) -> String {
    let v = value.map(fmt_raw).unwrap_or_default();
    format!("{date},{v},{source},{at}\n")
}

/// A value as the file keeps it: no exponent, no trailing zeros.
fn fmt_raw(v: f64) -> String {
    if v.fract() == 0.0 && v.abs() < 1e15 {
        format!("{}", v as i64)
    } else {
        let s = format!("{v:.6}");
        s.trim_end_matches('0').trim_end_matches('.').to_string()
    }
}

/// A source as a line of the file can hold it: one line, no comma.
fn clean_source(s: &str) -> String {
    one_line(&s.replace([',', '\n', '\r'], " "), SOURCE_CHARS)
}

/// Append to a figure's file, made with its head when there is none. A
/// folder linked to somewhere else is not ours to write through.
fn append(root: &str, key: &str, text: &str) -> Result<()> {
    use std::io::Write;
    let path = csv_path(root, key);
    let dir = path.parent().context("a figure's folder")?;
    fs::create_dir_all(dir)?;
    let (real_root, real_dir) = (fs::canonicalize(root)?, fs::canonicalize(dir)?);
    if !real_dir.starts_with(&real_root) {
        return refuse("a folder of records points outside the organization's folder");
    }
    let new = !path.exists();
    let mut f = fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(&path)
        .with_context(|| format!("opening {}", path.display()))?;
    if new {
        f.write_all(CSV_HEAD.as_bytes())?;
    }
    f.write_all(text.as_bytes())?;
    Ok(())
}

// ---------- the index ----------

/// Make `org_values` say what a figure's file says.
fn rebuild(conn: &Connection, root: &str, org: i64, key: &str) -> Result<()> {
    let path = csv_path(root, key);
    let text = fs::read_to_string(&path).unwrap_or_default();
    conn.execute(
        "DELETE FROM org_values WHERE org_id = ?1 AND key = ?2",
        params![org, key],
    )?;
    {
        let mut st = conn.prepare_cached(
            "INSERT INTO org_values(org_id, key, date, value, source, at) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
        )?;
        for (date, (v, source, at)) in fold(&parse_csv(&text)) {
            st.execute(params![org, key, date, v, source, at])?;
        }
    }
    let (mtime, size) = stat(&path);
    conn.execute(
        "INSERT INTO org_value_files(org_id, key, mtime, size) VALUES (?1, ?2, ?3, ?4)
         ON CONFLICT(org_id, key) DO UPDATE SET mtime = ?3, size = ?4",
        params![org, key, mtime, size],
    )?;
    Ok(())
}

/// Bring the values of every figure to what their files say: one stat a
/// figure when nothing moved. Called from `record::reindex`.
pub fn reindex_values(conn: &Connection, root: &str, org: i64) -> Result<()> {
    let keys: Vec<(String, i64, i64)> = {
        let mut st = conn.prepare_cached(
            "SELECT r.key, COALESCE(f.mtime, -1), COALESCE(f.size, -1) FROM org_records r
             LEFT JOIN org_value_files f ON f.org_id = r.org_id AND f.key = r.key
             WHERE r.org_id = ?1 AND r.kind = 'number' AND r.removed_at = 0",
        )?;
        let rows = st.query_map(params![org], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?;
        rows.collect::<rusqlite::Result<_>>()?
    };
    for (key, mtime, size) in keys {
        if stat(&csv_path(root, &key)) != (mtime, size) {
            rebuild(conn, root, org, &key)?;
        }
    }
    Ok(())
}

/// A figure's value on one date.
#[derive(Serialize, Debug, Clone, PartialEq)]
pub struct Value {
    pub date: String,
    pub value: f64,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub source: String,
    /// When it was measured, seconds since the epoch; 0 for a history
    /// brought in without one.
    pub at: i64,
}

fn value_row(r: &rusqlite::Row<'_>) -> rusqlite::Result<Value> {
    Ok(Value {
        date: r.get(0)?,
        value: r.get(1)?,
        source: r.get(2)?,
        at: r.get(3)?,
    })
}

/// A figure's newest value.
pub fn latest(conn: &Connection, org: i64, key: &str) -> Result<Option<Value>> {
    Ok(conn
        .query_row(
            "SELECT date, value, source, at FROM org_values WHERE org_id = ?1 AND key = ?2
             ORDER BY date DESC LIMIT 1",
            params![org, key],
            value_row,
        )
        .optional()?)
}

/// A figure's value on `date`, or the newest one before it.
pub fn on_or_before(conn: &Connection, org: i64, key: &str, date: &str) -> Result<Option<Value>> {
    Ok(conn
        .query_row(
            "SELECT date, value, source, at FROM org_values WHERE org_id = ?1 AND key = ?2 AND date <= ?3
             ORDER BY date DESC LIMIT 1",
            params![org, key, date],
            value_row,
        )
        .optional()?)
}

/// A figure's values from `from` on (every one when `from` is empty),
/// oldest first: `(date, value)`.
pub fn series(conn: &Connection, org: i64, key: &str, from: &str) -> Result<Vec<(String, f64)>> {
    let mut st = conn.prepare_cached(
        "SELECT date, value FROM org_values WHERE org_id = ?1 AND key = ?2 AND date >= ?3 ORDER BY date",
    )?;
    let rows = st.query_map(params![org, key, from], |r| Ok((r.get(0)?, r.get(1)?)))?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

/// What a plan says for `date`: a straight line between the plan's values
/// either side of it, its last value after its end, nothing before its start.
pub fn plan_at(plan: &[(String, f64)], date: &str) -> Option<f64> {
    let d = days_of(date)?;
    let mut before: Option<(i64, f64)> = None;
    for (pd, v) in plan {
        let Some(p) = days_of(pd) else { continue };
        if p == d {
            return Some(*v);
        }
        if p > d {
            let (b, bv) = before?;
            return Some(bv + (v - bv) * (d - b) as f64 / (p - b) as f64);
        }
        before = Some((p, *v));
    }
    before.map(|(_, v)| v)
}

// ---------- reading a figure ----------

/// A number as people read it: `45,210`, `3.4`, `0.125`.
pub fn fmt(v: f64) -> String {
    if !v.is_finite() {
        return "—".into();
    }
    let neg = v < 0.0;
    let a = v.abs();
    let (int, frac) = if a.fract().abs() < 1e-9 || a >= 1000.0 {
        (format!("{}", a.round() as i64), String::new())
    } else {
        let s = format!("{a:.3}");
        let s = s.trim_end_matches('0').trim_end_matches('.').to_string();
        match s.split_once('.') {
            Some((i, f)) => (i.to_string(), format!(".{f}")),
            None => (s, String::new()),
        }
    };
    let mut grouped = String::new();
    for (i, c) in int.chars().enumerate() {
        if i > 0 && (int.len() - i) % 3 == 0 {
            grouped.push(',');
        }
        grouped.push(c);
    }
    format!("{}{grouped}{frac}", if neg { "-" } else { "" })
}

/// A number from a field's words: `100000`, `1,00,000`, `45.5`. `None`
/// for anything else.
pub fn number_in(s: &str) -> Option<f64> {
    let t: String = s
        .trim()
        .chars()
        .filter(|c| *c != ',' && *c != '_')
        .collect();
    let t = t.trim_end_matches('%').trim();
    t.parse::<f64>().ok().filter(|v| v.is_finite())
}

/// One figure as Numbers lists it and an agent reads it.
#[derive(Serialize, Debug, Clone)]
pub struct Figure {
    pub key: String,
    pub title: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub unit: String,
    pub goal: Option<f64>,
    /// The plan figure's key, when there is one.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub plan: String,
    /// What the plan says for the newest value's date.
    pub planned: Option<f64>,
    pub latest: Option<Value>,
    /// The value 7 days before the newest, for "what moved".
    pub week_ago: Option<f64>,
    /// The figure's own Source field: where its values come from.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub source: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub watch: String,
    pub pinned: bool,
    /// `waiting` (no value yet), `behind plan`, `on plan`, `goal met`, or
    /// empty.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub state: String,
    /// The last values, oldest first, as many days as asked for.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub series: Vec<(String, f64)>,
}

/// A figure read from its record, with `days` of its values (none for 0).
pub fn figure(conn: &Connection, org: i64, r: &Record, days: i64, now: i64) -> Result<Figure> {
    let latest = latest(conn, org, &r.key)?;
    let goal = number_in(fact(&r.facts, "Goal"));
    let plan = key_of_figure(fact(&r.facts, "Plan")).unwrap_or_default();
    let planned = match (&latest, plan.is_empty()) {
        (Some(l), false) => plan_at(&series(conn, org, &plan, "")?, &l.date),
        _ => None,
    };
    let week_ago = match &latest {
        Some(l) => on_or_before(conn, org, &r.key, &days_before(&l.date, 7))?.map(|v| v.value),
        None => None,
    };
    let state = match (&latest, planned, goal) {
        (None, ..) => "waiting",
        (Some(l), _, Some(g)) if l.value >= g => "goal met",
        (Some(l), Some(p), _) if l.value < p => "behind plan",
        (Some(_), Some(_), _) => "on plan",
        _ => "",
    };
    let series = if days > 0 {
        series(conn, org, &r.key, &days_before(&today(now), days))?
    } else {
        Vec::new()
    };
    Ok(Figure {
        key: r.key.clone(),
        title: r.title.clone(),
        unit: fact(&r.facts, "Unit").to_string(),
        goal,
        plan,
        planned,
        latest,
        week_ago,
        source: fact(&r.facts, "Source").to_string(),
        watch: fact(&r.facts, "Watch").to_string(),
        pinned: !fact(&r.facts, "Pin").is_empty()
            && !fact(&r.facts, "Pin").eq_ignore_ascii_case("no"),
        state: state.to_string(),
        series,
    })
}

/// Every figure of an organization, by title, each with `days` of values.
pub fn figures(conn: &Connection, org: i64, days: i64, now: i64) -> Result<Vec<Figure>> {
    list(conn, org)?
        .iter()
        .filter(|r| r.kind == "number")
        .map(|r| figure(conn, org, r, days, now))
        .collect()
}

/// How long ago, in a word: `2 h ago`.
fn age(now: i64, at: i64) -> String {
    if at <= 0 {
        return "brought in".into();
    }
    crate::text::ago(now - at)
}

/// One figure as an agent reads it: `numbers/app-mau · App MAU · 45,210 on
/// 2026-12-13 · goal 100,000 · behind plan (52,000) · from counts API · 2 h ago`.
pub fn say_line(f: &Figure, now: i64) -> String {
    let mut out = format!("{} · {}", f.key, f.title);
    match &f.latest {
        None => out.push_str(" · no value yet"),
        Some(l) => {
            out.push_str(&format!(
                " · {}{} on {}",
                fmt(l.value),
                unit_of(&f.unit),
                l.date
            ));
            if let Some(w) = f.week_ago {
                if w != 0.0 {
                    out.push_str(&format!(
                        " ({:+.0}% in 7 days)",
                        (l.value - w) / w.abs() * 100.0
                    ));
                }
            }
        }
    }
    if let Some(g) = f.goal {
        out.push_str(&format!(" · goal {}", fmt(g)));
    }
    if !f.state.is_empty() && f.state != "waiting" {
        match f.planned {
            Some(p) => out.push_str(&format!(" · {} ({})", f.state, fmt(p))),
            None => out.push_str(&format!(" · {}", f.state)),
        }
    }
    let src = f
        .latest
        .as_ref()
        .map(|l| l.source.as_str())
        .filter(|s| !s.is_empty())
        .unwrap_or(&f.source);
    if !src.is_empty() {
        out.push_str(&format!(" · from {src}"));
    }
    if let Some(l) = &f.latest {
        out.push_str(&format!(" · {}", age(now, l.at)));
    }
    out
}

fn unit_of(u: &str) -> String {
    match u.trim() {
        "" => String::new(),
        "%" => "%".into(),
        u => format!(" {u}"),
    }
}

/// What an agent is handed under a figure it reads: its line and its last
/// fourteen values.
pub fn say(conn: &Connection, org: i64, r: &Record, now: i64) -> Result<String> {
    let f = figure(conn, org, r, 0, now)?;
    let mut out = format!("\n\nfigure: {}", say_line(&f, now));
    let last: Vec<(String, f64)> = {
        let mut v = series(conn, org, &r.key, "")?;
        let n = v.len().saturating_sub(14);
        v.drain(..n);
        v
    };
    if last.is_empty() {
        out.push_str("\nNo values yet. A collector or the user adds them (snyvi measure); you may with org_set and the field Value, from what you read.");
    } else {
        let vals: Vec<String> = last
            .iter()
            .map(|(d, v)| format!("{d} {}", fmt(*v)))
            .collect();
        out.push_str(&format!("\nlast values: {}", vals.join(" · ")));
    }
    Ok(out)
}

// ---------- measuring ----------

/// Who measures.
#[derive(Debug, Default)]
pub struct Who<'a> {
    /// `you` (the reader, the CLI, a script the reader allowed) or `agent`.
    pub who: &'a str,
    /// An agent's name, or the script's routine.
    pub by: &'a str,
}

/// What a `measure` did.
#[derive(Serialize, Debug)]
pub struct Measured {
    pub key: String,
    pub title: String,
    /// Values added.
    pub n: usize,
    pub latest: Option<Value>,
    /// Whether the figure was made by this call.
    pub made: bool,
    /// Watches this crossed.
    pub crossed: Vec<String>,
}

/// Values from text as a CSV gives them: `date,value` a line, with or
/// without a head, a value's thousands commas not allowed (the comma is the
/// file's). What is not a line is said, with its number.
pub fn parse_values(text: &str) -> Result<Vec<(String, f64)>> {
    let mut out = Vec::new();
    for (i, l) in text.lines().enumerate() {
        let l = l.trim();
        if l.is_empty() || (i == 0 && !l.starts_with(|c: char| c.is_ascii_digit())) {
            continue;
        }
        let mut parts = l.split(',');
        let (date, value) = (
            parts.next().unwrap_or("").trim(),
            parts.next().unwrap_or("").trim(),
        );
        let v = value.parse::<f64>().ok().filter(|v| v.is_finite());
        match (date_ok(date), v) {
            (true, Some(v)) => out.push((date.to_string(), v)),
            _ => {
                return refuse(format!(
                    "line {} is not `date,value` (2026-12-31,1234): {l}",
                    i + 1
                ))
            }
        }
    }
    Ok(out)
}

/// Add values to a figure: the one door. A figure that is not there yet is
/// made, titled from its name, when `make` (the CLI and a script do;
/// an agent proposes a figure first). Refused while paused, and below
/// propose on the access table: a script is the reader's, and still Pause
/// is their one stop.
#[allow(clippy::too_many_arguments)]
pub fn measure(
    conn: &Connection,
    root: &str,
    org: i64,
    name: &str,
    values: &[(String, f64)],
    source: &str,
    from: &Who<'_>,
    make: bool,
    now: i64,
) -> Result<Measured> {
    let Some(key) = key_of_figure(name) else {
        return refuse(format!(
            "\"{}\" is not a figure's name: lowercase letters, digits and dashes, like app-mau",
            name.trim()
        ));
    };
    if values.is_empty() {
        return refuse("no value to add: give one, or a CSV of `date,value` lines");
    }
    if values.len() > VALUES_PER_CALL {
        return refuse(format!("at most {VALUES_PER_CALL} values a call"));
    }
    if let Some((d, _)) = values.iter().find(|(d, _)| !date_ok(d)) {
        return refuse(format!("\"{d}\" is not a date as 2026-12-31"));
    }
    if run::paused(conn, org)? > 0 {
        return refuse(format!("{} Nothing was measured.", run::PAUSED));
    }
    if access::level(conn, org, "numbers")? < access::Level::Propose {
        return refuse("the access table has numbers below propose, so no value is added; only the user changes a level");
    }
    let source = clean_source(source);
    if source.is_empty() {
        return refuse(
            "a value needs `source`: where it was read (counts API, Instagram, a sheet)",
        );
    }
    if from.who == "agent" {
        let n: i64 = conn.query_row(
            "SELECT COUNT(*) FROM org_log WHERE org_id = ?1 AND who = 'agent' AND act = 'measured' AND at > ?2",
            params![org, now - 3600],
            |r| r.get(0),
        )?;
        if n >= MEASURES_PER_HOUR {
            return refuse(format!(
                "{MEASURES_PER_HOUR} values were added by agents here in the last hour; stop, and tell the user what is left"
            ));
        }
    }
    let mut made = false;
    let rec = match read(conn, root, org, &key)? {
        Some(w) => w.record,
        None if make => {
            let slug_part = key.trim_start_matches("numbers/");
            let d = Draft {
                kind: "number".into(),
                slug: slug_part.to_string(),
                title: titled(slug_part),
                facts: Some(vec![("Source".to_string(), source.clone())]),
                ..Default::default()
            };
            let w = write(conn, root, org, &d, from.by_or(from.who), now)?;
            log::add(
                conn,
                &log::Entry {
                    desk: org,
                    who: from.who,
                    by: from.by,
                    act: "wrote",
                    key: &w.record.key,
                    title: &w.record.title,
                    why: &format!("made by its first value, from {source}"),
                    before: None,
                    after: Some(&w.after),
                    ..Default::default()
                },
                now,
            )?;
            made = true;
            w.record
        }
        None => {
            return refuse(format!(
                "there is no figure {key}; org_propose one (kind number) first, or the user's `snyvi measure` makes it"
            ))
        }
    };
    let mut text = String::new();
    for (d, v) in values {
        text.push_str(&csv_line(d, Some(*v), &source, now));
    }
    append(root, &key, &text)?;
    rebuild(conn, root, org, &key)?;
    let latest = latest(conn, org, &key)?;
    let why = match (values.len(), &latest) {
        (1, _) => format!("{}: {} · from {source}", values[0].0, fmt(values[0].1)),
        (n, Some(l)) => format!(
            "{n} values, newest {}: {} · from {source}",
            l.date,
            fmt(l.value)
        ),
        (n, None) => format!("{n} values · from {source}"),
    };
    log::add(
        conn,
        &log::Entry {
            desk: org,
            who: from.who,
            by: from.by,
            act: "measured",
            key: &key,
            title: &rec.title,
            why: &why,
            before: None,
            after: Some(&text),
            ..Default::default()
        },
        now,
    )?;
    fill_goals(conn, root, org, &key, now)?;
    let crossed = watch::check_one(conn, root, org, &rec, now)?;
    Ok(Measured {
        key,
        title: rec.title,
        n: values.len(),
        latest,
        made,
        crossed,
    })
}

impl Who<'_> {
    fn by_or<'b>(&'b self, or: &'b str) -> &'b str {
        if self.by.is_empty() {
            or
        } else {
            self.by
        }
    }
}

/// An agent's `org_set numbers/<slug> Value <v>`: `1234`, or `1234 on
/// 2026-12-12` for another day than today.
#[allow(clippy::too_many_arguments)]
pub fn set_value(
    conn: &Connection,
    root: &str,
    org: i64,
    key: &str,
    value: &str,
    source: &str,
    by: &str,
    now: i64,
) -> Result<Record> {
    let v = value.trim();
    let (num, date) = match v.split_once(" on ") {
        Some((n, d)) => (n.trim(), d.trim().to_string()),
        None => (v, today(now)),
    };
    let Some(n) = number_in(num) else {
        return refuse(
            "Value is a number alone, like 1234, or `1234 on 2026-12-12` for another day",
        );
    };
    let from = Who {
        who: "agent",
        by: if by.is_empty() { "agent" } else { by },
    };
    let m = measure(
        conn,
        root,
        org,
        key,
        &[(date, n)],
        source,
        &from,
        false,
        now,
    )?;
    read(conn, root, org, &m.key)?
        .map(|w| w.record)
        .context("a figure just measured")
}

/// Take back what one `measured` line added: an undo line for each of its
/// dates. Refused when a date was measured again since, which the reader
/// then sets by hand.
pub fn undo(
    conn: &Connection,
    root: &str,
    org: i64,
    key: &str,
    added: &str,
    now: i64,
) -> Result<()> {
    let lines = parse_csv(added);
    let have = fold(&parse_csv(
        &fs::read_to_string(csv_path(root, key)).unwrap_or_default(),
    ));
    for l in &lines {
        let Some(v) = l.value else { continue };
        match have.get(&l.date) {
            Some((hv, hs, ha)) if *hv == v && *hs == l.source && *ha == l.at => {}
            _ => {
                return refuse(format!(
                    "{} was measured again since that line, so it cannot be taken back whole",
                    l.date
                ))
            }
        }
    }
    let mut text = String::new();
    for l in lines.iter().filter(|l| l.value.is_some()) {
        text.push_str(&csv_line(&l.date, None, "undo", now));
    }
    append(root, key, &text)?;
    rebuild(conn, root, org, key)?;
    fill_goals(conn, root, org, key, now)?;
    Ok(())
}

/// Each goal whose `Measure` names this figure: its `Progress` written from
/// the figure's newest value, the figure as its source.
fn fill_goals(conn: &Connection, root: &str, org: i64, key: &str, now: i64) -> Result<()> {
    let Some(l) = latest(conn, org, key)? else {
        return Ok(());
    };
    let unit = read(conn, root, org, key)?
        .map(|w| fact(&w.record.facts, "Unit").to_string())
        .unwrap_or_default();
    let goals: Vec<Record> = list(conn, org)?
        .into_iter()
        .filter(|r| {
            r.kind == "goal" && key_of_figure(fact(&r.facts, "Measure")).as_deref() == Some(key)
        })
        .collect();
    for g in goals {
        let target = number_in(fact(&g.facts, "Target"));
        let progress = match target {
            Some(t) if t != 0.0 => format!(
                "{}{} of {} ({:.0}%) on {}",
                fmt(l.value),
                unit_of(&unit),
                fmt(t),
                l.value / t * 100.0,
                l.date
            ),
            _ => format!("{}{} on {}", fmt(l.value), unit_of(&unit), l.date),
        };
        if fact(&g.facts, "Progress") == progress {
            continue;
        }
        let Some(w) = read(conn, root, org, &g.key)? else {
            continue;
        };
        let mut facts = w.record.facts.clone();
        put(&mut facts, "Progress", &progress);
        let d = Draft {
            kind: "goal".into(),
            slug: g.key.trim_start_matches("goals/").to_string(),
            title: w.record.title.clone(),
            state: w.record.state.clone(),
            body: w.body.clone(),
            facts: Some(facts),
        };
        let wr = write(conn, root, org, &d, "snyvi", now)?;
        let src = fields::Source {
            by: "snyvi",
            source: key,
            confirmed: true,
        };
        fields::note(conn, org, &g.key, ("Progress", &progress), &src, now)?;
        log::add(
            conn,
            &log::Entry {
                desk: org,
                who: "snyvi",
                by: "snyvi",
                act: "set",
                key: &g.key,
                title: &wr.record.title,
                why: &format!("Progress: {progress} · from {key}"),
                before: wr.before.as_deref(),
                after: Some(&wr.after),
                ..Default::default()
            },
            now,
        )?;
    }
    Ok(())
}

/// A figure's first title from the name a collector measured it by:
/// `app-back-day1` is "App back day1". The reader renames it as any record.
pub(super) fn titled(slug: &str) -> String {
    let words = slug.replace(['-', '_'], " ");
    let mut c = words.chars();
    match c.next() {
        Some(f) => f.to_uppercase().collect::<String>() + c.as_str(),
        None => words,
    }
}
