//! 1.78: a routine that names a script (plan f25cf31d68, part 1).
//!
//! A routine of the organization may say `Script: ~/Studio/growth/collect.sh`
//! in place of steps. snyvi runs it on its `When`, with no agent: on the
//! ground a routine's gate has (`server::script_run`), a cleared
//! environment, only the organization's keys the script names, its own
//! state folder, five minutes at most and 4 KB of what it prints read.
//!
//! It runs only as the reader allowed it: `allow` keeps the file's hash, and
//! a file that hashes otherwise is held, said once, until they allow it
//! again. An agent may propose a script routine; like every routine it is
//! written `off`, and switching it on asks for the allow first.
//!
//! The last line it prints is the run's line, on Today under Watched.
//! Three failures in a row go to Handed back with the reason.

use super::routine::{self, ON};
use super::task::fact;
use super::*;

/// The longest a script runs.
pub const TIMEOUT_SECS: u64 = 300;
/// Failures in a row before the reader is handed it back.
pub const FAILS: i64 = 3;
/// The largest script file read and hashed.
const MOST_BYTES: u64 = 1024 * 1024;
const LINE_CHARS: usize = 200;

/// The file a routine's `Script` names, `~` as the home folder. `None` when
/// it names none.
pub fn path_of(r: &Record) -> Option<PathBuf> {
    let s = fact(&r.facts, "Script").trim();
    if s.is_empty() {
        return None;
    }
    if let Some(rest) = s.strip_prefix("~/") {
        return dirs::home_dir().map(|h| h.join(rest));
    }
    let p = PathBuf::from(s);
    p.is_absolute().then_some(p)
}

/// A file's hash, when it is a file and not too large to be a script.
pub fn hash_file(p: &Path) -> Option<String> {
    let m = fs::metadata(p).ok()?;
    if !m.is_file() || m.len() > MOST_BYTES {
        return None;
    }
    Some(blake3::hash(&fs::read(p).ok()?).to_hex().to_string())
}

/// What the reader allowed of a routine: `(path, hash, when, seen)`.
fn allowed(
    conn: &Connection,
    org: i64,
    key: &str,
) -> Result<Option<(String, String, i64, String)>> {
    Ok(conn
        .query_row(
            "SELECT path, hash, allowed_at, seen_hash FROM org_scripts WHERE org_id = ?1 AND key = ?2",
            params![org, key],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
        )
        .optional()?)
}

/// Whether a script can run as it is now.
#[derive(Debug, PartialEq)]
pub enum Ready {
    Run(PathBuf),
    /// Never allowed, or allowed for another file.
    NotAllowed,
    /// The file changed since the allow: its hash now.
    Changed(String),
    /// No file there, or none readable.
    Missing,
}

pub fn ready(conn: &Connection, org: i64, r: &Record) -> Result<Ready> {
    let Some(path) = path_of(r) else {
        return Ok(Ready::Missing);
    };
    let Some(hash) = hash_file(&path) else {
        return Ok(Ready::Missing);
    };
    Ok(match allowed(conn, org, &r.key)? {
        Some((p, h, at, _)) if at > 0 && p == path.to_string_lossy() && h == hash => {
            Ready::Run(path)
        }
        Some((p, _, at, _)) if at > 0 && p == path.to_string_lossy() => Ready::Changed(hash),
        _ => Ready::NotAllowed,
    })
}

/// The reader allows a routine's script as the file is now.
pub fn allow(conn: &Connection, root: &str, org: i64, key: &str, now: i64) -> Result<Record> {
    let Some(w) = read(conn, root, org, key)?.filter(|w| w.record.kind == "routine") else {
        return refuse(format!("there is no routine {key}"));
    };
    let Some(path) = path_of(&w.record) else {
        return refuse(
            "this routine names no script: its Script is a full path, or one starting ~/",
        );
    };
    let Some(hash) = hash_file(&path) else {
        return refuse(format!(
            "{} is not a file snyvi can read (or it is over 1 MB)",
            path.display()
        ));
    };
    conn.execute(
        "INSERT INTO org_scripts(org_id, key, path, hash, allowed_at, seen_hash) VALUES (?1, ?2, ?3, ?4, ?5, ?4)
         ON CONFLICT(org_id, key) DO UPDATE SET path = ?3, hash = ?4, allowed_at = ?5, seen_hash = ?4",
        params![org, key, path.to_string_lossy(), hash, now],
    )?;
    log::add(
        conn,
        &log::Entry {
            desk: org,
            who: "you",
            act: "allowed",
            key,
            title: &w.record.title,
            why: &format!(
                "{} as it is now ({})",
                crate::text::tilde(&path),
                &hash[..12]
            ),
            ..Default::default()
        },
        now,
    )?;
    Ok(w.record)
}

/// A script routine switches on only once its file is allowed as it is.
pub fn may_switch_on(conn: &Connection, org: i64, r: &Record) -> Result<()> {
    if fact(&r.facts, "Script").trim().is_empty() {
        return Ok(());
    }
    match ready(conn, org, r)? {
        Ready::Run(_) => Ok(()),
        Ready::Missing => {
            refuse("its Script names no file snyvi can read: a full path, or one starting ~/")
        }
        Ready::Changed(_) => {
            refuse("the script changed since you allowed it: allow it again first")
        }
        Ready::NotAllowed => refuse("allow its script first: snyvi runs a file only as you saw it"),
    }
}

/// The script routines that are on and due now, and not running.
pub fn due(conn: &Connection, org: i64, now: i64) -> Result<Vec<(Record, i64)>> {
    let all = list(conn, org)?;
    let mut out = Vec::new();
    for r in all
        .iter()
        .filter(|r| r.kind == "routine" && r.state == ON && !fact(&r.facts, "Script").is_empty())
    {
        let since = routine::due_since(conn, org, r, &all, now)?;
        if since > 0 && routine::running(conn, org, &r.key, now)?.is_none() {
            out.push((r.clone(), since));
        }
    }
    Ok(out)
}

/// The script routine `key` when it is on, due or not: for the reader's
/// Run now on its row (2.5).
pub fn on(conn: &Connection, org: i64, key: &str) -> Result<Option<Record>> {
    Ok(list(conn, org)?.into_iter().find(|r| {
        r.kind == "routine" && r.state == ON && r.key == key && !fact(&r.facts, "Script").is_empty()
    }))
}

fn arm_next(conn: &Connection, org: i64, r: &Record, now: i64) -> Result<()> {
    let w = routine::when(fact(&r.facts, "When")).unwrap_or(routine::When::ByHand);
    routine::arm(conn, org, &r.key, routine::next(w, now), 0)
}

/// A run begins: its row, and the next time armed. The run's id.
pub fn start(conn: &Connection, org: i64, r: &Record, since: i64, now: i64) -> Result<i64> {
    let asked = routine::armed(conn, org, &r.key)?.1 > 0;
    conn.execute(
        "INSERT INTO org_runs(org_id, key, due_at, started_at, by, pane) VALUES (?1, ?2, ?3, ?4, 'script', '')",
        params![org, r.key, if asked { 0 } else { since }, now],
    )?;
    let id = conn.last_insert_rowid();
    arm_next(conn, org, r, now)?;
    Ok(id)
}

/// A changed file is held: said once for each new hash, as a run that did
/// not start, and the next time armed so it is not asked again at once.
pub fn hold(conn: &Connection, org: i64, r: &Record, hash: &str, now: i64) -> Result<bool> {
    arm_next(conn, org, r, now)?;
    let seen = allowed(conn, org, &r.key)?.map(|a| a.3).unwrap_or_default();
    if hash == seen {
        return Ok(false);
    }
    conn.execute(
        "UPDATE org_scripts SET seen_hash = ?3 WHERE org_id = ?1 AND key = ?2",
        params![org, r.key, hash],
    )?;
    conn.execute(
        "INSERT INTO org_runs(org_id, key, started_at, ended_at, state, line, by) VALUES (?1, ?2, ?3, ?3, 'held', ?4, 'script')",
        params![org, r.key, now, "The script changed since you allowed it, so it did not run. Read it, then allow it again on the routine's page."],
    )?;
    Ok(true)
}

/// A run's end: its row, and a line in the log. How many of the last runs
/// in a row failed.
pub fn end(
    conn: &Connection,
    org: i64,
    run: i64,
    r: &Record,
    ok: bool,
    line: &str,
    now: i64,
) -> Result<i64> {
    let line = one_line(line, LINE_CHARS);
    let line = if line.is_empty() {
        if ok {
            "ran, and printed nothing".to_string()
        } else {
            "failed, and said nothing".to_string()
        }
    } else {
        line
    };
    conn.execute(
        "UPDATE org_runs SET ended_at = ?2, state = ?3, line = ?4 WHERE id = ?1",
        params![run, now, if ok { "done" } else { "failed" }, line],
    )?;
    log::add(
        conn,
        &log::Entry {
            desk: org,
            who: "snyvi",
            by: "script",
            act: if ok { "ran" } else { "could not run" },
            key: &r.key,
            title: &r.title,
            why: &line,
            ..Default::default()
        },
        now,
    )?;
    fails(conn, org, &r.key)
}

/// How many of a script routine's last runs failed in a row.
pub fn fails(conn: &Connection, org: i64, key: &str) -> Result<i64> {
    let mut st = conn.prepare_cached(
        "SELECT state FROM org_runs WHERE org_id = ?1 AND key = ?2 AND by = 'script' AND state != 'held'
         ORDER BY id DESC LIMIT 20",
    )?;
    let states: Vec<String> = st
        .query_map(params![org, key], |r| r.get(0))?
        .collect::<rusqlite::Result<_>>()?;
    Ok(states.iter().take_while(|s| *s == "failed").count() as i64)
}

/// At the daemon's start: a script run the last daemon left going is over.
pub fn end_all(conn: &Connection, now: i64) -> Result<()> {
    conn.execute(
        "UPDATE org_runs SET ended_at = ?1, state = 'failed', line = 'snyvi stopped while it ran'
         WHERE by = 'script' AND ended_at = 0",
        params![now],
    )?;
    Ok(())
}

/// A script routine as its page shows it.
#[derive(Serialize, Debug)]
pub struct Sheet {
    pub path: String,
    pub allowed: bool,
    pub changed: bool,
    pub missing: bool,
    pub allowed_at: i64,
    pub fails: i64,
    /// `FAILS` in a row: it is handed back to the reader.
    pub back: bool,
    /// The file's first lines, to read before allowing it.
    pub head: String,
}

pub fn sheet(conn: &Connection, org: i64, r: &Record) -> Result<Option<Sheet>> {
    let Some(path) = path_of(r) else {
        return Ok(None);
    };
    let ready = ready(conn, org, r)?;
    let head: String = fs::read_to_string(&path)
        .map(|t| t.lines().take(40).collect::<Vec<_>>().join("\n"))
        .unwrap_or_default();
    Ok(Some(Sheet {
        path: crate::text::tilde(&path),
        allowed: matches!(ready, Ready::Run(_)),
        changed: matches!(ready, Ready::Changed(_)),
        missing: ready == Ready::Missing,
        allowed_at: allowed(conn, org, &r.key)?.map_or(0, |a| a.2),
        fails: fails(conn, org, &r.key)?,
        back: fails(conn, org, &r.key)? >= FAILS,
        head,
    }))
}
