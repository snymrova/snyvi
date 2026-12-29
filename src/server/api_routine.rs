//! Routines over HTTP (`crate::routine`, 1.50; the field and the draft,
//! 1.53, plan f30461f2c1): the window's, and only the window's. Every route
//! is behind the desk's gate (`refuse_desk`), and a routine is checked to
//! be on the desk the route names. No route behind the token makes, widens
//! or runs one: an agent may offer a routine (`suggest_desk_note` with
//! `every`), and only the reader's Start makes it run on its own.
//!
//! The way in is one: a line in the Routines field is read here first
//! (`read`, for the chip), then made a draft (`new_routine`), whose sheet
//! comes back in the same reply. The sheet's Try once now runs it while the
//! reader watches; Start it allows the file as it is and gives it its hour.
//!
//! 2.5 (plan 607bac8090, part 7): the sheet changes a routine's line and
//! its When, one line, and nothing else. What it runs with -- its model,
//! its effort, what waits for the reader, its check -- is its file's to
//! say, and the sheet shows it (`head`, `kept`, `check`). A routine whose
//! file has a new version runs on from its copy: `allow` takes the new one,
//! `keep` keeps the old. One that ended is listed apart (`ended`) and
//! `again` starts it again.

use super::*;
use crate::due::every::{every_times, once};
use crate::routine::{self, places, times, waits, Added, Made, Routine};

type Q = Query<std::collections::HashMap<String, String>>;

/// The longest diff a sheet shows, in lines.
const DIFF_LINES: usize = 400;
/// How many ended routines History lists.
const ENDED_SHOWN: i64 = 20;

fn refused(code: StatusCode, error: impl Into<String>) -> Response {
    (code, Json(json!({ "error": error.into() }))).into_response()
}

/// What a routine's row needs beyond the store: how its file stands, and
/// its state in one word.
fn row_json(r: &Routine, root: &std::path::Path) -> serde_json::Value {
    let mut v = json!(r);
    let file = routine::file_state(root, r);
    v["file"] = json!(file);
    v["state"] = json!(r.state());
    v["health"] = json!(routine_health(r, file));
    // A held hour runs when its hold is over, not at the hour it kept.
    v["next_at"] = json!(if r.due_at > 0 {
        r.due_at.max(r.retry_at)
    } else {
        0
    });
    v
}

/// A routine's health in one word (1.66), for its row's dot and the brief:
/// `ok`; `late`, its last run failed and it will try again; `stopped`, it
/// cannot run until the reader does something; `new` (2.5), its file has a
/// new version and it runs on as allowed, from its copy; and `paused`,
/// `draft`, `offer` or `ended` for the ones that are not meant to run.
fn routine_health(r: &Routine, file: &str) -> &'static str {
    match r.state() {
        "offer" => return "offer",
        "draft" => return "draft",
        "paused" => return "paused",
        "ended" => return "ended",
        _ => {}
    }
    // A version the reader passed over ("Keep the old one") is no news:
    // it runs on as allowed, and says nothing until the file changes again.
    let kept_old = r.stuck.is_empty() && !r.declined.is_empty() && file == "changed";
    if kept_old && routine::copy::SESSIONS && !r.copy.is_empty() {
        return "ok";
    }
    if !r.stuck.is_empty() || matches!(file, "changed" | "gone" | "two") {
        return if routine::copy::SESSIONS && !r.copy.is_empty() {
            "new"
        } else {
            "stopped"
        };
    }
    if r.outcome == "failed" {
        return "late";
    }
    "ok"
}

/// The routine `row` when it is on the desk `id`.
fn on_desk(app: &App, id: i64, row: i64) -> Option<(Routine, crate::desk::Desk)> {
    let r = app.store.clocked(|c, _| routine::get(c, row)).ok()??;
    if r.desk_id != id {
        return None;
    }
    let desk = app.store.desk(id).ok()??;
    Some((r, desk))
}

/// A desk's routines on view, for the rail, and the ones that ended, the
/// latest first, for its History.
pub(crate) async fn desk_routines(
    State(app): S,
    headers: HeaderMap,
    Path(id): Path<i64>,
    Query(q): Q,
) -> Response {
    if let Some(no) = refuse_desk(&app, &headers, &q) {
        return no;
    }
    let Ok(Some(desk)) = app.store.desk(id) else {
        return StatusCode::NOT_FOUND.into_response();
    };
    match app.store.clocked(|c, now| {
        let rs = routine::for_desk(c, id)?;
        let changes = rs
            .iter()
            .map(|r| routine::said::last(c, r.id, now))
            .collect::<anyhow::Result<Vec<_>>>()?;
        Ok((rs, changes, routine::ended_of(c, id, ENDED_SHOWN)?))
    }) {
        Ok((rs, changes, ended)) => {
            let root = std::path::PathBuf::from(&desk.root);
            // 2.6: what changed in it this week is on its own row.
            let rows: Vec<_> = rs
                .iter()
                .zip(changes)
                .map(|(r, change)| {
                    let mut v = row_json(r, &root);
                    if let Some(change) = change {
                        v["change"] = json!(change);
                    }
                    v
                })
                .collect();
            // One that ended is not read from disk: its file is not run.
            let ended: Vec<_> = ended
                .iter()
                .map(|r| {
                    let mut v = json!(r);
                    v["state"] = json!("ended");
                    v["health"] = json!("ended");
                    v
                })
                .collect();
            Json(json!({ "routines": rows, "ended": ended })).into_response()
        }
        Err(e) => err(e),
    }
}

/// The commands and skills `/` lists in the Routines field: each name once,
/// as Claude Code would run it (`places::list`, cached by the folders'
/// times), with how many are the project's and how many the reader's.
pub(crate) async fn desk_commands(
    State(app): S,
    headers: HeaderMap,
    Path(id): Path<i64>,
    Query(q): Q,
) -> Response {
    if let Some(no) = refuse_desk(&app, &headers, &q) {
        return no;
    }
    let Ok(Some(desk)) = app.store.desk(id) else {
        return StatusCode::NOT_FOUND.into_response();
    };
    let root = std::path::PathBuf::from(&desk.root);
    let list = tokio::task::spawn_blocking(move || places::list(&root))
        .await
        .unwrap_or_default();
    let mine = list.iter().filter(|p| p.who == places::Who::You).count();
    let v: Vec<_> = list
        .iter()
        .map(|p| json!({ "name": p.name, "tag": p.tag(), "who": p.who, "kind": p.kind, "about": p.about, "file": p.file }))
        .collect();
    Json(json!({ "commands": v, "project": list.len() - mine, "yours": mine })).into_response()
}

/// What a line would become, said as the chip says it: the daemon's own
/// grammar, so the window has none of its own (D7).
///
/// 1.63: the field is what-only, so a line needs no when; one it ends in is
/// still read, and a tail snyvi cannot read is a hint, not an error.
fn read_json(root: &std::path::Path, text: &str, now: i64) -> serde_json::Value {
    let text = text.trim();
    let Some(line) = routine::typed(text, now, crate::due::offset()) else {
        let first = text
            .trim_start_matches('/')
            .split_whitespace()
            .next()
            .unwrap_or("");
        if text.starts_with('/') && !first.is_empty() {
            return json!({ "error": format!("no /{first} here: no command or skill by that name") });
        }
        return json!({});
    };
    let mut v = json!({ "name": line.name });
    match &line.every {
        Some(t) => {
            v["every"] = json!(t.words());
            v["next"] = json!(t.next_after(now, crate::due::offset()));
        }
        None => {
            let low = text.to_ascii_lowercase();
            let tail = ["every ", "daily", "weekdays", "hourly"]
                .iter()
                .filter_map(|w| low.rfind(w))
                .max();
            if tail.is_some_and(|i| text.len() - i <= 24) {
                v["hint"] = json!("its when goes in its sheet: every day 07:30 · every mon 9 · every hour 8-20 · or once: tomorrow 9");
            }
        }
    }
    match routine::resolve(root, &line) {
        Made::File(p, _) => {
            v["cmd"] = json!(line.cmd);
            v["where"] = json!(p.tag());
            v["about"] = json!(p.about);
            v["path"] = json!(p.file);
            v["words"] = json!(false);
        }
        Made::Words => v["words"] = json!(true),
        Made::Two(a, b) => {
            v["error"] = json!(format!("two /{}: {a} and {b} -- rename one", line.cmd));
            v["two"] = json!([a, b]);
        }
        Made::NoFile(cmd) => {
            v["error"] = json!(format!("no /{cmd} here: no command or skill by that name"));
        }
    }
    v
}

/// A When read for the sheet as it is typed: each of its lines said back
/// with when it next runs, or why it is not one.
fn when_json(text: &str, now: i64) -> serde_json::Value {
    if text.trim().is_empty() {
        return json!({ "lines": [] });
    }
    match times::when(text, now) {
        Ok(w) => {
            let off = crate::due::offset();
            let lines: Vec<serde_json::Value> = w
                .lines
                .iter()
                .map(|l| {
                    json!({
                        "every": l.times.words(),
                        "words": l.words,
                        "gated": l.gated,
                        "next": l.times.next_after(now, off),
                    })
                })
                .collect();
            json!({ "lines": lines })
        }
        Err(why) => json!({ "error": why }),
    }
}

/// `GET …/routines/read?text=`: what Enter would make of the line.
pub(crate) async fn read_line(
    State(app): S,
    headers: HeaderMap,
    Path(id): Path<i64>,
    Query(q): Q,
) -> Response {
    if let Some(no) = refuse_desk(&app, &headers, &q) {
        return no;
    }
    let Ok(Some(desk)) = app.store.desk(id) else {
        return StatusCode::NOT_FOUND.into_response();
    };
    // 2.5: `?when=` reads a When, whole, as the sheet's one line says it.
    if let Some(w) = q.get("when") {
        return Json(when_json(w, crate::store::now())).into_response();
    }
    let text = q.get("text").cloned().unwrap_or_default();
    let root = std::path::PathBuf::from(&desk.root);
    let v = tokio::task::spawn_blocking(move || read_json(&root, &text, crate::store::now()))
        .await
        .unwrap_or_default();
    Json(v).into_response()
}

#[derive(Deserialize, Default)]
#[serde(default)]
pub(crate) struct LineBody {
    text: String,
}

/// From the Routines field: a draft, and its sheet in the same reply. A
/// line typed with `/` must name a command or skill; any other line whose
/// first word is none is the reader's own words. Nothing runs and nothing
/// is allowed until Try once now or Start it.
pub(crate) async fn new_routine(
    State(app): S,
    headers: HeaderMap,
    Path(id): Path<i64>,
    Query(q): Q,
    Json(b): Json<LineBody>,
) -> Response {
    if let Some(no) = refuse_desk(&app, &headers, &q) {
        return no;
    }
    let Ok(Some(desk)) = app.store.desk(id) else {
        return StatusCode::NOT_FOUND.into_response();
    };
    let Some(line) = routine::typed(&b.text, crate::store::now(), crate::due::offset()) else {
        return refused(
            StatusCode::BAD_REQUEST,
            "a routine is a command or your own words: /newsroom, or open PRs, summarise",
        );
    };
    let root = std::path::PathBuf::from(&desk.root);
    let made = match routine::resolve(&root, &line) {
        Made::File(p, _) => Ok(p.file),
        Made::Words => Ok(String::new()),
        Made::Two(a, b) => Err(format!("two /{}: {a} and {b}", line.cmd)),
        Made::NoFile(cmd) => Err(format!("no /{cmd} here")),
    };
    let file = match made {
        Ok(f) => f,
        Err(why) => {
            let more = if why.starts_with("two") {
                "Claude Code's docs don't say which runs, so rename one"
            } else {
                "no command or skill by that name in this desk's folder or yours"
            };
            return refused(StatusCode::CONFLICT, format!("{why}: {more}"));
        }
    };
    let line = if file.is_empty() {
        line.into_words()
    } else {
        line
    };
    match app
        .store
        .clocked(|c, now| routine::add(c, id, &line, &[], &file, &routine::Offer::default(), now))
    {
        Ok(Added::Routine(r)) => {
            super::routine_run::changed(&app, id);
            (StatusCode::CREATED, Json(sheet_json(&app, &r, &desk).await)).into_response()
        }
        Ok(Added::Full) => refused(
            StatusCode::CONFLICT,
            format!("a desk keeps {} routines", routine::PER_DESK),
        ),
        Ok(Added::NoSuchDesk) => StatusCode::NOT_FOUND.into_response(),
        Err(e) => err(e),
    }
}

/// The sheet: the routine, its When in one line, the file it runs and what
/// that says it runs with, Ready, the diff when it has a new version, and
/// its last runs.
pub(crate) async fn routine_sheet(
    State(app): S,
    headers: HeaderMap,
    Path((id, row)): Path<(i64, i64)>,
    Query(q): Q,
) -> Response {
    if let Some(no) = refuse_desk(&app, &headers, &q) {
        return no;
    }
    let Some((r, desk)) = on_desk(&app, id, row) else {
        return StatusCode::NOT_FOUND.into_response();
    };
    Json(sheet_json(&app, &r, &desk).await).into_response()
}

/// The text of the file a routine's name resolves to now, and where.
/// With its scripts' text after it (1.63, R6), so the diff and the keys
/// cover them too.
fn file_now(root: &std::path::Path, r: &Routine) -> Option<(places::Place, String)> {
    match routine::now_of(root, r) {
        Made::File(p, _) => Some(text_of(&p, &r.cmd)).map(|t| (p, t)),
        _ => None,
    }
}

/// A command's text as allowed: its file, then its scripts.
fn text_of(p: &places::Place, cmd: &str) -> String {
    let mut text = std::fs::read_to_string(&p.path).unwrap_or_default();
    text.push_str(&places::scripts_text(p, cmd));
    text
}

async fn sheet_json(app: &Arc<App>, r: &Routine, desk: &crate::desk::Desk) -> serde_json::Value {
    let root = std::path::PathBuf::from(&desk.root);
    let (rr, rt) = (r.clone(), root.clone());
    let found = tokio::task::spawn_blocking(move || {
        let now = file_now(&rt, &rr);
        let large = now.as_ref().is_some_and(|(p, _)| places::large(p));
        (now, large)
    })
    .await
    .unwrap_or((None, false));
    let (place, text) = match &found.0 {
        Some((p, t)) => (Some(p), t.as_str()),
        None => (None, ""),
    };
    let has: Vec<&str> = desk.keys.iter().map(|k| k.name.as_str()).collect();
    let keys: Vec<serde_json::Value> = key_names(text)
        .into_iter()
        .map(|k| json!({ "name": k, "has": has.contains(&k.as_str()) }))
        .collect();
    // 2.5: what waits for the reader is what the file's head names, with
    // what the routine kept from before the head could say it. The sheet
    // shows both and edits neither: the file is where it is said.
    let head = places::head(text);
    let asks = waits::of(&head.ask_before, &r.waits);
    let skill = place.is_some_and(|p| p.kind == places::Kind::Skill);
    let suggested: Vec<serde_json::Value> = waits::suggest(text, skill)
        .into_iter()
        .filter(|s| !asks.contains(&s.pattern))
        .map(|s| json!({ "pattern": s.pattern, "lines": s.lines, "why": s.why }))
        .collect();
    let catches: Vec<serde_json::Value> = asks
        .iter()
        .map(|w| {
            json!({
                "pattern": w,
                "lines": waits::catches(w, text),
                "kept": !head.ask_before.contains(w),
            })
        })
        .collect();
    let state = routine::file_state(&root, r);
    let diff = if state == "changed" {
        diff_of(&app.paths.data_dir, r, text)
    } else {
        String::new()
    };
    let ready = ready(r, desk, text, state).await;
    let (runs, when) = app
        .store
        .clocked(|c, _| {
            Ok((
                routine::runs_of(c, r.id, 30)?,
                times::lines(&times::times_of(c, r.id)?),
            ))
        })
        .unwrap_or_default();
    let scripts = scripts_json(&root, r).await;
    let check = scripts["files"]
        .as_array()
        .is_some_and(|f| f.iter().any(|n| n == super::routine_run::CHECK));
    json!({
        "when": when_line(&when),
        "times": when,
        "scripts": scripts,
        "head": { "model": head.model, "effort": head.effort, "ask_before": head.ask_before },
        "kept": { "model": r.model, "effort": r.effort, "waits": r.waits },
        "check": check,
        "minutes": routine::MINUTES,
        "five_hour": routine::FIVE_HOUR,
        "routine": row_json(r, &root),
        "place": place.map(|p| json!({ "file": p.file, "where": p.tag(), "large": found.1 })),
        "about": place.map(|p| p.about.clone()).unwrap_or_default(),
        "keys": keys,
        "suggested": suggested,
        "catches": catches,
        "continues": !r.words() && routine::continues(text),
        "ready": ready,
        "diff": diff,
        "runs": runs,
    })
}

/// A routine's When as one line, the way `times::when` reads it back:
/// `every day 09:30 13:00; every mon 09:30 case; tomorrow 9 launch`.
fn when_line(lines: &[times::Said]) -> String {
    lines
        .iter()
        .map(|l| {
            let mut s = l.every.clone();
            if !l.words.is_empty() {
                s.push(' ');
                s.push_str(&l.words);
            }
            if !l.gated {
                s.push_str(" always");
            }
            s
        })
        .collect::<Vec<_>>()
        .join("; ")
}

/// The routine's scripts folder and what is in it (R6), as the sheet lists
/// them; `null` for words, `{ folder, files: [] }` when there is none yet.
async fn scripts_json(root: &std::path::Path, r: &Routine) -> serde_json::Value {
    if r.words() {
        return json!(null);
    }
    let (root, rr) = (root.to_path_buf(), r.clone());
    tokio::task::spawn_blocking(move || {
        let Some(p) =
            places::from_file(&root, &rr.file).or_else(|| match routine::now_of(&root, &rr) {
                Made::File(p, _) => Some(p),
                _ => None,
            })
        else {
            return json!(null);
        };
        let folder = places::scripts_said(&p, &rr.cmd);
        let files: Vec<String> = places::scripts(&p, &rr.cmd)
            .and_then(|d| {
                places::script_files(&d).map(|v| {
                    v.iter()
                        .filter_map(|f| f.strip_prefix(&d).ok())
                        .map(|f| f.to_string_lossy().replace('\\', "/"))
                        .collect()
                })
            })
            .unwrap_or_default();
        json!({ "folder": folder, "files": files })
    })
    .await
    .unwrap_or(json!(null))
}

/// One Ready line: whether it holds, what it says, and the fix -- a button
/// the sheet draws (`act`) or words.
fn item(ok: bool, says: impl Into<String>, fix: serde_json::Value) -> serde_json::Value {
    json!({ "ok": ok, "says": says.into(), "fix": fix })
}

/// Whether Claude Code has trusted the desk's folder: its own record,
/// `~/.claude.json`'s `projects[root].hasTrustDialogAccepted`. `None` when
/// it cannot be read.
fn trusted(root: &str) -> Option<bool> {
    let f = dirs::home_dir()?.join(".claude.json");
    let v: serde_json::Value = serde_json::from_slice(&std::fs::read(f).ok()?).ok()?;
    // A folder Claude Code has never opened has no entry: not trusted yet.
    let p = v.get("projects")?.get(root.trim_end_matches('/'));
    Some(
        p.and_then(|p| p.get("hasTrustDialogAccepted"))
            .and_then(|b| b.as_bool())
            == Some(true),
    )
}

/// Ready (T2, T12, T13): what would stop a run, read when the sheet opens.
/// It never blocks Try or Start: it says, and the reader decides. 2.5: a
/// full back is no longer one of them (a run takes the panel of a routine
/// that is done), nor how answers reach a run, which was the author's.
async fn ready(
    r: &Routine,
    desk: &crate::desk::Desk,
    text: &str,
    state: &str,
) -> Vec<serde_json::Value> {
    let mut v = Vec::new();
    let root = desk.root.clone();
    let (trust, login) =
        tokio::task::spawn_blocking(move || (trusted(&root), crate::setup::starts_at_login()))
            .await
            .unwrap_or((None, None));
    match trust {
        Some(true) => v.push(item(true, "Claude Code trusts this folder", json!(null))),
        Some(false) => v.push(item(
            false,
            "Claude Code has not been trusted in this folder yet: a run would stop at its question",
            json!("Open a panel here once and answer it"),
        )),
        None => {}
    }
    if state == "two" {
        v.push(item(
            false,
            format!("two /{}: Claude Code's docs don't say which runs", r.cmd),
            json!("Rename one of them"),
        ));
    }
    let has: Vec<&str> = desk.keys.iter().map(|k| k.name.as_str()).collect();
    let names = key_names(text);
    let missing: Vec<&String> = names
        .iter()
        .filter(|k| !has.contains(&k.as_str()))
        .collect();
    if !missing.is_empty() {
        let m: Vec<&str> = missing.iter().map(|s| s.as_str()).collect();
        v.push(item(
            false,
            format!("not on this desk: {}", m.join(", ")),
            json!("Add it under Keys, by that name"),
        ));
    } else if !names.is_empty() {
        v.push(item(
            true,
            "the keys it names are on this desk",
            json!(null),
        ));
    }
    match login {
        Some(true) => v.push(item(true, "snyvi starts at login", json!(null))),
        Some(false) => v.push(item(
            false,
            "snyvi does not start at login: a routine runs only while snyvi does",
            json!({ "act": "login", "label": "Start at login" }),
        )),
        None => v.push(item(
            false,
            "a routine runs only while snyvi does",
            json!("Add snyvi to your login items"),
        )),
    }
    if desk.parked.is_some() {
        v.push(item(
            false,
            "this desk is parked: its hours are passed by",
            json!("Unpark it"),
        ));
    }
    v
}

/// Where the text a routine was allowed with is kept, for its diff.
fn allowed_file(data_dir: &std::path::Path, id: i64) -> std::path::PathBuf {
    data_dir
        .join("routines")
        .join(id.to_string())
        .join("allowed.md")
}

/// Keep the text as allowed (Allow, Start).
fn keep_allowed(data_dir: &std::path::Path, id: i64, text: &str) {
    let f = allowed_file(data_dir, id);
    if let Some(d) = f.parent() {
        let _ = std::fs::create_dir_all(d);
    }
    let _ = std::fs::write(f, text);
}

/// What changed since it was allowed: a unified diff of the kept text
/// against the file now, cut at `DIFF_LINES` (T9).
fn diff_of(data_dir: &std::path::Path, r: &Routine, now: &str) -> String {
    let Ok(was) = std::fs::read_to_string(allowed_file(data_dir, r.id)) else {
        return String::new();
    };
    let d = similar::TextDiff::from_lines(was.as_str(), now)
        .unified_diff()
        .context_radius(2)
        .header("allowed", "now")
        .to_string();
    let mut lines: Vec<&str> = d.lines().take(DIFF_LINES + 1).collect();
    if lines.len() > DIFF_LINES {
        lines.truncate(DIFF_LINES);
        lines.push("…");
    }
    lines.join("\n")
}

/// The keys a command file names: words like `OPENROUTER_API_KEY`. In its
/// prose any such word counts; inside a fenced block only what the shell
/// reads as one -- `$NAME`, `${NAME}`, `snyvi key NAME` -- since a code
/// block's `"key":"SHORT_KEY"` is an example's text, and a "not on this
/// desk" for it taught the reader to pass over the real ones (audit
/// 566d17f746, R6).
pub(crate) fn key_names(text: &str) -> Vec<String> {
    let keyish = |w: &str| {
        w.len() >= 6
            && w.starts_with(|c: char| c.is_ascii_uppercase())
            && ["_KEY", "_TOKEN", "_SECRET"].iter().any(|e| w.ends_with(e))
    };
    let word = |c: char| c.is_ascii_uppercase() || c.is_ascii_digit() || c == '_';
    let mut v: Vec<String> = Vec::new();
    let mut fenced = false;
    for line in text.lines() {
        if line.trim_start().starts_with("```") {
            fenced = !fenced;
            continue;
        }
        let mut at = 0;
        for w in line.split(|c: char| !word(c)) {
            let start = line[at..].find(w).map_or(at, |i| at + i);
            at = start + w.len();
            if w.is_empty() || !keyish(w) {
                continue;
            }
            let before = line[..start].trim_end_matches('{');
            let read = before.ends_with('$') || line[..start].ends_with("snyvi key ");
            if !fenced || read {
                v.push(w.to_string());
            }
        }
    }
    v.sort();
    v.dedup();
    v.truncate(8);
    v
}

#[derive(Deserialize, Default)]
#[serde(default)]
pub(crate) struct SaveBody {
    name: String,
    /// 2.5: the When in one line, as `times::when` reads it; empty for no
    /// when. Absent keeps the times as they are.
    when: Option<String>,
    /// 1.63-2.4: the When as lines, still read from an older window.
    times: Option<Vec<TimeBody>>,
    /// Before 1.63, the one when; still read when neither is sent.
    every: String,
}

/// One line of a When, as the sheet or an agent's offer sends it.
#[derive(Deserialize, Default, Clone)]
#[serde(default)]
pub(crate) struct TimeBody {
    pub(crate) every: String,
    pub(crate) words: String,
    pub(crate) gated: Option<bool>,
}

/// The When as the sheet sent it, read: each line a cadence and hours,
/// its words, its tick. A time with words is not gated unless ticked (C1).
fn times_ok(b: &SaveBody) -> Result<Option<Vec<times::Line>>, String> {
    if let Some(w) = &b.when {
        if w.trim().is_empty() {
            return Ok(Some(Vec::new()));
        }
        return times::when(w, crate::store::now()).map(|w| Some(w.lines));
    }
    let sent: Vec<TimeBody> = match &b.times {
        Some(t) => t.clone(),
        None if b.every.trim().is_empty() => return Ok(None),
        None => vec![TimeBody {
            every: b.every.clone(),
            ..TimeBody::default()
        }],
    };
    read_times(&sent).map(Some)
}

/// Lines of a When read: each a cadence and its hours, its words, its tick.
pub(crate) fn read_times(sent: &[TimeBody]) -> Result<Vec<times::Line>, String> {
    let mut v = Vec::new();
    for t in sent.iter().filter(|t| !t.every.trim().is_empty()) {
        let read = every_times(&t.every)
            .or_else(|| once(&t.every, crate::store::now(), crate::due::offset()));
        let Some(times) = read else {
            return Err(format!("\"{}\" is not a time snyvi reads, or has passed: try every day 07:30, every weekday 9 13:00, every mon 09:00, every hour 8-20, or once as tomorrow 9", t.every.trim()));
        };
        let Some(words) = times::words_ok(&t.words) else {
            return Err(format!(
                "a time's words are one short line, {} characters at most, not starting with /",
                times::WORDS_CHARS
            ));
        };
        let gated = t.gated.unwrap_or(words.is_empty());
        v.push(times::Line {
            times,
            words,
            gated,
        });
    }
    if times::count(&v) > times::MAX {
        return Err(format!("a routine has {} times at most", times::MAX));
    }
    Ok(v)
}

/// The name a Save keeps: a command's line starts with its command; the
/// reader's words are any line that does not start with `/`.
fn name_ok(r: &Routine, name: &str) -> Result<String, String> {
    if name.chars().any(char::is_control) {
        return Err("one line, please".into());
    }
    if r.words() {
        if name.starts_with('/') {
            return Err("your words can't start with /: that would be a command".into());
        }
        return Ok(crate::thread::line(name, routine::WORDS_CHARS));
    }
    let name = name.trim_start_matches('/').trim();
    if name.split_whitespace().next() != Some(r.cmd.as_str()) {
        return Err(format!("the line starts with its command, {}", r.cmd));
    }
    Ok(crate::thread::line(name, routine::WORDS_CHARS))
}

/// The sheet's Save: its line and its When, and an offer made the reader's
/// draft. 2.5: never its file. A new version waiting in the same sheet is
/// Allow's alone, so a changed hour cannot let a changed script run.
pub(crate) async fn save_routine(
    State(app): S,
    headers: HeaderMap,
    Path((id, row)): Path<(i64, i64)>,
    Query(q): Q,
    Json(b): Json<SaveBody>,
) -> Response {
    if let Some(no) = refuse_desk(&app, &headers, &q) {
        return no;
    }
    let Some((r, _)) = on_desk(&app, id, row) else {
        return StatusCode::NOT_FOUND.into_response();
    };
    let when = match times_ok(&b) {
        Ok(w) => w,
        Err(why) => return refused(StatusCode::BAD_REQUEST, why),
    };
    let name = b.name.trim();
    let name = match name_ok(
        &r,
        if name.is_empty() {
            r.name.as_str()
        } else {
            name
        },
    ) {
        Ok(n) => n,
        Err(why) => return refused(StatusCode::BAD_REQUEST, why),
    };
    // A live routine keeps a when (C3): saved with no time, it would never
    // run, and Start refused it for that.
    let kept_times = match &when {
        Some(t) => !t.is_empty(),
        None => app
            .store
            .clocked(|c, _| times::times_of(c, r.id))
            .map(|t| !t.is_empty())
            .unwrap_or(true),
    };
    if r.started_at != 0 && !kept_times {
        return refused(
            StatusCode::BAD_REQUEST,
            "a started routine needs a when: a time -- or Pause it",
        );
    }
    let s = routine::Save { name, times: when };
    match app.store.clocked(|c, now| routine::save(c, r.id, &s, now)) {
        Ok(true) => {
            super::routine_run::changed(&app, id);
            Json(json!({ "ok": true })).into_response()
        }
        Ok(false) => StatusCode::NOT_FOUND.into_response(),
        Err(e) => err(e),
    }
}

/// Start it, or Allow: the file as it is now, hashed and kept for a later
/// diff. A words routine has none.
fn allow_now(app: &App, r: &Routine, root: &std::path::Path, start: bool) -> Result<bool, String> {
    let (hash, file, text) = if r.words() {
        (String::new(), String::new(), String::new())
    } else {
        match routine::now_of(root, r) {
            Made::File(p, h) => {
                let text = text_of(&p, &r.cmd);
                (h, p.file, text)
            }
            Made::Two(a, b) => return Err(format!("two /{}: {a} and {b} -- rename one", r.cmd)),
            _ => {
                return Err(format!(
                    "/{} is gone: no command or skill by that name",
                    r.cmd
                ))
            }
        }
    };
    if start
        && !app
            .store
            .clocked(|c, _| routine::has_when(c, r))
            .unwrap_or(false)
    {
        return Err("give it a when first: a time".into());
    }
    let done = app
        .store
        .clocked(|c, now| {
            if start {
                routine::start(c, r.id, &hash, &file, now)
            } else {
                routine::allow(c, r.id, &hash, &file, now)
            }
        })
        .map_err(|e| format!("{e:#}"))?;
    if done && !r.words() {
        keep_allowed(&app.paths.data_dir, r.id, &text);
        // 1.66: what it may run and its words, as the reader allowed them.
        let (root, rr) = (root.to_path_buf(), r.clone());
        if let Some((h, sp)) = routine::split_now(&root, &rr).filter(|(h, _)| *h == hash) {
            let _ = app
                .store
                .clocked(|c, _| routine::set_split(c, r.id, &h, &sp));
        }
    }
    Ok(done)
}

/// The words a try is given (1.63): what a time's words would be.
#[derive(Deserialize, Default)]
#[serde(default)]
struct ActBody {
    words: String,
}

/// A try's words (B6) are held to what a run could be woken with: the
/// words of one of its times. None is always fine.
fn try_words_ok(app: &App, r: &Routine, words: &str) -> bool {
    words.is_empty()
        || app
            .store
            .clocked(|c, _| times::times_of(c, r.id))
            .is_ok_and(|ts| ts.iter().any(|t| t.words == words))
}

/// The row's menu and the sheet's acts: `run` (Run now), `try` (Try once
/// now, with `{ words }` in its body when the sheet has them), `start`
/// (Start it), `allow`, `pause`, `resume`, `remove` (Cancel, on a draft),
/// `restore`, `stop` (1.63: the run under way); and 2.5's `keep` (keep the
/// old version, on a new version's card) and `again` (one that ended).
pub(crate) async fn routine_act(
    State(app): S,
    headers: HeaderMap,
    Path((id, row, act)): Path<(i64, i64, String)>,
    Query(q): Q,
    body: axum::body::Bytes,
) -> Response {
    if let Some(no) = refuse_desk(&app, &headers, &q) {
        return no;
    }
    let Some((r, desk)) = on_desk(&app, id, row) else {
        return StatusCode::NOT_FOUND.into_response();
    };
    let root = std::path::PathBuf::from(&desk.root);
    let done = match act.as_str() {
        "run" | "try" => {
            let words = serde_json::from_slice::<ActBody>(&body)
                .map(|b| b.words)
                .unwrap_or_default();
            let Some(words) = times::words_ok(&words) else {
                return refused(
                    StatusCode::BAD_REQUEST,
                    "a try's words are one short line, not starting with /",
                );
            };
            if !try_words_ok(&app, &r, &words) {
                return refused(
                    StatusCode::BAD_REQUEST,
                    "a try's words are one of its times' words",
                );
            }
            let ran = if act == "run" {
                super::routine_run::start(&app, r.id, "you").await
            } else {
                super::routine_run::try_with(&app, r.id, &words).await
            };
            return match ran {
                Ok(()) => Json(json!({ "ok": true })).into_response(),
                Err(why) => refused(StatusCode::CONFLICT, why),
            };
        }
        "stop" => {
            return if super::routine_run::stop(&app, &r) {
                Json(json!({ "ok": true })).into_response()
            } else {
                refused(StatusCode::CONFLICT, "nothing is running")
            };
        }
        "start" | "allow" => match allow_now(&app, &r, &root, act == "start") {
            Ok(d) => {
                // 2.5: what was allowed is copied, so it runs on as this
                // whatever the file becomes.
                if d {
                    super::routine_run::keep_copy(&app, r.id, &root).await;
                }
                Ok(d)
            }
            Err(why) => return refused(StatusCode::CONFLICT, why),
        },
        // 2.5: the new version is passed over, and its card with it.
        "keep" => {
            if r.stuck.is_empty() {
                return refused(StatusCode::CONFLICT, "there is no new version to pass over");
            }
            let key = super::routine_run::version_key(&r, &root, &r.stuck).await;
            let done = app.store.clocked(|c, _| routine::decline(c, r.id, &key));
            if matches!(done, Ok(true)) {
                super::api_thread::threads_moved(&app, id);
            }
            done
        }
        // 2.6: what changed in it is put back, or read and off its row.
        "undo" | "ok" => {
            let said = app
                .store
                .clocked(|c, now| routine::said::last(c, r.id, now));
            let Ok(Some(change)) = said else {
                return refused(StatusCode::CONFLICT, "nothing changed in it lately");
            };
            let back = act == "undo";
            if back && !change.undo {
                return refused(StatusCode::CONFLICT, "this change cannot be put back");
            }
            if back {
                let how = serde_json::from_str(&change.how).unwrap_or_default();
                match super::routine_offer::undo_change(&app, &how) {
                    Ok(true) => {}
                    Ok(false) => {
                        return refused(StatusCode::CONFLICT, "it is not there to put back")
                    }
                    Err(e) => return err(e),
                }
            }
            app.store
                .clocked(|c, now| routine::said::passed(c, r.id, back.then_some(change.id), now))
        }
        // Removed, its panel goes too, stopped first if a run is in it: kept
        // in the back, it held one of the four slots every routine needs.
        "remove" => {
            super::routine_run::stop(&app, &r);
            let done = app
                .store
                .clocked(|c, now| routine::act(c, r.id, routine::Act::Remove, now));
            if matches!(done, Ok(true)) {
                super::routine_run::free_left(&app, Some(r.desk_id));
            }
            done
        }
        word => match routine::Act::of(word) {
            Some(a) => app.store.clocked(|c, now| routine::act(c, r.id, a, now)),
            None => return StatusCode::NOT_FOUND.into_response(),
        },
    };
    match done {
        Ok(true) => {
            super::routine_run::changed(&app, id);
            let r = app
                .store
                .clocked(|c, _| routine::get(c, r.id))
                .ok()
                .flatten();
            Json(json!({ "ok": true, "routine": r.map(|r| row_json(&r, &root)) })).into_response()
        }
        Ok(false) => refused(StatusCode::CONFLICT, "it is not on view, or was already"),
        Err(e) => err(e),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_command_files_keys_are_read() {
        let f = "---\ndescription: x\n---\n\n# The newsroom: today's news\n\nUses $OPENROUTER_API_KEY and GH_TOKEN, not PATH or HOME_DIR.\n";
        assert_eq!(key_names(f), vec!["GH_TOKEN", "OPENROUTER_API_KEY"]);
    }

    /// An example inside a code block is not a key the run reads; what the
    /// shell reads there is (audit 566d17f746, R6).
    #[test]
    fn a_code_blocks_example_is_not_a_key() {
        let f = "Log it:\n\n```bash\nlog '{\"key\":\"SHORT_KEY\"}'\ncurl -H \"$API_TOKEN\" -d ${POST_SECRET} x\nT=$(snyvi key CLOUD_TOKEN)\n```\n";
        assert_eq!(
            key_names(f),
            vec!["API_TOKEN", "CLOUD_TOKEN", "POST_SECRET"]
        );
    }

    #[test]
    fn the_chip_says_what_enter_would_make() {
        let dir = crate::store::tempdir::Dir::new("snyvi-routine-read");
        let cmds = dir.path.join(".claude").join("commands");
        std::fs::create_dir_all(&cmds).unwrap();
        std::fs::write(cmds.join("zz-snyvi-read.md"), "# Read the news").unwrap();
        let now = 1_800_000_000;
        let v = read_json(&dir.path, "zz-snyvi-read · every day 7:30", now);
        assert_eq!(v["every"], "every day 07:30");
        assert_eq!(v["where"], "project · command");
        assert_eq!(v["about"], "Read the news");
        assert_eq!(v["words"], false);
        assert!(v["next"].as_i64().unwrap() > now);
        let v = read_json(&dir.path, "open PRs, summarise · every weekday 9", now);
        assert_eq!(
            (v["words"].as_bool(), v["name"].as_str()),
            (Some(true), Some("open PRs, summarise"))
        );
        let v = read_json(&dir.path, "/zz-snyvi-read", now);
        assert_eq!(
            (v["cmd"].as_str(), v.get("every")),
            (Some("zz-snyvi-read"), None),
            "a what with no when"
        );
        assert!(
            read_json(&dir.path, "/zz-snyvi-gone · every day", now)["error"]
                .as_str()
                .unwrap()
                .starts_with("no /zz-snyvi-gone here")
        );
        assert!(read_json(&dir.path, "news every fortnight", now)["hint"].is_string());
        assert_eq!(read_json(&dir.path, "buy milk", now)["words"], true);
        let v = read_json(&dir.path, "zz-snyvi-read · every day 09:30 13:00", now);
        assert_eq!(v["every"], "every day 09:30 13:00");
    }

    #[test]
    fn a_when_is_read_back_for_the_sheet() {
        let now = 1_800_000_000;
        let v = when_json("every day 9 13:00; every mon 9:30 case", now);
        assert_eq!(v["lines"].as_array().unwrap().len(), 2);
        assert_eq!(v["lines"][0]["every"], "every day 09:00 13:00");
        assert_eq!(v["lines"][1]["words"], "case");
        assert!(v["lines"][0]["next"].as_i64().unwrap() > now);
        assert!(when_json("whenever", now)["error"].is_string());
        assert_eq!(when_json("  ", now)["lines"].as_array().unwrap().len(), 0);
    }

    #[test]
    fn a_when_is_said_in_one_line_that_reads_back() {
        let said = |every: &str, words: &str, gated: bool| times::Said {
            every: every.into(),
            words: words.into(),
            gated,
            next: 0,
        };
        let line = when_line(&[
            said("every day 09:30 13:00", "", true),
            said("every mon 09:30", "case", false),
            said("every hour 08-20", "", true),
        ]);
        assert_eq!(
            line,
            "every day 09:30 13:00; every mon 09:30 case always; every hour 08-20"
        );
        let back = times::when(&line, 1_800_000_000).unwrap();
        assert_eq!(back.lines.len(), 3);
        assert_eq!(back.lines[1].words, "case");
        assert!(!back.lines[1].gated);
        assert_eq!(when_line(&[]), "");
    }

    #[test]
    fn a_save_keeps_a_commands_line_and_the_readers_words() {
        let c = Routine {
            name: "bench".into(),
            cmd: "bench".into(),
            ..Routine::default()
        };
        assert_eq!(name_ok(&c, "/bench main").unwrap(), "bench main");
        assert!(name_ok(&c, "rm -rf").is_err());
        let w = Routine::default();
        assert_eq!(name_ok(&w, "open PRs").unwrap(), "open PRs");
        assert!(
            name_ok(&w, "/bench").is_err(),
            "words never become a command"
        );
        assert!(name_ok(&w, "a\u{7}b").is_err());
    }

    #[test]
    fn a_changed_file_shows_what_changed_since_it_was_allowed() {
        let dir = crate::store::tempdir::Dir::new("snyvi-routine-diff");
        let r = Routine {
            id: 3,
            ..Routine::default()
        };
        assert_eq!(
            diff_of(&dir.path, &r, "x"),
            "",
            "nothing kept, nothing said"
        );
        keep_allowed(&dir.path, 3, "# News\nfetch\npublish\n");
        let d = diff_of(&dir.path, &r, "# News\nfetch\npublish --all\n");
        assert!(d.contains("-publish\n+publish --all"), "{d}");
    }
}

#[cfg(test)]
mod save_tests {
    use super::*;

    fn body(times: serde_json::Value) -> SaveBody {
        serde_json::from_value(json!({ "times": times })).unwrap()
    }

    #[test]
    fn the_when_is_read_line_by_line_and_a_time_with_words_is_not_gated() {
        let t = times_ok(&body(json!([
            { "every": "every day 09:30 13:00 17:30" },
            { "every": "every mon 09:30", "words": "case" },
            { "every": "every fri 18:00", "words": "week", "gated": true },
            { "every": "  " }
        ])))
        .unwrap()
        .unwrap();
        assert_eq!(t.len(), 3, "an empty line is no time");
        assert_eq!((t[0].times.at.len(), t[0].gated), (3, true));
        assert_eq!((t[1].words.as_str(), t[1].gated), ("case", false));
        assert!(t[2].gated, "ticked by the reader");
        assert!(
            times_ok(&body(
                json!([{ "every": "every day 1 2 3 4 5 6" }, { "every": "every mon 1 2 3 4 5 6" }, { "every": "every sun 7" }])
            ))
            .is_err(),
            "twelve at most"
        );
        assert!(times_ok(&body(json!([{ "every": "every fortnight" }]))).is_err());
        assert!(times_ok(&body(json!([{ "every": "every day", "words": "/rm" }]))).is_err());
        // 2.5: the sheet sends the When as one line, and a once in it.
        let one: SaveBody = serde_json::from_value(
            json!({ "when": "every day 9 13:00; every mon 9:30 case always; every hour 8-20" }),
        )
        .unwrap();
        let t = times_ok(&one).unwrap().unwrap();
        assert_eq!(t.len(), 3);
        assert!(!t[1].gated);
        let none: SaveBody = serde_json::from_value(json!({ "when": " " })).unwrap();
        assert_eq!(times_ok(&none).unwrap(), Some(vec![]), "no when");
        let bad: SaveBody = serde_json::from_value(json!({ "when": "whenever" })).unwrap();
        assert!(times_ok(&bad).is_err());
        // An older window sends `every` alone; nothing sent keeps them.
        let old: SaveBody = serde_json::from_value(json!({ "every": "every day 07:30" })).unwrap();
        assert_eq!(times_ok(&old).unwrap().unwrap().len(), 1);
        assert_eq!(times_ok(&SaveBody::default()).unwrap(), None);
        assert_eq!(
            times_ok(&body(json!([]))).unwrap(),
            Some(vec![]),
            "a draft with no when"
        );
    }
}
