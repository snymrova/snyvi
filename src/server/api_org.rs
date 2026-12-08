//! 1.71: an organization's records, the page's side (`crate::record`).
//!
//! Eleven routes, each behind `refuse_desk` like every write on a desk: the
//! records with what waits and what happened, one record whole, the
//! reader's own save, a paste (1.72), their yes or no to a proposal, and a
//! row of the access table; and since 1.73 Pause, an answer to a gap, an
//! undo from the log, what an agent is handed for a screen, and the
//! reader's own search. Pasting, answering, levels, budgets, Pause and Undo
//! are the reader's alone: no route an agent can reach (`api_org_agent`)
//! does any of them.
//!
//! The desk's folder is looked up before the store is locked, never inside
//! the lock: `clocked` holds the one connection, and a second call into the
//! store from within it would wait on itself.

use super::*;
use crate::record::{self, access, gap, log, propose, run, task, undo, Draft, Refused};

#[derive(Deserialize, Default)]
pub(crate) struct RecordBody {
    #[serde(default)]
    pub(crate) kind: String,
    #[serde(default)]
    pub(crate) slug: String,
    #[serde(default)]
    pub(crate) title: String,
    #[serde(default)]
    pub(crate) state: String,
    #[serde(default)]
    pub(crate) body: String,
    /// 1.72: the facts to set, whole: `{"Plan": "Group"}` or
    /// `[["Plan", "Group"]]` to keep an order. Left out, they stay.
    #[serde(default)]
    pub(crate) facts: Option<serde_json::Value>,
}

/// Facts as a caller may send them: an object, or a list of pairs.
fn facts_of(v: &serde_json::Value) -> Vec<(String, String)> {
    let text = |v: &serde_json::Value| match v {
        serde_json::Value::String(s) => s.clone(),
        serde_json::Value::Null => String::new(),
        other => other.to_string(),
    };
    match v {
        serde_json::Value::Object(m) => m.iter().map(|(k, v)| (k.clone(), text(v))).collect(),
        serde_json::Value::Array(a) => a
            .iter()
            .filter_map(|p| p.as_array().filter(|p| p.len() == 2))
            .map(|p| (text(&p[0]), text(&p[1])))
            .collect(),
        _ => Vec::new(),
    }
}

#[derive(Deserialize, Default)]
pub(crate) struct PasteBody {
    #[serde(default)]
    pub(crate) text: String,
    /// Where it came from, when the reader said: one of `record::SOURCES`.
    #[serde(default)]
    pub(crate) source: String,
}

impl RecordBody {
    pub(crate) fn draft(self) -> Draft {
        Draft {
            kind: self.kind,
            slug: self.slug,
            title: self.title,
            state: self.state,
            body: self.body,
            facts: self.facts.as_ref().map(facts_of),
        }
    }
}

#[derive(Deserialize, Default)]
pub(crate) struct AnswerBody {
    #[serde(default)]
    pub(crate) yes: bool,
    /// What the reader says back to the agent, with a no or a yes.
    #[serde(default)]
    pub(crate) said: String,
    /// 1.73: with a yes, the text to write in place of the agent's.
    #[serde(default)]
    pub(crate) body: Option<String>,
}

#[derive(Deserialize, Default)]
pub(crate) struct PauseBody {
    #[serde(default)]
    pub(crate) on: bool,
}

#[derive(Deserialize, Default)]
pub(crate) struct GapAnswer {
    /// "page", "handbook" or "later".
    #[serde(default)]
    pub(crate) how: String,
    /// The page's title, when it is not the question.
    #[serde(default)]
    pub(crate) title: String,
    /// The answer, or the handbook line.
    #[serde(default)]
    pub(crate) text: String,
}

#[derive(Deserialize, Default)]
pub(crate) struct AccessBody {
    #[serde(default)]
    pub(crate) feature: String,
    /// "none", "read", "propose" or "do". Left out with a budget, it stays.
    #[serde(default)]
    pub(crate) level: String,
    /// 1.73: how many words of this feature a panel reads in a run; 0 is no
    /// limit.
    #[serde(default)]
    pub(crate) budget: Option<i64>,
}

/// A refusal in the caller's own terms is a 409 with its words; anything
/// else is ours.
pub(crate) fn org_err(e: anyhow::Error) -> Response {
    match e.downcast_ref::<Refused>() {
        Some(r) => (StatusCode::CONFLICT, Json(json!({ "error": r.0 }))).into_response(),
        None => err(e),
    }
}

/// The records of a desk moved: the page reads them again.
pub(crate) fn org_moved(app: &App, desk: i64) {
    emit(app, "org", json!({ "desk": desk }));
}

/// A desk's folder, or the 404 to answer with.
fn root_of(app: &App, id: i64) -> Result<String, Box<Response>> {
    desk_of(app, id).map(|(root, _)| root)
}

/// A desk's folder and name, or the 404 to answer with.
fn desk_of(app: &App, id: i64) -> Result<(String, String), Box<Response>> {
    match app.store.desk(id) {
        Ok(Some(d)) => Ok((d.root, d.name)),
        Ok(None) => Err(Box::new(StatusCode::NOT_FOUND.into_response())),
        Err(e) => Err(Box::new(err(e))),
    }
}

/// Everything the plain list shows: the records, what waits for a yes, the
/// access table and the newest of the log. The index is brought to the
/// files first, so a record edited in an editor is here as edited.
pub(crate) async fn org_get(
    State(app): S,
    headers: HeaderMap,
    Path(id): Path<i64>,
    Query(q): Query<std::collections::HashMap<String, String>>,
) -> Response {
    if let Some(no) = refuse_desk(&app, &headers, &q) {
        return no;
    }
    let (root, name) = match desk_of(&app, id) {
        Ok(r) => r,
        Err(no) => return *no,
    };
    let r = app.store.clocked(|c, now| {
        record::reindex(c, &root, id, now)?;
        // 1.73: the reader has opened the organization on this desk, so its
        // panels are offered the tools from here on.
        run::open(c, id, now)?;
        Ok(json!({
            "paused": run::paused(c, id)?,
            "gaps": gap::open(c, id)?,
            "week": log::week(c, id, now)?,
            "earned": propose::earned(c, id, now)?,
            "budgets": run::budgets(c, id)?,
            "reads": run::reads(c, id)?,
            "name": name,
            // 1.72: the first words of About, as every brief carries them.
            "brief": record::brief_about(c, &root, id)?,
            "records": record::list(c, id)?,
            // 1.74: what done means, a line a task, for Work's rows.
            "means": task::means(c, &root, id)?,
            "proposals": propose::waiting(c, id)?,
            "access": access::table(c, id)?,
            "log": log::recent(c, id, 200)?,
        }))
    });
    match r {
        Ok(v) => Json(v).into_response(),
        Err(e) => org_err(e),
    }
}

/// One record whole, by `?key=`.
pub(crate) async fn org_record(
    State(app): S,
    headers: HeaderMap,
    Path(id): Path<i64>,
    Query(q): Query<std::collections::HashMap<String, String>>,
) -> Response {
    if let Some(no) = refuse_desk(&app, &headers, &q) {
        return no;
    }
    let root = match root_of(&app, id) {
        Ok(r) => r,
        Err(no) => return *no,
    };
    let key = q.get("key").cloned().unwrap_or_default();
    let r = app.store.clocked(|c, now| {
        record::reindex(c, &root, id, now)?;
        let Some(w) = record::read(c, &root, id, &key)? else {
            return Ok(None);
        };
        // 1.72: the page shows the file as it is, what happened to it, and
        // what agents made of it when it is something they read.
        Ok(Some(json!({
            "file": w.raw,
            "history": log::of(c, id, &key, 30)?,
            "came": propose::came_of(c, id, &key)?,
            "record": w,
        })))
    });
    match r {
        Ok(Some(v)) => Json(v).into_response(),
        Ok(None) => StatusCode::NOT_FOUND.into_response(),
        Err(e) => org_err(e),
    }
}

/// 1.72: the reader pastes something in. Kept whole as a record of its own
/// and logged as theirs; an agent's next brief names it.
pub(crate) async fn org_paste(
    State(app): S,
    headers: HeaderMap,
    Path(id): Path<i64>,
    Query(q): Query<std::collections::HashMap<String, String>>,
    Json(b): Json<PasteBody>,
) -> Response {
    if let Some(no) = refuse_desk(&app, &headers, &q) {
        return no;
    }
    let root = match root_of(&app, id) {
        Ok(r) => r,
        Err(no) => return *no,
    };
    let r = app.store.clocked(|c, now| {
        let w = record::paste(c, &root, id, &b.text, &b.source, now)?;
        log::add(
            c,
            &log::Entry {
                desk: id,
                who: "you",
                act: "pasted",
                key: &w.record.key,
                title: &w.record.title,
                after: Some(&w.after),
                ..Default::default()
            },
            now,
        )?;
        Ok(w.record)
    });
    match r {
        Ok(rec) => {
            org_moved(&app, id);
            (StatusCode::CREATED, Json(json!({ "record": rec }))).into_response()
        }
        Err(e) => org_err(e),
    }
}

/// The reader writes a record, new or changed. Theirs needs no table: it
/// is logged as theirs.
pub(crate) async fn org_write(
    State(app): S,
    headers: HeaderMap,
    Path(id): Path<i64>,
    Query(q): Query<std::collections::HashMap<String, String>>,
    Json(b): Json<RecordBody>,
) -> Response {
    if let Some(no) = refuse_desk(&app, &headers, &q) {
        return no;
    }
    let root = match root_of(&app, id) {
        Ok(r) => r,
        Err(no) => return *no,
    };
    let d = b.draft();
    let r = app.store.clocked(|c, now| {
        let w = record::write(c, &root, id, &d, "you", now)?;
        log::add(
            c,
            &log::Entry {
                desk: id,
                who: "you",
                act: "wrote",
                key: &w.record.key,
                title: &w.record.title,
                before: w.before.as_deref(),
                after: Some(&w.after),
                ..Default::default()
            },
            now,
        )?;
        Ok(w.record)
    });
    match r {
        Ok(rec) => {
            org_moved(&app, id);
            (StatusCode::CREATED, Json(json!({ "record": rec }))).into_response()
        }
        Err(e) => org_err(e),
    }
}

/// The reader's yes or no to a proposal. A yes writes the record.
pub(crate) async fn org_answer(
    State(app): S,
    headers: HeaderMap,
    Path((id, proposal)): Path<(i64, i64)>,
    Query(q): Query<std::collections::HashMap<String, String>>,
    Json(b): Json<AnswerBody>,
) -> Response {
    if let Some(no) = refuse_desk(&app, &headers, &q) {
        return no;
    }
    let root = match root_of(&app, id) {
        Ok(r) => r,
        Err(no) => return *no,
    };
    let r = app.store.clocked(|c, now| {
        propose::answer_with(
            c,
            &root,
            id,
            proposal,
            b.yes,
            &b.said,
            b.body.as_deref(),
            now,
        )
    });
    match r {
        Ok(Some(written)) => {
            org_moved(&app, id);
            Json(json!({ "ok": true, "record": written })).into_response()
        }
        Ok(None) => StatusCode::NOT_FOUND.into_response(),
        Err(e) => org_err(e),
    }
}

/// The reader sets a row of the access table. Logged, with what it was.
pub(crate) async fn org_access(
    State(app): S,
    headers: HeaderMap,
    Path(id): Path<i64>,
    Query(q): Query<std::collections::HashMap<String, String>>,
    Json(b): Json<AccessBody>,
) -> Response {
    if let Some(no) = refuse_desk(&app, &headers, &q) {
        return no;
    }
    let to = access::Level::named(b.level.trim());
    if to.is_none() && (b.budget.is_none() || !b.level.trim().is_empty()) {
        return (
            StatusCode::BAD_REQUEST,
            Json(json!({ "error": "a level is none, read, propose or do" })),
        )
            .into_response();
    }
    let feature = b.feature.trim().to_string();
    let r = app.store.clocked(|c, now| {
        if let Some(words) = b.budget {
            let Some(was) = run::set_budget(c, id, &feature, words, now)? else {
                return Ok(false);
            };
            if was != words {
                log::add(
                    c,
                    &log::Entry {
                        desk: id,
                        who: "you",
                        act: "budget",
                        title: &feature,
                        why: &format!("{was} to {words} words a run"),
                        ..Default::default()
                    },
                    now,
                )?;
            }
        }
        let Some(to) = to else {
            return Ok(true);
        };
        let Some(was) = access::set(c, id, &feature, to, now)? else {
            return Ok(false);
        };
        if was != to {
            log::add(
                c,
                &log::Entry {
                    desk: id,
                    who: "you",
                    act: "level",
                    title: &feature,
                    why: &format!("{} to {}", was.name(), to.name()),
                    ..Default::default()
                },
                now,
            )?;
        }
        Ok(true)
    });
    match r {
        Ok(true) => {
            org_moved(&app, id);
            Json(json!({ "ok": true })).into_response()
        }
        Ok(false) => StatusCode::NOT_FOUND.into_response(),
        Err(e) => org_err(e),
    }
}

/// 1.73: the reader pauses or resumes every agent of this organization
/// (screen 19). Logged; the reader's alone.
pub(crate) async fn org_pause(
    State(app): S,
    headers: HeaderMap,
    Path(id): Path<i64>,
    Query(q): Query<std::collections::HashMap<String, String>>,
    Json(b): Json<PauseBody>,
) -> Response {
    if let Some(no) = refuse_desk(&app, &headers, &q) {
        return no;
    }
    let r = app.store.clocked(|c, now| {
        if run::pause(c, id, b.on, now)? {
            log::add(
                c,
                &log::Entry {
                    desk: id,
                    who: "you",
                    act: if b.on { "paused" } else { "resumed" },
                    title: "agents",
                    ..Default::default()
                },
                now,
            )?;
        }
        run::paused(c, id)
    });
    match r {
        Ok(at) => {
            org_moved(&app, id);
            Json(json!({ "ok": true, "paused": at })).into_response()
        }
        Err(e) => org_err(e),
    }
}

#[derive(Deserialize, Default)]
pub(crate) struct MineBody {
    #[serde(default)]
    pub(crate) key: String,
    /// "accept", "take", "free" or "back".
    #[serde(default)]
    pub(crate) act: String,
    /// With back: what is still wrong.
    #[serde(default)]
    pub(crate) say: String,
}

/// 1.74: the reader's own presses on a task (screen 23): accept it as
/// done, take it over, give it up, or send it back with a word.
pub(crate) async fn org_task(
    State(app): S,
    headers: HeaderMap,
    Path(id): Path<i64>,
    Query(q): Query<std::collections::HashMap<String, String>>,
    Json(b): Json<MineBody>,
) -> Response {
    if let Some(no) = refuse_desk(&app, &headers, &q) {
        return no;
    }
    let root = match root_of(&app, id) {
        Ok(r) => r,
        Err(no) => return *no,
    };
    let act = match b.act.as_str() {
        "accept" => task::Mine::Accept,
        "take" => task::Mine::Take,
        "free" => task::Mine::Free,
        "back" => task::Mine::Back { say: &b.say },
        _ => return StatusCode::BAD_REQUEST.into_response(),
    };
    let r = app.store.clocked(|c, now| {
        record::reindex(c, &root, id, now)?;
        task::mine(c, &root, id, b.key.trim(), &act, now)
    });
    match r {
        Ok(rec) => {
            org_moved(&app, id);
            Json(json!({ "record": rec })).into_response()
        }
        Err(e) => org_err(e),
    }
}

/// 1.73: the reader answers a gap (screen 17): their words as a Knowledge
/// page, a handbook line that keeps these theirs, or later.
pub(crate) async fn org_gap(
    State(app): S,
    headers: HeaderMap,
    Path((id, gap)): Path<(i64, i64)>,
    Query(q): Query<std::collections::HashMap<String, String>>,
    Json(b): Json<GapAnswer>,
) -> Response {
    if let Some(no) = refuse_desk(&app, &headers, &q) {
        return no;
    }
    let root = match root_of(&app, id) {
        Ok(r) => r,
        Err(no) => return *no,
    };
    let how = match b.how.as_str() {
        "page" => gap::How::Page {
            title: &b.title,
            text: &b.text,
        },
        "handbook" => gap::How::Handbook { line: &b.text },
        "later" => gap::How::Later,
        _ => {
            return (
                StatusCode::BAD_REQUEST,
                Json(json!({ "error": "how is page, handbook or later" })),
            )
                .into_response()
        }
    };
    let r = app
        .store
        .clocked(|c, now| gap::answer(c, &root, id, gap, &how, now));
    match r {
        Ok(Some(written)) => {
            org_moved(&app, id);
            Json(json!({ "ok": true, "record": written })).into_response()
        }
        Ok(None) => StatusCode::NOT_FOUND.into_response(),
        Err(e) => org_err(e),
    }
}

/// 1.73: the reader takes back what a line of the log did (`record::undo`).
pub(crate) async fn org_undo(
    State(app): S,
    headers: HeaderMap,
    Path((id, line)): Path<(i64, i64)>,
    Query(q): Query<std::collections::HashMap<String, String>>,
) -> Response {
    if let Some(no) = refuse_desk(&app, &headers, &q) {
        return no;
    }
    let root = match root_of(&app, id) {
        Ok(r) => r,
        Err(no) => return *no,
    };
    let r = app
        .store
        .clocked(|c, now| undo::undo(c, &root, id, line, now));
    match r {
        Ok(Some(done)) => {
            org_moved(&app, id);
            Json(json!({ "ok": true, "done": done })).into_response()
        }
        Ok(None) => StatusCode::NOT_FOUND.into_response(),
        Err(e) => org_err(e),
    }
}

/// 1.73: what an agent is handed for the screen the reader is on
/// (`api_org_agent::org_seen_text`), by `?view=` and `?key=`.
pub(crate) async fn org_seen(
    State(app): S,
    headers: HeaderMap,
    Path(id): Path<i64>,
    Query(q): Query<std::collections::HashMap<String, String>>,
) -> Response {
    if let Some(no) = refuse_desk(&app, &headers, &q) {
        return no;
    }
    let (root, name) = match desk_of(&app, id) {
        Ok(r) => r,
        Err(no) => return *no,
    };
    let get = |k: &str| q.get(k).map(String::as_str).unwrap_or("");
    let r = app.store.clocked(|c, now| {
        record::reindex(c, &root, id, now)?;
        org_seen_text(c, &root, id, &name, get("view"), get("key"), now)
    });
    match r {
        Ok(text) => Json(json!({ "text": text })).into_response(),
        Err(e) => org_err(e),
    }
}

/// 1.73: the reader's own search of the records, by `?q=` (screen 24). Every
/// kind: the access table is about agents, not about them.
pub(crate) async fn org_find(
    State(app): S,
    headers: HeaderMap,
    Path(id): Path<i64>,
    Query(q): Query<std::collections::HashMap<String, String>>,
) -> Response {
    if let Some(no) = refuse_desk(&app, &headers, &q) {
        return no;
    }
    let root = match root_of(&app, id) {
        Ok(r) => r,
        Err(no) => return *no,
    };
    let words = q.get("q").cloned().unwrap_or_default();
    let r = app.store.clocked(|c, now| {
        record::reindex(c, &root, id, now)?;
        record::find(c, id, &words, 12)
    });
    match r {
        Ok(hits) => Json(json!({ "hits": hits })).into_response(),
        Err(e) => org_err(e),
    }
}
