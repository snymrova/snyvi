//! The command line: what each `snyvi <subcommand>` parses to, and one
//! function per subcommand. `main` only hands over to [`run`].

use crate::{
    agents, bench, client, config, desktop, hook, mcp, platform, plural, receive, render, reset,
    secrets, server, setup, statusline, store, update, version, watch,
};
use anyhow::{Context, Result};
use clap::{Parser, Subcommand};
use std::io::Read;
use std::path::PathBuf;

#[derive(Parser)]
#[command(
    name = "snyvi",
    version,
    about = "All your passion projects, in one calm place"
)]
struct Cli {
    #[command(subcommand)]
    cmd: Cmd,
}

#[derive(Subcommand)]
enum Cmd {
    /// Run the viewer daemon in the foreground.
    Serve,
    /// Send a file (or stdin) to the viewer and print its link.
    Send {
        /// File to send. Reads stdin when omitted.
        file: Option<PathBuf>,
        #[arg(short, long)]
        title: Option<String>,
        #[arg(short, long)]
        workflow: Option<String>,
        /// Format hint: md, diff, rs, py, ...
        #[arg(short, long)]
        lang: Option<String>,
        /// Project directory (defaults to the current directory).
        #[arg(short, long)]
        project: Option<PathBuf>,
        /// Open the link in the browser after sending.
        #[arg(short, long)]
        open: bool,
    },
    /// Send a file now and again whenever it changes on disk, until interrupted.
    Watch {
        /// Files to watch.
        #[arg(required = true)]
        files: Vec<PathBuf>,
        /// Title (meant for a single file).
        #[arg(short, long)]
        title: Option<String>,
        #[arg(short, long)]
        workflow: Option<String>,
        /// Format hint: md, diff, rs, py, ...
        #[arg(short, long)]
        lang: Option<String>,
        /// Project directory (defaults to the current directory).
        #[arg(short, long)]
        project: Option<PathBuf>,
        /// Open the link in the browser after the first send.
        #[arg(short, long)]
        open: bool,
    },
    /// Open the viewer (or a document) in the native window if one is running, else the browser.
    Open { id: Option<String> },
    /// Read a folder straight from disk. Nothing is stored or added to the library.
    Browse {
        /// Directory to browse. Defaults to the current directory.
        dir: Option<PathBuf>,
        /// Print the link without opening a browser.
        #[arg(long)]
        no_open: bool,
    },
    /// Open the viewer in a native window (needs the `desktop` build feature; falls back to the browser).
    App {
        /// What to open there: a document id, a `snyvi://` link, or a URL on the daemon.
        /// This is what the desktop runs for a click on a `snyvi://` link.
        target: Option<String>,
    },
    /// Run the MCP server on stdio (for Claude Code).
    Mcp,
    /// Claude Code hook (reads hook JSON on stdin): sends Markdown files Claude writes, and tells a desk panel what Claude in it is doing.
    Hook,
    /// Claude Code status line (reads its JSON on stdin): tells a desk panel which model it is and how full its context window is. Prints nothing, or the status line you had before.
    Statusline,
    /// Register snyvi with an agent: claude, codex, cursor, claude-desktop, gemini, windsurf, vscode or zed. Safe to run again.
    Init {
        /// Which agent. Alone, lists every agent and what each has of snyvi.
        agent: Option<String>,
        /// Claude Code: also install the PostToolUse hook so every Markdown file Claude writes is sent automatically.
        #[arg(long)]
        auto: bool,
        /// Also add one line to the agent's instructions file (CLAUDE.md, AGENTS.md, GEMINI.md, ...) asking it to send you what it writes.
        #[arg(long, visible_alias = "claude-md")]
        instructions: bool,
    },
    /// Undo `init <agent>`: the MCP server entry and the instructions line. Documents are kept.
    Uninstall {
        /// Which agent: claude, codex, cursor, claude-desktop, gemini, windsurf, vscode or zed.
        agent: String,
    },
    /// The same as `init claude`: the MCP server and a session hook. Safe to run again.
    InitClaude {
        /// Also install the PostToolUse hook so every Markdown file Claude writes is sent automatically.
        #[arg(long)]
        auto: bool,
        /// Also add one line to ~/.claude/CLAUDE.md asking Claude to send you what it writes.
        #[arg(long)]
        claude_md: bool,
        /// What an installer runs on an update: point whatever Claude Code already has of snyvi at this binary, and add nothing.
        #[arg(long, conflicts_with_all = ["auto", "claude_md"])]
        refresh: bool,
    },
    /// The same as `uninstall claude`: the MCP server, the hooks and the CLAUDE.md line. Documents are kept.
    UninstallClaude,
    /// Linux: a menu entry, the icon, `snyvi://` links, and a systemd user unit (written, not enabled), all for this binary and all in your home. Safe to run again.
    InstallDesktop,
    /// Undo `install-desktop`: exactly the files it wrote.
    UninstallDesktop,
    /// Put `snyvi` on PATH: a link in /usr/local/bin or ~/.local/bin, or the binary's folder on Windows.
    InstallCli {
        /// Directory to link into (Linux and macOS). Defaults to /usr/local/bin when writable, else ~/.local/bin.
        dir: Option<PathBuf>,
    },
    /// Delete unpinned documents older than N days.
    Prune {
        #[arg(long, default_value_t = 30)]
        days: u32,
        /// List what would be deleted without deleting.
        #[arg(long)]
        dry_run: bool,
    },
    /// Back to a fresh install: every document, the index, the token, every key and Claude account, and the page's preferences go; the agents stay registered.
    Reset {
        /// Do not ask. Without it the number of documents has to be typed back, at a terminal.
        #[arg(long)]
        yes: bool,
        /// Say what would go, and stop.
        #[arg(long)]
        dry_run: bool,
        /// Also take snyvi out of Claude Code (what `uninstall-claude` does).
        #[arg(long)]
        agents: bool,
        /// Reset even though some documents are pinned. Refused otherwise: a pin means keep.
        #[arg(long)]
        pinned: bool,
    },
    /// Stop the background daemon.
    Stop,
    /// Restart the daemon so a newly installed binary takes over. Waits until no panel has an agent mid-turn or a program printing; Claude panels come back with their conversation.
    Restart {
        /// Do not wait for the panels to be quiet.
        #[arg(long)]
        now: bool,
        /// Call off a restart that is waiting for the panels to be quiet.
        #[arg(long, conflicts_with = "now")]
        cancel: bool,
    },
    /// Check for a new version, stage it, and restart onto it when the panels are quiet. Ignores the once-a-day floor: you asked.
    Update {
        #[command(subcommand)]
        what: Option<UpdateCmd>,
        /// Do not wait for the panels to be quiet.
        #[arg(long)]
        now: bool,
        /// One release by number, even an older one.
        #[arg(long)]
        to: Option<String>,
        /// Put the previous version back: the one the last update replaced.
        #[arg(long)]
        back: bool,
    },
    /// Print one of this desk's keys, for a command in a snyvi panel: `curl -H "x-api-key: $(snyvi key NAME)" ...`. Works only inside a panel; a key added after the panel started works at once.
    Key {
        /// The key's name, as the desk's Keys list shows it.
        name: String,
    },
    /// A desk's gallery, for a script calling an image or video model: `snyvi gallery add out.png --caption "warm" --model flux --cost 0.04 --desk 3`.
    Gallery {
        #[command(subcommand)]
        cmd: GalleryCmd,
    },
    /// A line for a desk's notes, from a script or another desk: `snyvi note suggest --desk OMD "Post on the site: …"`. It waits there as a suggestion the user keeps or removes.
    Note {
        #[command(subcommand)]
        cmd: NoteCmd,
    },
    /// Values for one of an organization's figures, for a collector script or by hand: `snyvi measure app-mau 45210 --source "counts API"`. A figure that is not there yet is made.
    Measure {
        /// The figure: lowercase letters, digits and dashes (app-mau).
        name: String,
        /// The value. Leave it out with --csv.
        value: Option<String>,
        /// Where it was read: an API, a store, a sheet. Shown beside the number.
        #[arg(long)]
        source: String,
        /// Its date, as 2026-12-31. Today when left out.
        #[arg(long)]
        date: Option<String>,
        /// A file of `date,value` lines, for a history brought in once.
        #[arg(long, conflicts_with_all = ["value", "date"])]
        csv: Option<PathBuf>,
        /// The organization, by name or id. A script snyvi runs is told its own (SNYVI_ORG); otherwise the one whose desk's folder you are in.
        #[arg(long)]
        org: Option<String>,
    },
    /// Show daemon status.
    Status,
    /// Say hello: the face, the version and the address. Not in the help; for whoever thought to ask.
    #[command(hide = true)]
    Hi,
    /// Print the HTML the reader view would show for a Markdown file. Not in the help; snyvi.com's build renders the docs with it (site/build.mjs).
    #[command(hide = true)]
    Render { file: PathBuf },
    /// Measure render speed on synthetic documents, and a daemon of its own: binary size, cold start, send, first byte, resident memory.
    Bench {
        /// Exit non-zero if any case exceeds its budget (SNYVI_BENCH_FACTOR scales budgets for slow CI runners).
        #[arg(long)]
        check: bool,
    },
}

#[derive(Subcommand)]
enum GalleryCmd {
    /// Add an output: a picture (png, jpg, gif, webp, avif) or a clip (mp4, webm, mov, m4v), copied in. Inside a snyvi panel it is that desk's; otherwise give --desk.
    Add {
        /// The file. Leave it out, with --job, for a tile that says it is being made.
        file: Option<PathBuf>,
        /// Your id for this output: the same job again with the file fills its tile.
        #[arg(long)]
        job: Option<String>,
        #[arg(long)]
        caption: Option<String>,
        #[arg(long)]
        model: Option<String>,
        #[arg(long)]
        prompt: Option<String>,
        /// In dollars.
        #[arg(long)]
        cost: Option<f64>,
        /// A clip's first frame, as a picture.
        #[arg(long)]
        poster: Option<PathBuf>,
        /// Why the job made nothing.
        #[arg(long)]
        failed: Option<String>,
        /// The gallery's name (gallery).
        #[arg(long)]
        name: Option<String>,
        /// On this desk, by its id, from anywhere.
        #[arg(long)]
        desk: Option<i64>,
    },
}

#[derive(Subcommand)]
enum NoteCmd {
    /// Suggest one line for a desk's notes. The desk is --desk (its name or id), else the desk of the folder you are in. It starts nothing: the user keeps it or removes it.
    Suggest {
        /// The line, at most 200 characters.
        text: String,
        /// The desk, by its name or id.
        #[arg(long)]
        desk: Option<String>,
        /// When it is due, in the user's words: `fri 10`, `tomorrow`, `in 3 days`.
        #[arg(long, default_value = "")]
        due: String,
        /// Who suggests it, shown on the row: `research`.
        #[arg(long, default_value = "")]
        by: String,
    },
}

/// `snyvi note suggest`: one line to a desk's notes, as a suggestion.
fn note_cmd(paths: &config::Paths, cmd: NoteCmd) -> Result<()> {
    let NoteCmd::Suggest {
        text,
        desk,
        due,
        by,
    } = cmd;
    let cwd = project_dir(None).unwrap_or_default();
    let pane = std::env::var(crate::agents::PANE_VAR).unwrap_or_default();
    let v = client::suggest_to_desk(
        paths,
        desk.as_deref().unwrap_or(""),
        &cwd,
        &text,
        &due,
        &by,
        &pane,
    )?;
    let at = v["desk"].as_str().unwrap_or("the desk");
    match v["due_error"].as_str() {
        Some(why) => println!("suggested on {at}, without a date: {why}"),
        None => println!("suggested on {at}: it waits there until the user keeps or removes it"),
    }
    Ok(())
}

#[derive(Subcommand)]
enum UpdateCmd {
    /// Say whether a newer version is out, and stop. Exit 10 when one is, 0 on the latest, 1 when the check failed.
    Check,
    /// Automatic updates on (the default): checked a few times a day, applied once a day at a quiet moment.
    On,
    /// Automatic updates off. `snyvi update` still works when you ask.
    Off,
}

/// `snyvi measure`: one value, or a history from a CSV, for a figure.
fn measure_cmd(paths: &config::Paths, cmd: Cmd) -> Result<()> {
    let Cmd::Measure {
        name,
        value,
        source,
        date,
        csv,
        org,
    } = cmd
    else {
        unreachable!("measure_cmd is handed Measure")
    };
    let values: Vec<(String, f64)> = match (csv, value) {
        (Some(file), _) => {
            let text = std::fs::read_to_string(&file)
                .with_context(|| format!("reading {}", file.display()))?;
            crate::record::number::parse_values(&text).map_err(|e| anyhow::anyhow!("{e}"))?
        }
        (None, Some(v)) => {
            let Some(n) = crate::record::number::number_in(&v) else {
                anyhow::bail!("\"{v}\" is not a number");
            };
            let d = date.unwrap_or_else(|| crate::record::number::today(crate::store::now()));
            vec![(d, n)]
        }
        (None, None) => anyhow::bail!("give a value, or --csv with a file of `date,value` lines"),
    };
    let org = org
        .or_else(|| std::env::var("SNYVI_ORG").ok())
        .unwrap_or_default();
    let by = std::env::var("SNYVI_ROUTINE").unwrap_or_default();
    let cwd = project_dir(None).unwrap_or_default();
    println!(
        "{}",
        client::measure(paths, &org, &cwd, &name, &values, &source, &by)?
    );
    Ok(())
}

pub(crate) fn run() -> Result<()> {
    let paths = config::paths();
    match Cli::parse().cmd {
        Cmd::Serve => serve(&paths),
        Cmd::Send {
            file,
            title,
            workflow,
            lang,
            project,
            open,
        } => send(&paths, file, title, workflow, lang, project, open),
        Cmd::Watch {
            files,
            title,
            workflow,
            lang,
            project,
            open,
        } => {
            let base = receive::Payload {
                title,
                workflow,
                lang,
                cwd: project_dir(project),
                ..Default::default()
            };
            watch::run_cli(&paths, &files, &base, open)
        }
        Cmd::Open { id } => {
            client::ensure_daemon()?;
            let url = match id {
                Some(id) => format!("{}/d/{id}", config::base_url()),
                None => config::base_url(),
            };
            client::open_where_the_reader_is(&url);
            Ok(())
        }
        Cmd::Browse { dir, no_open } => browse(&paths, dir, no_open),
        Cmd::App { target } => app(&paths, target),
        Cmd::Mcp => mcp::run(paths),
        Cmd::Hook => hook::run(&paths),
        Cmd::Statusline => statusline::run(&paths),
        Cmd::Init {
            agent: None,
            auto: _,
            instructions: _,
        } => agents::list(&paths),
        Cmd::Init {
            agent: Some(id),
            auto,
            instructions,
        } => init(&id, auto, instructions),
        Cmd::Uninstall { agent: id } => match agents::find(&id) {
            Some(a) if a.id == "claude" => setup::uninstall_claude(),
            Some(a) => agents::uninstall(&a),
            None => no_such_agent(&id),
        },
        Cmd::InitClaude { refresh: true, .. } => setup::refresh_claude(),
        Cmd::InitClaude {
            auto, claude_md, ..
        } => setup::init_claude(auto, claude_md),
        Cmd::InstallDesktop => setup::install_desktop(),
        Cmd::UninstallDesktop => setup::uninstall_desktop(),
        Cmd::UninstallClaude => setup::uninstall_claude(),
        Cmd::InstallCli { dir } => setup::install_cli(dir),
        Cmd::Prune { days, dry_run } => prune(&paths, days, dry_run),
        Cmd::Reset {
            yes,
            dry_run,
            agents,
            pinned,
        } => reset::run(
            &paths,
            reset::Opts {
                yes,
                dry_run,
                agents,
                pinned,
            },
        ),
        Cmd::Stop => {
            if !client::stop(&paths)? {
                println!("not running");
            }
            Ok(())
        }
        Cmd::Restart { cancel: true, .. } => client::cancel_restart(&paths),
        Cmd::Restart { now, .. } => client::restart(&paths, now),
        Cmd::Update {
            what,
            now,
            to,
            back,
        } => match what {
            Some(UpdateCmd::Check) => {
                if client::update_check(&paths)? {
                    std::process::exit(10);
                }
                Ok(())
            }
            Some(UpdateCmd::On) => client::update_auto(&paths, true),
            Some(UpdateCmd::Off) => client::update_auto(&paths, false),
            None => client::update(&paths, client::UpdateOpts { now, to, back }),
        },
        Cmd::Key { name } => print_key(&paths, &name),
        Cmd::Gallery { cmd } => gallery_cmd(&paths, cmd),
        Cmd::Note { cmd } => note_cmd(&paths, cmd),
        c @ Cmd::Measure { .. } => measure_cmd(&paths, c),
        Cmd::Status => status(&paths),
        Cmd::Bench { check } => bench::run(check),
        Cmd::Hi => hi(),
        Cmd::Render { file } => render_file(&file),
    }
}

/// `snyvi render FILE`: the reader view's HTML for a Markdown file, on
/// stdout. snyvi.com's build renders the docs with it, so a page on the
/// site reads as it does in the window.
fn render_file(file: &std::path::Path) -> Result<()> {
    let source =
        std::fs::read_to_string(file).with_context(|| format!("reading {}", file.display()))?;
    print!(
        "{}",
        render::Renderer::new().render_markdown_uncapped(&source, None, None)
    );
    Ok(())
}

/// `snyvi key NAME`: a desk key's value with no newline. `$(...)` would drop
/// one anyway, and a pipe should get the value exactly.
fn print_key(paths: &config::Paths, name: &str) -> Result<()> {
    use std::io::Write;
    let value = client::key(paths, name)?;
    let mut out = std::io::stdout().lock();
    out.write_all(value.as_bytes())?;
    out.flush()?;
    Ok(())
}

/// `--project`, or the current directory: the project a send is filed under.
fn project_dir(project: Option<PathBuf>) -> Option<String> {
    project
        .or_else(|| std::env::current_dir().ok())
        .map(|p| p.to_string_lossy().to_string())
}

fn no_such_agent(id: &str) -> Result<()> {
    anyhow::bail!(
        "no agent called `{id}`; one of {}",
        agents::ids().join(", ")
    )
}

fn serve(paths: &config::Paths) -> Result<()> {
    // First, before anything a bad release could break: a version
    // just applied that keeps dying before it holds the port is
    // taken back out, and the one before it started instead.
    if let Ok(exe) = std::env::current_exe() {
        let exe = exe.canonicalize().unwrap_or(exe);
        if let update::FirstStart::RolledBack(v) = update::first_start(paths, &exe) {
            eprintln!("snyvi: {v} was started and never came up, twice; the previous version is back in its place, and starting");
            return restart_self(&exe);
        }
    }
    // The reader's time zone, while this is the only thread: dates on notes
    // ring at their hour (`crate::due`).
    crate::due::read_offset();
    let rt = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(2)
        // Renders run on blocking threads, and a thread's freed memory
        // is only handed back when that thread next touches the
        // allocator -- which an idle one never does. Tokio keeps an
        // idle blocking thread for ten seconds, so a 1 MB document
        // left the daemon at 84 MB resident for ten seconds after it
        // had answered, and 42 MB the moment the thread went. A
        // thread is cheap to start next to a render; a second is
        // enough to serve a burst of sends from one.
        .thread_keep_alive(std::time::Duration::from_secs(1))
        .enable_all()
        .build()?;
    let why = rt.block_on(server::run(paths.clone()))?;
    // The runtime goes before a successor is started: its listener
    // is what the successor binds, and it must be closed, not merely
    // no longer served.
    drop(rt);
    match why {
        server::Leaving::Stopped => Ok(()),
        server::Leaving::Restart { exe, apply } => server::relaunch(exe, apply, paths),
    }
}

fn send(
    paths: &config::Paths,
    file: Option<PathBuf>,
    title: Option<String>,
    workflow: Option<String>,
    lang: Option<String>,
    project: Option<PathBuf>,
    open: bool,
) -> Result<()> {
    let (content, path) = match &file {
        Some(f) => (
            None,
            Some(
                f.canonicalize()
                    .unwrap_or(f.clone())
                    .to_string_lossy()
                    .to_string(),
            ),
        ),
        None => {
            let mut s = String::new();
            std::io::stdin()
                .read_to_string(&mut s)
                .context("reading stdin")?;
            (Some(s), None)
        }
    };
    let cwd = project_dir(project);
    let payload = receive::Payload {
        path,
        content,
        title,
        workflow,
        lang,
        cwd,
        session: None,
        origin: Some("cli".into()),
        sender: None,
        pane: None,
        peer: None,
    };
    let resp = client::send(paths, &payload)?;
    let url = resp
        .get("url")
        .and_then(|u| u.as_str())
        .unwrap_or("")
        .to_string();
    println!("{url}");
    // Where it went, beside the link and never in place of it: stdout stays
    // the URL alone, which scripts read.
    let said = |k: &str| resp.get(k).and_then(|v| v.as_bool()).unwrap_or(false);
    if said("existing") {
        eprintln!("already in snyvi, unchanged");
    } else if said("window") {
        eprintln!("waiting in snyvi");
    }
    if open {
        client::open_where_the_reader_is(&url);
    }
    Ok(())
}

fn browse(paths: &config::Paths, dir: Option<PathBuf>, no_open: bool) -> Result<()> {
    let dir = dir
        .or_else(|| std::env::current_dir().ok())
        .context("no directory given and no current directory")?;
    let dir = dir
        .canonicalize()
        .with_context(|| format!("no such directory: {}", dir.display()))?;
    let url = client::browse(paths, &dir.to_string_lossy())?;
    println!("{url}");
    if !no_open {
        client::open_where_the_reader_is(&url);
    }
    Ok(())
}

fn app(paths: &config::Paths, target: Option<String>) -> Result<()> {
    client::ensure_daemon()?;
    let url = match target {
        Some(t) => desktop::resolve(&t),
        None => config::base_url(),
    };
    // A window that is up takes the link and comes forward; there is
    // no starting another. Without one, this becomes the window --
    // and a new window is the only thing a capability is minted for,
    // since the one already up has held its own since it opened.
    if client::window_is_up() && desktop::hand_to_window(&url) {
        return Ok(());
    }
    desktop::open(&url, client::mint_capability(paths).as_deref())
}

fn init(id: &str, auto: bool, instructions: bool) -> Result<()> {
    match agents::find(id) {
        Some(a) if a.id == "claude" => setup::init_claude(auto, instructions),
        Some(a) if auto => anyhow::bail!(
            "--auto is Claude Code's hook; `snyvi init {}` takes no flags but --instructions",
            a.id
        ),
        Some(a) => agents::init(&a, instructions),
        None => no_such_agent(id),
    }
}

fn prune(paths: &config::Paths, days: u32, dry_run: bool) -> Result<()> {
    let store = store::Store::open(paths)?;
    let before = store::now() - i64::from(days) * 86_400;
    let gone = store.prune(before, dry_run)?;
    for (id, title) in &gone {
        println!(
            "{} {id}  {title}",
            if dry_run { "would delete" } else { "deleted" }
        );
    }
    println!(
        "{}{}",
        plural(gone.len(), "document"),
        if dry_run {
            " would be deleted"
        } else {
            " deleted"
        }
    );
    // Closed panels, on the same terms as a deleted document: kept
    // for Undo until a prune, and their saved text goes with them.
    let panels = store.prune_panes(before, dry_run)?;
    for (id, what) in &panels {
        if !dry_run {
            // Its kept lines and its last screen (`.scr`, from 1.17).
            for ext in ["txt", "scr"] {
                let _ =
                    std::fs::remove_file(paths.data_dir.join("panes").join(format!("{id}.{ext}")));
            }
        }
        println!(
            "{} panel {id}  {what}",
            if dry_run { "would delete" } else { "deleted" }
        );
    }
    if !panels.is_empty() {
        println!(
            "{}{}",
            plural(panels.len(), "closed panel"),
            if dry_run {
                " would be deleted"
            } else {
                " deleted"
            }
        );
    }
    // A pruned desk's keys go with it: the names from the store, the
    // values from the keychain or the file they were kept in.
    let keys = store.prune_desk_keys(before, dry_run)?;
    if !dry_run {
        let secrets = secrets::Secrets::new(paths.config_dir.join("keys.json"));
        for (desk, name) in &keys {
            secrets.forget(*desk, name);
        }
    }
    for (desk, name) in &keys {
        println!(
            "{} key {name} of desk {desk}",
            if dry_run { "would forget" } else { "forgot" }
        );
    }
    // Closed desks, after their panels: the cascade takes their notes
    // and what is left of their rows, and the text went just above.
    let desks = store.prune_desks(before, dry_run)?;
    for (id, name) in &desks {
        println!(
            "{} desk {id}  {name}",
            if dry_run { "would delete" } else { "deleted" }
        );
    }
    if !desks.is_empty() {
        println!(
            "{}{}",
            plural(desks.len(), "closed desk"),
            if dry_run {
                " would be deleted"
            } else {
                " deleted"
            }
        );
    }
    Ok(())
}

fn status(paths: &config::Paths) -> Result<()> {
    match client::health() {
        Some(h) => {
            println!("{}", serde_json::to_string_pretty(&h)?);
            let running = h.get("version").and_then(|v| v.as_str()).unwrap_or("");
            if running != version::VERSION {
                println!(
                    "\nthis binary is {} but the daemon is {running}; run `snyvi restart`",
                    version::VERSION
                );
            }
            if let Some(line) = client::update_line(&h["update"]) {
                println!("{line}");
            }
            let log = platform::daemon_log(&paths.data_dir);
            if log.exists() {
                println!("log: {}", log.display());
            }
        }
        None => println!("not running (would listen on {})", config::base_url()),
    }
    println!("{}", setup::claude_code_status());
    for line in agents::status_lines() {
        println!("{line}");
    }
    Ok(())
}

/// The one place the mascot is in a terminal, and only when asked
/// (docs/DESIGN.md §2.4): never in an install's last line, never in a
/// hook. Awake when a daemon answers, asleep when none does.
fn hi() -> Result<()> {
    let h = client::health();
    let up = h.is_some();
    let running = h
        .as_ref()
        .and_then(|h| h.get("version").and_then(|v| v.as_str()))
        .map(str::to_string);
    let eyes = if up { "●  ●" } else { "-  -" };
    println!("     ▪\n   ╭──────╮\n   │ {eyes} │\n   │  ‿   │\n   ╰──────╯");
    match running {
        Some(v) if v != version::VERSION => println!(
            "   snyvi {v} at {} · this binary is {}",
            config::base_url(),
            version::VERSION
        ),
        Some(_) => println!(
            "   snyvi {} at {} · here",
            version::VERSION,
            config::base_url()
        ),
        None => println!(
            "   snyvi {} · asleep; would listen at {}",
            version::VERSION,
            config::base_url()
        ),
    }
    Ok(())
}

/// The file at `exe`, which `update::first_start` has just put the previous
/// version back into, in place of this process: the same pid under
/// systemd, so the unit carries on as if nothing happened.
fn restart_self(exe: &std::path::Path) -> Result<()> {
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        let e = std::process::Command::new(exe).arg("serve").exec();
        anyhow::bail!("starting {} again: {e}", exe.display());
    }
    #[cfg(not(unix))]
    {
        platform::spawn_daemon(exe)?;
        Ok(())
    }
}

/// `snyvi gallery add`: the paths made absolute here, since the daemon
/// reads them from wherever it runs.
fn gallery_cmd(paths: &config::Paths, cmd: GalleryCmd) -> Result<()> {
    let GalleryCmd::Add {
        file,
        job,
        caption,
        model,
        prompt,
        cost,
        poster,
        failed,
        name,
        desk,
    } = cmd;
    let abs = |p: Option<PathBuf>| -> Result<String> {
        Ok(match p {
            None => String::new(),
            Some(p) => std::path::absolute(&p)?.to_string_lossy().to_string(),
        })
    };
    let body = serde_json::json!({
        "file": abs(file)?, "job": job, "caption": caption, "model": model, "prompt": prompt,
        "cost": cost, "poster": abs(poster)?, "failed": failed, "name": name,
    });
    // The panel's own desk by its id is still the panel's add, said as
    // the panel's.
    let desk = desk.filter(|d| Some(*d) != panel_desk(paths));
    let v = client::gallery(paths, body, desk)?;
    println!("{}", v["id"]);
    Ok(())
}

/// The desk of the snyvi panel this runs in, read from the database (read
/// only: it is the daemon's), or None outside one.
fn panel_desk(paths: &config::Paths) -> Option<i64> {
    let pane = std::env::var("SNYVI_SESSION")
        .ok()
        .filter(|p| crate::pane::valid_id(p))?;
    rusqlite::Connection::open_with_flags(
        &paths.db_path,
        rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY,
    )
    .ok()?
    .query_row("SELECT desk_id FROM panes WHERE id = ?1", [pane], |r| {
        r.get(0)
    })
    .ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    use clap::CommandFactory;

    /// 1.67.1: every command line the skill shows an agent is one this
    /// binary has. A code span that opens with `snyvi ` is read word by word
    /// for as long as the words are subcommands; the first must be one, and a
    /// lower-case word after a group (`snyvi gallery ad`) must be too.
    #[test]
    fn every_command_the_skill_shows_exists() {
        let cli = Cli::command();
        let mut seen = 0;
        for (file, text) in crate::setup::skill_files() {
            for span in text.split('`').skip(1).step_by(2) {
                let Some(rest) = span.strip_prefix("snyvi ") else {
                    continue;
                };
                let mut at = &cli;
                for (i, word) in rest.split_whitespace().enumerate() {
                    let plain = word.chars().all(|c| c.is_ascii_lowercase() || c == '-');
                    match at.find_subcommand(word) {
                        Some(next) => at = next,
                        None if i == 0 => panic!("{file}: `{span}`: no command `{word}`"),
                        None if plain && at.has_subcommands() && !word.starts_with('-') => {
                            panic!("{file}: `{span}`: no `{word}` under `{}`", at.get_name())
                        }
                        None => break,
                    }
                }
                seen += 1;
            }
        }
        assert!(seen >= 5, "the skill showed only {seen} commands");
    }
}
