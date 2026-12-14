//! The snyvi mod for Claude Code (#90), and how a panel gets it.
//!
//! The mod's files are in `mod/` and built into this binary. The daemon
//! writes them to `<data>/claude-mod/<version>/` when it starts, with a
//! `snyvi.json` beside them saying where the daemon is and where its token
//! is kept, and a panel it starts is given that folder in
//! `CLAUDE_CODE_PLUGIN_DIRS`: Claude Code loads a folder named there as it
//! would a `--plugin-dir`. So nothing is installed into `~/.claude`, there is
//! no marketplace and nothing to uninstall, a `claude` started in a terminal
//! outside snyvi has no mod, and the mod is always the version of the snyvi
//! that started the panel. Nothing is written for another binary.
//!
//! It is on when the Claude Code on this machine has mods (`SINCE`) and the
//! reader has not turned it off in About ("Claude Code mod in panels"). A
//! panel started before a change picks it up at its next start.

use crate::config::Paths;
use std::path::PathBuf;
use std::sync::OnceLock;

/// The mod, as the binary carries it: its path under the folder, its text.
const FILES: [(&str, &str); 4] = [
    (
        ".claude-plugin/plugin.json",
        include_str!("../mod/.claude-plugin/plugin.json"),
    ),
    ("hooks/hooks.json", include_str!("../mod/hooks/hooks.json")),
    (
        "hooks/register.tsx",
        include_str!("../mod/hooks/register.tsx"),
    ),
    ("types/index.d.ts", include_str!("../mod/types/index.d.ts")),
];

/// The first Claude Code with mods.
pub const SINCE: (u32, u32, u32) = (2, 1, 287);

/// Where this version's mod is written.
pub fn dir(paths: &Paths) -> PathBuf {
    paths
        .data_dir
        .join("claude-mod")
        .join(crate::version::VERSION)
}

/// Write the mod and its `snyvi.json`, leaving a file that already says the
/// same alone. Older versions' folders are `prune`'s.
pub fn write(paths: &Paths, url: &str) -> std::io::Result<PathBuf> {
    let root = dir(paths);
    let link = serde_json::json!({
        "url": url,
        "token_file": paths.token_path.to_string_lossy(),
    })
    .to_string();
    let mut all: Vec<(&str, &str)> = FILES.to_vec();
    all.push(("snyvi.json", &link));
    for (rel, text) in all {
        let at = root.join(rel);
        if std::fs::read_to_string(&at).ok().as_deref() == Some(text) {
            continue;
        }
        if let Some(parent) = at.parent() {
            std::fs::create_dir_all(parent)?;
        }
        std::fs::write(&at, text)?;
    }
    Ok(root)
}

/// Remove the folders of other versions beside this one's. A panel reads its
/// mod's folder only while the daemon that started it runs, and those
/// panels end with it: what a restart brings back is started by this daemon,
/// with this version's folder. So an older folder is only disk, one per
/// update (49 of them, 43 MB, by 1.78). Only a folder whose name is a
/// version goes; anything else here is not snyvi's to remove.
///
/// And only one no daemon has started on for `UNUSED_FOR`: a test daemon
/// on a spare port may share this data folder with the daily one on
/// another version, and taking the daily's folder would pull the mod out
/// from under its open panels. Each start marks its own folder (`STARTED`),
/// so a folder in use is never that old.
pub fn prune(paths: &Paths) -> std::io::Result<usize> {
    let here = dir(paths);
    let Some(parent) = here.parent() else {
        return Ok(0);
    };
    let mut gone = 0;
    for e in std::fs::read_dir(parent)?.flatten() {
        let name = e.file_name();
        let is_version = name
            .to_str()
            .is_some_and(|n| semver::Version::parse(n).is_ok());
        if !is_version || e.path() == here || !e.file_type().is_ok_and(|t| t.is_dir()) {
            continue;
        }
        if !unused(&e.path()) {
            continue;
        }
        std::fs::remove_dir_all(e.path())?;
        gone += 1;
    }
    Ok(gone)
}

/// How long a version's folder sits with no daemon started on it before
/// `prune` takes it.
const UNUSED_FOR: std::time::Duration = std::time::Duration::from_secs(30 * 24 * 3600);

/// The file each start touches in its own folder: `write` leaves identical
/// files alone, so their times do not say when the folder was last used.
const STARTED: &str = ".started";

/// Whether no daemon has started on this folder for `UNUSED_FOR`: by its
/// `STARTED` mark, or for a folder from before 1.79 by the folder itself.
/// A time that cannot be read keeps the folder.
fn unused(folder: &std::path::Path) -> bool {
    let mark = folder.join(STARTED);
    let at = std::fs::metadata(&mark)
        .or_else(|_| std::fs::metadata(folder))
        .and_then(|m| m.modified());
    at.ok()
        .and_then(|t| t.elapsed().ok())
        .is_some_and(|age| age >= UNUSED_FOR)
}

/// `2.1.291 (Claude Code)` as three numbers.
pub fn parse_version(out: &str) -> Option<(u32, u32, u32)> {
    let v = out.split_whitespace().next()?;
    let mut n = v.split('.').map(|p| p.parse::<u32>().ok());
    Some((n.next()??, n.next()??, n.next()??))
}

static HAS_MODS: OnceLock<bool> = OnceLock::new();

/// Whether the `claude` on the daemon's PATH has mods, asked once: on a
/// thread of its own at start (`warm`), so a panel's start never waits on it.
/// Until it has answered, it is no.
pub fn claude_has_mods() -> bool {
    HAS_MODS.get().copied().unwrap_or(false)
}

/// At the daemon's start: this version's files on disk, older versions'
/// gone, and whether the `claude` here has mods.
pub fn start(paths: &Paths) {
    warm();
    let root = match write(paths, &crate::config::base_url()) {
        Ok(root) => root,
        Err(e) => {
            eprintln!("snyvi: could not write the Claude Code mod: {e}");
            return;
        }
    };
    if let Err(e) = std::fs::write(root.join(STARTED), b"") {
        eprintln!("snyvi: could not mark the Claude Code mod as in use: {e}");
    }
    if let Err(e) = prune(paths) {
        eprintln!("snyvi: could not remove an older Claude Code mod: {e}");
    }
}

fn warm() {
    std::thread::spawn(|| {
        let ok = crate::platform::find_on_path("claude")
            .and_then(|exe| {
                std::process::Command::new(exe)
                    .arg("--version")
                    .stdin(std::process::Stdio::null())
                    .output()
                    .ok()
            })
            .and_then(|o| parse_version(&String::from_utf8_lossy(&o.stdout)))
            .is_some_and(|v| v >= SINCE);
        let _ = HAS_MODS.set(ok);
    });
}

/// `CLAUDE_CODE_PLUGIN_DIRS` for a panel: the mod's folder, after whatever
/// the daemon's own environment already names.
pub fn plugin_dirs(root: &std::path::Path) -> String {
    let sep = if cfg!(windows) { ";" } else { ":" };
    match std::env::var("CLAUDE_CODE_PLUGIN_DIRS") {
        Ok(had) if !had.trim().is_empty() => format!("{had}{sep}{}", root.display()),
        _ => root.display().to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_version_is_three_numbers_and_mods_came_in_2_1_287() {
        assert_eq!(parse_version("2.1.291 (Claude Code)\n"), Some((2, 1, 291)));
        assert_eq!(parse_version("garbage"), None);
        assert!(parse_version("2.1.291").unwrap() >= SINCE);
        assert!(parse_version("2.1.286").unwrap() < SINCE);
        assert!(parse_version("2.2.0").unwrap() >= SINCE);
    }

    /// The mod is written whole beside its `snyvi.json`, and the version it
    /// says is this binary's.
    #[test]
    fn the_mod_is_written_whole_and_is_this_versions() {
        let tmp = std::env::temp_dir().join(format!("snyvi-mod-{}", std::process::id()));
        let paths = Paths {
            data_dir: tmp.join("data"),
            config_dir: tmp.join("config"),
            docs_dir: tmp.join("docs"),
            db_path: tmp.join("db"),
            token_path: tmp.join("token"),
        };
        let root = write(&paths, "http://127.0.0.1:7999").unwrap();
        for (rel, _) in FILES {
            assert!(root.join(rel).is_file(), "{rel}");
        }
        let link: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(root.join("snyvi.json")).unwrap())
                .unwrap();
        assert_eq!(link["url"], "http://127.0.0.1:7999");
        let manifest: serde_json::Value = serde_json::from_str(FILES[0].1).unwrap();
        assert_eq!(manifest["version"], crate::version::VERSION);
        let _ = std::fs::remove_dir_all(&tmp);
    }

    /// Older versions' folders unused for a month go at start; this
    /// version's, another version's a daemon started on lately (a test
    /// daemon sharing the data folder), a folder whose name is no version
    /// and a file named like one stay.
    #[test]
    fn older_versions_folders_are_pruned_and_nothing_else() {
        let tmp = std::env::temp_dir().join(format!("snyvi-mod-prune-{}", std::process::id()));
        let paths = Paths {
            data_dir: tmp.join("data"),
            config_dir: tmp.join("config"),
            docs_dir: tmp.join("docs"),
            db_path: tmp.join("db"),
            token_path: tmp.join("token"),
        };
        let mods = paths.data_dir.join("claude-mod");
        for old in [
            "1.70.0",
            "1.78.0/hooks",
            "2.0.0-rc.1",
            "notes",
            "1.7",
            "1.76.0",
        ] {
            std::fs::create_dir_all(mods.join(old)).unwrap();
        }
        // A start mark aged by hand. It is a file opened for writing, because
        // Windows will not set a folder's time through a handle that only reads.
        let long_ago = std::time::SystemTime::now() - 2 * UNUSED_FOR;
        for old in ["1.70.0", "1.78.0", "2.0.0-rc.1"] {
            let mark = mods.join(old).join(STARTED);
            std::fs::write(&mark, b"").unwrap();
            std::fs::OpenOptions::new()
                .write(true)
                .open(&mark)
                .and_then(|f| f.set_modified(long_ago))
                .unwrap();
        }
        // In use by another daemon: its mark is fresh.
        std::fs::write(mods.join("1.76.0").join(STARTED), b"").unwrap();
        std::fs::write(mods.join("1.71.0"), "a file, not a folder").unwrap();
        let root = write(&paths, "http://127.0.0.1:7999").unwrap();
        assert_eq!(prune(&paths).unwrap(), 3);
        let mut left: Vec<String> = std::fs::read_dir(&mods)
            .unwrap()
            .flatten()
            .map(|e| e.file_name().to_string_lossy().into_owned())
            .collect();
        left.sort();
        let mut want = vec![
            "1.7".to_string(),
            "1.71.0".into(),
            "1.76.0".into(),
            "notes".into(),
            crate::version::VERSION.into(),
        ];
        want.sort();
        assert_eq!(left, want);
        assert!(root.join("snyvi.json").is_file());
        let _ = std::fs::remove_dir_all(&tmp);
    }
}
