//! 1.78: an organization's script routines, run by the daemon (plan
//! f25cf31d68, part 1; `record::script`).
//!
//! Every half minute, each named organization's script routines that are on
//! and due are run, one at a time a routine, on a routine gate's ground
//! (`routine_gate::run`): a cleared environment, the organization's keys the
//! script names and no others, `SNYVI_STATE` its own folder, `SNYVI_ORG` so
//! `snyvi measure` knows where it is, its own process group, five minutes at
//! most and 4 KB of output read. A file that changed since the reader
//! allowed it is held, and said once.
//!
//! The same clock asks every figure's watches every five minutes, so a
//! `stale` watch crosses with nobody looking.

use super::routine_gate::{self, Ground, Said};
use super::*;
use crate::record::{self, script, watch};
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

/// What one tick found to run: `(org, root, record, since)`.
type Due = (i64, String, record::Record, i64);

async fn tick(app: &Arc<App>, watches: bool) {
    let data = app.paths.data_dir.clone();
    let found = app.store.clocked(|c, now| {
        let mut due: Vec<Due> = Vec::new();
        let mut moved: Vec<i64> = Vec::new();
        for l in crate::org::list(c, &data, now)? {
            let o = l.org;
            if o.personal || !record::run::on(c, o.id)? {
                continue;
            }
            record::reindex(c, &o.root, o.id, now)?;
            if watches && watch::check(c, &o.root, o.id, now)? > 0 {
                moved.push(o.id);
            }
            if record::run::paused(c, o.id)? > 0 {
                continue;
            }
            for (r, since) in script::due(c, o.id, now)? {
                due.push((o.id, o.root.clone(), r, since));
            }
        }
        Ok((due, moved))
    });
    let Ok((due, moved)) = found else { return };
    for org in moved {
        org_moved(app, org);
    }
    for d in due {
        let app = app.clone();
        tokio::spawn(async move { run_one(&app, d).await });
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

async fn run_one(app: &Arc<App>, (org, _root, r, since): Due) {
    let ready = app.store.clocked(|c, _| script::ready(c, org, &r));
    let path = match ready {
        Ok(script::Ready::Run(p)) => p,
        Ok(script::Ready::Changed(hash)) => {
            if let Ok(true) = app
                .store
                .clocked(|c, now| script::hold(c, org, &r, &hash, now))
            {
                org_moved(app, org);
            }
            return;
        }
        // Not allowed, or no file: switching it on asks for both, so this is
        // a file taken away since. Held, as a changed one is.
        Ok(_) => {
            if let Ok(true) = app
                .store
                .clocked(|c, now| script::hold(c, org, &r, "gone", now))
            {
                org_moved(app, org);
            }
            return;
        }
        Err(_) => return,
    };
    let Ok(run) = app
        .store
        .clocked(|c, now| script::start(c, org, &r, since, now))
    else {
        return;
    };
    org_moved(app, org);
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
    let _ = app
        .store
        .clocked(|c, now| script::end(c, org, run, &r, ok, &line, now));
    org_moved(app, org);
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
