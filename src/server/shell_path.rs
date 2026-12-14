//! The reader's shell PATH, and the two pieces of process care every
//! routine's command shares (`routine_gate::run`, `script_run`).
//!
//! A daemon started by systemd or launchd has almost no `PATH`, so a
//! routine's `npm` or `gh` would not be found on it. The login shell's is
//! read once, at start (`spawn`), and every command after that runs with it
//! (`path_now`). Until it is read -- a few seconds at most -- a command gets
//! the daemon's own. This was the widget runner's start-up until 1.79; the
//! widgets went and this stayed.

use std::time::Duration;
use tokio::io::AsyncReadExt;

/// The login shell's PATH, once it has been read.
static LOGIN_PATH: std::sync::OnceLock<String> = std::sync::OnceLock::new();

/// Read the login shell's PATH, once, off the start's own path: the daemon
/// answers while a slow `.zshrc` loads.
pub(crate) fn spawn() {
    tokio::spawn(async {
        let path = login_path().await;
        let _ = LOGIN_PATH.set(path);
    });
}

/// The PATH a command is given: the login shell's, or the daemon's own
/// before it has been read.
pub(crate) fn path_now() -> String {
    LOGIN_PATH
        .get()
        .cloned()
        .unwrap_or_else(|| std::env::var("PATH").unwrap_or_default())
}

/// At most `cap` bytes of stderr, and the rest read and let go: a run
/// that chatters there (node's warnings, git's progress) and prints its
/// answer fine is not killed by a closed pipe. The timeout still ends it.
pub(crate) async fn read_drained<R: tokio::io::AsyncRead + Unpin>(
    p: Option<R>,
    cap: u64,
) -> Vec<u8> {
    let mut buf = Vec::new();
    if let Some(mut p) = p {
        let _ = AsyncReadExt::take(&mut p, cap).read_to_end(&mut buf).await;
        let _ = tokio::io::copy(&mut p, &mut tokio::io::sink()).await;
    }
    buf
}

/// End a run and everything it started: a `git` under `sh` does not live
/// on past its command's timeout.
pub(crate) fn stop_group(pid: Option<u32>) {
    let Some(pid) = pid else { return };
    #[cfg(unix)]
    unsafe {
        libc::kill(-(pid as i32), libc::SIGKILL);
    }
    #[cfg(windows)]
    {
        let _ = std::process::Command::new("taskkill")
            .args(["/T", "/F", "/PID", &pid.to_string()])
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .status();
    }
}

/// The reader's PATH as their shell has it, read once: a shell on every
/// run would be slow. Interactive as well as login, because a version
/// manager -- nvm, pyenv, asdf -- is loaded in `.zshrc` or `.bashrc`, which
/// a login shell alone skips (#112). An interactive shell may print a
/// greeting, so the PATH comes between markers. A login shell when that
/// says nothing, and the daemon's own when neither does.
async fn login_path() -> String {
    let own = std::env::var("PATH").unwrap_or_default();
    if cfg!(windows) {
        return own;
    }
    let shell = std::env::var("SHELL")
        .ok()
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "/bin/sh".into());
    shell_path(&shell).await.unwrap_or(own)
}

/// The PATH `shell` has, interactive and login, or login alone.
async fn shell_path(shell: &str) -> Option<String> {
    let say = format!("printf '\\n{PATH_MARK}%s{PATH_MARK}\\n' \"$PATH\"");
    for flags in [&["-i", "-l", "-c"][..], &["-l", "-c"][..]] {
        let ask = tokio::process::Command::new(shell)
            .args(flags)
            .arg(&say)
            .stdin(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .kill_on_drop(true)
            .output();
        if let Ok(Ok(o)) = tokio::time::timeout(Duration::from_secs(5), ask).await {
            if let Some(p) = marked_path(&String::from_utf8_lossy(&o.stdout)) {
                return Some(p);
            }
        }
    }
    None
}

/// What a shell's PATH is fenced with, so whatever else it prints is not.
const PATH_MARK: &str = "__snyvi_path__";

/// The PATH between the markers, when it is there and not empty.
fn marked_path(out: &str) -> Option<String> {
    let (_, rest) = out.split_once(PATH_MARK)?;
    let (p, _) = rest.split_once(PATH_MARK)?;
    let p = p.trim();
    (!p.is_empty()).then(|| p.to_string())
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;

    #[test]
    fn the_path_is_read_between_its_markers() {
        let out = format!("Welcome back!\n{PATH_MARK}/a/bin:/usr/bin{PATH_MARK}\nbye");
        assert_eq!(marked_path(&out).as_deref(), Some("/a/bin:/usr/bin"));
        assert_eq!(marked_path("no markers here"), None);
        assert_eq!(marked_path(&format!("{PATH_MARK}{PATH_MARK}")), None);
    }

    #[tokio::test]
    async fn a_shell_rc_reaches_the_path() {
        // What .zshrc or .bashrc adds -- nvm's way -- is on it: the shell
        // here is a script that adds to PATH only when interactive.
        let dir = std::env::temp_dir().join(format!("snyvi-shell-rc-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let sh = dir.join("fakesh");
        std::fs::write(
            &sh,
            "#!/bin/sh\ncase \"$1\" in -i) PATH=/from/rc:$PATH;; esac\n\
             for a; do last=$a; done\necho hello\n/bin/sh -c \"$last\"\n",
        )
        .unwrap();
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&sh, std::fs::Permissions::from_mode(0o755)).unwrap();
        let p = shell_path(sh.to_str().unwrap()).await.unwrap();
        let _ = std::fs::remove_dir_all(&dir);
        assert!(p.starts_with("/from/rc:"), "{p}");
    }
}
