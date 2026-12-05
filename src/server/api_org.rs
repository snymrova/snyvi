//! 1.71: an organization's records, the page's side (`crate::record`).
//!
//! Five routes, each behind `refuse_desk` like every write on a desk: the
//! records with what waits and what happened, one record whole, the
//! reader's own save, their yes or no to a proposal, and a row of the
//! access table. The last two are the reader's alone: no route an agent
//! can reach (`api_org_agent`) answers a proposal or sets a level.
//!
//! The desk's folder is looked up before the store is locked, never inside
//! the lock: `clocked` holds the one connection, and a second call into the
//! store from within it would wait on itself.

use super::*;
use crate::record::{self, access, log, propose, Draft, Refused};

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
}

impl RecordBody {
    pub(crate) fn draft(self) -> Draft {
        Draft {
            kind: self.kind,
            slug: self.slug,
            title: self.title,
            state: self.state,
            body: self.body,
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
}

#[derive(Deserialize, Default)]
pub(crate) struct AccessBody {
    #[serde(default)]
    pub(crate) feature: String,
    /// "none", "read", "propose" or "do".
    #[serde(default)]
    pub(crate) level: String,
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
    match app.store.desk(id) {
        Ok(Some(d)) => Ok(d.root),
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
    let root = match root_of(&app, id) {
        Ok(r) => r,
        Err(no) => return *no,
    };
    let r = app.store.clocked(|c, now| {
        record::reindex(c, &root, id, now)?;
        Ok(json!({
            "records": record::list(c, id)?,
            "proposals": propose::waiting(c, id)?,
            "access": access::table(c, id)?,
            "log": log::recent(c, id, 50)?,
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
        record::read(c, &root, id, &key)
    });
    match r {
        Ok(Some(w)) => Json(json!({ "record": w })).into_response(),
        Ok(None) => StatusCode::NOT_FOUND.into_response(),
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
    let r = app
        .store
        .clocked(|c, now| propose::answer(c, &root, id, proposal, b.yes, &b.said, now));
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
    let Some(to) = access::Level::named(b.level.trim()) else {
        return (
            StatusCode::BAD_REQUEST,
            Json(json!({ "error": "a level is none, read, propose or do" })),
        )
            .into_response();
    };
    let feature = b.feature.trim().to_string();
    let r = app.store.clocked(|c, now| {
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
