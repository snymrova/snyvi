//! The page's side of a desk: Home, desks, panels, notes, keys, pastes and
//! Ctrl-clicked paths. Every route here is behind `refuse_desk`: this page,
//! and a live capability.

use super::*;

/// A desk, by its address. The page is the same page in a window and a tab --
/// what differs is that a tab holds no capability, and the desk view says so
/// in one sentence rather than drawing a grid that could never run anything.
/// Home in one call: every desk with what its card shows, what is waiting,
/// the update, the agents and the account's quota. The desk half is behind
/// the desk gate, as `/api/desks` is: a tab gets the rest, and a line saying
/// desks are the window's.
///
/// A desk's card is where the work stands -- when it was last touched, where
/// it was left or else the last thing that happened on it, what is open, what
/// git says in its folder -- and `days` is what happened on every desk over the
/// last `DAYS_SHOWN` days, a row per tick, document, left-off line and commit,
/// for the page to group by the reader's own days. `pulse` is each desk's
/// active hours over git's `WEEKS`, for its rhythm. Git is read off the
/// runtime, a folder at a time, and kept for half a minute (`crate::git`).
pub(crate) async fn home(
    State(app): S,
    headers: HeaderMap,
    Query(q): Query<std::collections::HashMap<String, String>>,
) -> Response {
    let gated = refuse_desk(&app, &headers, &q).is_none();
    let app2 = app.clone();
    let (desks, days) = if gated {
        tokio::task::spawn_blocking(move || home_desks(&app2))
            .await
            .unwrap_or((serde_json::Value::Null, serde_json::Value::Null))
    } else {
        (serde_json::Value::Null, serde_json::Value::Null)
    };
    // On you across desks, each marked fresh or stale, and the threads by
    // stage (`crate::thread`): behind the same gate as the desks they are
    // on. What has waited its time is put away first (a question a day, an errand three).
    // And what is due by the end of the reader's day, and what has waited
    // on them long enough to say so (`crate::due`, `crate::waiting`).
    let null = serde_json::Value::Null;
    // On you's box is the same ranked list as the corner's tray (1.54,
    // `crate::onyou`); `due` and `wait` stay one release for a page that
    // has not reloaded since.
    let prompts = app.panes.prompting();
    let (turns, threads, due, wait, onyou) = if gated {
        app.store
            .clocked(|c, now| {
                crate::thread::retire(c, now)?;
                Ok((
                    crate::thread::waiting(c, now)?,
                    crate::thread::across_desks(c, now - THREADS_SHIPPED_SHOWN)?,
                    crate::due::due_by(c, crate::due::end_of_day(now))?,
                    crate::waiting::rows(c, now)?,
                    crate::onyou::gather_with(c, now, &prompts)?,
                ))
            })
            .map(|(t, th, du, w, o)| {
                // Each card's panel and whether Run can type into it (1.56).
                let (mut t, mut o) = (json!(t), json!(o));
                super::api_thread::place_turns(&app, &mut t);
                super::api_thread::place_turns(&app, &mut o);
                (t, json!(th), json!(du), json!(w), o)
            })
            .unwrap_or((null.clone(), null.clone(), null.clone(), null.clone(), null))
    } else {
        (null.clone(), null.clone(), null.clone(), null.clone(), null)
    };
    Json(json!({
        "desks": desks,
        "days": days,
        "turns": turns,
        "threads": threads,
        "due": due,
        "wait": wait,
        "onyou": onyou,
        // Your week, Sunday 20:00 to Tuesday 06:00 (1.48, `crate::week`).
        "week": if gated { super::api_week::week_json(&app) } else { serde_json::Value::Null },
        "queue": app.store.queue(5).unwrap_or_default(),
        // Arrived: the newest unread, so Home is still one read.
        "arrived": app.store.queue(ARRIVED).unwrap_or_default(),
        "waiting": waiting(&app),
        "update": update_json(&app),
        "agents": app.online(),
        // Every account's windows, labelled; and, for a page that shows
        // one figure, the account with the least left.
        "quotas": home_quotas(&app),
        "quota": app.usage.least(crate::store::now()).map(|(_, q)| q),
        "version": VERSION,
        // 1.58: what a crash or a stop left on offer, for the bar over
        // Home (`restore_run`); absent when there is none.
        "restore": if gated { super::restore_run::for_home(&app) } else { None },
    }))
    .into_response()
}

/// Home's bars: one per account heard from, by the name the sheet gives it,
/// your login first.
fn home_quotas(app: &App) -> Vec<serde_json::Value> {
    let names = app.store.claude_accounts().unwrap_or_default();
    let all = app.usage.quotas();
    all.as_object()
        .into_iter()
        .flatten()
        .map(|(id, q)| {
            let id: i64 = id.parse().unwrap_or_default();
            let label = names
                .iter()
                .find(|a| a.id == id)
                .map_or_else(|| "your login".to_string(), |a| a.label.clone());
            let mut q = q.clone();
            q["account"] = json!(id);
            q["label"] = json!(label);
            q
        })
        .collect()
}

/// How long a shipped thread stays on Home's Threads: a week.
pub(crate) const THREADS_SHIPPED_SHOWN: i64 = 7 * 86_400;

/// How many days of rows Home's log is sent: a week, and the day before it,
/// so "this week" is whole on any day it is read.
pub(crate) const DAYS_SHOWN: i64 = 8;

/// How many documents Home's Arrived is sent: as many as it shows, with
/// the offers and a friend's lines ahead of them.
pub(crate) const ARRIVED: usize = 5;

/// How many of a desk's open lines Home shows under it before "and N more".
pub(crate) const HOME_NOTES: usize = 5;

/// The desk half of Home, blocking: the store and git.
pub(crate) fn home_desks(app: &App) -> (serde_json::Value, serde_json::Value) {
    let now = crate::store::now();
    let since = now - crate::git::WEEKS * 7 * 86_400;
    let shown = now - DAYS_SHOWN * 86_400;
    let list = app.store.desks().unwrap_or_default();
    let done = app.store.desks_done_since(since).unwrap_or_default();
    let sent = app.store.desks_sent_since(since).unwrap_or_default();
    let mut days: Vec<serde_json::Value> = Vec::new();
    let cards: Vec<serde_json::Value> = list
        .iter()
        .map(|d| {
            let mut notes = app.store.desk_notes(d.id).unwrap_or_default();
            settle_stages(app, &mut notes);
            let open = notes.iter().filter(|n| !n.done && n.suggested_by.is_empty()).count();
            let notes_done = notes.iter().filter(|n| n.done).count();
            let suggested = notes.iter().filter(|n| !n.done && !n.suggested_by.is_empty()).count();
            // The first open lines, by id as well as by text: Home ticks
            // them where they stand, and adds to the list, without the desk.
            let next: Vec<serde_json::Value> = notes
                .iter()
                .filter(|n| !n.done && n.suggested_by.is_empty())
                .take(HOME_NOTES)
                .map(|n| json!({ "id": n.id, "text": n.text, "stage": n.stage, "stage_by": n.stage_by,
                    "stage_doc": n.stage_doc, "stage_panel": n.stage_panel,
                    "landed_commit": n.landed_commit, "reply": n.reply, "reply_by": n.reply_by,
                    "due_at": n.due_at, "ok_at": n.ok_at,
                    // Its dot breathes only while the agent is at it.
                    "stage_busy": n.stage == "working" && app.panes.status(&n.stage_pane).agent == "working" }))
                .collect();
            let last_doc = app.store.desk_last(d.id);
            let git = app.git.read(std::path::Path::new(&d.root), now);
            let ticks: Vec<&crate::desk::Done> = done.iter().filter(|t| t.desk_id == d.id).collect();
            let docs: Vec<&(i64, String, String, i64)> = sent.iter().filter(|x| x.0 == d.id).collect();
            let commits: &[crate::git::Commit] = git.as_deref().map(|g| g.commits.as_slice()).unwrap_or(&[]);

            // The rows of the log.
            for t in ticks.iter().filter(|t| t.at >= shown) {
                days.push(json!({ "desk": d.id, "kind": "tick", "at": t.at, "text": t.text, "by": t.by,
                    "commit": t.commit, "doc": t.doc, "evidence": t.evidence }));
            }
            for x in docs.iter().filter(|x| x.3 >= shown) {
                days.push(json!({ "desk": d.id, "kind": "doc", "at": x.3, "id": x.1, "text": x.2 }));
            }
            for c in commits.iter().filter(|c| c.at >= shown) {
                days.push(json!({ "desk": d.id, "kind": "commit", "at": c.at, "hash": c.hash, "text": c.subject }));
            }
            if let Some(l) = d.left_off.as_ref().filter(|l| l.at >= shown) {
                days.push(json!({ "desk": d.id, "kind": "left", "at": l.at, "text": l.text, "by": l.by }));
            }

            // Its rhythm: the hours anything happened in, once each.
            let mut pulse: Vec<i64> = ticks
                .iter()
                .map(|t| t.at)
                .chain(docs.iter().map(|x| x.3))
                .chain(commits.iter().map(|c| c.at))
                .chain(d.left_off.iter().map(|l| l.at))
                .filter(|&at| at >= since)
                .map(|at| at - at.rem_euclid(3600))
                .collect();
            pulse.sort_unstable();
            pulse.dedup();

            // The last thing that happened, for a desk no one said Left off on.
            let tick = ticks.last().map(|t| (t.at, json!({ "kind": "tick", "at": t.at, "text": t.text, "commit": t.commit })));
            // A friend's says whose it is: "sent" alone reads as the reader's (F13).
            let doc = last_doc.as_ref().map(|x| {
                let from = app.store.get(&x.id).ok().flatten().filter(|d| d.origin == "peer").map(|d| d.sender);
                (x.received_at, json!({ "kind": "doc", "at": x.received_at, "text": x.title, "id": x.id, "from": from }))
            });
            let last = match (tick, doc) {
                (Some(t), Some(x)) => Some(if t.0 >= x.0 { t.1 } else { x.1 }),
                (t, x) => t.or(x).map(|p| p.1),
            };

            // Touched: opened, or anything that happened on it.
            let touched = [
                d.visited_at,
                d.left_off.as_ref().map_or(0, |l| l.at),
                last_doc.as_ref().map_or(0, |x| x.received_at),
                ticks.last().map_or(0, |t| t.at),
                git.as_deref().and_then(|g| g.last.as_ref()).map_or(0, |c| c.at),
            ]
            .into_iter()
            .max()
            .unwrap_or(0);

            let panes: Vec<serde_json::Value> = d
                .panes
                .iter()
                .map(|p| {
                    let st = app.panes.status(&p.id);
                    json!({
                        "id": p.id, "slot": p.slot, "grp": p.grp, "name": p.name,
                        "running": st.running, "agent": st.agent, "agent_since": st.agent_since,
                        "blocked": st.blocked, "blocked_since": st.blocked_since,
                        "title": st.title, "model": st.model,
                        "ctx_pct": st.ctx_pct, "ctx_used": st.ctx_used, "ctx_size": st.ctx_size,
                    })
                })
                .collect();
            let (goal, answered) = goal_and_answer(app, d.id);
            json!({
                "id": d.id, "name": d.name, "root": d.root, "left_off": d.left_off,
                "goal": goal, "answered": answered,
                "visited_at": d.visited_at, "parked": d.parked, "touched": touched,
                "panes": panes, "open": open, "done": notes_done, "suggested": suggested, "next": next,
                "last": last, "git": git.as_deref(), "pulse": pulse,
                // By name, for Home's Keys widget; never a value.
                "keys": d.keys,
                // 1.57: its tabs, for the card's chips (#217).
                "groups": d.groups.iter().map(|g| json!({ "id": g.id, "name": g.name })).collect::<Vec<_>>(),
            })
        })
        .collect();
    days.sort_by_key(|r| r["at"].as_i64().unwrap_or(0));
    (json!(cards), json!(days))
}

/// For Home's pick-up card and its Where you left off rows (1.70): the goal
/// the reader gave the desk, and the last question they answered on it, as
/// `{ text, answer }` or null. One read of each, by the desk's id.
fn goal_and_answer(app: &App, id: i64) -> (String, serde_json::Value) {
    app.store
        .clocked(|c, _| {
            let goal: String = c
                .query_row("SELECT goal FROM desks WHERE id = ?1", [id], |r| r.get(0))
                .unwrap_or_default();
            let answered = c
                .query_row(
                    "SELECT text, answer FROM turns WHERE desk_id = ?1 AND removed_at = 0
                     AND kind = 'decide' AND answered_at != 0 AND answer != ''
                     ORDER BY answered_at DESC, id DESC LIMIT 1",
                    [id],
                    |r| Ok(json!({ "text": r.get::<_, String>(0)?, "answer": r.get::<_, String>(1)? })),
                )
                .unwrap_or(serde_json::Value::Null);
            Ok((goal, answered))
        })
        .unwrap_or_default()
}

/// What git says about a desk's folder, for its rail: the repository's page
/// on the web. The same half-minute cache Home reads (`crate::git`), off the
/// runtime; `null` for a folder with no repository or no remote.
pub(crate) async fn desk_git(
    State(app): S,
    headers: HeaderMap,
    Path(id): Path<i64>,
    Query(q): Query<std::collections::HashMap<String, String>>,
) -> Response {
    if let Some(no) = refuse_desk(&app, &headers, &q) {
        return no;
    }
    let Ok(Some(desk)) = app.store.desk(id) else {
        return StatusCode::NOT_FOUND.into_response();
    };
    let app2 = app.clone();
    let git = tokio::task::spawn_blocking(move || {
        app2.git
            .read(std::path::Path::new(&desk.root), crate::store::now())
    })
    .await
    .ok()
    .flatten();
    Json(json!({ "remote": git.as_deref().and_then(|g| g.remote.clone()) })).into_response()
}

/// The reader opened a desk: Home's "last touched" and the desk it offers to
/// pick up are read from this.
pub(crate) async fn visit_desk(
    State(app): S,
    headers: HeaderMap,
    Path(id): Path<i64>,
    Query(q): Query<std::collections::HashMap<String, String>>,
) -> Response {
    if let Some(no) = refuse_desk(&app, &headers, &q) {
        return no;
    }
    match app.store.visit_desk(id) {
        Ok(_) => Json(json!({ "ok": true })).into_response(),
        Err(e) => err(e),
    }
}

#[derive(Deserialize)]
pub(crate) struct ParkBody {
    /// Park with this next step; absent takes the desk down off the shelf.
    #[serde(default)]
    pub(crate) next: Option<String>,
}

/// Put a desk on the shelf with its next step, or take it down. What it was
/// comes back, for the Undo in the row.
pub(crate) async fn park_desk(
    State(app): S,
    headers: HeaderMap,
    Path(id): Path<i64>,
    Query(q): Query<std::collections::HashMap<String, String>>,
    Json(b): Json<ParkBody>,
) -> Response {
    if let Some(no) = refuse_desk(&app, &headers, &q) {
        return no;
    }
    match app.store.park_desk(id, b.next.as_deref()) {
        Ok(Some(was)) => {
            desks_moved(&app);
            Json(json!({ "ok": true, "was": was })).into_response()
        }
        Ok(None) => StatusCode::NOT_FOUND.into_response(),
        Err(e) => err(e),
    }
}

#[derive(Deserialize)]
pub(crate) struct WeekBody {
    pub(crate) title: String,
    pub(crate) content: String,
}

/// A week of a desk's log, as a document in the desk's own project: the
/// page writes the markdown from the rows it drew, and the folder it is filed
/// under is the desk's, never one the page names.
pub(crate) async fn desk_week(
    State(app): S,
    headers: HeaderMap,
    Path(id): Path<i64>,
    Query(q): Query<std::collections::HashMap<String, String>>,
    Json(b): Json<WeekBody>,
) -> Response {
    if let Some(no) = refuse_desk(&app, &headers, &q) {
        return no;
    }
    let Ok(Some(desk)) = app.store.desk(id) else {
        return StatusCode::NOT_FOUND.into_response();
    };
    let payload = Payload {
        content: Some(b.content),
        title: Some(b.title.chars().take(200).collect()),
        workflow: Some("Your days".into()),
        lang: Some("md".into()),
        cwd: Some(desk.root),
        origin: Some("home".into()),
        sender: Some("snyvi".into()),
        ..Default::default()
    };
    match receive_and_emit(&app, payload).await {
        Ok(received) => Json(json!({ "ok": true, "id": received.doc.id })).into_response(),
        Err(no) => *no,
    }
}

/// One line for a desk's list. Bounded and trimmed by `desk::add_note`, not
/// here: the cap belongs beside the list it is a cap on.
#[derive(Deserialize)]
pub(crate) struct NoteTextBody {
    pub(crate) text: String,
}

/// What changed about a line. Either half may be absent, so ticking a row off
/// does not have to send its text back with it.
#[derive(Debug, Default, Deserialize)]
pub(crate) struct NoteEditBody {
    #[serde(default)]
    pub(crate) text: Option<String>,
    #[serde(default)]
    pub(crate) done: Option<bool>,
    /// A date on its own, in the reader's words (`crate::due::parse`), or
    /// empty to clear it: the chip's menu.
    #[serde(default)]
    pub(crate) due: Option<String>,
    /// The line's document by id, or empty to clear it (1.54): what a
    /// pasted link sets from the words, set on its own.
    #[serde(default)]
    pub(crate) doc: Option<String>,
}

#[derive(Deserialize)]
pub(crate) struct NewDeskBody {
    /// A browse root's id, and the path of a folder inside it -- the two things
    /// every directory row in the sidebar already carries. None is a desk on
    /// no folder in particular, which starts in the home directory.
    #[serde(default)]
    pub(crate) root: Option<String>,
    #[serde(default)]
    pub(crate) path: String,
    /// Or a project, by id: the folder its agents wrote from, which the store
    /// holds. The page names the project, never the path.
    #[serde(default)]
    pub(crate) project: Option<i64>,
    #[serde(default)]
    pub(crate) name: Option<String>,
}

#[derive(Deserialize)]
pub(crate) struct LayoutBody {
    pub(crate) col: f64,
    pub(crate) row: f64,
    /// The slot in full view, 0 for the grid; left out keeps what is there.
    #[serde(default)]
    pub(crate) full: Option<i64>,
    /// 1.57: the tab the page shows, whose layout this is; 0 for none.
    #[serde(default)]
    pub(crate) grp: i64,
    /// And the panel with the keys in it, for a switch back to come to.
    #[serde(default)]
    pub(crate) focused: Option<String>,
}

#[derive(Deserialize)]
pub(crate) struct MoveBody {
    pub(crate) from: i64,
    pub(crate) to: i64,
    /// 1.57: the tab both slots are in; 0 for a desk with no tabs.
    #[serde(default)]
    pub(crate) grp: i64,
}

#[derive(Deserialize)]
pub(crate) struct NewPaneBody {
    /// What to re-run when the reader asks for it. Nothing here means a shell,
    /// and nothing here starts anything: Phase 3 spawns, this phase records.
    #[serde(default)]
    pub(crate) cmd: Option<String>,
    /// Wait for the reader's Start on every load (`desk::Pane::held`): a new
    /// project desk's first panel, made by the window behind `refuse_desk`.
    #[serde(default)]
    pub(crate) held: bool,
    /// 1.49: open it in the back (`desk::BACK`): "New panel in the back…",
    /// a dev server that is its own command.
    #[serde(default)]
    pub(crate) back: bool,
    /// 1.57: the tab to open it in; 0 the one the desk reopens on.
    #[serde(default)]
    pub(crate) grp: i64,
}

#[derive(Deserialize)]
pub(crate) struct BackBody {
    pub(crate) back: bool,
}

/// The 409 for a side with no free slot, saying which side.
fn side_full(back: bool) -> Response {
    let error = if back {
        format!("the back holds {}", crate::desk::BACK)
    } else {
        format!("this desk holds {}", crate::desk::GRID)
    };
    (
        StatusCode::CONFLICT,
        Json(json!({ "error": error, "full": if back { "back" } else { "desk" } })),
    )
        .into_response()
}

/// Every desk, with its panes, and how many panes are open across them.
pub(crate) async fn desks(
    State(app): S,
    headers: HeaderMap,
    Query(q): Query<std::collections::HashMap<String, String>>,
) -> Response {
    if let Some(no) = refuse_desk(&app, &headers, &q) {
        return no;
    }
    match (app.store.desks(), app.store.panes_open()) {
        (Ok(desks), Ok(panes)) => Json(json!({
            "desks": with_status(&app, &desks),
            "orgs": super::api_orgs::listed(&app), // 1.77: each with its desks
            // Each desk's views, by id: Folder, and a board per design/*/ (1.58).
            "views": super::api_board::views_by_desk(&desks),
            // And their names (1.62): the menu and switcher say a board's
            // title, not its folder.
            "boards": super::api_board::boards_by_desk(&desks),
            // And the ones the reader removed (1.68), to bring back.
            "removed_boards": super::api_board::removed_by_desk(&desks),
            // So a pane's header can say `~/snyvi` rather than the whole path.
            "home": dirs::home_dir(),
            "panes": panes,
            // The grid's cap; the back's is beside it, its slots after.
            "per_desk": crate::desk::GRID,
            "in_back": crate::desk::BACK,
            // The Claude accounts, for the keys sheet, a panel's head and
            // its limit strip: names and dates, no token, which no answer
            // carries. What each has left and whether its sign-in still
            // works are by id, `0` being your login.
            "accounts": super::api_accounts::listed(&app),
            "quotas": app.usage.quotas(),
            "broken": app.usage.broken(),
        }))
        .into_response(),
        (Err(e), _) | (_, Err(e)) => err(e),
    }
}

/// The desks, each pane carrying what its runtime says about it: running or
/// not, blocked or not, and the rest of what the rail draws.
pub(crate) fn with_status(app: &App, desks: &[crate::desk::Desk]) -> serde_json::Value {
    let mut v = serde_json::to_value(desks).unwrap_or_default();
    let on_you = on_you_by_desk(app);
    for d in v.as_array_mut().into_iter().flatten() {
        // 1.64 (C6): the cards fresh on the reader here, a card of several
        // questions once, for the sidebar's row: a desk's own On you said
        // only in its own rail, or a tooltip, was a desk no one went to.
        if let Some(n) = on_you
            .get(&d["id"].as_i64().unwrap_or(0))
            .filter(|n| **n > 0)
        {
            d["on_you"] = json!(n);
        }
        // 1.58: how many conversations are on offer here, for the head's
        // Resume (`restore_run`). Only when there are any.
        let offers = super::restore_run::offers_on(app, d["id"].as_i64().unwrap_or(0));
        if offers > 0 {
            d["offers"] = json!(offers);
        }
        for p in d["panes"].as_array_mut().into_iter().flatten() {
            let id = p["id"].as_str().unwrap_or_default().to_string();
            p["status"] = serde_json::to_value(app.panes.status(&id)).unwrap_or_default();
        }
    }
    v
}

/// Fresh cards waiting on the reader, by desk: not Claude's own dialog,
/// not gone quiet or old, a card of questions counted once.
fn on_you_by_desk(app: &App) -> std::collections::HashMap<i64, usize> {
    let waiting = app
        .store
        .clocked(|c, now| crate::thread::waiting(c, now))
        .unwrap_or_default();
    let mut seen = std::collections::HashSet::new();
    let mut n = std::collections::HashMap::new();
    for t in waiting.iter().filter(|t| !t.stale && t.via != "dialog") {
        if seen.insert(if t.ask_group != 0 { t.ask_group } else { t.id }) {
            *n.entry(t.desk_id).or_insert(0) += 1;
        }
    }
    n
}

/// A new desk, on a folder, on a project's folder, or on none.
///
/// The folder arrives as a root id and a relative path rather than as an
/// absolute one, so it goes through `resolve` -- the same guard Open in file
/// manager and every byte `browse_file` reads go through, which is what keeps
/// a path from the page inside the root it names. A project arrives as its id,
/// and its folder is the one the store recorded, as Open in file manager's is.
pub(crate) async fn create_desk(
    State(app): S,
    headers: HeaderMap,
    Query(q): Query<std::collections::HashMap<String, String>>,
    Json(b): Json<NewDeskBody>,
) -> Response {
    if let Some(no) = refuse_desk(&app, &headers, &q) {
        return no;
    }
    // No folder is the home directory, which the daemon names and the page
    // does not: nothing from the page reaches the filesystem on this path.
    let (dir, fallback) = match &b.root {
        Some(root) => match app.browse.resolve(root, &b.path) {
            Ok(dir) => (dir, None),
            Err(_) => {
                return (
                    StatusCode::BAD_REQUEST,
                    Json(json!({ "error": "no such folder" })),
                )
                    .into_response()
            }
        },
        None if b.project.is_some() => match b.project.and_then(|id| app.store.project_root(id)) {
            Some(root) => (std::path::PathBuf::from(root), None),
            None => {
                return (
                    StatusCode::BAD_REQUEST,
                    Json(json!({ "error": "no such project" })),
                )
                    .into_response()
            }
        },
        None => match dirs::home_dir() {
            Some(home) => (home, Some("desk")),
            None => {
                return (
                    StatusCode::BAD_REQUEST,
                    Json(json!({ "error": "there is no home directory to start in" })),
                )
                    .into_response()
            }
        },
    };
    if !dir.is_dir() {
        return (
            StatusCode::BAD_REQUEST,
            Json(json!({ "error": "a desk is rooted at a folder" })),
        )
            .into_response();
    }
    // A desk on the home directory would otherwise be named after the user.
    let name = b
        .name
        .as_deref()
        .and_then(clean_name)
        .or(fallback.map(String::from));
    match app
        .store
        .create_desk(&dir.to_string_lossy(), name.as_deref())
    {
        Ok(desk) => {
            desks_moved(&app);
            (StatusCode::CREATED, Json(json!({ "desk": desk }))).into_response()
        }
        Err(e) => err(e),
    }
}

/// The documents the panes on a desk have sent, for the rail's Documents
/// list. Forty is more than a rail shows without scrolling and fewer than a
/// long day of a file being watched produces; the library has the rest.
pub(crate) async fn desk_docs(
    State(app): S,
    headers: HeaderMap,
    Path(id): Path<i64>,
    Query(q): Query<std::collections::HashMap<String, String>>,
) -> Response {
    if let Some(no) = refuse_desk(&app, &headers, &q) {
        return no;
    }
    let removed = app.store.desk_docs(id, 40, true).unwrap_or_default();
    match app.store.desk_docs(id, 40, false) {
        Ok(docs) => Json(json!({ "docs": docs, "removed": removed })).into_response(),
        Err(e) => err(e),
    }
}

/// The reader takes a document off this desk's list, from its ✕. The
/// document stays in the library, the Inbox and search: this is the desk's
/// list, and nothing is deleted. The other windows hear it (`deskdocs`).
pub(crate) async fn remove_desk_doc(
    State(app): S,
    headers: HeaderMap,
    Path((id, doc)): Path<(i64, String)>,
    Query(q): Query<std::collections::HashMap<String, String>>,
) -> Response {
    if let Some(no) = refuse_desk(&app, &headers, &q) {
        return no;
    }
    desk_doc_off(&app, id, &doc, true)
}

/// The reader's ✕ on a card above the rail's foot (`hide`), or its Undo
/// (`show`): the pane keeps the id on its `closed` list for the session,
/// and the page hears it on the pane's own socket (1.43). Only a pane on
/// this desk, and only an id a card could have.
pub(crate) async fn desk_card_act(
    State(app): S,
    headers: HeaderMap,
    Path((id, pane, card, act)): Path<(i64, String, String, String)>,
    Query(q): Query<std::collections::HashMap<String, String>>,
) -> Response {
    if let Some(no) = refuse_desk(&app, &headers, &q) {
        return no;
    }
    let shut = match act.as_str() {
        "hide" => true,
        "show" => false,
        _ => return StatusCode::NOT_FOUND.into_response(),
    };
    let ok = (1..=40).contains(&card.len())
        && card
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_');
    if !ok || !crate::pane::valid_id(&pane) {
        return StatusCode::BAD_REQUEST.into_response();
    }
    match app.store.pane(&pane) {
        Ok(Some(p)) if p.desk_id == id => {}
        Ok(_) => return StatusCode::NOT_FOUND.into_response(),
        Err(e) => return err(e),
    }
    match app.panes.close_card(&pane, &card, shut) {
        Some(changed) => Json(json!({ "ok": true, "changed": changed })).into_response(),
        None => StatusCode::NOT_FOUND.into_response(),
    }
}

/// Undo, or Show's way back: the document is on the desk's list again.
pub(crate) async fn restore_desk_doc(
    State(app): S,
    headers: HeaderMap,
    Path((id, doc)): Path<(i64, String)>,
    Query(q): Query<std::collections::HashMap<String, String>>,
) -> Response {
    if let Some(no) = refuse_desk(&app, &headers, &q) {
        return no;
    }
    desk_doc_off(&app, id, &doc, false)
}

pub(crate) fn desk_doc_off(app: &App, id: i64, doc: &str, off: bool) -> Response {
    match app.store.set_desk_doc_off(id, doc, off) {
        Ok(true) => {
            emit(app, "deskdocs", json!({ "desk": id }));
            Json(json!({ "ok": true })).into_response()
        }
        Ok(false) => StatusCode::NOT_FOUND.into_response(),
        Err(e) => err(e),
    }
}

/// A desk's own list, which is the reader's and not an agent's: `/api/notes`
/// is an agent's asides, and the two never meet. Behind the same gate as the rest
/// of a desk, so what someone wrote on theirs is as unreachable from a tab as
/// their panes are.
///
/// Every write below tells the other windows (`desknotes`), as an agent's tick
/// does: Home counts every desk's list, and a second window on the same desk
/// was showing a list that another had changed. A write is a line committed --
/// Enter, a tick, a ✕ -- never a keystroke, so it is not an event per key.
pub(crate) async fn desk_notes(
    State(app): S,
    headers: HeaderMap,
    Path(id): Path<i64>,
    Query(q): Query<std::collections::HashMap<String, String>>,
) -> Response {
    if let Some(no) = refuse_desk(&app, &headers, &q) {
        return no;
    }
    match app.store.desk_notes(id) {
        Ok(mut notes) => {
            settle_stages(&app, &mut notes);
            // Who a line was promised to, and whether it was kept (1.48).
            let promised = app
                .store
                .clocked(|c, _| crate::promise::promised(c, id))
                .unwrap_or_default();
            let promised: Vec<_> = promised
                .into_iter()
                .map(|(n, to, kept)| json!({ "note": n, "to": to, "kept": kept }))
                .collect();
            // 1.58: the checks held on each line, the page's alone: the
            // agent's read (`pane_notes`) has only their count.
            let checks = app
                .store
                .clocked(|c, _| crate::desk::checks::for_desk(c, id))
                .unwrap_or_default();
            Json(json!({ "notes": notes, "promised": promised, "checks": checks })).into_response()
        }
        Err(e) => err(e),
    }
}

/// A line said to be `working` is only still being worked on while the
/// conversation that said so is going, in the pane it was said from: a
/// session that ended, a panel closed, a daemon restarted, and the line is
/// back at the stage before (`desk::settle_stage`). While it holds, the line
/// carries the panel's name as the reader sees it. Read, never written: the
/// stage in the store is what the agent said, and this is what is true now.
pub(crate) fn settle_stages(app: &App, notes: &mut [crate::desk::DeskNote]) {
    for n in notes.iter_mut().filter(|n| n.stage == "working") {
        let s = app.panes.status(&n.stage_pane);
        let pane = if s.running && !s.agent.is_empty() {
            app.store.pane(&n.stage_pane).ok().flatten()
        } else {
            None
        };
        let pane = pane.filter(|p| p.pane.agent_session == n.stage_session);
        if let Some(p) = &pane {
            n.stage_panel = if p.pane.name.is_empty() {
                format!("panel {}", p.pane.slot)
            } else {
                p.pane.name.clone()
            };
        }
        crate::desk::settle_stage(n, pane.is_some());
    }
}

pub(crate) async fn add_desk_note(
    State(app): S,
    headers: HeaderMap,
    Path(id): Path<i64>,
    Query(q): Query<std::collections::HashMap<String, String>>,
    Json(b): Json<NoteTextBody>,
) -> Response {
    if let Some(no) = refuse_desk(&app, &headers, &q) {
        return no;
    }
    match app.store.add_desk_note(id, &b.text) {
        // One refusal for three states -- no such desk, an empty line, a full
        // list -- because the page has just been told the count and can say
        // which it is; the daemon repeating it would be two sources for one
        // sentence.
        Ok(Some(note)) => {
            notes_moved(&app, id);
            (StatusCode::CREATED, Json(json!({ "note": note }))).into_response()
        }
        Ok(None) => (
            StatusCode::CONFLICT,
            Json(json!({ "error": format!("a desk keeps {} notes", crate::desk::NOTES_PER_DESK) })),
        )
            .into_response(),
        Err(e) => err(e),
    }
}

/// Rewrite a line, tick it off, or both. An emptied line is taken off the list
/// rather than kept as a blank row, which is what `desk::set_note` does with it.
pub(crate) async fn set_desk_note(
    State(app): S,
    headers: HeaderMap,
    Path((id, note)): Path<(i64, i64)>,
    Query(q): Query<std::collections::HashMap<String, String>>,
    Json(b): Json<NoteEditBody>,
) -> Response {
    if let Some(no) = refuse_desk(&app, &headers, &q) {
        return no;
    }
    if let Some(words) = b.due.as_deref() {
        return set_due(&app, id, note, words);
    }
    if let Some(doc) = b.doc.as_deref() {
        let doc = doc.trim().to_ascii_lowercase();
        return match app
            .store
            .clocked(|c, _| crate::desk::set_note_doc(c, id, note, &doc))
        {
            Ok(true) => {
                notes_moved(&app, id);
                Json(json!({ "ok": true })).into_response()
            }
            Ok(false) => StatusCode::NOT_FOUND.into_response(),
            Err(e) => err(e),
        };
    }
    match app.store.set_desk_note(id, note, b.text.as_deref(), b.done) {
        Ok(true) => {
            notes_moved(&app, id);
            Json(json!({ "ok": true })).into_response()
        }
        Ok(false) => StatusCode::NOT_FOUND.into_response(),
        Err(e) => err(e),
    }
}

/// A line's date from the chip's menu: words the daemon reads
/// (`crate::due::parse`), or empty to clear. A date it cannot read is said
/// back, so the menu's "pick a time" can say why.
fn set_due(app: &App, desk: i64, note: i64, words: &str) -> Response {
    let words = words.trim();
    let r = app.store.clocked(|c, now| {
        let at = if words.is_empty() {
            0
        } else {
            match crate::due::parse(words, now) {
                Some(at) => at,
                None => return Ok(None),
            }
        };
        Ok(Some((crate::due::set(c, desk, note, at, now)?, at)))
    });
    match r {
        Ok(Some((true, at))) => {
            notes_moved(app, desk);
            Json(json!({ "ok": true, "due_at": at })).into_response()
        }
        Ok(Some((false, _))) => StatusCode::NOT_FOUND.into_response(),
        Ok(None) => (
            StatusCode::BAD_REQUEST,
            Json(json!({ "error": format!("\"{words}\" is not a time snyvi reads: try fri 10, tomorrow, in 3 days, 28 oct") })),
        )
            .into_response(),
        Err(e) => err(e),
    }
}

#[derive(Deserialize, Default)]
pub(crate) struct CheckBody {
    /// It works, or it is still broken.
    #[serde(default)]
    pub(crate) works: bool,
    /// What is still wrong, in the reader's words: the line's reply.
    #[serde(default)]
    pub(crate) say: String,
}

/// The reader's check of a line whose work is out (`desk::check_note`):
/// Works ticks it, theirs; Still broken reopens it with what they said, for
/// the next agent's brief. The page's, under the capability, as every write
/// on the list is.
pub(crate) async fn check_desk_note(
    State(app): S,
    headers: HeaderMap,
    Path((id, note)): Path<(i64, i64)>,
    Query(q): Query<std::collections::HashMap<String, String>>,
    Json(b): Json<CheckBody>,
) -> Response {
    if let Some(no) = refuse_desk(&app, &headers, &q) {
        return no;
    }
    match app.store.clocked(|c, now| {
        let ok = crate::desk::check_note(c, id, note, b.works, &b.say, now)?;
        // A second reopen in a week suggests a rule (1.48, `crate::week`).
        if ok && !b.works {
            crate::week::reopen_rule(c, id, now)?;
            // Held checks run fresh at the next check-it (1.58).
            crate::desk::checks::clear_results(c, id, note)?;
        }
        Ok(ok)
    }) {
        Ok(true) => {
            notes_moved(&app, id);
            Json(json!({ "ok": true })).into_response()
        }
        Ok(false) => StatusCode::NOT_FOUND.into_response(),
        Err(e) => err(e),
    }
}

/// Take a line off the list. The row is kept and `restore` puts it back: this
/// path deletes nothing, which is why it does not ask twice the way closing a
/// desk does.
pub(crate) async fn remove_desk_note(
    State(app): S,
    headers: HeaderMap,
    Path((id, note)): Path<(i64, i64)>,
    Query(q): Query<std::collections::HashMap<String, String>>,
) -> Response {
    if let Some(no) = refuse_desk(&app, &headers, &q) {
        return no;
    }
    match app.store.remove_desk_note(id, note) {
        Ok(true) => {
            notes_moved(&app, id);
            Json(json!({ "ok": true })).into_response()
        }
        Ok(false) => StatusCode::NOT_FOUND.into_response(),
        Err(e) => err(e),
    }
}

pub(crate) async fn restore_desk_note(
    State(app): S,
    headers: HeaderMap,
    Path((id, note)): Path<(i64, i64)>,
    Query(q): Query<std::collections::HashMap<String, String>>,
) -> Response {
    if let Some(no) = refuse_desk(&app, &headers, &q) {
        return no;
    }
    match app.store.restore_desk_note(id, note) {
        Ok(true) => {
            notes_moved(&app, id);
            Json(json!({ "ok": true })).into_response()
        }
        Ok(false) => StatusCode::NOT_FOUND.into_response(),
        Err(e) => err(e),
    }
}

/// The reader's ✕ on one of the desk's links (`crate::links`), and its
/// Undo: `hide` true takes it out of the rail's foot, false brings it back.
/// The link stays in the desk's row either way.
pub(crate) async fn hide_desk_link(
    State(app): S,
    headers: HeaderMap,
    Path((id, link, to)): Path<(i64, i64, String)>,
    Query(q): Query<std::collections::HashMap<String, String>>,
) -> Response {
    if let Some(no) = refuse_desk(&app, &headers, &q) {
        return no;
    }
    let hidden = match to.as_str() {
        "hide" => true,
        "show" => false,
        _ => return StatusCode::NOT_FOUND.into_response(),
    };
    match app.store.hide_desk_link(id, link, hidden) {
        Ok(true) => {
            desks_moved(&app);
            Json(json!({ "ok": true })).into_response()
        }
        Ok(false) => StatusCode::NOT_FOUND.into_response(),
        Err(e) => err(e),
    }
}

/// Keep an agent's suggestion: it is an ordinary line of the reader's from
/// here. Its ✕ is `remove_desk_note`, as any row's.
pub(crate) async fn keep_desk_note(
    State(app): S,
    headers: HeaderMap,
    Path((id, note)): Path<(i64, i64)>,
    Query(q): Query<std::collections::HashMap<String, String>>,
) -> Response {
    if let Some(no) = refuse_desk(&app, &headers, &q) {
        return no;
    }
    // Keep all: the set the suggestion came in (`crate::launch`).
    if q.get("all").is_some_and(|v| v == "1") {
        return match app
            .store
            .clocked(|c, _| crate::launch::keep_set(c, id, note))
        {
            Ok(0) => StatusCode::NOT_FOUND.into_response(),
            Ok(n) => {
                notes_moved(&app, id);
                Json(json!({ "ok": true, "kept": n })).into_response()
            }
            Err(e) => err(e),
        };
    }
    match app.store.keep_desk_note(id, note) {
        Ok(true) => {
            notes_moved(&app, id);
            Json(json!({ "ok": true })).into_response()
        }
        Ok(false) => StatusCode::NOT_FOUND.into_response(),
        Err(e) => err(e),
    }
}

/// A desk's list changed: every window that shows it -- its rail, Home --
/// asks for it again. The desk's id and nothing of what is on it, for the
/// reason `desks_moved` gives: the stream reaches tabs too.
/// How big a picture on a line may be: a screenshot of a whole screen, with room.
pub(crate) const NOTE_IMAGE_BYTES: usize = 8 * 1024 * 1024;

/// A picture pasted or dropped on a line: kept in `note_images/`, named by
/// its content so the same picture twice is one file, and put at the end of
/// the line's pictures. The answer is the line's pictures now.
pub(crate) async fn add_note_image(
    State(app): S,
    headers: HeaderMap,
    Path((id, note)): Path<(i64, i64)>,
    Query(q): Query<std::collections::HashMap<String, String>>,
    body: axum::body::Bytes,
) -> Response {
    if let Some(no) = refuse_desk(&app, &headers, &q) {
        return no;
    }
    let ext = match headers
        .get(header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .unwrap_or_default()
    {
        "image/png" => "png",
        "image/jpeg" => "jpg",
        "image/gif" => "gif",
        "image/webp" => "webp",
        _ => {
            return (
                StatusCode::UNSUPPORTED_MEDIA_TYPE,
                Json(json!({ "error": "an image, as png, jpeg, gif or webp" })),
            )
                .into_response()
        }
    };
    if body.is_empty() {
        return (
            StatusCode::BAD_REQUEST,
            Json(json!({ "error": "an empty image" })),
        )
            .into_response();
    }
    let dir = app.paths.data_dir.join(crate::desk::NOTE_IMAGES);
    let name = format!("{}.{ext}", &blake3::hash(&body).to_hex()[..16]);
    let file = dir.join(&name);
    if !file.exists() {
        if let Err(e) = std::fs::create_dir_all(&dir).and_then(|_| std::fs::write(&file, &body)) {
            return err(anyhow::anyhow!("keeping the picture: {e}"));
        }
    }
    match app.store.add_note_image(id, note, &name) {
        Ok(Some(images)) => {
            notes_moved(&app, id);
            Json(json!({ "name": name, "images": images })).into_response()
        }
        Ok(None) => (
            StatusCode::CONFLICT,
            Json(json!({ "error": format!("a line holds {} pictures", crate::desk::IMAGES_PER_NOTE) })),
        )
            .into_response(),
        Err(e) => err(e),
    }
}

#[derive(Deserialize)]
pub(crate) struct NoteImagesBody {
    pub(crate) images: Vec<String>,
}

/// A line's pictures, set whole: one taken off, or Undo putting the list back.
/// The files stay; only the line's list changes.
pub(crate) async fn set_note_images(
    State(app): S,
    headers: HeaderMap,
    Path((id, note)): Path<(i64, i64)>,
    Query(q): Query<std::collections::HashMap<String, String>>,
    Json(b): Json<NoteImagesBody>,
) -> Response {
    if let Some(no) = refuse_desk(&app, &headers, &q) {
        return no;
    }
    match app.store.set_note_images(id, note, &b.images) {
        Ok(true) => {
            notes_moved(&app, id);
            Json(json!({ "ok": true })).into_response()
        }
        Ok(false) => StatusCode::NOT_FOUND.into_response(),
        Err(e) => err(e),
    }
}

/// A picture on a line, for the page to draw. Behind the gate like the rest
/// of a desk: the page fetches it with the capability and shows the bytes.
pub(crate) async fn note_image(
    State(app): S,
    headers: HeaderMap,
    Path((_id, name)): Path<(i64, String)>,
    Query(q): Query<std::collections::HashMap<String, String>>,
) -> Response {
    if let Some(no) = refuse_desk(&app, &headers, &q) {
        return no;
    }
    if !crate::desk::image_name_ok(&name) {
        return StatusCode::NOT_FOUND.into_response();
    }
    let kind = match name.rsplit('.').next() {
        Some("png") => "image/png",
        Some("jpg") => "image/jpeg",
        Some("gif") => "image/gif",
        _ => "image/webp",
    };
    match std::fs::read(
        app.paths
            .data_dir
            .join(crate::desk::NOTE_IMAGES)
            .join(&name),
    ) {
        Ok(bytes) => (
            [
                (header::CONTENT_TYPE, kind),
                (
                    header::CACHE_CONTROL,
                    "private, max-age=31536000, immutable",
                ),
            ],
            bytes,
        )
            .into_response(),
        Err(_) => StatusCode::NOT_FOUND.into_response(),
    }
}

pub(crate) fn notes_moved(app: &App, desk: i64) {
    emit(app, "desknotes", json!({ "desk": desk }));
}

/// The reader writes, rewrites or clears where the work on a desk was left,
/// in the desk's head. The answer carries the one it replaced, `was`, which
/// the page's Undo sends back as it came -- its time and its author with it.
pub(crate) async fn desk_left_off(
    State(app): S,
    headers: HeaderMap,
    Path(id): Path<i64>,
    Query(q): Query<std::collections::HashMap<String, String>>,
    Json(b): Json<LeftOffBody>,
) -> Response {
    if let Some(no) = refuse_desk(&app, &headers, &q) {
        return no;
    }
    // On you's row (1.54, `crate::onyou`): Go ahead on a routine's line
    // resumes its session inside its Waits, and approves the line so the
    // row goes; on a session's it is Approve. Tomorrow and Next week take
    // the row off until then; Not this takes it off with the reader's word.
    if b.go {
        return left_off_go(&app, id).await;
    }
    let answered = match (b.later.as_deref(), b.not.as_deref(), b.not_undo) {
        (Some(when), _, _) => Some(app.store.clocked(|c, now| {
            let until = later_until(when, now);
            crate::onyou::later_left_off(c, id, until)
        })),
        (None, Some(word), _) => Some(
            app.store
                .clocked(|c, _| crate::onyou::not_left_off(c, id, Some(word))),
        ),
        (None, None, true) => Some(
            app.store
                .clocked(|c, _| crate::onyou::not_left_off(c, id, None)),
        ),
        _ => None,
    };
    // Home's Approve and *On me* change the sentence's standing, not the
    // sentence (`crate::waiting`).
    let standing = answered.or_else(|| match (b.approve, b.mark.as_deref()) {
        (Some(yes), _) => Some(
            app.store
                .clocked(|c, now| crate::waiting::approve_left_off(c, id, !yes, now)),
        ),
        (None, Some(needs)) => Some(
            app.store
                .clocked(|c, _| crate::waiting::set_needs(c, id, needs)),
        ),
        (None, None) => None,
    });
    if let Some(r) = standing {
        return match r {
            Ok(true) => {
                desks_moved(&app);
                Json(json!({ "ok": true })).into_response()
            }
            Ok(false) => StatusCode::NOT_FOUND.into_response(),
            Err(e) => err(e),
        };
    }
    match app.store.set_left_off(id, &b.left) {
        Ok(Some(was)) => {
            desks_moved(&app);
            Json(json!({ "ok": true, "was": was })).into_response()
        }
        Ok(None) => StatusCode::NOT_FOUND.into_response(),
        Err(e) => err(e),
    }
}

/// The desk head's sentence, or Home's word on it: `approve` (false takes
/// an Approve back) or `mark` (whose the next step is) leave the sentence
/// as it is.
#[derive(Deserialize)]
pub(crate) struct LeftOffBody {
    #[serde(flatten)]
    pub(crate) left: crate::desk::LeftOff,
    #[serde(default)]
    pub(crate) approve: Option<bool>,
    #[serde(default)]
    pub(crate) mark: Option<String>,
    /// On you's ✕ (1.54): `tomorrow`, `next week`, or empty to bring it
    /// back; `not` with the reader's word, `not_undo` to take it back.
    #[serde(default)]
    pub(crate) later: Option<String>,
    #[serde(default)]
    pub(crate) not: Option<String>,
    #[serde(default)]
    pub(crate) not_undo: bool,
    /// On you's Go ahead.
    #[serde(default)]
    pub(crate) go: bool,
}

/// Tomorrow and Next week, as On you's ✕ says them, at the reader's
/// nine in the morning; anything else is now, which brings the row back.
pub(crate) fn later_until(when: &str, now: i64) -> i64 {
    let words = match when {
        "tomorrow" => "tomorrow 9",
        "next week" => "mon 9",
        _ => return 0,
    };
    crate::due::parse(words, now).unwrap_or(now + 86_400)
}

/// Go ahead on a desk's left-off: a routine's resumes its own session with
/// the line (`routine_run::go_ahead`); a session's is Approve, which its
/// panel hears at its next prompt. Either way the line is approved, so the
/// row goes. A routine that cannot start says why, and the row stays.
async fn left_off_go(app: &std::sync::Arc<App>, id: i64) -> Response {
    let found = app.store.clocked(|c, _| {
        let Some(desk) = crate::desk::get(c, id)? else {
            return Ok(None);
        };
        let Some(left) = desk.left_off else {
            return Ok(None);
        };
        let routine = match left.pane.as_str() {
            "" => None,
            pane => crate::routine::of_pane(c, pane)?.map(|r| r.id),
        };
        Ok(Some((left.text, routine)))
    });
    let (line, routine) = match found {
        Ok(Some(f)) => f,
        Ok(None) => return StatusCode::NOT_FOUND.into_response(),
        Err(e) => return err(e),
    };
    if let Some(rid) = routine {
        if let Err(why) = super::routine_run::go_ahead(app, rid, &line).await {
            return Json(json!({ "ok": false, "why": why })).into_response();
        }
    }
    match app
        .store
        .clocked(|c, now| crate::waiting::approve_left_off(c, id, false, now))
    {
        Ok(true) => {
            desks_moved(app);
            Json(json!({ "ok": true, "resumed": routine.is_some() })).into_response()
        }
        Ok(false) => StatusCode::NOT_FOUND.into_response(),
        Err(e) => err(e),
    }
}

#[derive(Deserialize, Default)]
pub(crate) struct ApproveBody {
    #[serde(default)]
    pub(crate) undo: bool,
}

/// Approve on a plan's head (`crate::waiting::approve_plan`): every open
/// line on the desk whose plan the document is. The daemon types the
/// go-ahead into the panel that planned it when that Claude is at its prompt
/// (1.67, `press::approved`), wherever the press was; otherwise its panel
/// hears it at its next prompt, or on the reader's Start on the line (#223).
pub(crate) async fn approve_plan(
    State(app): S,
    headers: HeaderMap,
    Path((id, doc)): Path<(i64, String)>,
    Query(q): Query<std::collections::HashMap<String, String>>,
    Json(b): Json<ApproveBody>,
) -> Response {
    if let Some(no) = refuse_desk(&app, &headers, &q) {
        return no;
    }
    if !crate::desk::doc_ok(&doc) {
        return StatusCode::NOT_FOUND.into_response();
    }
    let doc = doc.to_ascii_lowercase();
    match app
        .store
        .clocked(|c, now| crate::waiting::approve_plan(c, id, &doc, b.undo, now))
    {
        Ok(notes) if notes.is_empty() => StatusCode::NOT_FOUND.into_response(),
        Ok(notes) => {
            // The list moved; and the go-ahead is typed here, wherever the
            // press was -- the plan's own page, Home, the corner (#242, 1.67).
            // `sent` says whether it was, for the row the press was on.
            notes_moved(&app, id);
            let sent = (!b.undo)
                .then(|| super::press::approved(&app, id, &doc))
                .flatten()
                .unwrap_or_else(|| json!({}));
            Json(json!({ "ok": true, "notes": notes, "sent": sent["sent"], "why": sent["why"] }))
                .into_response()
        }
        Err(e) => err(e),
    }
}

/// A desk's keys by name: its own and the every-desk ones, with when a panel
/// last started with each. No value is ever in this answer.
pub(crate) async fn desk_keys(
    State(app): S,
    headers: HeaderMap,
    Path(id): Path<i64>,
    Query(q): Query<std::collections::HashMap<String, String>>,
) -> Response {
    if let Some(no) = refuse_desk(&app, &headers, &q) {
        return no;
    }
    match app.store.desk_keys(id) {
        Ok(keys) => Json(json!({ "keys": keys })).into_response(),
        Err(e) => err(e),
    }
}

#[derive(Deserialize)]
pub(crate) struct KeyBody {
    pub(crate) name: String,
    pub(crate) value: String,
    #[serde(default)]
    pub(crate) provider: String,
    /// For every desk rather than this one.
    #[serde(default)]
    pub(crate) every: bool,
}

#[derive(Deserialize, Default)]
pub(crate) struct KeyWhere {
    #[serde(default)]
    pub(crate) every: bool,
}

/// Keep a key for a desk, or for every desk: the value to the keychain (or
/// the 0600 file when no keychain answers), the name to the store. The value
/// is in no log, no event and no response; `kept` says where it went.
pub(crate) async fn add_desk_key(
    State(app): S,
    headers: HeaderMap,
    Path(id): Path<i64>,
    Query(q): Query<std::collections::HashMap<String, String>>,
    Json(b): Json<KeyBody>,
) -> Response {
    if let Some(no) = refuse_desk(&app, &headers, &q) {
        return no;
    }
    let name = b.name.trim().to_string();
    if let Err(why) = crate::secrets::valid_name(&name) {
        return (
            StatusCode::UNPROCESSABLE_ENTITY,
            Json(json!({ "error": why })),
        )
            .into_response();
    }
    let value = b.value.trim().to_string();
    if value.is_empty() || value.len() > 4096 {
        return (
            StatusCode::UNPROCESSABLE_ENTITY,
            Json(json!({ "error": "a key is one line, up to 4 KB" })),
        )
            .into_response();
    }
    if !matches!(app.store.desk(id), Ok(Some(_))) {
        return StatusCode::NOT_FOUND.into_response();
    }
    let desk_id = if b.every { crate::desk::EVERY_DESK } else { id };
    let Ok(owner) = key_home(&app, id, b.every, None) else {
        return StatusCode::NOT_FOUND.into_response();
    };
    let secrets = app.secrets.clone();
    let (n, v) = (name.clone(), value);
    let kept = match tokio::task::spawn_blocking(move || secrets.keep(owner, &n, &v)).await {
        Ok(Ok(kept)) => kept,
        Ok(Err(e)) => return err(e),
        Err(e) => return err(anyhow::anyhow!("keeping the key: {e}")),
    };
    if let Err(e) = app.store.add_desk_key(owner, &name, b.provider.trim()) {
        return err(e);
    }
    // A key an agent handed over by name is in now: its turn is settled,
    // and the agent hears it at its next prompt (audit e0a854b732, B5).
    if let Ok(n) = app
        .store
        .clocked(|c, now| crate::thread::settle_key(c, desk_id, &name, now))
    {
        if n > 0 {
            notes_moved(&app, id);
        }
    }
    desks_moved(&app);
    Json(json!({ "ok": true, "kept": kept })).into_response()
}

/// Take a key off a desk (or off every desk): the name from the store, the
/// value from wherever it was kept. The window held the row for its Undo
/// before asking, so this is the end of it.
pub(crate) async fn remove_desk_key(
    State(app): S,
    headers: HeaderMap,
    Path((id, name)): Path<(i64, String)>,
    Query(q): Query<std::collections::HashMap<String, String>>,
    Json(b): Json<KeyWhere>,
) -> Response {
    if let Some(no) = refuse_desk(&app, &headers, &q) {
        return no;
    }
    let Ok(desk_id) = key_home(&app, id, b.every, Some(&name)) else {
        return StatusCode::NOT_FOUND.into_response();
    };
    match app.store.remove_desk_key(desk_id, &name) {
        Ok(true) => {
            let secrets = app.secrets.clone();
            let n = name.clone();
            let _ = tokio::task::spawn_blocking(move || secrets.forget(desk_id, &n)).await;
            desks_moved(&app);
            Json(json!({ "ok": true })).into_response()
        }
        Ok(false) => StatusCode::NOT_FOUND.into_response(),
        Err(e) => err(e),
    }
}

/// Whether a Claude starting in a panel is handed the desk brief: on unless
/// the reader turned it off in About. A file, not a row: the hook's route
/// reads it on every session start, and it is the daemon's own setting.
pub(crate) fn brief_on(app: &App) -> bool {
    !off_flag(app, "brief").exists()
}

/// Whether an agent's aside is taken: on unless the reader turned asides off
/// in About. A file, like the brief's, read on every aside.
pub(crate) fn asides_on(app: &App) -> bool {
    !off_flag(app, "asides").exists()
}

/// The file that says one of About's switches is off: `brief-off`, `asides-off`.
fn off_flag(app: &App, name: &str) -> std::path::PathBuf {
    app.paths.config_dir.join(format!("{name}-off"))
}

fn set_switch(app: &App, name: &str, on: bool) -> std::io::Result<()> {
    let flag = off_flag(app, name);
    if on {
        match std::fs::remove_file(&flag) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e),
            _ => Ok(()),
        }
    } else {
        std::fs::create_dir_all(&app.paths.config_dir).and_then(|_| std::fs::write(&flag, b""))
    }
}

#[derive(Deserialize)]
pub(crate) struct SwitchBody {
    pub(crate) on: bool,
}

/// One of About's switches, read or set by the window: `GET` says whether it
/// is on, `POST {on}` sets it and says the same.
fn switch(
    app: &App,
    headers: &HeaderMap,
    q: &std::collections::HashMap<String, String>,
    name: &str,
    on: fn(&App) -> bool,
    to: Option<bool>,
) -> Response {
    if let Some(no) = refuse_desk(app, headers, q) {
        return no;
    }
    match to.map_or(Ok(()), |to| set_switch(app, name, to)) {
        Ok(()) => Json(json!({ "on": on(app) })).into_response(),
        Err(e) => err(e.into()),
    }
}

pub(crate) async fn brief_setting(
    State(app): S,
    headers: HeaderMap,
    Query(q): Query<std::collections::HashMap<String, String>>,
) -> Response {
    switch(&app, &headers, &q, "brief", brief_on, None)
}

pub(crate) async fn set_brief_setting(
    State(app): S,
    headers: HeaderMap,
    Query(q): Query<std::collections::HashMap<String, String>>,
    Json(b): Json<SwitchBody>,
) -> Response {
    switch(&app, &headers, &q, "brief", brief_on, Some(b.on))
}

/// Whether a panel's Claude Code is given the snyvi mod (`crate::claude_mod`):
/// on when the `claude` here has mods, unless the reader turned it off in
/// About. A file, like the brief's, read at every panel's start.
pub(crate) fn mod_on(app: &App) -> bool {
    !off_flag(app, "claude-mod").exists() && crate::claude_mod::claude_has_mods()
}

pub(crate) async fn mod_setting(
    State(app): S,
    headers: HeaderMap,
    Query(q): Query<std::collections::HashMap<String, String>>,
) -> Response {
    switch(&app, &headers, &q, "claude-mod", mod_on, None)
}

pub(crate) async fn set_mod_setting(
    State(app): S,
    headers: HeaderMap,
    Query(q): Query<std::collections::HashMap<String, String>>,
    Json(b): Json<SwitchBody>,
) -> Response {
    switch(&app, &headers, &q, "claude-mod", mod_on, Some(b.on))
}

pub(crate) async fn asides_setting(
    State(app): S,
    headers: HeaderMap,
    Query(q): Query<std::collections::HashMap<String, String>>,
) -> Response {
    switch(&app, &headers, &q, "asides", asides_on, None)
}

pub(crate) async fn set_asides_setting(
    State(app): S,
    headers: HeaderMap,
    Query(q): Query<std::collections::HashMap<String, String>>,
    Json(b): Json<SwitchBody>,
) -> Response {
    switch(&app, &headers, &q, "asides", asides_on, Some(b.on))
}

/// Whether a first desk still shows its three steps (#191): until they are
/// done or skipped, in any window -- a flag here, like About's switches, so
/// the window and a browser agree.
pub(crate) fn steps_on(app: &App) -> bool {
    !off_flag(app, "first-steps").exists()
}

/// What ui/guide.js needs (#191): the features it can point at (Show me →
/// and the dots), the last update's page while it is fresh, and the three
/// steps' flag. Nothing in it is the reader's, so any page on this host
/// reads it; only the window's page ends the steps.
pub(crate) async fn guide(State(app): S) -> Response {
    let now = crate::store::now();
    let page = app
        .whats_new
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .as_ref()
        .and_then(|s| crate::whats_new::fresh_json(s, now));
    Json(json!({
        "features": crate::features::shown_json(),
        "whats_new": page,
        "dots_secs": crate::whats_new::DOTS_SECS,
        "steps": steps_on(&app),
    }))
    .into_response()
}

#[derive(Deserialize)]
pub(crate) struct GuideBody {
    pub(crate) steps: bool,
}

/// The three steps done, or Skip pressed: `{steps: false}`. `true` brings
/// them back, which nothing in the page asks for yet.
pub(crate) async fn set_guide(
    State(app): S,
    headers: HeaderMap,
    Query(q): Query<std::collections::HashMap<String, String>>,
    Json(b): Json<GuideBody>,
) -> Response {
    if let Some(no) = refuse_desk(&app, &headers, &q) {
        return no;
    }
    match set_switch(&app, "first-steps", b.steps) {
        Ok(()) => Json(json!({ "steps": steps_on(&app) })).into_response(),
        Err(e) => err(e.into()),
    }
}

pub(crate) async fn rename_desk(
    State(app): S,
    headers: HeaderMap,
    Path(id): Path<i64>,
    Query(q): Query<std::collections::HashMap<String, String>>,
    Json(b): Json<RenameBody>,
) -> Response {
    if let Some(no) = refuse_desk(&app, &headers, &q) {
        return no;
    }
    let Some(name) = clean_name(&b.name) else {
        return (
            StatusCode::BAD_REQUEST,
            Json(json!({ "error": "a name cannot be empty" })),
        )
            .into_response();
    };
    match app.store.rename_desk(id, &name) {
        Ok(true) => {
            desks_moved(&app);
            Json(json!({ "ok": true, "name": name })).into_response()
        }
        Ok(false) => StatusCode::NOT_FOUND.into_response(),
        Err(e) => err(e),
    }
}

#[derive(Deserialize)]
pub(crate) struct OrderBody {
    pub(crate) ids: Vec<i64>,
}

/// The reader's order for the desks, top first: every open desk, or nothing
/// changes (`desk::reorder`). Every page redraws its lists from the `desks`
/// event, this one too.
pub(crate) async fn order_desks(
    State(app): S,
    headers: HeaderMap,
    Query(q): Query<std::collections::HashMap<String, String>>,
    Json(b): Json<OrderBody>,
) -> Response {
    if let Some(no) = refuse_desk(&app, &headers, &q) {
        return no;
    }
    match app.store.reorder_desks(&b.ids) {
        Ok(true) => {
            desks_moved(&app);
            Json(json!({ "ok": true })).into_response()
        }
        Ok(false) => (
            StatusCode::CONFLICT,
            Json(json!({ "error": "the desks changed; this is not the whole list of them" })),
        )
            .into_response(),
        Err(e) => err(e),
    }
}

/// The two divider fractions, which are the whole of a desk's geometry.
pub(crate) async fn desk_layout(
    State(app): S,
    headers: HeaderMap,
    Path(id): Path<i64>,
    Query(q): Query<std::collections::HashMap<String, String>>,
    Json(b): Json<LayoutBody>,
) -> Response {
    if let Some(no) = refuse_desk(&app, &headers, &q) {
        return no;
    }
    if let (Some(pane), true) = (&b.focused, b.grp != 0) {
        let _ = app.store.focus_group(id, b.grp, pane);
    }
    match app.store.set_desk_layout(id, b.grp, (b.col, b.row), b.full) {
        // Silent: a drag ends hundreds of times an hour and no other window
        // needs to be told where this one's divider came to rest.
        Ok(true) => Json(json!({ "ok": true })).into_response(),
        Ok(false) => StatusCode::NOT_FOUND.into_response(),
        Err(e) => err(e),
    }
}

/// A pane to another position on its desk, trading places with the pane
/// there. Every window redraws: the numbers moved, not only this one's grid.
pub(crate) async fn move_pane(
    State(app): S,
    headers: HeaderMap,
    Path(id): Path<i64>,
    Query(q): Query<std::collections::HashMap<String, String>>,
    Json(b): Json<MoveBody>,
) -> Response {
    if let Some(no) = refuse_desk(&app, &headers, &q) {
        return no;
    }
    match app.store.move_pane(id, b.grp, b.from, b.to) {
        Ok(true) => {
            desks_moved(&app);
            Json(json!({ "ok": true })).into_response()
        }
        Ok(false) => StatusCode::NOT_FOUND.into_response(),
        Err(e) => err(e),
    }
}

pub(crate) async fn delete_desk(
    State(app): S,
    headers: HeaderMap,
    Path(id): Path<i64>,
    Query(q): Query<std::collections::HashMap<String, String>>,
) -> Response {
    if let Some(no) = refuse_desk(&app, &headers, &q) {
        return no;
    }
    // Closed, not deleted (`desk::close`): its panes stop and keep their
    // text, as a closed panel's does, and its notes stay on it, until prune.
    // Which panel each was, for what its agent left in a widget: the rows
    // go with the desk, so they are read first.
    let slots: std::collections::HashMap<String, i64> = app
        .store
        .desk(id)
        .ok()
        .flatten()
        .map(|d| d.panes.iter().map(|p| (p.id.clone(), p.slot)).collect())
        .unwrap_or_default();
    match app.store.close_desk(id) {
        Ok(Some(panes)) => {
            for p in &panes {
                app.panes.forget(p);
                pane_widgets_ended(&app, p, slots.get(p).copied());
            }
            desks_moved(&app);
            Json(json!({ "ok": true, "restore": format!("/api/desks/{id}/reopen") }))
                .into_response()
        }
        Ok(None) => StatusCode::NOT_FOUND.into_response(),
        Err(e) => err(e),
    }
}

/// A closed desk back, with its notes and the panels that closed with it,
/// stopped: the Undo on a close, and its row in the Removed list.
pub(crate) async fn reopen_desk(
    State(app): S,
    headers: HeaderMap,
    Path(id): Path<i64>,
    Query(q): Query<std::collections::HashMap<String, String>>,
) -> Response {
    if let Some(no) = refuse_desk(&app, &headers, &q) {
        return no;
    }
    match app.store.reopen_desk(id) {
        Ok(true) => {
            desks_moved(&app);
            Json(json!({ "ok": true })).into_response()
        }
        Ok(false) => StatusCode::NOT_FOUND.into_response(),
        Err(e) => err(e),
    }
}

/// A pane on a desk, in the lowest free slot, rooted where the desk is.
///
/// The cwd is the desk's own and is not taken from the caller: a desk is
/// already a folder the reader chose, and a second place for a path to come
/// from would be a second place to guard.
pub(crate) async fn open_pane(
    State(app): S,
    headers: HeaderMap,
    Path(id): Path<i64>,
    Query(q): Query<std::collections::HashMap<String, String>>,
    Json(b): Json<NewPaneBody>,
) -> Response {
    if let Some(no) = refuse_desk(&app, &headers, &q) {
        return no;
    }
    let Ok(Some(desk)) = app.store.desk(id) else {
        return StatusCode::NOT_FOUND.into_response();
    };
    let cmd = b.cmd.unwrap_or_default();
    let held = b.held && !cmd.trim().is_empty();
    // A tab's own folder, never one the page named (`api_groups::group_root`).
    let (grp, root) = group_root(&desk, b.grp);
    match app
        .store
        .open_pane_on(desk.id, &root, cmd.trim(), held, (grp, b.back))
    {
        Ok(crate::desk::Opened::Pane(pane)) => {
            desks_moved(&app);
            (StatusCode::CREATED, Json(json!({ "pane": pane }))).into_response()
        }
        // Full: another desk takes the next pane. There is no cap across desks.
        Ok(crate::desk::Opened::DeskFull) => side_full(b.back),
        Ok(crate::desk::Opened::NoSuchDesk) => StatusCode::NOT_FOUND.into_response(),
        Err(e) => err(e),
    }
}

pub(crate) async fn close_pane(
    State(app): S,
    headers: HeaderMap,
    Path(id): Path<String>,
    Query(q): Query<std::collections::HashMap<String, String>>,
) -> Response {
    if let Some(no) = refuse_desk(&app, &headers, &q) {
        return no;
    }
    // Which panel it was, for what its agent left in a widget.
    let slot = app.store.pane(&id).ok().flatten().map(|p| p.pane.slot);
    match app.store.close_pane(&id) {
        // Stopped and kept: the row waits in `panes_closed` and the text on
        // disk, for Undo, until `prune`.
        Ok(true) => {
            app.panes.forget(&id);
            pane_widgets_ended(&app, &id, slot);
            desks_moved(&app);
            Json(json!({ "ok": true })).into_response()
        }
        Ok(false) => StatusCode::NOT_FOUND.into_response(),
        Err(e) => err(e),
    }
}

/// A closed pane back on its desk, stopped, in the lowest free slot: the
/// Undo on a close. 409 when the desk filled up in the meantime.
pub(crate) async fn restore_pane(
    State(app): S,
    headers: HeaderMap,
    Path(id): Path<String>,
    Query(q): Query<std::collections::HashMap<String, String>>,
) -> Response {
    if let Some(no) = refuse_desk(&app, &headers, &q) {
        return no;
    }
    match app.store.restore_pane(&id) {
        Ok(crate::desk::Restored::Pane(pane)) => {
            app.panes
                .get(&id)
                .set_back(crate::desk::in_back(pane.slot), &app.panes);
            desks_moved(&app);
            Json(json!({ "pane": pane })).into_response()
        }
        // Which side it was on is the closed row's; the grid's cap names both.
        Ok(crate::desk::Restored::DeskFull) => side_full(false),
        Ok(crate::desk::Restored::Gone) => StatusCode::NOT_FOUND.into_response(),
        Err(e) => err(e),
    }
}

/// 1.49: a pane to the back, or forward into the grid (`desk::send_back`),
/// from the menu, a drag onto the chips or `⌃⌥B`. Running or not, its
/// process is untouched: only its place, and what its death means, change.
pub(crate) async fn back_pane(
    State(app): S,
    headers: HeaderMap,
    Path(id): Path<String>,
    Query(q): Query<std::collections::HashMap<String, String>>,
    Json(b): Json<BackBody>,
) -> Response {
    if let Some(no) = refuse_desk(&app, &headers, &q) {
        return no;
    }
    match app.store.send_back(&id, b.back) {
        Ok(crate::desk::Sent::Moved { to, .. }) => {
            app.panes.get(&id).set_back(b.back, &app.panes);
            desks_moved(&app);
            Json(json!({ "slot": to })).into_response()
        }
        Ok(crate::desk::Sent::Stays) => Json(json!({ "ok": true })).into_response(),
        Ok(crate::desk::Sent::Full) => side_full(b.back),
        Ok(crate::desk::Sent::Gone) => StatusCode::NOT_FOUND.into_response(),
        Err(e) => err(e),
    }
}

/// Call a pane something; empty gives it back to its program's title.
pub(crate) async fn rename_pane(
    State(app): S,
    headers: HeaderMap,
    Path(id): Path<String>,
    Query(q): Query<std::collections::HashMap<String, String>>,
    Json(b): Json<RenameBody>,
) -> Response {
    if let Some(no) = refuse_desk(&app, &headers, &q) {
        return no;
    }
    renamed(&app, &id, &b.name, "")
}

/// The one rename, the reader's ✎ and an agent's `name_panel` alike; `by`
/// says which (`desk::rename_pane`).
pub(crate) fn renamed(app: &App, id: &str, name: &str, by: &str) -> Response {
    match app.store.rename_pane(id, name, by) {
        Ok(true) => {
            desks_moved(app);
            Json(json!({ "ok": true })).into_response()
        }
        Ok(false) => StatusCode::NOT_FOUND.into_response(),
        Err(e) => err(e),
    }
}

/// Tell the windows that the list changed.
///
/// A nudge and nothing in it. The event stream goes to every page, tabs
/// included, and a pane's command and its folder are the desk's business, not
/// a tab's: so a window hearing this asks `/api/desks` again, with its
/// capability, and a tab hearing it can ask nothing.
pub(crate) fn desks_moved(app: &App) {
    emit(app, "desks", json!({}));
}

#[derive(Deserialize)]
pub(crate) struct StartBody {
    /// What to run, as typed into the pane's `Start`. Absent means what the
    /// pane ran last; empty means the shell.
    #[serde(default)]
    pub(crate) cmd: Option<String>,
    /// Resume the conversation the pane last had, instead of `cmd`. The
    /// command is built here, from the id the pane kept, never from the page.
    #[serde(default)]
    pub(crate) resume: bool,
    /// The start is the page's own, after a restart, not a click. A resume is
    /// honoured only while this daemon still holds the pane's mark. A pane
    /// whose conversation is on offer -- the mark lapsed while its panel sat
    /// unshown, or the last daemon stopped unplanned -- starts the shell,
    /// whatever `cmd` says, with the conversation offered (#108): a `claude`
    /// started there would be a new, empty conversation, and its first hook
    /// would put its id over the one on offer.
    #[serde(default)]
    pub(crate) marked: bool,
    /// Run `cmd` this once, and keep what `Start` re-runs as it was: the
    /// held panel's *Ask Claude* button, whose question is asked once and
    /// is not what the panel should run again on its next Start.
    #[serde(default)]
    pub(crate) once: bool,
    #[serde(default = "default_cols")]
    pub(crate) cols: u16,
    #[serde(default = "default_rows")]
    pub(crate) rows: u16,
    /// The accent the window wears, `#rrggbb`, as its CSS resolved it. The
    /// pane's prompt is drawn in it; absent means snyvi's own.
    #[serde(default)]
    pub(crate) accent: String,
}

pub(crate) fn default_cols() -> u16 {
    80
}

pub(crate) fn default_rows() -> u16 {
    24
}

/// Start a pane's process. The only way one starts: this request, from a
/// click in a window holding the capability. Nothing on a timer, nothing at
/// daemon start, and nothing derived from a document -- premise 3. The
/// other click-started paths are a routine's Run (`routine_run`) and, 1.58,
/// a restore's (`POST /api/restore`, `restore_run`), which starts only the
/// panes that click named, of the ones this start found on offer.
pub(crate) async fn start_pane(
    State(app): S,
    headers: HeaderMap,
    Path(id): Path<String>,
    Query(q): Query<std::collections::HashMap<String, String>>,
    Json(b): Json<StartBody>,
) -> Response {
    if let Some(no) = refuse_desk(&app, &headers, &q) {
        return no;
    }
    let Ok(Some(placed)) = app.store.pane(&id) else {
        return StatusCode::NOT_FOUND.into_response();
    };
    // A panel made to wait for the reader starts on their press only: the
    // page's own start after a reload or a restart is refused, so an older
    // page that does not know about the hold cannot start it either.
    if placed.pane.held {
        if b.marked {
            return (
                StatusCode::CONFLICT,
                Json(json!({ "error": "this panel waits for Start", "held": true })),
            )
                .into_response();
        }
        let _ = app.store.unhold_pane(&id);
        desks_moved(&app);
    }
    let lapsed = b.resume && b.marked && !app.panes.marked(&id);
    let offer = b.marked && (lapsed || !b.resume) && app.panes.offered(&id);
    // A resume is a one-off: what `Start` re-runs stays what the reader typed.
    // So is the shell an offer comes back as.
    let cmd = if offer {
        String::new()
    } else if b.resume && !lapsed {
        // Built from the pane's kept id (`desk::row_to_pane`), never from
        // the page: empty when there is nothing to go back to.
        if placed.pane.resume.is_empty() {
            return (
                StatusCode::CONFLICT,
                Json(json!({ "error": "this panel has no conversation to resume" })),
            )
                .into_response();
        }
        placed.pane.resume.clone()
    } else {
        let cmd = b.cmd.unwrap_or_else(|| placed.pane.cmd.clone());
        if cmd.trim() != placed.pane.cmd && !b.once {
            let _ = app.store.set_pane_cmd(&id, &cmd);
        }
        cmd
    };
    let live = app.panes.get(&id);
    // Where the shell last was; the desk's own folder if that one is gone.
    let cwd = if std::path::Path::new(&placed.pane.cwd).is_dir() {
        placed.pane.cwd.as_str()
    } else {
        placed.root.as_str()
    };
    let PaneEnv {
        env,
        account,
        account_missing,
        outranked,
    } = pane_env(&app, &placed).await;
    let start = crate::pane::Start {
        cwd,
        root: &placed.root,
        cmd: &cmd,
        args: &[],
        desk: &placed.desk_name,
        slot: placed.pane.slot,
        cols: b.cols,
        rows: b.rows,
        accent: &b.accent,
        offer,
        env: &env,
        account,
        back: crate::desk::in_back(placed.pane.slot),
    };
    match live.start(start, &app.panes) {
        Ok(status) => {
            let mut said = json!({ "status": status });
            if account_missing {
                said["account_missing"] = json!(true);
            }
            if !outranked.is_empty() {
                said["outranked"] = json!(outranked);
            }
            Json(said).into_response()
        }
        Err(e) => (
            StatusCode::CONFLICT,
            Json(json!({ "error": e.to_string() })),
        )
            .into_response(),
    }
}

/// What a panel's process is started with besides its command: the desk's
/// keys, the snyvi mod's folder, and the Claude account's token -- for the
/// reader's Start (`start_pane`) and a pipeline's stage alike
/// (until 1.67), so a stage ran as its panel would.
pub(crate) struct PaneEnv {
    pub(crate) env: Vec<(String, String)>,
    pub(crate) account: i64,
    pub(crate) account_missing: bool,
    /// What Claude Code takes over that token, by name only.
    pub(crate) outranked: Vec<&'static str>,
}

pub(crate) async fn pane_env(app: &App, placed: &crate::desk::Placed) -> PaneEnv {
    // The desk's keys: names from the store, values from the keychain on a
    // blocking thread, into the child's environment and nowhere else. A key
    // whose value is nowhere is not set at all.
    let keys = app.store.desk_keys(placed.desk_id).unwrap_or_default();
    let mut env: Vec<(String, String)> = if keys.is_empty() {
        Vec::new()
    } else {
        let secrets = app.secrets.clone();
        let wanted = keys.clone();
        tokio::task::spawn_blocking(move || secrets.values(&wanted))
            .await
            .unwrap_or_default()
    };
    if !env.is_empty() {
        let found: Vec<_> = keys
            .iter()
            .filter(|k| env.iter().any(|(n, _)| n == &k.name))
            .cloned()
            .collect();
        let _ = app.store.touch_desk_keys(&found);
    }
    // The snyvi mod, for a Claude Code started in this panel: its folder is
    // named here and nowhere else (`crate::claude_mod`).
    if mod_on(app) {
        env.push((
            "CLAUDE_CODE_PLUGIN_DIRS".into(),
            crate::claude_mod::plugin_dirs(&crate::claude_mod::dir(&app.paths)),
        ));
    }
    // The panel's Claude account (`crate::accounts`): its token, off the
    // keychain the way a key's value is, as `CLAUDE_CODE_OAUTH_TOKEN` -- in
    // place of a desk key by that name, since the account was picked over
    // it. The `/login` account sets nothing. A token that is nowhere starts
    // the panel on `/login`, and the answer says so rather than the panel
    // quietly running as someone else.
    let mut account = placed.account();
    let mut account_missing = false;
    if account != crate::accounts::DEFAULT {
        let secrets = app.secrets.clone();
        let token = tokio::task::spawn_blocking(move || secrets.claude_value(account))
            .await
            .ok()
            .flatten();
        match token {
            Some(token) => {
                env.retain(|(name, _)| name != crate::accounts::TOKEN_VAR);
                env.push((crate::accounts::TOKEN_VAR.into(), token));
                let _ = app.store.touch_claude_account(account);
            }
            None => {
                account_missing = true;
                account = crate::accounts::DEFAULT;
            }
        }
    }
    // What Claude Code takes over that token, by name only: a desk key, or
    // the daemon's own environment, which a panel inherits.
    let outranked: Vec<&'static str> = if account == crate::accounts::DEFAULT {
        Vec::new()
    } else {
        crate::accounts::OUTRANKS
            .into_iter()
            .filter(|n| env.iter().any(|(k, _)| k == n) || std::env::var_os(n).is_some())
            .collect()
    };
    PaneEnv {
        env,
        account,
        account_missing,
        outranked,
    }
}

/// Hang up on a pane's process. The pane stays, stopped, with `Start` offered.
pub(crate) async fn stop_pane(
    State(app): S,
    headers: HeaderMap,
    Path(id): Path<String>,
    Query(q): Query<std::collections::HashMap<String, String>>,
) -> Response {
    if let Some(no) = refuse_desk(&app, &headers, &q) {
        return no;
    }
    let Ok(Some(_)) = app.store.pane(&id) else {
        return StatusCode::NOT_FOUND.into_response();
    };
    app.panes.get(&id).stop();
    Json(json!({ "ok": true })).into_response()
}

/// An image pasted into a pane. A terminal cannot take a bitmap, so the image
/// is kept as a file and what goes back to the page is its path, which the
/// page then types into the pane as the reader's paste.
///
/// A file and not a document: the reader already has the picture -- they just
/// pasted it -- and the agent takes its own copy when the prompt is sent, so a
/// document per paste was an unread entry nobody opened. A path and not a URL:
/// an agent opens a file with its own tools and has no reason to be able to
/// fetch from this daemon. The file sits beside the store, in `pastes/`, named
/// by its content so pasting it twice is one file, and `sweep_pastes` clears
/// it out after a week, as Claude Code clears its own paste cache. A sandboxed
/// agent may not be allowed to read there; `docs/DESK.md` says so.
pub(crate) async fn paste_image(
    State(app): S,
    headers: HeaderMap,
    Path(id): Path<String>,
    Query(q): Query<std::collections::HashMap<String, String>>,
    body: axum::body::Bytes,
) -> Response {
    if let Some(no) = refuse_desk(&app, &headers, &q) {
        return no;
    }
    let Ok(Some(_)) = app.store.pane(&id) else {
        return StatusCode::NOT_FOUND.into_response();
    };
    let ext = match headers
        .get(header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .unwrap_or_default()
    {
        "image/png" => "png",
        "image/jpeg" => "jpg",
        "image/gif" => "gif",
        "image/webp" => "webp",
        _ => {
            return (
                StatusCode::UNSUPPORTED_MEDIA_TYPE,
                Json(json!({ "error": "an image, as png, jpeg, gif or webp" })),
            )
                .into_response()
        }
    };
    if body.is_empty() {
        return (
            StatusCode::BAD_REQUEST,
            Json(json!({ "error": "an empty paste" })),
        )
            .into_response();
    }
    let dir = app.paths.data_dir.join("pastes");
    let name = format!("{}.{ext}", &blake3::hash(&body).to_hex()[..16]);
    let file = dir.join(&name);
    if let Err(e) = std::fs::create_dir_all(&dir).and_then(|_| std::fs::write(&file, &body)) {
        return err(anyhow::anyhow!("keeping the pasted image: {e}"));
    }
    Json(json!({ "path": file })).into_response()
}

/// How long a pasted picture's file is kept. It is needed from the paste
/// until the agent reads it, which is when the prompt is sent; a week is that
/// with room to spare. Pasting it again writes it again, which starts the
/// week over.
const PASTES_KEPT: std::time::Duration = std::time::Duration::from_secs(7 * 24 * 3600);
/// How often the sweep looks, by `pastes/.last-cleanup`: a daemon restarted
/// ten times in a day reads the folder once.
const PASTES_SWEPT_EVERY: std::time::Duration = std::time::Duration::from_secs(24 * 3600);

/// Clears pasted pictures older than `PASTES_KEPT` out of `dir`, at most once
/// per `PASTES_SWEPT_EVERY`. Only the pictures `paste_image` writes, by their
/// extension: anything else someone put there is not this sweep's to remove.
/// These are files snyvi made for an agent to read, not documents, so the rule
/// that nothing is deleted is not theirs. Returns how many went.
pub(crate) fn sweep_pastes(dir: &std::path::Path, now: std::time::SystemTime) -> usize {
    let marker = dir.join(".last-cleanup");
    // A file dated after `now` -- a clock set back -- counts as new, never as
    // old enough to go.
    let age = |p: &std::path::Path| {
        std::fs::metadata(p)
            .and_then(|m| m.modified())
            .ok()
            .map(|t| now.duration_since(t).unwrap_or_default())
    };
    if age(&marker).is_some_and(|a| a < PASTES_SWEPT_EVERY) {
        return 0;
    }
    let Ok(entries) = std::fs::read_dir(dir) else {
        return 0;
    };
    let mut gone = 0;
    for path in entries.flatten().map(|e| e.path()) {
        let picture = matches!(
            path.extension().and_then(|e| e.to_str()),
            Some("png" | "jpg" | "gif" | "webp")
        );
        if picture
            && age(&path).is_some_and(|a| a > PASTES_KEPT)
            && std::fs::remove_file(&path).is_ok()
        {
            gone += 1;
        }
    }
    let _ = std::fs::write(&marker, b"");
    gone
}

#[derive(Deserialize)]
pub(crate) struct ResolveBody {
    /// The word under the pointer, as the page cut it out.
    pub(crate) word: String,
    /// Where it was: a panel (`desk` and `pane`), a document (`doc`), or a
    /// file in the folder reader (`root` and `path`).
    pub(crate) desk: Option<i64>,
    pub(crate) pane: Option<String>,
    pub(crate) doc: Option<String>,
    pub(crate) root: Option<String>,
    pub(crate) path: Option<String>,
    /// Asked on the click: open what the word names. Without it the answer
    /// only says whether it names anything, for the underline while Ctrl is
    /// held, and nothing is opened or remembered.
    #[serde(default)]
    pub(crate) open: bool,
}

/// A path the reader Ctrl-clicked (see `crate::resolve`).
///
/// The page names the word and where it stood, never a folder: the folders a
/// relative path is tried against are looked up here, from ids snyvi holds.
/// In a panel, the folder its program is in now, then the desk's. In a
/// document, the folder of the file it was sent from, then the desk it was
/// sent from, then its project's. In the folder reader, the file's folder,
/// then the folder open for reading.
///
/// Behind the desk's gate, as the folder dialog is: the answer says whether a
/// path exists, and the click opens it in the folder reader -- a file at its
/// line, a folder on its folder page. Nothing is run.
pub(crate) async fn resolve_path(
    State(app): S,
    headers: HeaderMap,
    Query(q): Query<std::collections::HashMap<String, String>>,
    Json(b): Json<ResolveBody>,
) -> Response {
    if let Some(no) = refuse_desk(&app, &headers, &q) {
        return no;
    }
    let mut bases: Vec<std::path::PathBuf> = Vec::new();
    if let (Some(id), Some(pane)) = (b.desk, b.pane.as_deref()) {
        let Ok(Some(d)) = app.store.desk(id) else {
            return StatusCode::NOT_FOUND.into_response();
        };
        let Some(p) = d.panes.iter().find(|p| p.id == pane) else {
            return StatusCode::NOT_FOUND.into_response();
        };
        let now = app.panes.status(&p.id).cwd;
        bases.extend([now, p.cwd.clone(), d.root.clone()].map(std::path::PathBuf::from));
    } else if let Some(id) = b.doc.as_deref() {
        let Ok(Some(d)) = app.store.get(id) else {
            return StatusCode::NOT_FOUND.into_response();
        };
        bases.extend(
            d.source_path
                .as_deref()
                .and_then(|p| std::path::Path::new(p).parent().map(|d| d.to_path_buf())),
        );
        if let Some(o) = &d.desk {
            if let Ok(Some(desk)) = app.store.desk(o.id) {
                bases.push(desk.root.into());
            }
        }
        bases.extend(
            app.store
                .project_root(d.project_id)
                .map(std::path::PathBuf::from),
        );
    } else if let Some(id) = b.root.as_deref() {
        let Some(root) = app.browse.get(id) else {
            return StatusCode::NOT_FOUND.into_response();
        };
        bases.extend(
            app.browse
                .resolve(id, b.path.as_deref().unwrap_or(""))
                .ok()
                .and_then(dir_of),
        );
        bases.push(root.path.into());
    }
    bases.retain(|d| !d.as_os_str().is_empty() && d.is_dir());
    bases.dedup();
    let home = dirs::home_dir();
    let Some(found) = crate::resolve::find(&b.word, &bases, home.as_deref()) else {
        return StatusCode::NOT_FOUND.into_response();
    };
    let shown = crate::agents::tilde(&found.path);
    let kind = if found.dir { "dir" } else { "file" };
    if !b.open {
        return Json(json!({ "kind": kind, "path": shown, "line": found.line })).into_response();
    }
    // A file or a folder opens in the folder reader: under a folder already
    // open for reading when it is in one, or else under the first of the
    // bases it is in -- the panel's desk, the document's project -- or else
    // a file's own folder, or the folder itself. Since 1.56 the sidebar lists
    // no open folders: one opened here is read over the panel's desk and
    // listed nowhere (#214).
    let roots: Vec<(String, std::path::PathBuf)> = app
        .browse
        .list()
        .into_iter()
        .map(|r| (r.id, r.path.into()))
        .collect();
    let (id, rel) = match crate::resolve::under(&found.path, &roots) {
        Some((id, rel)) => (id.to_string(), rel),
        None => {
            let dir = bases
                .iter()
                .rev()
                .filter_map(|b| b.canonicalize().ok())
                .find(|b| found.path.starts_with(b))
                .or_else(|| {
                    if found.dir {
                        Some(found.path.clone())
                    } else {
                        found.path.parent().map(|p| p.to_path_buf())
                    }
                });
            let Some(root) = dir.and_then(|d| app.browse.open(&d).ok()) else {
                return StatusCode::NOT_FOUND.into_response();
            };
            emit(&app, "browse", json!({ "roots": app.browse.list() }));
            let rel = found
                .path
                .strip_prefix(&root.path)
                .map(|r| r.to_string_lossy().replace('\\', "/"))
                .unwrap_or_default();
            (root.id, rel)
        }
    };
    Json(json!({ "kind": kind, "path": shown, "line": found.line, "root": id, "rel": rel }))
        .into_response()
}

/// The desk's own folder, for the button in its head (#214): the folder
/// reader rooted at `desk.root`, opened if it is not open yet.
///
/// The page names the desk, never a path: the folder is the one snyvi holds
/// for that desk, so a page cannot reach any other folder through here. It
/// is behind the desk's gate, as the Ctrl-click is. The sidebar no longer
/// lists open folders (1.56), so nothing about this shows anywhere but on the
/// page that asked. A desk whose folder is gone says so in words.
pub(crate) async fn desk_folder(
    State(app): S,
    headers: HeaderMap,
    Path(id): Path<i64>,
    Query(q): Query<std::collections::HashMap<String, String>>,
) -> Response {
    if let Some(no) = refuse_desk(&app, &headers, &q) {
        return no;
    }
    let Ok(Some(d)) = app.store.desk(id) else {
        return StatusCode::NOT_FOUND.into_response();
    };
    match app.browse.open(std::path::Path::new(&d.root)) {
        Ok(root) => {
            emit(&app, "browse", json!({ "roots": app.browse.list() }));
            Json(json!({ "root": root })).into_response()
        }
        Err(_) => (
            StatusCode::NOT_FOUND,
            Json(json!({
                "error": format!("{} is not there any more", crate::agents::tilde(std::path::Path::new(&d.root)))
            })),
        )
            .into_response(),
    }
}
