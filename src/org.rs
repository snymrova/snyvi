//! 1.77: desks in an organization (plan d97a1140ca). 2.6 (plan
//! e7ba646c34): an organization is a group, and that is all it is -- a name
//! above its desks, the keys they get (`crate::vault`) and an About page
//! their new sessions are told (`about`). The records it kept through 2.5
//! are in `past`.
//!
//! Every desk is in exactly one (`org_desks`, the desk its primary key), and
//! an organization has a folder of its own (`root`). This file owns the two
//! tables and the one place a desk becomes its organization (`of`).
//!
//! An organization made in 1.77 or later has its folder under snyvi's data
//! folder (`<data>/orgs/<id>/`), outside every git repository. One carried
//! over from 1.76 keeps its files where they are, `<desk>/org/`, and that
//! folder is written into the repository's own `.git/info/exclude` so a
//! `git add -A` does not publish them (`exclude`).
//!
//! An agent never calls anything here that writes: making an organization,
//! naming it and moving a desk are the reader's, behind the capability.

pub mod about;
pub mod past;

use anyhow::{Context, Result};
use rusqlite::{params, Connection, OptionalExtension};
use serde::Serialize;
use std::path::{Path, PathBuf};

/// What a caller got wrong, in words it can be told: a name taken, a desk
/// that is not there. Apart from an error of ours, which is a 500.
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

/// Version 48 of `store::MIGRATIONS`, in this order:
///
/// 1. Each 1.76 organization (a desk that was opened as one, or holds a
///    record) becomes an organization **with the desk's own id**, so none of
///    its rows has to be rewritten, and with its files where they are. One
///    that was taken out of view arrives removed; nothing is deleted.
/// 2. Each of those desks, unless it was taken out of view, is in its own
///    organization.
/// 3. Personal takes every other desk, open or closed. Its id is past every
///    desk's, so a stray `org_*` row of a desk that was never an
///    organization cannot become Personal's.
/// 4. `desk_id` becomes `org_id` in every `org_*` table (the indexes and the
///    UNIQUE and PRIMARY KEY clauses follow the rename), and the four tables
///    an agent writes to say which desk it was in (`tag`).
///
/// With no desks (a new install) nothing is made; first open makes the
/// organization. A 1.76 binary cannot read these tables afterwards.
pub const SCHEMA_1_77: &str = "
CREATE TABLE orgs (
  id INTEGER PRIMARY KEY,
  name TEXT NOT NULL,
  root TEXT NOT NULL DEFAULT '',
  personal INTEGER NOT NULL DEFAULT 0,
  created_at INTEGER NOT NULL DEFAULT 0,
  removed_at INTEGER NOT NULL DEFAULT 0
);
CREATE TABLE org_desks (
  desk_id INTEGER PRIMARY KEY,
  org_id INTEGER NOT NULL,
  added_at INTEGER NOT NULL DEFAULT 0
);
CREATE INDEX org_desks_org ON org_desks(org_id);
INSERT INTO orgs (id, name, root, personal, created_at, removed_at)
  SELECT d.id, d.name, d.root || '/org', 0,
         COALESCE((SELECT s.opened_at FROM org_state s WHERE s.desk_id = d.id), d.created_at),
         COALESCE((SELECT s.left_at FROM org_state s WHERE s.desk_id = d.id), 0)
  FROM desks d
  WHERE EXISTS (SELECT 1 FROM org_state s WHERE s.desk_id = d.id)
     OR EXISTS (SELECT 1 FROM org_records r WHERE r.desk_id = d.id AND r.removed_at = 0);
INSERT INTO org_desks (desk_id, org_id, added_at)
  SELECT o.id, o.id, o.created_at FROM orgs o WHERE o.removed_at = 0;
INSERT INTO orgs (id, name, root, personal, created_at)
  SELECT (SELECT MAX(m) FROM (SELECT MAX(id) AS m FROM desks UNION ALL SELECT MAX(id) FROM orgs)) + 1,
         'Personal', '', 1, CAST(strftime('%s','now') AS INTEGER)
  WHERE EXISTS (SELECT 1 FROM desks WHERE id NOT IN (SELECT desk_id FROM org_desks));
INSERT INTO org_desks (desk_id, org_id, added_at)
  SELECT d.id, (SELECT id FROM orgs WHERE personal = 1), d.created_at
  FROM desks d WHERE d.id NOT IN (SELECT desk_id FROM org_desks);
ALTER TABLE org_records RENAME COLUMN desk_id TO org_id;
ALTER TABLE org_access RENAME COLUMN desk_id TO org_id;
ALTER TABLE org_log RENAME COLUMN desk_id TO org_id;
ALTER TABLE org_proposals RENAME COLUMN desk_id TO org_id;
ALTER TABLE org_state RENAME COLUMN desk_id TO org_id;
ALTER TABLE org_gaps RENAME COLUMN desk_id TO org_id;
ALTER TABLE org_reads RENAME COLUMN desk_id TO org_id;
ALTER TABLE org_out RENAME COLUMN desk_id TO org_id;
ALTER TABLE org_next RENAME COLUMN desk_id TO org_id;
ALTER TABLE org_runs RENAME COLUMN desk_id TO org_id;
ALTER TABLE org_used RENAME COLUMN desk_id TO org_id;
ALTER TABLE org_rules RENAME COLUMN desk_id TO org_id;
ALTER TABLE org_proposals ADD COLUMN from_desk INTEGER NOT NULL DEFAULT 0;
ALTER TABLE org_gaps ADD COLUMN from_desk INTEGER NOT NULL DEFAULT 0;
ALTER TABLE org_log ADD COLUMN from_desk INTEGER NOT NULL DEFAULT 0;
ALTER TABLE org_runs ADD COLUMN from_desk INTEGER NOT NULL DEFAULT 0;
";

/// What an organization with no name is called, until the reader names it.
pub const PERSONAL: &str = "Personal";
/// How long a name is, at most.
pub const NAME_CHARS: usize = 60;
/// The folder under snyvi's data folder that holds each organization's own.
pub const DIR: &str = "orgs";

/// One organization. `root` is its folder, whole: `about.md` is in it.
#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Org {
    pub id: i64,
    pub name: String,
    pub root: String,
    /// Personal: where a desk is until the reader sorts it, with no keys or
    /// About of its own until it is renamed.
    pub personal: bool,
    /// Whether the folder is the default one under snyvi's data folder.
    pub own_folder: bool,
    pub created_at: i64,
}

/// An organization as the left side lists it.
#[derive(Debug, Serialize)]
pub struct Listed {
    #[serde(flatten)]
    pub org: Org,
    /// Its desks, open and closed, by id.
    pub desks: Vec<i64>,
}

/// An organization's folder: the one it was given, or
/// `<data>/orgs/<id>`.
fn folder(data: &Path, id: i64, stored: &str) -> PathBuf {
    if stored.is_empty() {
        data.join(DIR).join(id.to_string())
    } else {
        PathBuf::from(stored)
    }
}

fn row(data: &Path, r: &rusqlite::Row) -> rusqlite::Result<Org> {
    let id: i64 = r.get(0)?;
    let stored: String = r.get(2)?;
    Ok(Org {
        id,
        name: r.get(1)?,
        root: folder(data, id, &stored).to_string_lossy().into_owned(),
        personal: r.get::<_, i64>(3)? != 0,
        own_folder: stored.is_empty(),
        created_at: r.get(4)?,
    })
}

const COLS: &str = "id, name, root, personal, created_at";

/// One organization still in view, by id.
pub fn get(conn: &Connection, data: &Path, id: i64) -> Result<Option<Org>> {
    Ok(conn
        .query_row(
            &format!("SELECT {COLS} FROM orgs WHERE id = ?1 AND removed_at = 0"),
            params![id],
            |r| row(data, r),
        )
        .optional()?)
}

/// Personal's id, made if there is none: the one organization snyvi makes
/// by itself, so that a desk is never in no organization.
pub fn personal(conn: &Connection, now: i64) -> Result<i64> {
    if let Some(id) = conn
        .query_row(
            "SELECT id FROM orgs WHERE personal = 1 AND removed_at = 0 ORDER BY id LIMIT 1",
            [],
            |r| r.get(0),
        )
        .optional()?
    {
        return Ok(id);
    }
    conn.execute(
        "INSERT INTO orgs (name, personal, created_at) VALUES (?1, 1, ?2)",
        params![PERSONAL, now],
    )?;
    Ok(conn.last_insert_rowid())
}

/// The organization a desk is in. The one place a desk becomes its
/// organization.
///
/// A desk with no row (made by a path that did not say where it goes) is put
/// in Personal on the spot, as is one whose organization was removed from
/// under it, so this always answers.
pub fn of(conn: &Connection, data: &Path, desk: i64, now: i64) -> Result<Org> {
    let found = conn
        .query_row(
            &format!(
                "SELECT {COLS} FROM orgs WHERE removed_at = 0
                   AND id = (SELECT org_id FROM org_desks WHERE desk_id = ?1)"
            ),
            params![desk],
            |r| row(data, r),
        )
        .optional()?;
    if let Some(o) = found {
        return Ok(o);
    }
    let id = personal(conn, now)?;
    place(conn, desk, id, now)?;
    get(conn, data, id)?.context("Personal was made and is not there")
}

/// The id of a desk's organization, for a caller with no data folder at
/// hand (a count, a tag); 0 when the desk has no row yet.
pub fn id_of(conn: &Connection, desk: i64) -> Result<i64> {
    Ok(conn
        .query_row(
            "SELECT org_id FROM org_desks WHERE desk_id = ?1",
            params![desk],
            |r| r.get(0),
        )
        .optional()?
        .unwrap_or(0))
}

/// The desks of an organization, open and closed, oldest first. A desk
/// pruned for good is not one: its row here is left behind and not read.
pub fn desks(conn: &Connection, org: i64) -> Result<Vec<i64>> {
    let mut stmt = conn.prepare(
        "SELECT od.desk_id FROM org_desks od JOIN desks d ON d.id = od.desk_id
         WHERE od.org_id = ?1 ORDER BY od.added_at, od.desk_id",
    )?;
    let rows = stmt
        .query_map(params![org], |r| r.get(0))?
        .collect::<rusqlite::Result<_>>()?;
    Ok(rows)
}

/// Every organization in view, Personal last, each with its desks.
///
/// A desk no path has placed yet (`POST /api/desks` says nothing of an
/// organization, and `of` places one only when asked) goes to Personal
/// first: listed in none, the window would draw it under whichever
/// organization was last on screen.
pub fn list(conn: &Connection, data: &Path, now: i64) -> Result<Vec<Listed>> {
    sweep(conn, now)?;
    let orgs: Vec<Org> = {
        let mut stmt = conn.prepare(&format!(
            "SELECT {COLS} FROM orgs WHERE removed_at = 0 ORDER BY personal, created_at, id"
        ))?;
        let rows = stmt
            .query_map([], |r| row(data, r))?
            .collect::<rusqlite::Result<_>>()?;
        rows
    };
    orgs.into_iter()
        .map(|org| {
            Ok(Listed {
                desks: desks(conn, org.id)?,
                org,
            })
        })
        .collect()
}

/// Every desk with no organization row, open or closed, into Personal.
fn sweep(conn: &Connection, now: i64) -> Result<()> {
    let loose: Vec<i64> = {
        let mut stmt =
            conn.prepare("SELECT id FROM desks WHERE id NOT IN (SELECT desk_id FROM org_desks)")?;
        let rows = stmt
            .query_map([], |r| r.get(0))?
            .collect::<rusqlite::Result<_>>()?;
        rows
    };
    if loose.is_empty() {
        return Ok(());
    }
    let p = personal(conn, now)?;
    for d in loose {
        place(conn, d, p, now)?;
    }
    Ok(())
}

/// A name as kept: trimmed, one line, at most `NAME_CHARS`. Empty stays
/// empty, and the caller decides what that means.
fn clean(name: &str) -> String {
    name.split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .chars()
        .take(NAME_CHARS)
        .collect()
}

/// Whether another organization in view already has this name, whatever
/// its case.
fn taken(conn: &Connection, name: &str, but: i64) -> Result<bool> {
    Ok(conn.query_row(
        "SELECT EXISTS (SELECT 1 FROM orgs WHERE removed_at = 0 AND id != ?2 AND name = ?1 COLLATE NOCASE)",
        params![name, but],
        |r| r.get(0),
    )?)
}

/// Make an organization and say its id. With no name it is Personal: the
/// one there is, or a new one. Two organizations cannot share a name.
pub fn make(conn: &Connection, name: &str, now: i64) -> Result<i64> {
    let name = clean(name);
    if name.is_empty() || name.eq_ignore_ascii_case(PERSONAL) {
        return personal(conn, now);
    }
    if taken(conn, &name, 0)? {
        return refuse(format!(
            "there is an organization called \"{name}\" already"
        ));
    }
    conn.execute(
        "INSERT INTO orgs (name, personal, created_at) VALUES (?1, 0, ?2)",
        params![name, now],
    )?;
    Ok(conn.last_insert_rowid())
}

/// Name an organization. Naming Personal makes it an organization like any
/// other: from then on it has keys and an About of its own.
pub fn rename(conn: &Connection, id: i64, name: &str) -> Result<()> {
    let name = clean(name);
    if name.is_empty() {
        return refuse("an organization needs a name");
    }
    if taken(conn, &name, id)? {
        return refuse(format!(
            "there is an organization called \"{name}\" already"
        ));
    }
    let personal = i64::from(name.eq_ignore_ascii_case(PERSONAL));
    let n = conn.execute(
        "UPDATE orgs SET name = ?2, personal = ?3 WHERE id = ?1 AND removed_at = 0",
        params![id, name, personal],
    )?;
    if n == 0 {
        return refuse("there is no such organization");
    }
    Ok(())
}

/// Put a desk in an organization; it leaves the one it was in. Its own
/// files stay where they are. Whether it moved (false: it was there already).
pub fn place(conn: &Connection, desk: i64, org: i64, now: i64) -> Result<bool> {
    if id_of(conn, desk)? == org {
        return Ok(false);
    }
    conn.execute(
        "INSERT INTO org_desks (desk_id, org_id, added_at) VALUES (?1, ?2, ?3)
         ON CONFLICT(desk_id) DO UPDATE SET org_id = ?2, added_at = ?3",
        params![desk, org, now],
    )?;
    Ok(true)
}

/// Take an organization out of view. Only one with no desks, closed ones
/// counted, so a desk reopened later still has its organization; and never
/// Personal, which is where a desk with nowhere to be goes. Its rows and its
/// files stay.
pub fn remove(conn: &Connection, id: i64, now: i64) -> Result<()> {
    let (personal, n): (i64, i64) = conn
        .query_row(
            "SELECT personal, (SELECT COUNT(*) FROM org_desks od JOIN desks d ON d.id = od.desk_id WHERE od.org_id = ?1)
             FROM orgs WHERE id = ?1 AND removed_at = 0",
            params![id],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()?
        .ok_or_else(|| anyhow::Error::new(Refused("there is no such organization".into())))?;
    if personal != 0 {
        return refuse("Personal stays: it is where a desk is until you sort it");
    }
    if n > 0 {
        return refuse(format!(
            "it still has {n} desk{}, closed ones counted; move them out first",
            if n == 1 { "" } else { "s" }
        ));
    }
    conn.execute(
        "UPDATE orgs SET removed_at = ?2 WHERE id = ?1",
        params![id, now],
    )?;
    Ok(())
}

/// The top of the git work tree a folder is in, if it is in one. Looks for
/// `.git` (a folder, or a worktree's file) from the folder upwards; it runs
/// no program.
pub fn work_tree(folder: &Path) -> Option<PathBuf> {
    let mut at = Some(folder);
    while let Some(p) = at {
        if p.join(".git").exists() {
            return Some(p.to_path_buf());
        }
        at = p.parent();
    }
    None
}

/// Write such a folder into its repository's `.git/info/exclude`, so git
/// does not offer its files to a commit. Nothing happens outside a work
/// tree, in a worktree whose `.git` is a file (its exclude is the main
/// checkout's, which we do not go looking for), or when the line is there.
pub fn exclude(folder: &Path) -> Result<()> {
    let Some(top) = work_tree(folder) else {
        return Ok(());
    };
    let git = top.join(".git");
    if !git.is_dir() {
        return Ok(());
    }
    let Ok(rel) = folder.strip_prefix(&top) else {
        return Ok(());
    };
    let rel = rel.to_string_lossy().replace('\\', "/");
    if rel.is_empty() {
        return Ok(());
    }
    let line = format!("/{rel}/");
    let file = git.join("info").join("exclude");
    let have = std::fs::read_to_string(&file).unwrap_or_default();
    if have.lines().any(|l| l.trim() == line) {
        return Ok(());
    }
    std::fs::create_dir_all(git.join("info"))?;
    let mut text = have;
    if !text.is_empty() && !text.ends_with('\n') {
        text.push('\n');
    }
    text.push_str("# snyvi: an organization's records stay out of commits\n");
    text.push_str(&line);
    text.push('\n');
    std::fs::write(&file, text).with_context(|| format!("writing {}", file.display()))
}

/// At the daemon's start: every organization whose folder is one carried
/// over from 1.76 (`<desk>/org`), or picked before 2.6, is kept out of its
/// repository's commits. A failure is one organization's and is skipped.
pub fn exclude_all(conn: &Connection) -> Result<()> {
    let mut stmt = conn.prepare("SELECT root FROM orgs WHERE removed_at = 0 AND root != ''")?;
    let roots: Vec<String> = stmt
        .query_map([], |r| r.get(0))?
        .collect::<rusqlite::Result<_>>()?;
    for r in roots {
        let _ = exclude(Path::new(&r));
    }
    Ok(())
}

/// The names of the keys every desk of an organization gets
/// (`vault::names_for_org`). A move into it says them before the press.
pub fn key_names(conn: &Connection, org: i64) -> Result<Vec<String>> {
    crate::vault::names_for_org(conn, org)
}

/// A reset's part of this file: every organization and every desk's place,
/// and what they kept (`past`), gone. The folders stay where they are.
pub fn clear(conn: &Connection) -> Result<()> {
    past::clear(conn)?;
    conn.execute_batch("DELETE FROM org_desks; DELETE FROM orgs;")?;
    Ok(())
}

#[cfg(test)]
mod tests;
