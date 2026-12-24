//! The routines' runner (1.50, plan 4f1379f4a4): at a routine's hour, the
//! desk's slash command in a panel in the back (`crate::routine`).
//!
//! What it holds to:
//!
//! - **Started by the clock the reader set, or their Run now.** Nothing a
//!   token says starts a routine. The prompt is the reader's line; the
//!   next session's prompt is the reader's answers on its cards, never the
//!   questions an agent wrote.
//! - **A session is an argument, never keystrokes**, as a pipeline's stage
//!   is: `claude --permission-mode auto --settings <file> -- /newsroom`,
//!   the prompt one argv entry. The settings file is written here, at each
//!   start, beside the store: the pipelines' `DENY` and the routine's
//!   Waits list as deny rules (spike S1, 24 Oct: a deny matched behind
//!   `cd x && …`, and Claude said so in a line).
//! - **Each start is checked, and a skip says why**: the desk open and not
//!   parked, the command on disk as it was allowed, the account signed in,
//!   the five-hour window under the routine's limit, no run under way.
//! - **It stops.** A run past its minutes is stopped; the reader typing in
//!   its panel takes it over; a turn's end is the run's end. Its minutes
//!   are the ones it ran: a laptop asleep mid-run does not use them up
//!   (1.54, #198, `asleep`).
//! - **Run on a card starts the command as the panel's process** (decision
//!   of 24 Oct), on the reader's click, in the desk's folder with its keys:
//!   at once when the command is on the routine's Waits list, and only at a
//!   second press, Run anyway, when it is not (1.53, T7).
//! - **A draft runs only as a try** (1.53, plan f30461f2c1): Try once now
//!   while the reader watches, and the answers to that try once; the clock
//!   and Run now wait for Start.
//! - **Answers go on where the run was.** A command whose file reads a
//!   `continue:` form starts fresh as `/<cmd> continue: …`; any other, and
//!   the reader's own words, resume the run's own session with the answers
//!   (`--resume`, spike S4, 26 Oct: the session went on with what it had).
//! - **1.63: what wakes it.** A time's words are added to its prompt;
//!   nothing else is (`Routine::prompt_with`). The gate is asked for a clock
//!   run at a ticked time only (C2): an answer never meets it. (A watch's
//!   lines woke a run too, 1.63-1.78.) A run
//!   no hook has spoken from in 90 s did not start, and says so (R9).
//! - **2.5 (plan 607bac8090): a change never stops it.** A routine whose
//!   file is no longer as allowed runs on from its allowed copy
//!   (`routine::copy`), and one card asks about the new version. Its check
//!   always runs from the copy.
//! - **2.5: an hour refused for a reason that passes is kept**: a limit, or
//!   another routine running on the desk. It runs once, late, when the
//!   reason is over (`keep_hour`), and a once keeps its moment through any
//!   refusal, since it has no next.
//! - **2.5: one at a time on a desk**, so a desk's eight routines never
//!   want eight panels: the next to run takes the panel of one that is done.
//! - **2.5: a run's end is read** (`routine::outcome`): did, nothing, needs
//!   you, failed. `finished:` ends the routine, and so does the run of its
//!   one moment.

use super::*;
use crate::routine::{self, times, Routine};
use std::collections::HashMap;
use std::sync::{LazyLock, Mutex};
use std::time::Duration;

/// How often runs under way are looked at.
const TICK: Duration = Duration::from_secs(5);
/// A session gone this soon after its start is still starting.
const GRACE_S: i64 = 15;
/// How long a panel's last process is given to go before a run starts.
const STOP_WAIT: Duration = Duration::from_secs(10);
/// A tick this much later than its `TICK` is a machine that slept. A busy
/// box or a held store lock keeps a tick back a few seconds; half a minute
/// is longer than any of that and shorter than any sleep worth counting.
const ASLEEP_AFTER_S: i64 = 30;
/// A session no hook has spoken from this long after its start did not
/// start: a sign-in, a trust question, a crash. Not 60: a start with a few
/// hundred skills is slow on a small box.
const START_S: i64 = 90;
/// A five-hour reading older than this is not kept on a run (R12).
const FRESH_S: i64 = 300;
/// How long a finished run's session stays open before it is ended (memory
/// audit 2026-12-13): a Claude session and its MCP servers held 670 MB at
/// its prompt in the back for as long as the panel lasted -- seen 2.5 hours
/// after a run that took 18 seconds. Long enough to glance at; answers do
/// not need it, they start `claude --resume` anew (`Begin::Resume`).
const END_AFTER_DONE: Duration = Duration::from_secs(120);

/// The last time any hook spoke from each panel, in memory (R9), and
/// whether one ever has since the daemon started: on a machine whose hook
/// is not set up, no run is ended for its silence.
static HEARD: LazyLock<Mutex<(bool, HashMap<String, i64>)>> =
    LazyLock::new(|| Mutex::new((false, HashMap::new())));

/// Routines a start is under way for: from its checks to its run written
/// down, a gate's minute included. The clock, an answer and Run now are
/// separate looks, and two starts of one routine at once would each
/// pass `blocked` and the second would stop the first's panel.
static STARTING: LazyLock<Mutex<std::collections::HashSet<i64>>> =
    LazyLock::new(|| Mutex::new(std::collections::HashSet::new()));

/// What woke the clock's run under way, by routine (2.5): a run the
/// account's limit ends is given its hour back (`heard`). In memory: after
/// a restart such a run is not tried again.
static WOKE: LazyLock<Mutex<HashMap<i64, Wake>>> = LazyLock::new(|| Mutex::new(HashMap::new()));

/// Why a run waits when another routine has the desk: no line in History,
/// the hour is kept.
/// How long an organization's routine is held after a start: the shortest
/// `every N min` its record can say.
const ORG_HOLD_S: i64 = 300;
const BUSY: &str = "waiting: another routine is running on this desk";

/// A routine claimed for one start, let go when the start is over. A desk
/// is claimed the same way under its id below zero, so two routines of one
/// desk never start in the same moment.
struct Starting(i64);

impl Starting {
    fn claim(id: i64) -> Option<Starting> {
        // The lock is let go before a `Starting` exists: one made and
        // dropped under it would take it again, and free the other's claim.
        let took = STARTING
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .insert(id);
        took.then(|| Starting(id))
    }
}

impl Drop for Starting {
    fn drop(&mut self) {
        STARTING
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .remove(&self.0);
    }
}

/// A hook spoke from `pane`: its session is up.
pub(crate) fn stamp(pane: &str) {
    if let Ok(mut h) = HEARD.lock() {
        h.0 = true;
        h.1.insert(pane.to_string(), crate::store::now());
    }
}

/// Whether a session in `pane` started at `since` has not been heard from,
/// on a machine whose hook speaks.
fn unheard(pane: &str, since: i64) -> bool {
    HEARD
        .lock()
        .map(|h| h.0 && h.1.get(pane).is_none_or(|t| *t < since))
        .unwrap_or(false)
}

/// The runner, on its own task, from the daemon's start: a run that was
/// under way when the last daemon stopped is over, and says so.
///
/// Sleep is a gap between ticks on the wall clock. Not a monotonic clock:
/// whether one counts a suspend differs by OS, and a wall-clock gap between
/// 5 s ticks reads the same on Linux, macOS and Windows. The clock set
/// forward by more than half a minute reads as sleep too, and a run gets
/// those minutes back; set back, it reads as nothing.
pub(crate) fn spawn(app: Arc<App>) {
    let _ = app.store.clocked(|c, now| routine::end_all(c, now));
    free_left(&app, None);
    tokio::spawn(async move {
        let mut last = crate::store::now();
        loop {
            tokio::time::sleep(TICK).await;
            let slept = asleep(crate::store::now() - last);
            if slept > 0 {
                let _ = app.store.clocked(|c, _| routine::slept(c, slept));
            }
            tick(&app).await;
            last = crate::store::now();
        }
    });
}

/// The seconds a machine slept, from the wall time between two ticks: what
/// came after the tick's own `TICK`, once that is past `ASLEEP_AFTER_S`.
fn asleep(gap_s: i64) -> i64 {
    let after = gap_s - TICK.as_secs() as i64;
    if after > ASLEEP_AFTER_S {
        after
    } else {
        0
    }
}

/// A desk's routines moved: its windows read them again, on the
/// `desknotes` event the rail already listens to.
pub(crate) fn changed(app: &App, desk: i64) {
    emit(app, "desknotes", json!({ "desk": desk, "routines": true }));
}

/// A line in `daemon.log` with its time (1.66): a routine stuck or
/// reworded, said where it can be read back.
pub(crate) fn log(what: &str) {
    let t = time::OffsetDateTime::now_utc().to_offset(crate::due::offset());
    eprintln!(
        "{}-{:02}-{:02} {:02}:{:02}:{:02} snyvi: {what}",
        t.year(),
        u8::from(t.month()),
        t.day(),
        t.hour(),
        t.minute(),
        t.second()
    );
}

/// A routine cannot run, and why (1.66): said once, loudly -- a row in
/// Waiting (`onyou`), the rail redrawn, a log line.
pub(crate) fn stuck(app: &App, r: &Routine, why: &str) {
    let news = app
        .store
        .clocked(|c, now| routine::stuck(c, r.id, why, now))
        .unwrap_or(false);
    if news {
        let how = if copied(app, r) {
            "runs on from its allowed copy"
        } else {
            "cannot run"
        };
        log(&format!("routine {} ({}) {how}: {why}", r.id, r.name));
        changed(app, r.desk_id);
        super::api_thread::threads_moved(app, r.desk_id);
    }
}

/// A reason a run cannot start that waits for the reader: its file, and
/// nothing a minute will mend (a run under way, a limit, a parked desk).
pub(crate) fn stuck_kind(no: &str) -> bool {
    no.starts_with("changed") || no.contains(" is gone") || no.starts_with("two /")
}

/// A routine's file as it stands (1.66), with what that settles. A pre-1.66
/// routine whose file is as it was allowed gets its two hashes; one whose
/// words alone changed keeps them as allowed, says so in News with the
/// diff, and runs on. What is left -- `changed` (what it may run), `gone`,
/// `two`, `new` -- blocks; `ok` and `words` do not. A file that is back as
/// allowed takes the routine out of Waiting.
pub(crate) async fn file_now(app: &App, r: &Routine, root: &std::path::Path) -> &'static str {
    let at = root.to_path_buf();
    let (root, rr) = (root.to_path_buf(), r.clone());
    let (state, split) = tokio::task::spawn_blocking(move || {
        let st = routine::file_state(&root, &rr);
        let split = if (st == "ok" && rr.may_hash.is_empty()) || st == "reworded" {
            routine::split_now(&root, &rr)
        } else {
            None
        };
        (st, split)
    })
    .await
    .unwrap_or(("gone", None));
    let state = match (state, split) {
        ("ok", Some((h, s))) => {
            let _ = app
                .store
                .clocked(|c, _| routine::set_split(c, r.id, &h, &s));
            "ok"
        }
        ("reworded", Some((h, s))) => {
            let said = app.store.clocked(|c, now| {
                let Some(was) = routine::reworded(c, r.id, &h, &s)? else {
                    return Ok(false);
                };
                let detail = crate::news::diff(&was, &s.text, 40);
                let text = format!(
                    "{}'s command was reworded. It runs on with the new words.",
                    r.name
                );
                crate::news::add(
                    c,
                    r.desk_id,
                    &crate::news::New {
                        kind: "reworded",
                        text: &text,
                        detail: &detail,
                        routine_id: r.id,
                        ..Default::default()
                    },
                    now,
                )?;
                Ok(true)
            });
            if matches!(said, Ok(true)) {
                log(&format!(
                    "routine {} ({}): its command was reworded, runs on",
                    r.id, r.name
                ));
                changed(app, r.desk_id);
                super::api_thread::threads_moved(app, r.desk_id);
            }
            "ok"
        }
        ("reworded", None) => "gone",
        (s, _) => s,
    };
    if matches!(state, "ok" | "words")
        && r.stuck.starts_with("changed")
        && app
            .store
            .clocked(|c, _| routine::unstuck(c, r.id))
            .unwrap_or(false)
    {
        changed(app, r.desk_id);
        super::api_thread::threads_moved(app, r.desk_id);
    }
    if state == "ok" {
        keep_copy(app, r.id, &at).await;
    }
    state
}

/// A routine's allowed copy, made when it has none of its file as allowed
/// (2.5, `routine::copy`): at Start and Allow, after a rewording, and once
/// for a routine from before 2.5 at the first look that finds its file as
/// it was allowed. A file that has moved on makes no copy.
pub(crate) async fn keep_copy(app: &App, id: i64, root: &std::path::Path) {
    let Ok(Some(r)) = app.store.clocked(|c, _| routine::get(c, id)) else {
        return;
    };
    if r.words() || r.cmd_hash.is_empty() {
        return;
    }
    let data = app.paths.data_dir.clone();
    if r.copy == r.cmd_hash && routine::copy::has(&data, r.id, &r.copy) {
        return;
    }
    let (root, rr) = (root.to_path_buf(), r.clone());
    let made = tokio::task::spawn_blocking(move || {
        let p = routine::places::from_file(&root, &rr.file)?;
        if !routine::copy::make(&data, rr.id, &p, &rr.cmd, &rr.cmd_hash).ok()? {
            return None;
        }
        // What the file says for itself now, read with the copy: its head,
        // and whether it has a check.
        let head = routine::places::head(&std::fs::read_to_string(&p.path).ok()?);
        let check = routine::copy::scripts(&data, rr.id, &rr.cmd_hash)
            .is_some_and(|d| d.join(CHECK).is_file());
        Some((head, check))
    })
    .await
    .ok()
    .flatten();
    let Some((head, check)) = made else {
        return;
    };
    let waits = routine::waits::left(&head.ask_before, &r.waits);
    let model = if head.model.is_empty() {
        r.model.as_str()
    } else {
        ""
    };
    let effort = if head.effort.is_empty() {
        r.effort.as_str()
    } else {
        ""
    };
    // A check there is the check; one gone takes its line with it. A line
    // of the reader's own from before 1.66 that names no `gate.sh` stays.
    let gate = if check {
        CHECK
    } else if r.gate.ends_with(CHECK) {
        ""
    } else {
        r.gate.as_str()
    };
    let _ = app.store.clocked(|c, _| {
        routine::set_copy(c, r.id, &r.cmd_hash)?;
        routine::kept(c, r.id, &waits, model, effort)?;
        routine::set_gate(c, r.id, gate)
    });
}

/// A routine's check, by its name in its scripts folder: asked before a
/// clock run, exit 0 to run and 1 when there is nothing to do.
pub(crate) const CHECK: &str = "gate.sh";

/// Whether a routine has its allowed copy to run a session from.
fn copied(app: &App, r: &Routine) -> bool {
    routine::copy::SESSIONS
        && !r.copy.is_empty()
        && routine::copy::has(&app.paths.data_dir, r.id, &r.copy)
}

/// What names the version a card asks about (2.5): the file's hash as it is
/// now, or for a file that is gone or two, the reason itself. "Keep the old
/// one" keeps it (`routine::decline`), and the card is not raised for it
/// again.
pub(crate) async fn version_key(r: &Routine, root: &std::path::Path, why: &str) -> String {
    if !why.starts_with("changed") {
        return why.to_string();
    }
    let (root, rr) = (root.to_path_buf(), r.clone());
    tokio::task::spawn_blocking(move || match routine::now_of(&root, &rr) {
        routine::Made::File(_, h) => h,
        _ => String::new(),
    })
    .await
    .unwrap_or_default()
}

/// A routine running on from its copy says so once, in Waiting: Allow the
/// new version, or keep the old one. Not again for a version kept.
async fn new_version(app: &App, r: &Routine, root: &std::path::Path, why: &str) {
    let key = version_key(r, root, why).await;
    if !key.is_empty() && key == r.declined {
        return;
    }
    stuck(app, r, why);
}

/// Raise one card on the reader's On you list about a routine: failed
/// gates, a run that did not start.
pub(crate) fn card(app: &App, r: &Routine, text: &str) {
    let ask = crate::thread::Ask {
        kind: "do".into(),
        text: crate::thread::line(text, 400),
        by: "snyvi".into(),
        pane: r.pane.clone(),
        ..Default::default()
    };
    if let Ok(crate::thread::Asked::Turn(t)) = app
        .store
        .clocked(|c, now| crate::thread::ask(c, r.desk_id, &ask, now))
    {
        super::api_thread::threads_moved(app, r.desk_id);
        notify_turn(app, &t, 0);
    }
}

/// What woke a run besides its line: a time's words and whether its gate
/// is asked, and the hour, as History and the brief say it.
#[derive(Clone, Debug, Default)]
pub(crate) struct Wake {
    pub words: String,
    pub gated: bool,
    pub at: String,
    /// 2.5: the times that rang and when they were due, so an hour that
    /// cannot start now is made due again (`keep_hour`), and whether it is
    /// a once.
    pub ids: Vec<i64>,
    pub due_at: i64,
    pub once: bool,
}

/// The clock's half-minute look (`lifecycle::ring_due`): each routine whose
/// hour has come has its earliest set of words taken (R3), those times set
/// to their next first, then started.
pub(crate) fn ring(app: &Arc<App>) {
    let mut orgs: Vec<i64> = Vec::new();
    let due = match app.store.clocked(|c, now| {
        routine::pass_closed(c, now)?;
        let mut out = Vec::new();
        for r in routine::due(c, now)? {
            // 2.5: an organization's routine has no times of its own: its
            // row is due when its record is (`script_run`'s mirror), and
            // starting it arms its next.
            if r.org_id != 0 {
                orgs.push(r.id);
                continue;
            }
            match times::fired(c, r.id, now)? {
                Some(f) => {
                    routine::rearm(c, &r, &f, now)?;
                    out.push((r.id, f));
                }
                // The cached soonest was stale: read again.
                None => times::sync(c, r.id)?,
            }
        }
        Ok(out)
    }) {
        Ok(d) => d,
        Err(e) => {
            eprintln!("snyvi: the clock for routines: {e:#}");
            return;
        }
    };
    for (id, f) in due {
        let app = app.clone();
        let wake = Wake {
            words: f.words,
            gated: f.gated,
            at: f.at,
            ids: f.ids,
            due_at: f.due_at,
            once: f.once,
        };
        tokio::spawn(async move {
            let _ = start_with(&app, id, "clock", None, wake).await;
        });
    }
    for id in orgs {
        let app = app.clone();
        tokio::spawn(async move {
            let _ = start_with(&app, id, "clock", None, Wake::default()).await;
        });
    }
}

/// What a session starts with: a prompt, or the run's own session resumed
/// with the reader's answers (its id, their words).
pub(crate) enum Begin {
    Prompt(String),
    Resume(String, String),
}

impl Begin {
    /// As the history keeps it.
    fn what(&self) -> String {
        match self {
            Begin::Prompt(p) => p.clone(),
            Begin::Resume(_, said) => format!("resumed: {said}"),
        }
    }
}

/// Why a run cannot start now, in the row's words; or that it can, and
/// whether from its allowed copy (2.5): `Ok(true)` when the file is no
/// longer as allowed and the copy is what runs.
async fn blocked(
    app: &App,
    r: &Routine,
    desk: &crate::desk::Desk,
    why: &str,
) -> Result<bool, String> {
    if !r.suggested_by.is_empty() {
        return Err("an offer: Accept… first".into());
    }
    if r.ended_at != 0 {
        return Err("ended: start it again first".into());
    }
    let draft = r.started_at == 0;
    if draft && why != "try" && why != "answer" {
        return Err("a draft: Start it first".into());
    }
    if desk.parked.is_some() && why == "clock" {
        return Err("desk parked".into());
    }
    let mut from_copy = false;
    // An organization's routine is a record, not a file of the desk.
    if !r.words() && r.org_id == 0 {
        let root = std::path::PathBuf::from(&desk.root);
        let no = match file_now(app, r, &root).await {
            "gone" => Some(format!(
                "/{} is gone: no command or skill by that name",
                r.cmd
            )),
            "two" => Some(format!("two /{}: rename one", r.cmd)),
            "changed" | "new" if !draft => Some("changed · Allow".to_string()),
            _ => None,
        };
        if let Some(no) = no {
            // 2.5: it runs on as allowed, from its copy, and one card asks.
            if draft || !copied(app, r) {
                return Err(no);
            }
            from_copy = true;
            new_version(app, r, &root, &no).await;
        }
    }
    if r.running_since != 0 {
        return Err("running".into());
    }
    if app
        .store
        .clocked(|c, _| routine::desk_busy(c, r.desk_id, r.id))
        .unwrap_or(false)
    {
        return Err(BUSY.into());
    }
    let account = crate::accounts::effective(desk.account, None);
    if app.usage.is_broken(account) {
        return Err("sign in".into());
    }
    if let Some(l) = app.usage.five_hour(account) {
        let now = crate::store::now();
        if l.resets_at > now && l.used >= routine::FIVE_HOUR as f64 {
            return Err(format!(
                "limit: the five-hour window is {}% used, until {}",
                l.used.round(),
                hm(l.resets_at)
            ));
        }
    }
    Ok(from_copy)
}

/// An hour that could not start is kept when the reason passes (2.5): the
/// times that rang are due again as they were, and the routine is held
/// until the reason is over, so the hour runs once, late, and says how
/// late. A limit holds it to the window's opening; another routine on the
/// desk, a minute. Any other reason passes an hour by as before, for the
/// next one -- but a once has no next, so it is tried again: in ten
/// minutes, or after six hours when only the reader can mend it, and their
/// Allow, Save or Resume lets it through at once.
fn keep_hour(app: &App, r: &Routine, desk: &crate::desk::Desk, wake: &Wake, no: &str) {
    // An organization's routine rang by its record, with no times of its
    // own: it stays due there, and is only held.
    let org = r.org_id != 0;
    if wake.ids.is_empty() && !org {
        return;
    }
    let now = crate::store::now();
    let until = if no.starts_with("limit") {
        window_opens(app, desk, now)
    } else if no == BUSY || no == "running" {
        now + 60
    } else if wake.once {
        now + if stuck_kind(no) { 6 * 3600 } else { 600 }
    } else if org {
        now + ORG_HOLD_S
    } else {
        return;
    };
    let _ = app.store.clocked(|c, _| {
        if !wake.ids.is_empty() {
            times::unring(c, r.id, &wake.ids, wake.due_at)?;
        }
        routine::hold(c, r.id, until)
    });
}

/// When the account's five-hour window opens again, and a minute: a
/// quarter of an hour from now when the reading does not say.
fn window_opens(app: &App, desk: &crate::desk::Desk, now: i64) -> i64 {
    let account = crate::accounts::effective(desk.account, None);
    app.usage
        .five_hour(account)
        .map(|l| l.resets_at)
        .filter(|t| *t > now)
        .unwrap_or(now + 900)
        + 60
}

/// `07:30`, in the reader's time.
fn hm(at: i64) -> String {
    time::OffsetDateTime::from_unix_timestamp(at)
        .map(|t| {
            let t = t.to_offset(crate::due::offset());
            format!("{:02}:{:02}", t.hour(), t.minute())
        })
        .unwrap_or_default()
}

/// Start a routine's session: from the clock, Run now (`you`), or the
/// reader's answers (`answer`, with `prompt` the continue line). A start
/// that cannot happen is a skip on the row, and the reason is the answer.
pub(crate) async fn start(app: &Arc<App>, id: i64, why: &str) -> Result<(), String> {
    start_with(app, id, why, None, Wake::default()).await
}

/// Try once now with words (1.63): the words as a time's would be.
pub(crate) async fn try_with(app: &Arc<App>, id: i64, words: &str) -> Result<(), String> {
    let wake = Wake {
        words: words.to_string(),
        ..Wake::default()
    };
    start_with(app, id, "try", None, wake).await
}

/// Stop, from the row's menu (1.63, R15): the run under way ends, said so,
/// its panel's program stopped.
pub(crate) fn stop(app: &App, r: &Routine) -> bool {
    if r.running_since == 0 {
        return false;
    }
    if !r.pane.is_empty() {
        app.panes.get(&r.pane).stop();
    }
    let done = app
        .store
        .clocked(|c, now| routine::act(c, r.id, routine::Act::Stop, now))
        .unwrap_or(false);
    changed(app, r.desk_id);
    done
}

/// The five-hour window's use for a desk's account, when the reading is fresh.
fn five_now(app: &App, desk: &crate::desk::Desk) -> Option<f64> {
    let account = crate::accounts::effective(desk.account, None);
    app.usage
        .five_hour_fresh(account, crate::store::now(), FRESH_S)
}

/// What woke a run, said once: `at its hour (13:00) · case`.
fn woke_words(why: &str, wake: &Wake) -> String {
    let mut parts: Vec<String> = Vec::new();
    match why {
        "clock" if !wake.at.is_empty() => parts.push(format!("at its hour ({})", wake.at)),
        "try" if !wake.words.is_empty() => parts.push("a try with words".into()),
        _ => {}
    }
    if !wake.words.is_empty() {
        parts.push(wake.words.clone());
    }
    parts.join(" · ")
}

/// The gate's answer for a clock run at a ticked time (C2): `None` to go
/// on, or the reason it does not, already kept on the row.
async fn gated(
    app: &Arc<App>,
    r: &Routine,
    desk: &crate::desk::Desk,
    woke: &str,
) -> Option<String> {
    match super::routine_gate::ask(app, r, desk).await {
        super::routine_gate::Said::Yes(_) => None,
        super::routine_gate::Said::No => {
            let _ = app
                .store
                .clocked(|c, now| routine::quiet(c, r.id, woke, now));
            changed(app, r.desk_id);
            Some("quiet".into())
        }
        super::routine_gate::Said::Failed(why) => {
            let states = app
                .store
                .clocked(|c, now| {
                    routine::gate_failed(c, r.id, &why, woke, now)?;
                    routine::last_states(c, r.id, 4)
                })
                .unwrap_or_default();
            if super::routine_gate::fails_to_card(&states) {
                card(
                    app,
                    r,
                    &format!(
                        "The gate of routine \"{}\" failed three times in a row: {why}. Look at its sheet.",
                        r.name
                    ),
                );
            }
            changed(app, r.desk_id);
            Some(format!("gate failed: {why}"))
        }
    }
}

/// Go ahead on a routine's line in On you (1.54, `crate::onyou`): its own
/// session resumes with *go ahead* and the line it said, as the reader's
/// answers resume it (`after_answers`), so the run goes on inside its
/// Waits -- a command outside them still stops at a run card. Without a
/// session to resume, its prompt again, saying so. Started as `answer`,
/// which `blocked` lets through a draft and a parked desk; running, paused
/// or changed come back as the reason.
pub(crate) async fn go_ahead(app: &Arc<App>, id: i64, line: &str) -> Result<(), String> {
    let Ok(Some(r)) = app.store.clocked(|c, _| routine::get(c, id)) else {
        return Err("no such routine".into());
    };
    let said = format!("go ahead: {}", crate::thread::line(line, 200));
    let session = app
        .store
        .pane(&r.pane)
        .ok()
        .flatten()
        .map(|p| p.pane.agent_session)
        .unwrap_or_default();
    let begin = if session.is_empty() {
        Begin::Prompt(format!("{} (resumed: no) The user said {said}", r.prompt()))
    } else {
        Begin::Resume(session, said)
    };
    start_with(app, id, "answer", Some(begin), Wake::default()).await
}

async fn start_with(
    app: &Arc<App>,
    id: i64,
    why: &str,
    begin: Option<Begin>,
    wake: Wake,
) -> Result<(), String> {
    let Ok(Some(r)) = app.store.clocked(|c, _| routine::get(c, id)) else {
        return Err("no such routine".into());
    };
    let Ok(Some(desk)) = app.store.desk(r.desk_id) else {
        return Err("its desk is closed".into());
    };
    if r.removed_at != 0 {
        return Err("removed".into());
    }
    // 2.5: an organization's script is run by snyvi itself, with no
    // session, no panel and no turn on the desk to wait for.
    if r.org_id != 0 && !r.session() {
        let _claim = Starting::claim(id).ok_or("running")?;
        return super::script_run::run_row(app, &r, why).await;
    }
    // An organization's routine starts with snyvi's own words around its
    // key; its steps are handed by `org_routine start`.
    let begin = match begin {
        None if r.org_id != 0 => Some(Begin::Prompt(
            routine::org::prompt(&r.cmd).ok_or("its key is not a record's")?,
        )),
        b => b,
    };
    // Another start of it under way reads as a run: it is one, a moment
    // early. Its desk is claimed with it: one routine at a time there.
    let claim = Starting::claim(id);
    let desk_claim = Starting::claim(-desk.id);
    let can = match (&claim, &desk_claim) {
        (None, _) => Err("running".to_string()),
        (_, None) => Err(BUSY.to_string()),
        _ => blocked(app, &r, &desk, why).await,
    };
    let from_copy = match can {
        Ok(c) => c,
        Err(no) => {
            // 1.66: what only the reader can fix is said once, in Waiting.
            if why == "clock" && stuck_kind(&no) {
                stuck(app, &r, &no);
            }
            if why == "clock" {
                keep_hour(app, &r, &desk, &wake, &no);
            }
            // Run now refused is said where it was clicked; an hour passed
            // by is kept on the row and in the history, said once: an hour
            // tried again for the same reason adds no second line.
            let waits = no == "running" || no == BUSY;
            let said = r.last_state == format!("skipped: {no}");
            if !waits && !said && why != "you" && why != "try" {
                let _ = app
                    .store
                    .clocked(|c, now| routine::skipped(c, id, why, &no, now));
                changed(app, r.desk_id);
            } else if why == "clock" {
                // An hour that came while a run was still under way: the
                // row keeps that run's lateness, not the hour's.
                let _ = app.store.clocked(|c, _| routine::late_as_last(c, id));
            }
            return Err(no);
        }
    };
    if why == "clock" && wake.gated && !r.gate.trim().is_empty() {
        let woke = woke_words(why, &wake);
        if let Some(no) = gated(app, &r, &desk, &woke).await {
            return Err(no);
        }
    }
    if why != "clock" {
        let _ = app.store.clocked(|c, _| routine::not_late(c, id));
    }
    let woke = woke_words(why, &wake);
    let _ = app.store.clocked(|c, _| routine::waking(c, id, &woke));
    let begin = begin.unwrap_or_else(|| Begin::Prompt(r.prompt_with(&wake.words)));
    let five = five_now(app, &desk);
    match start_now(app, &r, &desk, &begin, from_copy).await {
        Ok(()) => {
            let what = begin.what();
            let _ = app.store.clocked(|c, now| {
                let run = routine::began(c, id, why, &what, routine::SESSION, now)?;
                routine::woke(c, run, &woke, five)?;
                // 2.5: an organization's run is written for the panel it
                // is in, so that panel is handed its steps; and it is held
                // a while, so one that stays due (a message nobody could
                // draft for) starts no session on the heels of the last.
                if r.org_id != 0 && !matches!(why, "answer") {
                    let pane = routine::get(c, id)?.map(|r| r.pane).unwrap_or_default();
                    crate::record::routine::begin(c, r.org_id, &r.cmd, &pane, now)?;
                    routine::hold(c, id, now + ORG_HOLD_S)?;
                }
                Ok(())
            });
            if let Ok(mut w) = WOKE.lock() {
                match why {
                    "clock" => w.insert(id, wake),
                    _ => w.remove(&id),
                };
            }
            changed(app, r.desk_id);
            Ok(())
        }
        Err(e) => {
            let no = format!("{e:#}");
            let _ = app
                .store
                .clocked(|c, now| routine::skipped(c, id, why, &no, now));
            changed(app, r.desk_id);
            Err(no)
        }
    }
}

/// Close the panels removed routines left in the back (`routine::left_panels`),
/// as the reader's ✕ does: stopped, and kept in `panes_closed` with their
/// text for Undo. On a routine's Remove, once at start for what earlier
/// versions left, and when a due run finds the back full. How many closed.
pub(crate) fn free_left(app: &App, desk: Option<i64>) -> usize {
    let ids = app
        .store
        .clocked(|c, _| routine::left_panels(c, desk))
        .unwrap_or_default();
    let mut n = 0;
    for id in &ids {
        if matches!(app.store.close_pane(id), Ok(true)) {
            app.panes.forget(id);
            n += 1;
        }
    }
    if n > 0 {
        super::api_desk::desks_moved(app);
    }
    n
}

/// The routine's panel in the back, made at its first run and named by its
/// line; made again when the reader closed it.
async fn panel(app: &App, r: &Routine, desk: &crate::desk::Desk) -> anyhow::Result<String> {
    if !r.pane.is_empty() && app.store.pane(&r.pane)?.is_some() {
        return Ok(r.pane.clone());
    }
    let open = || {
        app.store
            .open_pane_on(desk.id, &desk.root, "", false, (0, true))
    };
    let mut opened = open()?;
    // Full, and a removed routine's panel holds a slot: that one goes first.
    if matches!(opened, crate::desk::Opened::DeskFull) && free_left(app, Some(desk.id)) > 0 {
        opened = open()?;
    }
    // 2.5: still full, and a routine that is done holds a panel there: this
    // run takes its place. One runs at a time on a desk, so its eight never
    // want more of the back than one panel at once; the panel given up
    // keeps its text in `panes_closed`, as any closed panel does.
    if matches!(opened, crate::desk::Opened::DeskFull) {
        let idle = app
            .store
            .clocked(|c, _| routine::idle_panel(c, desk.id, r.id))?;
        if let Some(idle) = idle {
            if app.store.close_pane(&idle)? {
                app.panes.forget(&idle);
                opened = open()?;
            }
        }
    }
    let pane = match opened {
        crate::desk::Opened::Pane(p) => p,
        crate::desk::Opened::DeskFull => {
            anyhow::bail!("the desk's back is full: close a panel there")
        }
        crate::desk::Opened::NoSuchDesk => anyhow::bail!("its desk is closed"),
    };
    app.store
        .rename_pane(&pane.id, &crate::thread::line(&r.name, 40), "")?;
    app.store
        .clocked(|c, _| routine::set_pane(c, r.id, &pane.id))?;
    super::api_desk::desks_moved(app);
    Ok(pane.id)
}

/// Stop what the panel is running, and wait for it to go. The restore
/// queue's too (`restore_run`), before a shell on offer becomes its
/// conversation.
pub(crate) async fn stop_then(app: &App, pane: &str) -> anyhow::Result<()> {
    if !app.panes.is_running(pane) {
        return Ok(());
    }
    app.panes.get(pane).stop();
    let until = Instant::now() + STOP_WAIT;
    while app.panes.is_running(pane) {
        if Instant::now() > until {
            anyhow::bail!("the panel's program did not stop");
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    Ok(())
}

/// The run's settings, written by snyvi beside its store at each start:
/// the deny rules every run has, what waits for the reader (`waits`), and
/// for a run from the copy, the scripts where they lie (`extra`).
fn settings_file(
    data_dir: &std::path::Path,
    r: &Routine,
    waits: &[String],
    extra: Option<String>,
) -> anyhow::Result<std::path::PathBuf> {
    let dir = data_dir.join("routines").join(r.id.to_string());
    std::fs::create_dir_all(&dir)?;
    let f = dir.join("settings.json");
    let extra = extra.unwrap_or_default();
    let mut deny: Vec<&str> = super::turn_end::DENY.to_vec();
    if !extra.is_empty() {
        deny.push(&extra);
    }
    std::fs::write(&f, routine::settings(&deny, waits).to_string())?;
    Ok(f)
}

/// A model's or an effort's name as an argument: a short word.
fn word_ok(w: &str) -> bool {
    !w.is_empty()
        && w.len() <= 60
        && w.chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.' | '[' | ']'))
}

/// What a session is started with, beside its prompt (2.5).
struct With {
    settings: std::path::PathBuf,
    /// `--model` and `--effort` kept from before 2.5, each only while the
    /// file's head does not say its own: Claude Code reads the head itself.
    model: String,
    effort: String,
    /// The allowed copy, when the run is from it.
    copy: Option<std::path::PathBuf>,
}

/// The arguments a session starts with: its settings, the model and effort
/// it kept -- on a resume too, so a run does not change model halfway (S1)
/// -- its copy as a plugin when it runs from it, then the prompt or the
/// answers as one argument after `--`, never typed.
fn args_of(with: &With, begin: &Begin) -> Vec<String> {
    let mut args: Vec<String> = Vec::new();
    if let Begin::Resume(session, _) = begin {
        args.extend(["--resume".into(), session.clone()]);
    }
    args.extend([
        "--permission-mode".into(),
        "auto".into(),
        "--settings".into(),
        with.settings.to_string_lossy().into_owned(),
    ]);
    if word_ok(&with.model) {
        args.extend(["--model".into(), with.model.clone()]);
    }
    if word_ok(&with.effort) {
        args.extend(["--effort".into(), with.effort.clone()]);
    }
    if let Some(copy) = &with.copy {
        args.extend(["--plugin-dir".into(), copy.to_string_lossy().into_owned()]);
    }
    args.push("--".into());
    args.push(match begin {
        // From the copy, the routine's line is the plugin's command.
        Begin::Prompt(p) => match (&with.copy, p.strip_prefix('/')) {
            (Some(_), Some(line)) => routine::copy::prompt(line),
            _ => p.clone(),
        },
        Begin::Resume(_, said) => said.clone(),
    });
    args
}

/// What a routine's file says and where its scripts are, read once for a
/// start: from the copy when the run is from it, else where the file lies.
struct Read {
    head: routine::places::Head,
    /// The scripts the run calls by name, first on its `PATH`.
    scripts: Option<std::path::PathBuf>,
    /// The scripts where they lie, for what `state/` held before 1.66.
    live: Option<std::path::PathBuf>,
}

fn read_for(data: &std::path::Path, root: &std::path::Path, r: &Routine, from_copy: bool) -> Read {
    let place = routine::places::from_file(root, &r.file);
    let live = place
        .as_ref()
        .and_then(|p| routine::places::scripts(p, &r.cmd));
    let copy = routine::copy::dir(data, r.id, &r.copy).filter(|_| from_copy);
    let text = match &copy {
        Some(c) => std::fs::read_to_string(c.join("commands").join(format!("{}.md", r.cmd)))
            .or_else(|_| std::fs::read_to_string(c.join("skills").join(&r.cmd).join("SKILL.md"))),
        None => match &place {
            Some(p) => std::fs::read_to_string(&p.path),
            None => Ok(String::new()),
        },
    }
    .unwrap_or_default();
    let scripts = match &copy {
        Some(_) => routine::copy::scripts(data, r.id, &r.copy),
        None => live.clone(),
    };
    Read {
        head: routine::places::head(&text),
        scripts,
        live,
    }
}

/// What waits for the reader in a routine's runs: what its file names and
/// what it kept from before 2.5 (`routine::waits::of`). The file as it was
/// allowed, from the copy, so an edit waiting for Allow changes neither
/// what a run is told nor which card's Run is one click; a draft has no
/// copy, and its file is read where it lies.
pub(crate) fn waits_of(app: &App, r: &Routine) -> Vec<String> {
    if r.words() || r.org_id != 0 {
        return r.waits.clone();
    }
    let Ok(Some(d)) = app.store.desk(r.desk_id) else {
        return r.waits.clone();
    };
    let root = std::path::Path::new(&d.root);
    let read = read_for(&app.paths.data_dir, root, r, copied(app, r));
    routine::waits::of(&read.head.ask_before, &r.waits)
}

async fn start_now(
    app: &Arc<App>,
    r: &Routine,
    desk: &crate::desk::Desk,
    begin: &Begin,
    from_copy: bool,
) -> anyhow::Result<()> {
    use anyhow::Context;
    let pane = panel(app, r, desk).await?;
    let placed = app.store.pane(&pane)?.context("its panel is gone")?;
    let (data, root, rr) = (
        app.paths.data_dir.clone(),
        std::path::PathBuf::from(&desk.root),
        r.clone(),
    );
    let read = tokio::task::spawn_blocking(move || read_for(&data, &root, &rr, from_copy))
        .await
        .context("reading its file")?;
    let waits = routine::waits::of(&read.head.ask_before, &r.waits);
    let copy = routine::copy::dir(&app.paths.data_dir, r.id, &r.copy).filter(|_| from_copy);
    let deny_live = copy.as_ref().map(|_| routine::copy::deny_live(&r.cmd));
    let with = With {
        settings: settings_file(&app.paths.data_dir, r, &waits, deny_live)?,
        model: if read.head.model.is_empty() {
            r.model.clone()
        } else {
            String::new()
        },
        effort: if read.head.effort.is_empty() {
            r.effort.clone()
        } else {
            String::new()
        },
        copy,
    };
    let mut env = super::api_desk::pane_env(app, &placed).await.env;
    env.push(("CLAUDE_AUTOCOMPACT_PCT_OVERRIDE".into(), "85".into()));
    // 1.66: its own state folder, as its check has it.
    let state = super::routine_gate::state_dir(&app.paths.data_dir, r, read.live.as_deref());
    env.push(("SNYVI_STATE".into(), state.to_string_lossy().into_owned()));
    // 2.5: its scripts by name. The folder is first on the session's PATH
    // and in `SNYVI_ROUTINE_DIR`, as its check has had them since 1.63, so
    // a command says `gate.sh` and runs the one that was allowed.
    if let Some(dir) = &read.scripts {
        let dir = dir.to_string_lossy().into_owned();
        let login = super::shell_path::path_now();
        if !login.is_empty() {
            let sep = if cfg!(windows) { ";" } else { ":" };
            env.push(("PATH".into(), format!("{dir}{sep}{login}")));
        }
        env.push(("SNYVI_ROUTINE_DIR".into(), dir));
    }
    process(app, &placed, "claude", &args_of(&with, begin), &env).await
}

/// Start `cmd` as the panel's process, its last one stopped first.
async fn process(
    app: &Arc<App>,
    placed: &crate::desk::Placed,
    cmd: &str,
    args: &[String],
    env: &[(String, String)],
) -> anyhow::Result<()> {
    stop_then(app, &placed.pane.id).await?;
    let live = app.panes.get(&placed.pane.id);
    let (cols, rows) = live.size();
    live.start(
        crate::pane::Start {
            cwd: &placed.root,
            root: &placed.root,
            cmd,
            args,
            desk: &placed.desk_name,
            slot: placed.pane.slot,
            cols,
            rows,
            accent: "",
            offer: false,
            env,
            account: placed.account(),
            back: crate::desk::in_back(placed.pane.slot),
        },
        &app.panes,
    )?;
    Ok(())
}

/// What the hook said at a turn's end in a routine's panel: the session's
/// run is over, with its last line. A turn that failed ends it too.
pub(crate) fn heard(
    app: &Arc<App>,
    pane: &str,
    stopped: Option<&str>,
    stop: Option<&super::turn_end::StopBody>,
) {
    let failed = stopped.filter(|w| !w.is_empty());
    if stop.is_none() && failed.is_none() {
        return;
    }
    let Ok(Some(r)) = app.store.clocked(|c, _| routine::of_pane(c, pane)) else {
        return;
    };
    if r.running != routine::SESSION {
        return;
    }
    let (state, said) = match failed {
        Some(why) => (format!("ended: {why}"), String::new()),
        None => (
            "done".to_string(),
            stop.map(|s| s.reply.clone()).unwrap_or_default(),
        ),
    };
    let desk = app.store.desk(r.desk_id).ok().flatten();
    let five = desk.as_ref().and_then(|d| five_now(app, d));
    let woke = WOKE.lock().ok().and_then(|mut w| w.remove(&r.id));
    // 2.5: the run's end read (`routine::outcome`), and what follows from
    // it: a routine whose job is over ends.
    let over = app.store.clocked(|c, now| {
        let asked = routine::asks(c, &r.pane, r.running_since)?;
        let read = routine::outcome::read(&state, &said, asked);
        routine::ended_as(c, r.id, &state, &read.line, read.outcome, now)?;
        routine::five_after(c, r.id, five)?;
        let did = matches!(
            read.outcome,
            routine::Outcome::Did | routine::Outcome::Nothing
        );
        // An organization's routine ends when its record is switched off,
        // which is the reader's; no line of a run does that.
        if r.org_id != 0
            || !(read.finished || (did && times::spent(c, r.id)?))
            || !routine::finish(c, r.id, now)?
        {
            return Ok(false);
        }
        let text = if read.finished {
            format!("{} said it is finished, and ended: {}", r.name, read.line)
        } else {
            format!("{} ran at its one time, and ended.", r.name)
        };
        crate::news::add(
            c,
            r.desk_id,
            &crate::news::New {
                kind: "ended",
                text: &crate::thread::line(&text, 300),
                undo: r#"{"again":true}"#,
                routine_id: r.id,
                ..Default::default()
            },
            now,
        )?;
        Ok(true)
    });
    if matches!(over, Ok(true)) {
        log(&format!(
            "routine {} ({}) ended: its job is over",
            r.id, r.name
        ));
        super::api_thread::threads_moved(app, r.desk_id);
    }
    // 2.5: a run the account's limit ended is given its hour back, for
    // when the window opens.
    if let (Some(wake), Some(desk)) = (woke, desk.as_ref()) {
        if failed.is_some_and(|w| w.contains("limit")) {
            keep_hour(app, &r, desk, &wake, "limit");
        }
    }
    changed(app, r.desk_id);
    end_soon(app, &r, app.panes.status(pane).pid);
}

/// After `END_AFTER_DONE`, stop the finished run's session -- the same
/// process, if the reader has not taken the panel over (pressed Enter in it
/// since the run began) and no run of the routine has started since. The
/// panel keeps its text, as any process that ends does.
fn end_soon(app: &Arc<App>, r: &Routine, pid: Option<u32>) {
    let Some(pid) = pid else { return };
    let (app, id, pane, since) = (app.clone(), r.id, r.pane.clone(), r.running_since);
    tokio::spawn(async move {
        tokio::time::sleep(END_AFTER_DONE).await;
        let again = app.store.clocked(|c, _| routine::get(c, id)).ok().flatten();
        if again.is_none_or(|r| !r.running.is_empty() || r.pane != pane) {
            return;
        }
        if ends_now(&app.panes.status(&pane), pid, since) {
            app.panes.get(&pane).stop();
        }
    });
}

/// Whether a finished run's session is still the run's to end: the process
/// it ran as, and nobody has typed a line into it since the run began.
fn ends_now(status: &crate::pane::Status, pid: u32, since: i64) -> bool {
    status.running && status.pid == Some(pid) && status.entered_at <= since
}

/// The reader answered a card from a routine's panel. A run card's Run
/// starts its command as the panel's process; a question's answer waits for
/// the tick, which starts the next session once every question is in.
pub(crate) async fn answered(app: &Arc<App>, turn: &crate::thread::Turn) {
    if turn.kind != "run"
        || ![RUN, RUN_ANYWAY].contains(&turn.answer.as_str())
        || turn.cmd.is_empty()
    {
        return;
    }
    let Ok(Some(r)) = app.store.clocked(|c, _| routine::of_pane(c, &turn.pane)) else {
        return;
    };
    let Ok(Some(placed)) = app.store.pane(&r.pane) else {
        return;
    };
    let env = super::api_desk::pane_env(app, &placed).await.env;
    let cmd = turn.cmd.clone();
    if r.running == routine::SESSION {
        let _ = app
            .store
            .clocked(|c, now| routine::ended(c, r.id, "done", "", now).map(|_| ()));
    }
    match process(app, &placed, &cmd, &[], &env).await {
        Ok(()) => {
            let _ = app
                .store
                .clocked(|c, now| routine::began(c, r.id, "card", &cmd, &cmd, now).map(|_| ()));
        }
        Err(e) => {
            let _ = app
                .store
                .clocked(|c, now| routine::skipped(c, r.id, "card", &format!("{e:#}"), now));
        }
    }
    changed(app, r.desk_id);
}

/// The answer a routine's run card gives when its Run is pressed.
pub(crate) const RUN: &str = "Run";
/// Its second press, for a command not on the routine's Waits list.
pub(crate) const RUN_ANYWAY: &str = "Run anyway";

/// Before a card is answered: Run on a routine's run card whose command is
/// not on its Waits list is refused, with the words the card shows, and
/// the second press (`RUN_ANYWAY`) runs it (T7). `None` for anything else.
pub(crate) fn run_refused(app: &App, desk: i64, t: i64, answer: &str) -> Option<String> {
    if answer != RUN {
        return None;
    }
    let turn = app
        .store
        .clocked(|c, _| crate::thread::turn(c, desk, t))
        .ok()??;
    if turn.kind != "run" || turn.cmd.is_empty() {
        return None;
    }
    let r = app
        .store
        .clocked(|c, _| routine::of_pane(c, &turn.pane))
        .ok()??;
    (!routine::waits::on_list(&waits_of(app, &r), &turn.cmd))
        .then(|| "not on its ask-before list: Run anyway starts it".to_string())
}

/// A desk's turns, as the rail reads them: each run card from a routine's
/// panel says whether its command is on that routine's Waits list.
pub(crate) fn mark_waits(app: &App, desk: i64, turns: &mut serde_json::Value) {
    let Ok(rs) = app.store.clocked(|c, _| routine::for_desk(c, desk)) else {
        return;
    };
    let Some(list) = turns.as_array_mut() else {
        return;
    };
    for t in list {
        if t["kind"] != "run" {
            continue;
        }
        let pane = t["pane"].as_str().unwrap_or_default();
        if let Some(r) = rs.iter().find(|r| !pane.is_empty() && r.pane == pane) {
            let ok =
                routine::waits::on_list(&waits_of(app, r), t["cmd"].as_str().unwrap_or_default());
            t["waits_ok"] = json!(ok);
        }
    }
}

/// What the reader's answers start: `/<cmd> continue: …` when its file
/// reads that form; else the run's own session resumed with their words;
/// with no session to resume, a fresh one told the answers, and said so.
fn after_answers(app: &App, r: &Routine, answers: &[(i64, String)]) -> Begin {
    let said = routine::said(answers);
    if !r.words() {
        let text = app
            .store
            .desk(r.desk_id)
            .ok()
            .flatten()
            .and_then(|d| routine::places::from_file(std::path::Path::new(&d.root), &r.file))
            .and_then(|p| std::fs::read_to_string(p.path).ok())
            .unwrap_or_default();
        if routine::continues(&text) {
            return Begin::Prompt(routine::continue_prompt(r, answers));
        }
    }
    let session = app
        .store
        .pane(&r.pane)
        .ok()
        .flatten()
        .map(|p| p.pane.agent_session)
        .unwrap_or_default();
    if session.is_empty() {
        Begin::Prompt(format!(
            "{} (resumed: no) Your answers to its questions: {said}",
            r.prompt()
        ))
    } else {
        Begin::Resume(session, said)
    }
}

async fn tick(app: &Arc<App>) {
    let Ok(all) = app.store.clocked(|c, _| {
        let mut st =
            c.prepare_cached("SELECT DISTINCT desk_id FROM routines WHERE removed_at = 0")?;
        let desks: Vec<i64> = st
            .query_map([], |r| r.get(0))?
            .collect::<rusqlite::Result<_>>()?;
        let mut v = Vec::new();
        for d in desks {
            v.extend(routine::for_desk(c, d)?);
        }
        Ok(v)
    }) else {
        return;
    };
    let now = crate::store::now();
    for r in all.into_iter().filter(|r| !r.pane.is_empty()) {
        if r.running_since != 0 {
            watch(app, &r, now);
            continue;
        }
        // Paused, nothing starts; a draft goes on only from its try (T4).
        // A removed one is not in `all`, nor one that ended: their cards
        // wait, and start nothing.
        if r.paused_at != 0 || !r.suggested_by.is_empty() {
            continue;
        }
        // 2.5: one at a time on a desk. Answers wait, untold, while
        // another routine runs there, and start their session after it.
        if app
            .store
            .clocked(|c, _| routine::desk_busy(c, r.desk_id, r.id))
            .unwrap_or(false)
        {
            continue;
        }
        // The reader's answers, all in, start the next session.
        let Ok(ready) = app.store.clocked(|c, _| routine::answers_ready(c, &r.pane)) else {
            continue;
        };
        if ready.is_empty() || app.panes.status(&r.pane).agent == "working" {
            continue;
        }
        if r.started_at == 0
            && app
                .store
                .clocked(|c, _| routine::last_why(c, r.id))
                .unwrap_or_default()
                != "try"
        {
            continue;
        }
        let begin = after_answers(app, &r, &ready);
        let ids: Vec<i64> = ready.iter().map(|(id, _)| *id).collect();
        let _ = app.store.clocked(|c, now| routine::told(c, &ids, now));
        let app = app.clone();
        tokio::spawn(async move {
            let _ = start_with(&app, r.id, "answer", Some(begin), Wake::default()).await;
        });
    }
}

/// A run under way: over its minutes, taken over, or gone?
fn watch(app: &App, r: &Routine, now: i64) {
    let status = app.panes.status(&r.pane);
    let end = |state: String| {
        let _ = app
            .store
            .clocked(|c, now| routine::ended(c, r.id, &state, "", now));
        changed(app, r.desk_id);
    };
    if !status.running {
        // Not yet started, unless it has already said how it ended.
        if now - r.running_since < GRACE_S && status.exit.is_none() {
            return;
        }
        if r.running == routine::SESSION {
            return end("ended".into());
        }
        return end(match status.exit {
            Some(code) => format!("ran · exit {code}"),
            None => "ran".into(),
        });
    }
    if r.running == routine::SESSION && status.entered_at > r.running_since {
        return end(format!("taken over {}", hm(status.entered_at)));
    }
    if r.running == routine::SESSION
        && now - r.running_since >= START_S
        && unheard(&r.pane, r.running_since)
    {
        let why = app
            .store
            .clocked(|c, _| routine::last_why(c, r.id))
            .unwrap_or_default();
        end("didn't start: look at its panel".into());
        // A try is watched; any other start was not, so the reader is told.
        if why != "try" {
            card(
                app,
                r,
                &format!(
                    "Routine \"{}\" didn't start: its panel is waiting on something. Look at it in the desk's back.",
                    r.name
                ),
            );
        }
        return;
    }
    if over(r, now) {
        app.panes.get(&r.pane).stop();
        end(format!("stopped at {} min", routine::MINUTES));
    }
}

/// Whether a run under way is past its minutes: the time it ran, without
/// the time the machine slept through it.
fn over(r: &Routine, now: i64) -> bool {
    now - r.running_since - r.slept_s > routine::MINUTES * 60
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_tick_half_a_minute_late_is_a_machine_that_slept() {
        assert_eq!(asleep(5), 0);
        assert_eq!(asleep(-3600), 0, "a clock set back is not sleep");
        // A busy box holds a tick back; that is not sleep.
        assert_eq!(asleep(5 + ASLEEP_AFTER_S), 0);
        assert_eq!(asleep(6 + ASLEEP_AFTER_S), 1 + ASLEEP_AFTER_S);
        assert_eq!(asleep(5 + 40 * 60), 40 * 60);
    }

    #[test]
    fn a_runs_minutes_are_the_ones_it_ran_not_the_ones_it_slept() {
        let r = Routine {
            running_since: 1_000,
            ..Routine::default()
        };
        // Forty minutes on the wall, thirty-five of them asleep: five ran.
        let slept = Routine {
            slept_s: 35 * 60,
            ..r.clone()
        };
        assert!(!over(&slept, 1_000 + 40 * 60));
        // The same forty minutes awake are over its twenty-five.
        assert!(over(&r, 1_000 + 40 * 60));
        // Asleep or not, a run that truly ran past its minutes is over.
        assert!(over(&slept, 1_000 + 35 * 60 + 25 * 60 + 1));
        assert!(!over(&r, 1_000 + 25 * 60));
    }

    #[test]
    fn a_runs_settings_deny_what_no_run_may_do_and_what_waits() {
        let dir = crate::store::tempdir::Dir::new("snyvi-routine-settings");
        let r = Routine {
            id: 4,
            ..Routine::default()
        };
        let waits = vec!["python3 -I newsroom/publish.py *".to_string()];
        let f = settings_file(&dir.path, &r, &waits, None).unwrap();
        let v: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(&f).unwrap()).unwrap();
        let deny = v["permissions"]["deny"].as_array().unwrap();
        assert!(deny.iter().any(|x| x == "Bash(git push *)"));
        assert!(deny
            .iter()
            .any(|x| x == "Bash(python3 -I newsroom/publish.py *)"));
        assert!(f.ends_with("routines/4/settings.json"));
        assert!(!deny.iter().any(|x| x == "Bash(*.claude/routines/drip/*)"));
        // A run from the copy is kept off the scripts where they lie.
        let live = Some(routine::copy::deny_live("drip"));
        let f = settings_file(&dir.path, &r, &waits, live).unwrap();
        let v: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(&f).unwrap()).unwrap();
        let deny = v["permissions"]["deny"].as_array().unwrap();
        assert!(deny.iter().any(|x| x == "Bash(*.claude/routines/drip/*)"));
        assert!(deny.iter().any(|x| x == "Bash(git push *)"));
    }

    fn with(model: &str, effort: &str, copy: Option<&str>) -> With {
        With {
            settings: "/d/routines/4/settings.json".into(),
            model: model.into(),
            effort: effort.into(),
            copy: copy.map(Into::into),
        }
    }

    #[test]
    fn answers_resume_the_runs_session_as_one_argument() {
        let plain = with("", "", None);
        let a = args_of(
            &plain,
            &Begin::Resume("abc".into(), "1. approve; 2. skip".into()),
        );
        assert_eq!(
            a,
            [
                "--resume",
                "abc",
                "--permission-mode",
                "auto",
                "--settings",
                "/d/routines/4/settings.json",
                "--",
                "1. approve; 2. skip"
            ]
        );
        let a = args_of(&plain, &Begin::Prompt("/newsroom continue: approve".into()));
        assert_eq!(a.first().map(String::as_str), Some("--permission-mode"));
        assert_eq!(
            a.last().map(String::as_str),
            Some("/newsroom continue: approve")
        );
        assert_eq!(
            Begin::Resume("x".into(), "yes".into()).what(),
            "resumed: yes"
        );
    }

    #[test]
    fn a_kept_model_and_effort_go_before_its_prompt_on_a_resume_too() {
        let w = with("haiku", "low", None);
        let a = args_of(&w, &Begin::Resume("abc".into(), "yes".into()));
        let at = |w: &str| a.iter().position(|x| x == w).unwrap();
        assert_eq!(a[at("--model") + 1], "haiku");
        assert_eq!(a[at("--effort") + 1], "low");
        assert!(at("--effort") < at("--"));
        assert_eq!(a.last().map(String::as_str), Some("yes"));
        // A value that is not a word is never passed.
        let odd = with("--dangerously skip", "", None);
        assert!(!args_of(&odd, &Begin::Prompt("/x".into())).contains(&"--model".to_string()));
    }

    #[test]
    fn a_run_from_the_copy_loads_it_and_calls_the_plugins_command() {
        let w = with("", "", Some("/d/routines/4/copy/ab12"));
        let a = args_of(&w, &Begin::Prompt("/pro-forum news".into()));
        let at = |w: &str| a.iter().position(|x| x == w).unwrap();
        assert_eq!(a[at("--plugin-dir") + 1], "/d/routines/4/copy/ab12");
        assert!(at("--plugin-dir") < at("--"));
        assert_eq!(
            a.last().map(String::as_str),
            Some("/allowed:pro-forum news")
        );
        // The reader's answers are their words, whatever it runs from.
        let a = args_of(&w, &Begin::Resume("abc".into(), "yes".into()));
        assert_eq!(a.last().map(String::as_str), Some("yes"));
        // Where the file lies, the line is the line.
        let a = args_of(
            &with("", "", None),
            &Begin::Prompt("/pro-forum news".into()),
        );
        assert_eq!(a.last().map(String::as_str), Some("/pro-forum news"));
        assert!(!a.contains(&"--plugin-dir".to_string()));
    }

    #[test]
    fn what_woke_a_run_is_said_once() {
        let w = Wake {
            words: "case".into(),
            gated: true,
            at: "09:30".into(),
            ..Wake::default()
        };
        assert_eq!(woke_words("clock", &w), "at its hour (09:30) · case");
        assert_eq!(woke_words("you", &Wake::default()), "");
        let t = Wake {
            words: "tag 5304".into(),
            ..Wake::default()
        };
        assert_eq!(woke_words("try", &t), "a try with words · tag 5304");
    }

    /// The clock and a watch's batch came due in one moment on the 1.63
    /// stage, and the second start stopped the first's panel: one start of
    /// a routine at a time.
    #[test]
    fn a_finished_runs_session_is_ended_unless_taken_over_or_replaced() {
        let st = |running, pid, entered_at| crate::pane::Status {
            running,
            pid,
            entered_at,
            ..Default::default()
        };
        assert!(
            ends_now(&st(true, Some(7), 100), 7, 100),
            "the run's own, untouched"
        );
        assert!(
            !ends_now(&st(true, Some(7), 101), 7, 100),
            "the reader typed into it"
        );
        assert!(
            !ends_now(&st(true, Some(8), 0), 7, 100),
            "another process now"
        );
        assert!(!ends_now(&st(false, None, 0), 7, 100), "already gone");
    }

    #[test]
    fn a_routine_starts_once_at_a_time() {
        let first = Starting::claim(-41).expect("free");
        assert!(Starting::claim(-41).is_none(), "taken while it starts");
        assert!(Starting::claim(-42).is_some(), "another routine is not");
        drop(first);
        assert!(Starting::claim(-41).is_some(), "let go when it is over");
    }
}
