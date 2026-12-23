//! The allowed copy (2.5, plan 607bac8090, part 4): what the reader said
//! yes to, kept by snyvi, so a change to a routine's file never stops it.
//!
//! Until 2.5 a routine ran its file where it lies, checked against a hash:
//! any change to what it may run stopped it at "changed · Allow" until the
//! reader came by. In two months that skipped 24 hours, and `pack-drip`
//! stood still with 31 questions left to post. Now Allow and Start **copy**
//! the file, and a routine whose file has moved on runs from the copy,
//! as allowed, while one card asks about the new version.
//!
//! What it holds to:
//!
//! - **A copy is exactly what was allowed.** It is made only while the file
//!   hashes to the hash the reader saw, checked before and after the copy,
//!   and named by that hash: `<data>/routines/<id>/copy/<hash>/`. Old
//!   copies are kept, as everything is.
//! - **What snyvi runs itself, it runs from the copy.** A check (`gate.sh`)
//!   and a collector's script are executed from the copy's `scripts/`, so
//!   the bytes run are the bytes allowed, with no moment between a hash
//!   and a start.
//! - **A session runs the file where it lies while it is as allowed**,
//!   exactly as before 2.5. Only when the file differs is the copy loaded,
//!   as a plugin of one command (`--plugin-dir`), `/allowed:<name>`.
//! - **What scripts remember is not copied.** `state/` is written by every
//!   run and was never part of what is allowed (`places::STATE`).
//!
//! Laid out as a Claude Code plugin:
//!
//! ```text
//! <hash>/.claude-plugin/plugin.json
//! <hash>/commands/<name>.md        a command
//! <hash>/skills/<name>/…           or a skill's folder
//! <hash>/scripts/…                 its scripts folder, without state/
//! ```
//!
//! The file system's side only: which copy a routine holds is the store's
//! (`routines.copy`).

use super::places::{self, Kind, Place};
use anyhow::{Context, Result};
use std::path::{Path, PathBuf};

/// The plugin's name, so its command is `/allowed:<name>`.
pub const PLUGIN: &str = "allowed";

/// Whether a session may be started from the copy. `true` rests on Claude
/// Code loading a command from `--plugin-dir` and running it from a first
/// prompt of `/allowed:<name> words`, which its documentation says and
/// which could not be tried when this was written (the plan's spike S1).
/// With `false`, a routine whose file changed waits for Allow as before
/// 2.5, on one card; checks and collectors run from the copy either way.
pub const SESSIONS: bool = true;

/// Where a routine's copies are kept.
pub fn root(data: &Path, id: i64) -> PathBuf {
    data.join("routines").join(id.to_string()).join("copy")
}

/// One copy's folder. `hash` is hex, as `places::hash_with` gives it; any
/// other is no copy's name.
pub fn dir(data: &Path, id: i64, hash: &str) -> Option<PathBuf> {
    let hex = !hash.is_empty() && hash.len() <= 128 && hash.chars().all(|c| c.is_ascii_hexdigit());
    hex.then(|| root(data, id).join(hash))
}

/// Whether the copy named `hash` is there, whole: its manifest is written
/// last, into a folder that is renamed into place.
pub fn has(data: &Path, id: i64, hash: &str) -> bool {
    dir(data, id, hash).is_some_and(|d| d.join(".claude-plugin").join("plugin.json").is_file())
}

/// The copy's scripts folder, when it has one.
pub fn scripts(data: &Path, id: i64, hash: &str) -> Option<PathBuf> {
    let d = dir(data, id, hash)?.join("scripts");
    d.is_dir().then_some(d)
}

/// The first prompt of a session run from the copy: the routine's line as
/// the plugin's command, `/allowed:pro-forum news`.
pub fn prompt(name: &str) -> String {
    format!("/{PLUGIN}:{name}")
}

/// The deny rule that keeps a session run from the copy off the scripts
/// where they lie, which are not what was allowed: it calls them by name,
/// from the copy, first on its `PATH`.
pub fn deny_live(cmd: &str) -> String {
    format!("Bash(*.claude/routines/{cmd}/*)")
}

/// Copy `from` to `to`, making the folders above it. Permissions come with
/// it, so a script stays one that runs.
fn put(from: &Path, to: &Path) -> Result<()> {
    if let Some(up) = to.parent() {
        std::fs::create_dir_all(up)?;
    }
    std::fs::copy(from, to).with_context(|| format!("copying {}", from.display()))?;
    Ok(())
}

/// Make the copy of `p` as it is now, named `hash`: `Ok(true)` when it is
/// there after, `Ok(false)` when the file does not hash to `hash` (it moved
/// on, or moved while it was copied), and nothing is kept. A copy already
/// there is left as it is.
pub fn make(data: &Path, id: i64, p: &Place, cmd: &str, hash: &str) -> Result<bool> {
    let Some(dest) = dir(data, id, hash) else {
        return Ok(false);
    };
    if has(data, id, hash) {
        return Ok(true);
    }
    if places::hash_with(p, cmd).as_deref() != Some(hash) {
        return Ok(false);
    }
    let up = root(data, id);
    std::fs::create_dir_all(&up)?;
    let tmp = up.join(format!(".making-{hash}"));
    let _ = std::fs::remove_dir_all(&tmp);
    let made = fill(&tmp, p, cmd).and_then(|()| {
        // What was copied is what was hashed only if the file stood still.
        if places::hash_with(p, cmd).as_deref() != Some(hash) {
            return Ok(false);
        }
        let manifest = serde_json::json!({
            "name": PLUGIN,
            "description": format!("snyvi's allowed copy of /{cmd}"),
            "version": "0.0.0",
        });
        let m = tmp.join(".claude-plugin").join("plugin.json");
        std::fs::create_dir_all(m.parent().context("a manifest has a folder")?)?;
        std::fs::write(&m, manifest.to_string())?;
        let _ = std::fs::remove_dir_all(&dest);
        std::fs::rename(&tmp, &dest)?;
        Ok(true)
    });
    if !matches!(made, Ok(true)) {
        let _ = std::fs::remove_dir_all(&tmp);
    }
    made
}

/// The command or the skill, and the scripts, into `tmp`.
fn fill(tmp: &Path, p: &Place, cmd: &str) -> Result<()> {
    match (p.kind, p.folder()) {
        (Kind::Skill, Some(folder)) => {
            let to = tmp.join("skills").join(cmd);
            match places::skill_files(p) {
                Some(files) => {
                    for f in files {
                        let rel = f.strip_prefix(folder).unwrap_or(&f).to_path_buf();
                        put(&f, &to.join(rel))?;
                    }
                }
                // Past the bounds, `SKILL.md` alone is what was allowed.
                None => put(&p.path, &to.join("SKILL.md"))?,
            }
        }
        _ => put(&p.path, &tmp.join("commands").join(format!("{cmd}.md")))?,
    }
    if let Some(dir) = places::scripts(p, cmd) {
        if let Some(files) = places::script_files(&dir) {
            for f in files {
                let rel = f.strip_prefix(&dir).unwrap_or(&f).to_path_buf();
                put(&f, &tmp.join("scripts").join(rel))?;
            }
        }
    }
    Ok(())
}

/// The text of a copy's scripts, for the names of the keys they read.
pub fn scripts_text(dir: &Path) -> String {
    let mut s = String::new();
    for f in places::script_files(dir).unwrap_or_default() {
        if let Ok(t) = std::fs::read_to_string(&f) {
            s.push_str(&t);
            s.push('\n');
        }
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::routine::places::Who;

    /// A project command with a scripts folder, under a temp desk.
    fn project(dir: &Path) -> Place {
        let c = dir.join(".claude");
        std::fs::create_dir_all(c.join("commands")).unwrap();
        std::fs::create_dir_all(c.join("routines/drip/state")).unwrap();
        std::fs::write(
            c.join("commands/drip.md"),
            "---\nmodel: haiku\n---\nPost the next one.\n",
        )
        .unwrap();
        std::fs::write(c.join("routines/drip/gate.sh"), "#!/bin/sh\nexit 1\n").unwrap();
        std::fs::write(c.join("routines/drip/state/cursor"), "7").unwrap();
        Place {
            name: "drip".into(),
            kind: Kind::Command,
            who: Who::Project,
            file: ".claude/commands/drip.md".into(),
            about: String::new(),
            path: c.join("commands/drip.md"),
        }
    }

    #[test]
    fn a_copy_is_what_was_allowed_and_stays_when_the_file_moves_on() {
        let d = crate::store::tempdir::Dir::new("snyvi-routine-copy");
        let (desk, data) = (d.path.join("desk"), d.path.join("data"));
        let p = project(&desk);
        let hash = places::hash_with(&p, "drip").unwrap();
        assert!(!has(&data, 3, &hash));
        assert!(make(&data, 3, &p, "drip", &hash).unwrap());
        assert!(has(&data, 3, &hash));
        let copy = dir(&data, 3, &hash).unwrap();
        assert_eq!(
            std::fs::read_to_string(copy.join("commands/drip.md")).unwrap(),
            "---\nmodel: haiku\n---\nPost the next one.\n"
        );
        assert!(copy.join("scripts/gate.sh").is_file());
        assert!(
            !copy.join("scripts/state").exists(),
            "what scripts remember is not copied"
        );
        assert_eq!(scripts(&data, 3, &hash), Some(copy.join("scripts")));

        // The file moves on: the copy is as it was, and no copy is made
        // under the old hash from the new file.
        std::fs::write(&p.path, "Post two.\n").unwrap();
        assert!(
            make(&data, 3, &p, "drip", &hash).unwrap(),
            "the one there is kept"
        );
        assert!(std::fs::read_to_string(copy.join("commands/drip.md"))
            .unwrap()
            .contains("Post the next one."));
        let other = "0".repeat(64);
        assert!(!make(&data, 3, &p, "drip", &other).unwrap());
        assert!(!has(&data, 3, &other));
        // The new version, once allowed, is a second copy beside the first.
        let new = places::hash_with(&p, "drip").unwrap();
        assert!(make(&data, 3, &p, "drip", &new).unwrap());
        assert!(has(&data, 3, &hash) && has(&data, 3, &new));
    }

    #[test]
    fn a_copys_name_is_a_hash_and_its_prompt_is_the_plugins_command() {
        let data = Path::new("/nowhere");
        assert!(dir(data, 1, "../../etc").is_none());
        assert!(dir(data, 1, "").is_none());
        assert!(!has(data, 1, "abc"));
        assert_eq!(prompt("pro-forum news"), "/allowed:pro-forum news");
        assert_eq!(deny_live("drip"), "Bash(*.claude/routines/drip/*)");
    }
}
