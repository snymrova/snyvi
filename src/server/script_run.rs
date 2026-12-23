//! An organization's side of the one clock (2.5, plan 607bac8090 part 5),
//! and its script routines' runs (1.78, plan f25cf31d68; `record::script`).
//!
//! Every half minute each named organization's routine records are written
//! onto their rows (`routine::org::mirror`): which desk each runs on,
//! whether it is on, and since when it is due. Nothing is started here: a
//! row that is due rings on the clock every routine rings on
//! (`routine_run::ring`), which starts a session for a record's steps and
//! calls `run_row` for one that names a script. Until 2.5 this file had a
//! clock of its own for scripts, and a routine with steps waited for an
//! agent to read DUE NOW in a brief.
//!
//! A script runs on a routine gate's ground (`routine_gate::run`): a
//! cleared environment, the organization's keys the script names and no
//! others, `SNYVI_STATE` its own folder, `SNYVI_ORG` so `snyvi measure`
//! knows where it is, its own process group, five minutes at most and 4 KB
//! of output read. A file that changed since the reader allowed it is held,
//! and said once. An organization with no open desk has no rail for a row
//! to be on, so its scripts are still run from here.
//!
//! The same look asks every figure's watches every five minutes, so a
//! `stale` watch crosses with nobody looking.

use super::routine_gate::{self, Ground, Said};
use super::*;
use crate::record::{self, script, watch};
use crate::routine::{self, Outcome, Routine};
use std::path::{Path, PathBuf};
use std::time::Duration;

const TICK: Duration = Duration::from_secs(30);
/// Ticks between two checks of every watch.
const WATCH_EVERY: u32 = 10;
/// Files beside a script read for the keys it names, at most, and how
/// large each may be.
const NEIGHBOURS: usize = 40;
const NEIGHBOUR_BYTES: u64 = 256 * 1024;

pub(crate) fn spawn(app: Arc<App>) {
    let _ = app.store.clocked(|c, now| script::end_all(c, now));
    tokio::spawn(async move {
        let mut n: u32 = 0;
        loop {
            tokio::time::sleep(TICK).await;
            tick(&app, n.is_multiple_of(WATCH_EVERY)).await;
            n = n.wrapping_add(1);
        }
    });
}

/// A script to run: `(org, record, since when it is due)`.
type Due = (i64, record::Record, i64);

/// What one look found: scripts with no row to ring on, organizations
/// whose watches moved, and desks whose rail changed.
type Found = (Vec<Due>, Vec<i64>, Vec<i64>);

/// One organization's routine records written onto their rows. The desks
/// whose rail changed, and whether the organization has an open desk.
fn mirror(
    c: &rusqlite::Connection,
    org: i64,
    paused: bool,
    now: i64,
) -> anyhow::Result<(Vec<i64>, bool)> {
    let all = record::routine::standing(c, org, now)?;
    let mut desks = Vec::new();
    let mut seen: Vec<&str> = Vec::new();
    let mut open = false;
    for (r, due_at) in &all {
        let named = record::task::fact(&r.facts, record::route::FACT);
        let Some(desk) = routine::org::desk_for(c, org, named)? else {
            continue;
        };
        open = true;
        seen.push(r.key.as_str());
        let m = routine::org::Mirror {
            org,
            desk,
            key: &r.key,
            title: &r.title,
            when: record::task::fact(&r.facts, "When"),
            on: r.state == record::routine::ON,
            paused: r.state == record::routine::PAUSED,
            script: !record::task::fact(&r.facts, "Script").is_empty(),
            // While agents are paused nothing is due.
            due_at: if paused { 0 } else { *due_at },
        };
        desks.extend(routine::org::mirror(c, &m, now)?);
    }
    desks.extend(routine::org::sweep(c, org, &seen, now)?);
    Ok((desks, open))
}

async fn tick(app: &Arc<App>, watches: bool) {
    let data = app.paths.data_dir.clone();
    let found = app.store.clocked(|c, now| {
        let (mut due, mut moved, mut desks): Found = Default::default();
        for l in crate::org::list(c, &data, now)? {
            let o = l.org;
            if o.personal {
                continue;
            }
            if !record::run::on(c, o.id)? {
                desks.extend(routine::org::sweep(c, o.id, &[], now)?);
                continue;
            }
            record::reindex(c, &o.root, o.id, now)?;
            if watches && watch::check(c, &o.root, o.id, now)? > 0 {
                moved.push(o.id);
            }
            let paused = record::run::paused(c, o.id)? > 0;
            let (changed, open) = mirror(c, o.id, paused, now)?;
            desks.extend(changed);
            if paused || open {
                continue;
            }
            for (r, since) in script::due(c, o.id, now)? {
                due.push((o.id, r, since));
            }
        }
        Ok((due, moved, desks))
    });
    let Ok((due, moved, mut desks)) = found else {
        return;
    };
    for org in moved {
        org_moved(app, org);
    }
    desks.sort_unstable();
    desks.dedup();
    for desk in desks {
        super::routine_run::changed(app, desk);
    }
    for d in due {
        let app = app.clone();
        tokio::spawn(async move {
            run_one(&app, d, None).await;
        });
    }
}

/// The one clock rang an organization's script row, or the reader pressed
/// Run now on it (`why`: `clock` or `you`): the script is run, and the row
/// keeps the run with its line.
pub(crate) async fn run_row(app: &Arc<App>, row: &Routine, why: &str) -> Result<(), String> {
    if row.running_since != 0 {
        return Err("running".into());
    }
    let (org, key) = (row.org_id, row.cmd.clone());
    let found = app.store.clocked(|c, now| {
        if record::run::paused(c, org)? > 0 {
            return Ok(Err("agents are paused in this organization"));
        }
        if let Some(d) = script::due(c, org, now)?
            .into_iter()
            .find(|(r, _)| r.key == key)
        {
            return Ok(Ok(d));
        }
        // Not due: the reader's Run now runs it all the same.
        match script::on(c, org, &key)? {
            Some(r) if why != "clock" => Ok(Ok((r, now))),
            Some(_) => Ok(Err("not due")),
            None => Ok(Err("it is not on")),
        }
    });
    let (r, since) = match found {
        Ok(Ok(d)) => d,
        Ok(Err(no)) => return Err(no.into()),
        Err(e) => return Err(format!("{e:#}")),
    };
    match run_one(app, (org, r, since), Some((row, why))).await {
        Some(true) => Ok(()),
        Some(false) => Err("it ran, and failed".into()),
        None => Err("held: the script is not as you allowed it".into()),
    }
}

/// The text a script and the files beside it hold, for the keys they name.
fn text_of(path: &Path) -> String {
    let mut out = std::fs::read_to_string(path).unwrap_or_default();
    if let Some(dir) = path.parent() {
        if let Ok(rd) = std::fs::read_dir(dir) {
            for e in rd.flatten().take(NEIGHBOURS) {
                let p = e.path();
                let small = e
                    .metadata()
                    .is_ok_and(|m| m.is_file() && m.len() <= NEIGHBOUR_BYTES);
                if small && p != path {
                    out.push('\n');
                    out.push_str(&std::fs::read_to_string(&p).unwrap_or_default());
                }
            }
        }
    }
    out
}

/// Whether `name` is a word of `text`: not a part of a longer name.
fn names(text: &str, name: &str) -> bool {
    let word = |c: char| c.is_ascii_alphanumeric() || c == '_';
    text.match_indices(name).any(|(i, _)| {
        let before = text[..i].chars().next_back();
        let after = text[i + name.len()..].chars().next();
        !before.is_some_and(word) && !after.is_some_and(word)
    })
}

/// A single-quoted path, for `sh -c`.
fn quoted(p: &Path) -> String {
    format!("'{}'", p.to_string_lossy().replace('\'', r"'\''"))
}

async fn ground(app: &App, org: i64, key: &str, path: &Path) -> Ground {
    let p = path.to_path_buf();
    let text = tokio::task::spawn_blocking(move || text_of(&p))
        .await
        .unwrap_or_default();
    // An organization's script runs with the keys every desk of it gets
    // (`vault::for_org`), never one narrowed to some of its desks.
    let wanted: Vec<_> = app
        .store
        .clocked(|c, _| crate::vault::for_org(c, org))
        .unwrap_or_default()
        .into_iter()
        .filter(|k| names(&text, &k.name))
        .collect();
    let keys = if wanted.is_empty() {
        Vec::new()
    } else {
        let secrets = app.secrets.clone();
        tokio::task::spawn_blocking(move || secrets.values(&wanted))
            .await
            .unwrap_or_default()
    };
    let slug = key.rsplit('/').next().unwrap_or("script");
    let state = app
        .paths
        .data_dir
        .join(crate::org::DIR)
        .join(org.to_string())
        .join("scripts")
        .join(slug)
        .join("state");
    let _ = std::fs::create_dir_all(&state);
    let dir: Option<PathBuf> = path.parent().map(Path::to_path_buf);
    Ground {
        cwd: dir.clone().unwrap_or_else(|| PathBuf::from("/")),
        dir,
        keys,
        state,
    }
}

/// The line a run leaves: the last one it printed, or why it failed.
fn line_of(said: &Said) -> (bool, String) {
    match said {
        Said::Yes(lines) => (true, lines.last().cloned().unwrap_or_default()),
        Said::No => (false, "exit 1".into()),
        Said::Failed(why) => (false, why.clone()),
    }
}

/// Run one script. `row` is its routine row and what rang it, when it has
/// one: the run is kept there too, for the rail and its History. Whether
/// it ran well; `None` when it was held and did not run.
async fn run_one(
    app: &Arc<App>,
    (org, r, since): Due,
    row: Option<(&Routine, &str)>,
) -> Option<bool> {
    let drawn = |app: &App| {
        org_moved(app, org);
        if let Some((row, _)) = row {
            super::routine_run::changed(app, row.desk_id);
        }
    };
    let ready = app.store.clocked(|c, _| script::ready(c, org, &r));
    let path = match ready {
        Ok(script::Ready::Run(p)) => p,
        // Changed since it was allowed; or not allowed, or no file:
        // switching it on asks for both, so that is a file taken away
        // since. Held either way, and said once.
        Ok(other) => {
            let hash = match other {
                script::Ready::Changed(hash) => hash,
                _ => "gone".to_string(),
            };
            let said = app.store.clocked(|c, now| {
                let said = script::hold(c, org, &r, &hash, now)?;
                if let (true, Some((row, why))) = (said, row) {
                    routine::skipped(c, row.id, why, "its script is not as you allowed it", now)?;
                }
                Ok(said)
            });
            if let Ok(true) = said {
                drawn(app);
            }
            return None;
        }
        Err(_) => return None,
    };
    let run = app
        .store
        .clocked(|c, now| {
            let run = script::start(c, org, &r, since, now)?;
            if let Some((row, why)) = row {
                routine::began(c, row.id, why, &r.key, routine::SCRIPT, now)?;
            }
            Ok(run)
        })
        .ok()?;
    drawn(app);
    let g = ground(app, org, &r.key, &path).await;
    let mut extra = vec![
        ("SNYVI_ORG", org.to_string()),
        ("SNYVI_ROUTINE", r.key.clone()),
    ];
    if let Ok(port) = std::env::var("SNYVI_PORT") {
        extra.push(("SNYVI_PORT", port));
    }
    let said = routine_gate::run(
        &quoted(&path),
        &g,
        &extra,
        Duration::from_secs(script::TIMEOUT_SECS),
    )
    .await;
    let (ok, line) = line_of(&said);
    let _ = app.store.clocked(|c, now| {
        script::end(c, org, run, &r, ok, &line, now)?;
        if let Some((row, _)) = row {
            let (state, outcome) = came_of(ok, &line);
            routine::ended_as(c, row.id, state, &line, outcome, now)?;
        }
        Ok(())
    });
    drawn(app);
    Some(ok)
}

/// A script run's state and outcome on its row: a last line that starts
/// `nothing:` found nothing to do, as a session's does.
fn came_of(ok: bool, line: &str) -> (&'static str, Outcome) {
    if !ok {
        ("failed", Outcome::Failed)
    } else if line
        .trim_start()
        .to_ascii_lowercase()
        .starts_with("nothing:")
    {
        ("done", Outcome::Nothing)
    } else {
        ("done", Outcome::Did)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_key_is_named_as_a_word_only() {
        assert!(names("x=$IG_ACCESS_TOKEN\n", "IG_ACCESS_TOKEN"));
        assert!(names("os.environ['OMD_COUNTS_KEY']", "OMD_COUNTS_KEY"));
        assert!(!names("$IG_ACCESS_TOKEN_OLD", "IG_ACCESS_TOKEN"));
        assert!(!names("MY_IG_ACCESS_TOKEN", "IG_ACCESS_TOKEN"));
    }

    #[test]
    fn a_scripts_last_line_says_what_came_of_it() {
        assert_eq!(came_of(true, "19 figures"), ("done", Outcome::Did));
        assert_eq!(
            came_of(true, "Nothing: no new posts"),
            ("done", Outcome::Nothing)
        );
        assert_eq!(came_of(false, "exit 2: boom"), ("failed", Outcome::Failed));
    }

    #[test]
    fn a_path_is_quoted_for_the_shell() {
        assert_eq!(quoted(Path::new("/a b/it's.sh")), r"'/a b/it'\''s.sh'");
    }

    #[test]
    fn a_run_leaves_its_last_line_or_why() {
        assert_eq!(
            line_of(&Said::Yes(vec!["a".into(), "19 figures".into()])),
            (true, "19 figures".into())
        );
        assert_eq!(
            line_of(&Said::Failed("exit 2: boom".into())),
            (false, "exit 2: boom".into())
        );
    }
}
