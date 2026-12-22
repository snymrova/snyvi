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
//! 1.77: the desk in each path names its organization (`org_id`), and from
//! there on a handler's `id` is the organization's.
//!
//! The folder is looked up before the store is locked, never inside
//! the lock: `clocked` holds the one connection, and a second call into the
//! store from within it would wait on itself.

use super::*;
use crate::org;
use crate::record::{
    self, access, fields, gap, log, out, propose, run, talk, task, undo, Draft, Refused,
};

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

/// The records of an organization moved: the page reads them again. 1.77:
/// the event names the organization, where it named a desk.
pub(crate) fn org_moved(app: &App, org: i64) {
    emit(app, "org", json!({ "org": org }));
}

/// 1.77: the organization of the desk a route names, or the 404 to answer
/// with. Every route here keeps its `/api/desks/{id}/org/...` path, and this
/// is where the desk in it becomes its organization (`org::of`); what a
/// handler calls `id` from then on is the organization's.
pub(crate) fn org_id(app: &App, desk: i64) -> Result<i64, Box<Response>> {
    match app.store.desk(desk) {
        Ok(Some(_)) => {}
        Ok(None) => return Err(Box::new(StatusCode::NOT_FOUND.into_response())),
        Err(e) => return Err(Box::new(err(e))),
    }
    app.store
        .clocked(|c, now| Ok(org::of(c, &app.paths.data_dir, desk, now)?.id))
        .map_err(|e| Box::new(err(e)))
}

/// An organization's folder, or the 404 to answer with.
fn root_of(app: &App, id: i64) -> Result<String, Box<Response>> {
    desk_of(app, id).map(|(root, _)| root)
}

/// An organization's folder and name, or the 404 to answer with. (The name
/// is from when an organization was a desk.)
fn desk_of(app: &App, id: i64) -> Result<(String, String), Box<Response>> {
    match app
        .store
        .clocked(|c, _| org::get(c, &app.paths.data_dir, id))
    {
        Ok(Some(o)) => Ok((o.root, o.name)),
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
    let id = match org_id(&app, id) {
        Ok(i) => i,
        Err(no) => return *no,
    };
    let (root, name) = match desk_of(&app, id) {
        Ok(r) => r,
        Err(no) => return *no,
    };
    let r = app.store.clocked(|c, now| {
        record::reindex(c, &root, id, now)?;
        // When the reader first looked at it (`run::open`).
        run::open(c, id, now)?;
        // 1.78: each kind's field list and each desk's record, where missing.
        org::lay_fields(c, &root, id, now)?;
        Ok(json!({
            // 1.77: the organization itself, its desks by id, and which
            // desk each thing waiting came from.
            "org": org::get(c, &app.paths.data_dir, id)?,
            "desks": org::desks(c, id)?,
            "tags": org::tags(c, id)?,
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
            // 1.75: what leaves the organization, a row a service that sends.
            "out": out::table(c, id, now)?,
            "proposals": propose::waiting(c, id)?,
            // 2.4: the kinds the business named itself, and the batches
            // (a sheet brought in, a pack) that wait for a yes.
            "kinds": record::kind::all(c, &root, id)?,
            "batches": record::batch::waiting(c, id)?,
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
    let id = match org_id(&app, id) {
        Ok(i) => i,
        Err(no) => return *no,
    };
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
            // 1.78: its kind's fields, filled or not, and who filled each.
            "fields": fields::shown(c, &root, id, &w.record, now)?,
            "record": w,
        })))
    });
    match r {
        Ok(Some(mut v)) => {
            // 2.2: the body drawn as a document is (bold, tables, links,
            // code), by the same renderer and its sanitizer, outside the
            // store's lock. The page read five marks of Markdown by itself.
            let html = v["record"]["body"].as_str().map(|b| {
                app.renderer
                    .render(crate::render::Kind::Markdown, None, &linked(b))
            });
            v["html"] = json!(html);
            Json(v).into_response()
        }
        Ok(None) => StatusCode::NOT_FOUND.into_response(),
        Err(e) => org_err(e),
    }
}

/// A body's `[[people/meera-shah]]` as a Markdown link the page makes a
/// button of (`#org:` and the key). Only what can be a key is touched.
pub(crate) fn linked(body: &str) -> String {
    let mut out = String::with_capacity(body.len() + 32);
    let mut rest = body;
    while let Some(a) = rest.find("[[") {
        let Some(b) = rest[a + 2..].find("]]") else {
            break;
        };
        let (key, end) = (&rest[a + 2..a + 2 + b], a + b + 4);
        out.push_str(&rest[..a]);
        let keyish = !key.is_empty()
            && key.len() <= 120
            && key
                .bytes()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'-' | b'/' | b'_'));
        if keyish {
            out.push_str(&format!("[{key}](#org:{key})"));
        } else {
            out.push_str(&rest[a..end]);
        }
        rest = &rest[end..];
    }
    out.push_str(rest);
    out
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
    let id = match org_id(&app, id) {
        Ok(i) => i,
        Err(no) => return *no,
    };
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
    let id = match org_id(&app, id) {
        Ok(i) => i,
        Err(no) => return *no,
    };
    let root = match root_of(&app, id) {
        Ok(r) => r,
        Err(no) => return *no,
    };
    let d = b.draft();
    let r = app.store.clocked(|c, now| {
        // 1.78: what its fields said before, so those the reader moved are theirs.
        let was = record::settle(&d)
            .ok()
            .and_then(|s| record::read(c, &root, id, &s.key).ok().flatten())
            .map(|w| w.record.facts)
            .unwrap_or_default();
        let w = record::write(c, &root, id, &d, "you", now)?;
        fields::saved(c, &root, id, &was, &w.record, now)?;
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

#[derive(Deserialize, Default)]
pub(crate) struct BatchBody {
    /// `sample`, `rest` or `no`.
    #[serde(default)]
    pub(crate) say: String,
    #[serde(default)]
    pub(crate) said: String,
}

/// 2.4: the reader's answer to a batch (`record::batch`): write the sample,
/// write the rest, or no more of it.
pub(crate) async fn org_batch(
    State(app): S,
    headers: HeaderMap,
    Path((id, batch)): Path<(i64, i64)>,
    Query(q): Query<std::collections::HashMap<String, String>>,
    Json(b): Json<BatchBody>,
) -> Response {
    if let Some(no) = refuse_desk(&app, &headers, &q) {
        return no;
    }
    let id = match org_id(&app, id) {
        Ok(i) => i,
        Err(no) => return *no,
    };
    let root = match root_of(&app, id) {
        Ok(r) => r,
        Err(no) => return *no,
    };
    let say = match b.say.as_str() {
        "sample" => record::batch::Say::Sample,
        "rest" => record::batch::Say::Rest,
        "no" => record::batch::Say::No,
        _ => return StatusCode::BAD_REQUEST.into_response(),
    };
    let r = app.store.clocked(|c, now| {
        record::reindex(c, &root, id, now)?;
        record::batch::answer(c, &root, id, batch, say, &b.said, now)
    });
    match r {
        Ok(Some(done)) => {
            org_moved(&app, id);
            Json(json!({ "ok": true, "done": done })).into_response()
        }
        Ok(None) => StatusCode::NOT_FOUND.into_response(),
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
    let id = match org_id(&app, id) {
        Ok(i) => i,
        Err(no) => return *no,
    };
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
    let id = match org_id(&app, id) {
        Ok(i) => i,
        Err(no) => return *no,
    };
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
    let id = match org_id(&app, id) {
        Ok(i) => i,
        Err(no) => return *no,
    };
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
    let id = match org_id(&app, id) {
        Ok(i) => i,
        Err(no) => return *no,
    };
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

#[derive(Deserialize, Default)]
pub(crate) struct ForBody {
    #[serde(default)]
    pub(crate) key: String,
    /// A desk's name; empty for any desk.
    #[serde(default)]
    pub(crate) desk: String,
}

/// 1.77: the reader says which desk a task, a routine or a conversation is
/// for (`record::route`). Only an agent on that desk is handed it.
pub(crate) async fn org_for(
    State(app): S,
    headers: HeaderMap,
    Path(id): Path<i64>,
    Query(q): Query<std::collections::HashMap<String, String>>,
    Json(b): Json<ForBody>,
) -> Response {
    if let Some(no) = refuse_desk(&app, &headers, &q) {
        return no;
    }
    let id = match org_id(&app, id) {
        Ok(i) => i,
        Err(no) => return *no,
    };
    let root = match root_of(&app, id) {
        Ok(r) => r,
        Err(no) => return *no,
    };
    let r = app.store.clocked(|c, now| {
        record::reindex(c, &root, id, now)?;
        record::route::set(c, &root, id, b.key.trim(), &b.desk, now)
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
    let id = match org_id(&app, id) {
        Ok(i) => i,
        Err(no) => return *no,
    };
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
    let id = match org_id(&app, id) {
        Ok(i) => i,
        Err(no) => return *no,
    };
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
    let id = match org_id(&app, id) {
        Ok(i) => i,
        Err(no) => return *no,
    };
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
    let id = match org_id(&app, id) {
        Ok(i) => i,
        Err(no) => return *no,
    };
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

#[derive(Deserialize, Default)]
pub(crate) struct TalkBody {
    /// "paste", "send", "take_back", "change", "back", "myself", "no_reply",
    /// "reopen" or "regret".
    #[serde(default)]
    pub(crate) act: String,
    #[serde(default)]
    pub(crate) key: String,
    /// With send: several at once, each as if pressed alone.
    #[serde(default)]
    pub(crate) keys: Vec<String>,
    /// With paste: the message. With change: the reply.
    #[serde(default)]
    pub(crate) text: String,
    /// With back: what is wrong with the draft.
    #[serde(default)]
    pub(crate) say: String,
    /// With paste: who wrote it, and through what.
    #[serde(default)]
    pub(crate) from: String,
    #[serde(default)]
    pub(crate) channel: String,
}

/// 1.75: the reader's presses on a conversation (screens 9 and 21): keep a
/// message they were sent, ask for a reply to be sent, take that back,
/// change the words, send it back to an agent, or close it. The press on
/// Send sends nothing: it is a request an agent picks up (`record::talk`).
pub(crate) async fn org_talk(
    State(app): S,
    headers: HeaderMap,
    Path(id): Path<i64>,
    Query(q): Query<std::collections::HashMap<String, String>>,
    Json(b): Json<TalkBody>,
) -> Response {
    if let Some(no) = refuse_desk(&app, &headers, &q) {
        return no;
    }
    let id = match org_id(&app, id) {
        Ok(i) => i,
        Err(no) => return *no,
    };
    let root = match root_of(&app, id) {
        Ok(r) => r,
        Err(no) => return *no,
    };
    let act = match b.act.as_str() {
        "paste" => None,
        "send" => Some(talk::Mine::Send),
        "take_back" => Some(talk::Mine::TakeBack),
        "change" => Some(talk::Mine::Change { text: &b.text }),
        "back" => Some(talk::Mine::Back { say: &b.say }),
        "myself" => Some(talk::Mine::Myself),
        "no_reply" => Some(talk::Mine::NoReply),
        "reopen" => Some(talk::Mine::Reopen),
        "regret" => Some(talk::Mine::Regret),
        _ => return StatusCode::BAD_REQUEST.into_response(),
    };
    let mut keys: Vec<&str> = b.keys.iter().map(|k| k.trim()).collect();
    if keys.is_empty() {
        keys.push(b.key.trim());
    }
    let r = app.store.clocked(|c, now| {
        record::reindex(c, &root, id, now)?;
        let Some(act) = &act else {
            let m = talk::Came {
                from: &b.from,
                channel: &b.channel,
                text: &b.text,
                ..Default::default()
            };
            return Ok(vec![talk::paste(c, &root, id, &m, now)?]);
        };
        keys.iter()
            .take(50)
            .map(|k| talk::mine(c, &root, id, k, act, now))
            .collect()
    });
    match r {
        Ok(recs) => {
            org_moved(&app, id);
            Json(json!({ "record": recs.first(), "records": recs })).into_response()
        }
        Err(e) => org_err(e),
    }
}

#[derive(Deserialize, Default)]
pub(crate) struct OutBody {
    #[serde(default)]
    pub(crate) service: String,
    /// "nothing", "ask" or "own". Left out, the level stays.
    #[serde(default)]
    pub(crate) level: String,
    #[serde(default)]
    pub(crate) per_day: Option<i64>,
    #[serde(default)]
    pub(crate) from_hour: Option<i64>,
    #[serde(default)]
    pub(crate) to_hour: Option<i64>,
    #[serde(default)]
    pub(crate) back_after: Option<i64>,
    /// With own: for a week, then the row asks again.
    #[serde(default)]
    pub(crate) trial: bool,
}

/// 1.75: the reader sets how far a reply may go through a service (screen
/// 26), and the limits of "on its own". Logged, with what it was. No route
/// an agent can reach does this.
pub(crate) async fn org_out(
    State(app): S,
    headers: HeaderMap,
    Path(id): Path<i64>,
    Query(q): Query<std::collections::HashMap<String, String>>,
    Json(b): Json<OutBody>,
) -> Response {
    if let Some(no) = refuse_desk(&app, &headers, &q) {
        return no;
    }
    let id = match org_id(&app, id) {
        Ok(i) => i,
        Err(no) => return *no,
    };
    let level = out::Out::named(b.level.trim());
    if level.is_none() && !b.level.trim().is_empty() {
        return (
            StatusCode::BAD_REQUEST,
            Json(json!({ "error": "a level is nothing, ask or own" })),
        )
            .into_response();
    }
    let set = out::Set {
        level,
        per_day: b.per_day,
        from_hour: b.from_hour,
        to_hour: b.to_hour,
        back_after: b.back_after,
        trial: b.trial,
    };
    let service = b.service.trim().to_string();
    let r = app.store.clocked(|c, now| {
        let Some((was, to)) = out::set(c, id, &service, &set, now)? else {
            return Ok(false);
        };
        if was != to {
            log::add(
                c,
                &log::Entry {
                    desk: id,
                    who: "you",
                    act: "outward",
                    title: &service,
                    why: &format!(
                        "{} to {}{}",
                        was.words(),
                        to.words(),
                        if set.trial { ", for a week" } else { "" }
                    ),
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

/// 1.75, Replay (screen 27): by `?feature=`, the last ten proposals the
/// reader answered there, to set beside what Do would have written; by
/// `?service=`, the last thirty replies that went out through it and
/// whether they went as drafted. It only reads.
pub(crate) async fn org_replay(
    State(app): S,
    headers: HeaderMap,
    Path(id): Path<i64>,
    Query(q): Query<std::collections::HashMap<String, String>>,
) -> Response {
    if let Some(no) = refuse_desk(&app, &headers, &q) {
        return no;
    }
    let id = match org_id(&app, id) {
        Ok(i) => i,
        Err(no) => return *no,
    };
    let get = |k: &str| q.get(k).map(String::as_str).unwrap_or("");
    let skip: usize = get("skip").parse().unwrap_or(0);
    let r = app.store.clocked(|c, _| {
        Ok(if get("service").is_empty() {
            json!({ "proposals": propose::replay(c, id, get("feature"), 10, skip)? })
        } else {
            json!({ "went": out::went(c, id, get("service"), 30)? })
        })
    });
    match r {
        Ok(v) => Json(v).into_response(),
        Err(e) => org_err(e),
    }
}

#[derive(Deserialize, Default)]
pub(crate) struct FieldBody {
    #[serde(default)]
    pub(crate) key: String,
    #[serde(default)]
    pub(crate) field: String,
    /// What the reader typed. Left out: what is there is right.
    #[serde(default)]
    pub(crate) value: Option<String>,
}

/// 1.78: the reader's hand on one field of one record: a value of their
/// own, or their word that what an agent set is right (`fields::mine`).
pub(crate) async fn org_field(
    State(app): S,
    headers: HeaderMap,
    Path(id): Path<i64>,
    Query(q): Query<std::collections::HashMap<String, String>>,
    Json(b): Json<FieldBody>,
) -> Response {
    if let Some(no) = refuse_desk(&app, &headers, &q) {
        return no;
    }
    let id = match org_id(&app, id) {
        Ok(i) => i,
        Err(no) => return *no,
    };
    let root = match root_of(&app, id) {
        Ok(r) => r,
        Err(no) => return *no,
    };
    let r = app.store.clocked(|c, now| {
        fields::mine(
            c,
            &root,
            id,
            b.key.trim(),
            &b.field,
            b.value.as_deref(),
            now,
        )
    });
    match r {
        Ok(Some(rec)) => {
            org_moved(&app, id);
            Json(json!({ "ok": true, "record": rec })).into_response()
        }
        Ok(None) => StatusCode::NOT_FOUND.into_response(),
        Err(e) => org_err(e),
    }
}

#[cfg(test)]
mod drawn {
    use super::linked;

    #[test]
    fn a_bodys_double_brackets_become_links_only_where_they_hold_a_key() {
        assert_eq!(
            linked("See [[people/meera-shah]] and [[goals/a_b]]."),
            "See [people/meera-shah](#org:people/meera-shah) and [goals/a_b](#org:goals/a_b)."
        );
        // What could not be a key is left as it was written.
        for same in ["[[not a key]]", "[[x](y)]]", "[[open", "[[]]", "plain"] {
            assert_eq!(linked(same), same);
        }
    }

    #[test]
    fn a_drawn_body_keeps_no_script_and_no_handler() {
        let r = crate::render::Renderer::new();
        let html = r.render(
            crate::render::Kind::Markdown,
            None,
            &linked("**Bold** [[people/a]]\n\n<script>alert(1)</script>\n\n<img src=x onerror=alert(1)>\n\n[js](javascript:alert(1))"),
        );
        assert!(html.contains("<strong>Bold</strong>"), "{html}");
        assert!(html.contains("href=\"#org:people/a\""), "{html}");
        assert!(
            !html.contains("<script") && !html.contains("onerror") && !html.contains("javascript:"),
            "{html}"
        );
    }
}
