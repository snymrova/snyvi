//! 1.71: an organization's records (plan 9a256f6332, release 1).
//!
//! An organization is a desk, and what it knows is kept as records: a page
//! about the business, a person, a page of knowledge. A record is a plain
//! Markdown file under `org/` in the desk's folder, with a short head:
//!
//! ```text
//! ---
//! kind: person
//! title: Meera Shah
//! state: member
//! ---
//! Joined in March. See [[knowledge/night-routine]].
//! ```
//!
//! The files are the truth. SQLite holds an index of them (`org_records`),
//! their search text (`org_fts`) and the links one names in another
//! (`org_links`), and `reindex` rebuilds a row from its file, never the other
//! way: a record edited by hand in an editor is the record.
//!
//! Every write comes through `write`, which is called from two places only:
//! the reader's own save, and `propose` once the access table (`access`) or
//! the reader's yes allows it. Each lands in the log (`log`) with what the
//! file said before, so a record changes and its history does not.
//!
//! A path is made here from a kind's folder and a slug this file cut, never
//! from a string a caller sent: `key_path` is the one place a key becomes a
//! path, and it takes only what `parse_key` let through.

use anyhow::{Context, Result};
use rusqlite::{params, Connection, OptionalExtension};
use serde::Serialize;
use std::fs;
use std::path::{Path, PathBuf};

pub mod access;
pub mod log;
pub mod propose;

#[cfg(test)]
mod tests;

/// Version 43 of `store::MIGRATIONS`. No table here points at `desks` by a
/// foreign key: a reset empties them by name (`clear`).
pub const SCHEMA_1_71: &str = "
CREATE TABLE org_records (
  id INTEGER PRIMARY KEY,
  desk_id INTEGER NOT NULL,
  key TEXT NOT NULL,
  kind TEXT NOT NULL,
  title TEXT NOT NULL,
  state TEXT NOT NULL DEFAULT '',
  updated_at INTEGER NOT NULL,
  updated_by TEXT NOT NULL DEFAULT '',
  mtime INTEGER NOT NULL DEFAULT 0,
  size INTEGER NOT NULL DEFAULT 0,
  removed_at INTEGER NOT NULL DEFAULT 0,
  UNIQUE(desk_id, key)
);
CREATE INDEX org_records_changed ON org_records(desk_id, updated_at);
CREATE TABLE org_links (
  from_id INTEGER NOT NULL,
  to_key TEXT NOT NULL,
  UNIQUE(from_id, to_key)
);
CREATE VIRTUAL TABLE org_fts USING fts5(title, body, tokenize='unicode61');
CREATE TABLE org_access (
  desk_id INTEGER NOT NULL,
  feature TEXT NOT NULL,
  level INTEGER NOT NULL,
  budget INTEGER NOT NULL DEFAULT 6000,
  set_at INTEGER NOT NULL DEFAULT 0,
  PRIMARY KEY(desk_id, feature)
);
CREATE TABLE org_log (
  id INTEGER PRIMARY KEY,
  desk_id INTEGER NOT NULL,
  at INTEGER NOT NULL,
  who TEXT NOT NULL,
  by TEXT NOT NULL DEFAULT '',
  act TEXT NOT NULL,
  key TEXT NOT NULL DEFAULT '',
  title TEXT NOT NULL DEFAULT '',
  why TEXT NOT NULL DEFAULT '',
  before TEXT,
  after TEXT,
  proposal INTEGER NOT NULL DEFAULT 0
);
CREATE INDEX org_log_desk ON org_log(desk_id, at);
CREATE TABLE org_proposals (
  id INTEGER PRIMARY KEY,
  desk_id INTEGER NOT NULL,
  key TEXT NOT NULL,
  kind TEXT NOT NULL,
  title TEXT NOT NULL,
  state TEXT NOT NULL DEFAULT '',
  body TEXT NOT NULL,
  why TEXT NOT NULL,
  read TEXT NOT NULL DEFAULT '[]',
  by TEXT NOT NULL DEFAULT '',
  pane TEXT NOT NULL DEFAULT '',
  created_at INTEGER NOT NULL,
  answered_at INTEGER NOT NULL DEFAULT 0,
  answer TEXT NOT NULL DEFAULT '',
  said TEXT NOT NULL DEFAULT '',
  told_at INTEGER NOT NULL DEFAULT 0
);
CREATE INDEX org_proposals_desk ON org_proposals(desk_id, answered_at);
";

/// Every row of every organization, gone: a reset's part of this file. The
/// files under `org/` are the reader's own and stay where they are.
pub fn clear(conn: &Connection) -> Result<()> {
    conn.execute_batch(
        "DELETE FROM org_fts; DELETE FROM org_links; DELETE FROM org_records; DELETE FROM org_access;
         DELETE FROM org_log; DELETE FROM org_proposals;",
    )?;
    Ok(())
}

/// The folder in a desk's root that holds its records.
pub const DIR: &str = "org";
/// How long a title is, at most.
pub const TITLE_CHARS: usize = 160;
/// How long a state is, at most: a word or two ("member", "quiet").
pub const STATE_CHARS: usize = 40;
/// How large one record's body is, at most. A record is a page, not a file store.
pub const BODY_BYTES: usize = 64 * 1024;
/// How many files one `reindex` reads, at most.
const REINDEX_FILES: usize = 5000;

/// A kind of record: its name in a file's head, the feature whose row of the
/// access table governs it, and its folder under `org/` (none for the one
/// About page).
pub struct Kind {
    pub name: &'static str,
    pub feature: &'static str,
    pub dir: &'static str,
}

/// The kinds of the first version. Work, Conversations and the rest arrive
/// with their screens.
pub const KINDS: &[Kind] = &[
    Kind {
        name: "about",
        feature: "about",
        dir: "",
    },
    Kind {
        name: "person",
        feature: "people",
        dir: "people",
    },
    Kind {
        name: "page",
        feature: "knowledge",
        dir: "knowledge",
    },
];

pub fn kind(name: &str) -> Option<&'static Kind> {
    KINDS.iter().find(|k| k.name == name)
}

/// What a caller got wrong, in words it can be told: a kind there is not, a
/// record with no title, a level that does not allow it. Apart from an error
/// of ours, which is a 500.
#[derive(Debug)]
pub struct Refused(pub String);

impl std::fmt::Display for Refused {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for Refused {}

pub(crate) fn refuse<T>(why: impl Into<String>) -> Result<T> {
    Err(Refused(why.into()).into())
}

/// One record, as a list shows it: no body.
#[derive(Serialize, Debug, Clone, PartialEq)]
pub struct Record {
    pub id: i64,
    /// `about`, `people/meera-shah`: its file under `org/`, without `.md`.
    pub key: String,
    pub kind: String,
    pub title: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub state: String,
    pub updated_at: i64,
    /// An agent's name, `you`, or `file` for an edit made outside snyvi.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub updated_by: String,
}

const RECORD_COLS: &str = "id, key, kind, title, state, updated_at, updated_by";

fn record_row(r: &rusqlite::Row<'_>) -> rusqlite::Result<Record> {
    Ok(Record {
        id: r.get(0)?,
        key: r.get(1)?,
        kind: r.get(2)?,
        title: r.get(3)?,
        state: r.get(4)?,
        updated_at: r.get(5)?,
        updated_by: r.get(6)?,
    })
}

/// A record to write: what the reader typed, or what an agent proposed.
#[derive(Debug, Clone, Default)]
pub struct Draft {
    pub kind: String,
    /// Empty for a new record: cut from the title.
    pub slug: String,
    pub title: String,
    pub state: String,
    pub body: String,
}

/// A write that landed: the record, and the file's text before and after.
#[derive(Debug)]
pub struct Written {
    pub record: Record,
    pub before: Option<String>,
    pub after: String,
}

/// A slug for a file name: letters and digits lowercased, with single
/// hyphens between. Every ASCII character that is not a letter or a digit
/// is a break, which is every character a path or a shell reads: nothing
/// here can leave a folder. Past ASCII only spaces and controls break, so a
/// name in Devanagari keeps the vowel signs that are not "letters".
pub fn slug(s: &str) -> String {
    let mut out = String::new();
    for c in s.trim().chars() {
        let keep = if c.is_ascii() {
            c.is_ascii_alphanumeric()
        } else {
            !c.is_whitespace() && !c.is_control()
        };
        if keep {
            out.extend(c.to_lowercase());
        } else if !out.is_empty() && !out.ends_with('-') {
            out.push('-');
        }
        if out.chars().count() >= 60 {
            break;
        }
    }
    let out = out.trim_end_matches('-').to_string();
    // A name Windows keeps for a device is no file there.
    const KEPT: &[&str] = &["con", "prn", "aux", "nul"];
    let device = |s: &str| {
        s.strip_prefix("com")
            .or_else(|| s.strip_prefix("lpt"))
            .is_some_and(|n| n.len() == 1 && n.chars().all(|c| c.is_ascii_digit()))
    };
    if KEPT.contains(&out.as_str()) || device(&out) {
        format!("{out}-1")
    } else {
        out
    }
}

/// A key taken apart, when it is one this file could have made: a kind and
/// a slug that `slug` leaves as it is.
pub fn parse_key(key: &str) -> Option<(&'static Kind, &str)> {
    if key == "about" {
        return kind("about").map(|k| (k, "about"));
    }
    let (dir, s) = key.split_once('/')?;
    let k = KINDS.iter().find(|k| !k.dir.is_empty() && k.dir == dir)?;
    (!s.is_empty() && slug(s) == s).then_some((k, s))
}

fn key_of(k: &Kind, s: &str) -> String {
    if k.dir.is_empty() {
        k.name.to_string()
    } else {
        format!("{}/{s}", k.dir)
    }
}

/// Where a key's file is. The key has been through `parse_key`.
fn key_path(root: &str, key: &str) -> PathBuf {
    let mut p = Path::new(root).join(DIR);
    for part in key.split('/') {
        p.push(part);
    }
    p.set_extension("md");
    p
}

/// A file's head and where its body starts: the `key: value` lines between
/// two `---`. No head is no head, and the whole file is the body.
fn head(text: &str) -> (Vec<(&str, &str)>, usize) {
    let mut lines = text.split_inclusive('\n');
    let Some(first) = lines.next().filter(|l| l.trim_end() == "---") else {
        return (Vec::new(), 0);
    };
    let mut at = first.len();
    let mut pairs = Vec::new();
    for line in lines {
        at += line.len();
        let l = line.trim_end();
        if l == "---" {
            return (pairs, at);
        }
        if let Some((k, v)) = l.split_once(':') {
            pairs.push((k.trim(), v.trim()));
        }
    }
    (Vec::new(), 0)
}

fn one_line(s: &str, chars: usize) -> String {
    s.split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .chars()
        .take(chars)
        .collect()
}

/// The file a record is kept as.
fn compose(k: &Kind, title: &str, state: &str, body: &str) -> String {
    let mut s = format!("---\nkind: {}\ntitle: {title}\n", k.name);
    if !state.is_empty() {
        s.push_str(&format!("state: {state}\n"));
    }
    s.push_str("---\n");
    s.push_str(body.trim_start_matches('\n'));
    if !s.ends_with('\n') {
        s.push('\n');
    }
    s
}

/// The keys a body links to: every `[[key]]` whose key is one.
fn links(body: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut rest = body;
    while let Some(i) = rest.find("[[") {
        rest = &rest[i + 2..];
        let Some(j) = rest.find("]]") else { break };
        let key = rest[..j].trim();
        if parse_key(key).is_some() && !out.iter().any(|k| k == key) {
            out.push(key.to_string());
        }
        rest = &rest[j + 2..];
    }
    out
}

fn stat(path: &Path) -> (i64, i64) {
    let Ok(m) = fs::metadata(path) else {
        return (0, 0);
    };
    let mtime = m
        .modified()
        .ok()
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map_or(0, |d| d.as_millis() as i64);
    (mtime, m.len() as i64)
}

/// A row of the index made to say what a file says, and its search text and
/// links with it.
#[allow(clippy::too_many_arguments)]
fn index(
    conn: &Connection,
    desk: i64,
    key: &str,
    k: &Kind,
    title: &str,
    state: &str,
    body: &str,
    by: &str,
    now: i64,
    at: (i64, i64),
) -> Result<Record> {
    conn.execute(
        "INSERT INTO org_records(desk_id, key, kind, title, state, updated_at, updated_by, mtime, size)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)
         ON CONFLICT(desk_id, key) DO UPDATE SET kind = ?3, title = ?4, state = ?5, updated_at = ?6,
           updated_by = ?7, mtime = ?8, size = ?9, removed_at = 0",
        params![desk, key, k.name, title, state, now, by, at.0, at.1],
    )?;
    let rec = conn.query_row(
        &format!("SELECT {RECORD_COLS} FROM org_records WHERE desk_id = ?1 AND key = ?2"),
        params![desk, key],
        record_row,
    )?;
    conn.execute("DELETE FROM org_fts WHERE rowid = ?1", params![rec.id])?;
    conn.execute(
        "INSERT INTO org_fts(rowid, title, body) VALUES (?1, ?2, ?3)",
        params![rec.id, title, body],
    )?;
    conn.execute("DELETE FROM org_links WHERE from_id = ?1", params![rec.id])?;
    for to in links(body) {
        conn.execute(
            "INSERT OR IGNORE INTO org_links(from_id, to_key) VALUES (?1, ?2)",
            params![rec.id, to],
        )?;
    }
    Ok(rec)
}

/// A draft checked and given its key: the kind, the key, and the title,
/// state and body as they will be written.
pub(crate) fn settle(d: &Draft) -> Result<(&'static Kind, String, String, String, String)> {
    let Some(k) = kind(d.kind.trim()) else {
        let names: Vec<&str> = KINDS.iter().map(|k| k.name).collect();
        return refuse(format!(
            "there is no kind \"{}\"; the kinds are {}",
            d.kind.trim(),
            names.join(", ")
        ));
    };
    let title = one_line(&d.title, TITLE_CHARS);
    if title.is_empty() {
        return refuse("a record needs a title");
    }
    if d.body.len() > BODY_BYTES {
        return refuse(format!(
            "a record's body is at most {} KB; this one is {} KB",
            BODY_BYTES / 1024,
            d.body.len() / 1024
        ));
    }
    let s = if k.dir.is_empty() {
        k.name.to_string()
    } else if d.slug.trim().is_empty() {
        slug(&title)
    } else {
        slug(&d.slug)
    };
    if s.is_empty() {
        return refuse("the title has no letter or digit to name the file by");
    }
    let state = one_line(&d.state, STATE_CHARS);
    Ok((k, key_of(k, &s), title, state, d.body.clone()))
}

/// Write a record: its file, then its row. `by` is who, for the row; the
/// caller logs it. The file goes down whole beside its place and is moved
/// in, so a crash leaves the old one or the new one.
pub fn write(
    conn: &Connection,
    root: &str,
    desk: i64,
    d: &Draft,
    by: &str,
    now: i64,
) -> Result<Written> {
    let (k, key, title, state, body) = settle(d)?;
    let path = key_path(root, &key);
    let dir = path.parent().context("a record's folder")?;
    fs::create_dir_all(dir).with_context(|| format!("making {}", dir.display()))?;
    // `org/` or a folder in it linked to somewhere else is not ours to write through.
    let (real_root, real_dir) = (fs::canonicalize(root)?, fs::canonicalize(dir)?);
    if !real_dir.starts_with(&real_root) {
        return refuse("the records folder points outside this desk's folder");
    }
    let before = fs::read_to_string(&path).ok();
    let after = compose(k, &title, &state, &body);
    let name = path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("record");
    let tmp = dir.join(format!(".{name}.tmp"));
    fs::write(&tmp, &after).with_context(|| format!("writing {}", tmp.display()))?;
    fs::rename(&tmp, &path).with_context(|| format!("placing {}", path.display()))?;
    let record = index(
        conn,
        desk,
        &key,
        k,
        &title,
        &state,
        &body,
        by,
        now,
        stat(&path),
    )?;
    Ok(Written {
        record,
        before,
        after,
    })
}

/// Bring the index to what the files say: a file new or changed since its
/// row was written is read again, and a row whose file is gone is marked
/// removed (and comes back with the file). Cheap when nothing moved: one
/// stat a file. A hand edit that keeps a file's size inside one tick of the
/// clock is not seen until the next one.
pub fn reindex(conn: &Connection, root: &str, desk: i64, now: i64) -> Result<usize> {
    let base = Path::new(root).join(DIR);
    let mut have: Vec<(String, i64, i64)> = Vec::new();
    {
        let mut st = conn.prepare(
            "SELECT key, mtime, size FROM org_records WHERE desk_id = ?1 AND removed_at = 0",
        )?;
        for row in st.query_map(params![desk], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))? {
            have.push(row?);
        }
    }
    let mut seen: Vec<String> = Vec::new();
    let mut changed = 0;
    for k in KINDS {
        let files: Vec<PathBuf> = if k.dir.is_empty() {
            vec![base.join(format!("{}.md", k.name))]
        } else {
            let Ok(dir) = fs::read_dir(base.join(k.dir)) else {
                continue;
            };
            dir.flatten().map(|e| e.path()).collect()
        };
        for path in files {
            if seen.len() >= REINDEX_FILES {
                break;
            }
            let Some(stem) = path.file_stem().and_then(|s| s.to_str()) else {
                continue;
            };
            if path.extension().and_then(|e| e.to_str()) != Some("md") || stem.starts_with('.') {
                continue;
            }
            let key = key_of(k, stem);
            if parse_key(&key).is_none() || !path.is_file() {
                continue;
            }
            let at = stat(&path);
            seen.push(key.clone());
            if have.iter().any(|(h, m, s)| *h == key && (*m, *s) == at) {
                continue;
            }
            let Ok(text) = fs::read_to_string(&path) else {
                continue;
            };
            let (pairs, body_at) = head(&text);
            let get = |name: &str| pairs.iter().find(|(k, _)| *k == name).map(|(_, v)| *v);
            let body = &text[body_at..];
            let title = get("title")
                .map(|t| one_line(t, TITLE_CHARS))
                .filter(|t| !t.is_empty())
                .or_else(|| crate::frontmatter::title(body).map(|t| one_line(&t, TITLE_CHARS)))
                .unwrap_or_else(|| stem.replace('-', " "));
            let state = one_line(get("state").unwrap_or(""), STATE_CHARS);
            index(conn, desk, &key, k, &title, &state, body, "file", now, at)?;
            changed += 1;
        }
    }
    for (key, _, _) in have.iter().filter(|(k, _, _)| !seen.contains(k)) {
        conn.execute(
            "UPDATE org_records SET removed_at = ?3 WHERE desk_id = ?1 AND key = ?2",
            params![desk, key, now],
        )?;
        changed += 1;
    }
    Ok(changed)
}

/// Every record of a desk, by kind and then by title.
pub fn list(conn: &Connection, desk: i64) -> Result<Vec<Record>> {
    let mut st = conn.prepare(&format!(
        "SELECT {RECORD_COLS} FROM org_records WHERE desk_id = ?1 AND removed_at = 0
         ORDER BY kind, title COLLATE NOCASE"
    ))?;
    let rows = st.query_map(params![desk], record_row)?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

/// One record whole: its row, its body, the keys it links to and the keys
/// of those that link to it.
#[derive(Serialize, Debug)]
pub struct Whole {
    #[serde(flatten)]
    pub record: Record,
    pub body: String,
    pub links: Vec<String>,
    pub linked_from: Vec<String>,
}

pub fn read(conn: &Connection, root: &str, desk: i64, key: &str) -> Result<Option<Whole>> {
    if parse_key(key).is_none() {
        return Ok(None);
    }
    let rec = conn
        .query_row(
            &format!(
                "SELECT {RECORD_COLS} FROM org_records WHERE desk_id = ?1 AND key = ?2 AND removed_at = 0"
            ),
            params![desk, key],
            record_row,
        )
        .optional()?;
    let Some(record) = rec else { return Ok(None) };
    let Ok(text) = fs::read_to_string(key_path(root, key)) else {
        return Ok(None);
    };
    let body = text[head(&text).1..].to_string();
    let mut st = conn.prepare(
        "SELECT r.key FROM org_links l JOIN org_records r ON r.id = l.from_id
         WHERE r.desk_id = ?1 AND l.to_key = ?2 AND r.removed_at = 0 ORDER BY r.key",
    )?;
    let linked_from = st
        .query_map(params![desk, key], |r| r.get(0))?
        .collect::<rusqlite::Result<_>>()?;
    Ok(Some(Whole {
        links: links(&body),
        record,
        body,
        linked_from,
    }))
}

/// A record a search found, with the words around the match.
#[derive(Serialize, Debug)]
pub struct Hit {
    #[serde(flatten)]
    pub record: Record,
    pub line: String,
}

/// Search a desk's records. The words are matched as prefixes and all must
/// be there; anything that is not a letter or a digit only separates them,
/// so no caller's text reaches the query language.
pub fn find(conn: &Connection, desk: i64, q: &str, limit: usize) -> Result<Vec<Hit>> {
    let words: Vec<String> = q
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .take(8)
        .map(|w| format!("\"{w}\"*"))
        .collect();
    if words.is_empty() {
        return Ok(Vec::new());
    }
    let cols = RECORD_COLS
        .split(", ")
        .map(|c| format!("r.{c}"))
        .collect::<Vec<_>>()
        .join(", ");
    let mut st = conn.prepare(&format!(
        "SELECT {cols}, snippet(org_fts, 1, '', '', ' … ', 14)
         FROM org_fts JOIN org_records r ON r.id = org_fts.rowid
         WHERE org_fts MATCH ?1 AND r.desk_id = ?2 AND r.removed_at = 0
         ORDER BY rank LIMIT ?3"
    ))?;
    let rows = st.query_map(params![words.join(" "), desk, limit as i64], |r| {
        Ok(Hit {
            record: record_row(r)?,
            line: one_line(&r.get::<_, String>(7)?, 240),
        })
    })?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

/// What changed after `since`, newest first.
pub fn changed_since(
    conn: &Connection,
    desk: i64,
    since: i64,
    limit: usize,
) -> Result<Vec<Record>> {
    let mut st = conn.prepare(&format!(
        "SELECT {RECORD_COLS} FROM org_records WHERE desk_id = ?1 AND removed_at = 0 AND updated_at > ?2
         ORDER BY updated_at DESC, id DESC LIMIT ?3"
    ))?;
    let rows = st.query_map(params![desk, since, limit as i64], record_row)?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

/// How many records a desk holds of each kind, in `KINDS`' order.
pub fn counts(conn: &Connection, desk: i64) -> Result<Vec<(&'static str, i64)>> {
    let mut out = Vec::new();
    for k in KINDS {
        let n = conn.query_row(
            "SELECT COUNT(*) FROM org_records WHERE desk_id = ?1 AND kind = ?2 AND removed_at = 0",
            params![desk, k.name],
            |r| r.get(0),
        )?;
        out.push((k.feature, n));
    }
    Ok(out)
}

/// How many words of About a brief carries.
const BRIEF_ABOUT_WORDS: usize = 120;

/// What an agent is handed before it reads anything (screen 46): the
/// business in a few lines, how far it may go, what the reader answered
/// since it last asked, and what it was not shown. Short on purpose: the
/// records themselves are a call away.
pub fn brief(conn: &Connection, root: &str, desk: i64, name: &str, now: i64) -> Result<String> {
    let mut out = format!("{name} · organization brief\n\nABOUT\n");
    let table = access::table(conn, desk)?;
    let may = |feature: &str| {
        table
            .iter()
            .find(|r| r.feature == feature)
            .map_or(access::DEFAULT, |r| r.level)
    };
    if may("about") < access::Level::Read {
        out.push_str("Not shown to agents.\n");
    } else {
        match read(conn, root, desk, "about")? {
            Some(w) => {
                let words: Vec<&str> = w.body.split_whitespace().collect();
                out.push_str(&words[..words.len().min(BRIEF_ABOUT_WORDS)].join(" "));
                out.push_str(if words.len() > BRIEF_ABOUT_WORDS {
                    " … (org_read about has the rest)\n"
                } else {
                    "\n"
                });
            }
            None => out.push_str(
                "There is no About page yet. Ask the user what the business is, then propose one (kind about).\n",
            ),
        }
    }
    out.push_str("\nYOUR LEVEL\n");
    let levels: Vec<String> = table
        .iter()
        .map(|r| format!("{}: {}", r.feature, r.level.name()))
        .collect();
    out.push_str(&levels.join(" · "));
    out.push_str(
        "\nread: you may read. propose: your change waits for the user's yes. do: it is written at once and logged. Only the user changes a level.\n",
    );
    out.push_str("\nRECORDS\n");
    let counts: Vec<String> = counts(conn, desk)?
        .into_iter()
        .filter(|(f, _)| *f != "about" && may(f) >= access::Level::Read)
        .map(|(f, n)| format!("{n} {f}"))
        .collect();
    out.push_str(&counts.join(" · "));
    out.push('\n');
    let answers = propose::tell(conn, desk, now)?;
    if !answers.is_empty() {
        out.push_str("\nANSWERED SINCE YOU LAST ASKED\n");
        for a in answers {
            let said = if a.said.is_empty() {
                String::new()
            } else {
                format!(": \"{}\"", a.said)
            };
            out.push_str(&format!("#{} {} · {}{said}\n", a.id, a.key, a.answer));
        }
    }
    let waiting = propose::waiting(conn, desk)?.len();
    if waiting > 0 {
        out.push_str(&format!(
            "\nWAITING FOR THE USER\n{waiting} proposed changes not answered yet. Do not propose them again.\n"
        ));
    }
    let hidden: Vec<&str> = table
        .iter()
        .filter(|r| r.level < access::Level::Read)
        .map(|r| r.feature.as_str())
        .collect();
    if !hidden.is_empty() {
        out.push_str(&format!(
            "\nNOT READ\n{}: no access. Say so when an answer would have needed it.\n",
            hidden.join(", ")
        ));
    }
    out.push_str("\nNEXT\norg_find · org_read · org_changed · org_propose\n");
    Ok(out)
}
