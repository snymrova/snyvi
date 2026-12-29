//! 1.77: organizations above desks, the window's side (`crate::org`, plan
//! d97a1140ca; 2.6, plan e7ba646c34).
//!
//! The list the left side draws, making one, naming it, moving a desk into
//! it, taking an empty one out of view, and its About. Its keys are the
//! vault's grants (`api_vault`, 1.80). All are the reader's alone, behind
//! the desk gate (the capability). No route an agent can reach makes an
//! organization or moves a desk, because a move hands that desk's agents
//! the organization's keys by name: that is said to the reader before the
//! press (`keys` in the list).

use super::*;
use crate::org;

/// Every organization in view with its desks and the names of its keys: what a move into it would hand over.
pub(crate) fn listed(app: &App) -> serde_json::Value {
    let r = app.store.clocked(|c, now| {
        let mut out = Vec::new();
        for o in org::list(c, &app.paths.data_dir, now)? {
            let keys = org::key_names(c, o.org.id)?;
            let mut v = serde_json::to_value(&o)?;
            v["keys"] = json!(keys);
            out.push(v);
        }
        Ok(out)
    });
    json!(r.unwrap_or_default())
}

/// What an organization refused, in its own words, or an error of ours.
pub(crate) fn org_err(e: anyhow::Error) -> Response {
    match e.downcast_ref::<org::Refused>() {
        Some(r) => (StatusCode::CONFLICT, Json(json!({ "error": r.0 }))).into_response(),
        None => err(e),
    }
}

/// The organizations changed: every window draws its left side again.
fn orgs_moved(app: &App) {
    emit(app, "orgs", json!({}));
    desks_moved(app);
}

pub(crate) async fn orgs(
    State(app): S,
    headers: HeaderMap,
    Query(q): Query<std::collections::HashMap<String, String>>,
) -> Response {
    if let Some(no) = refuse_desk(&app, &headers, &q) {
        return no;
    }
    Json(json!({ "orgs": listed(&app) })).into_response()
}

#[derive(Deserialize, Default)]
pub(crate) struct NewOrgBody {
    /// Left empty it is Personal: the one there is, or a new one.
    #[serde(default)]
    pub(crate) name: String,
    /// Desks to put in it at once, by id: a new user's first desk, or the
    /// ones ticked on the first start of 1.77.
    #[serde(default)]
    pub(crate) desks: Vec<i64>,
}

/// Put one desk in an organization. False when it was there.
fn move_in(c: &rusqlite::Connection, org: i64, desk: i64, now: i64) -> anyhow::Result<bool> {
    if crate::desk::get(c, desk)?.is_none() {
        return org::refuse(format!("there is no desk {desk}"));
    }
    org::place(c, desk, org, now)
}

/// Make an organization, with the desks named in it.
pub(crate) async fn make_org(
    State(app): S,
    headers: HeaderMap,
    Query(q): Query<std::collections::HashMap<String, String>>,
    Json(b): Json<NewOrgBody>,
) -> Response {
    if let Some(no) = refuse_desk(&app, &headers, &q) {
        return no;
    }
    let r = app.store.clocked(|c, now| {
        let id = org::make(c, &b.name, now)?;
        for d in &b.desks {
            move_in(c, id, *d, now)?;
        }
        org::get(c, &app.paths.data_dir, id)
    });
    match r {
        Ok(o) => {
            orgs_moved(&app);
            (StatusCode::CREATED, Json(json!({ "org": o }))).into_response()
        }
        Err(e) => org_err(e),
    }
}

#[derive(Deserialize, Default)]
pub(crate) struct OrgBody {
    /// A new name. Naming Personal makes it an organization like any other.
    #[serde(default)]
    pub(crate) name: Option<String>,
}

/// Name an organization.
pub(crate) async fn set_org(
    State(app): S,
    headers: HeaderMap,
    Path(id): Path<i64>,
    Query(q): Query<std::collections::HashMap<String, String>>,
    Json(b): Json<OrgBody>,
) -> Response {
    if let Some(no) = refuse_desk(&app, &headers, &q) {
        return no;
    }
    let r = app.store.clocked(|c, _| {
        if let Some(name) = &b.name {
            org::rename(c, id, name)?;
        }
        org::get(c, &app.paths.data_dir, id)
    });
    match r {
        Ok(Some(o)) => {
            orgs_moved(&app);
            Json(json!({ "org": o })).into_response()
        }
        Ok(None) => StatusCode::NOT_FOUND.into_response(),
        Err(e) => org_err(e),
    }
}

#[derive(Deserialize, Default)]
pub(crate) struct MoveBody {
    #[serde(default)]
    pub(crate) desk: i64,
}

/// Move a desk into an organization. It leaves the one it was in; its own
/// files stay where they are.
pub(crate) async fn move_desk(
    State(app): S,
    headers: HeaderMap,
    Path(id): Path<i64>,
    Query(q): Query<std::collections::HashMap<String, String>>,
    Json(b): Json<MoveBody>,
) -> Response {
    if let Some(no) = refuse_desk(&app, &headers, &q) {
        return no;
    }
    let r = app.store.clocked(|c, now| {
        if org::get(c, &app.paths.data_dir, id)?.is_none() {
            return Ok(None);
        }
        move_in(c, id, b.desk, now).map(Some)
    });
    match r {
        Ok(Some(moved)) => {
            orgs_moved(&app);
            Json(json!({ "moved": moved })).into_response()
        }
        Ok(None) => StatusCode::NOT_FOUND.into_response(),
        Err(e) => org_err(e),
    }
}

/// Take an organization out of view: only one with no desks, and never
/// Personal. Its folder and every row stay.
pub(crate) async fn remove_org(
    State(app): S,
    headers: HeaderMap,
    Path(id): Path<i64>,
    Query(q): Query<std::collections::HashMap<String, String>>,
) -> Response {
    if let Some(no) = refuse_desk(&app, &headers, &q) {
        return no;
    }
    match app.store.clocked(|c, now| org::remove(c, id, now)) {
        Ok(()) => {
            orgs_moved(&app);
            Json(json!({ "ok": true })).into_response()
        }
        Err(e) => org_err(e),
    }
}

/// The folder of an organization the reader named, or the answer to give.
fn root_of(app: &App, id: i64) -> Result<String, Box<Response>> {
    match app
        .store
        .clocked(|c, _| org::get(c, &app.paths.data_dir, id))
    {
        Ok(Some(o)) => Ok(o.root),
        Ok(None) => Err(Box::new(StatusCode::NOT_FOUND.into_response())),
        Err(e) => Err(Box::new(err(e))),
    }
}

/// What an organization is about (`org::about`), and where its file is.
pub(crate) async fn org_about(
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
    match org::about::read(&root) {
        Ok(text) => Json(json!({ "text": text, "file": org::about::file(&root) })).into_response(),
        Err(e) => err(e),
    }
}

#[derive(Deserialize, Default)]
#[serde(default)]
pub(crate) struct AboutBody {
    text: String,
    /// The text the reader was shown: what changed since is not written over.
    was: String,
}

pub(crate) async fn set_org_about(
    State(app): S,
    headers: HeaderMap,
    Path(id): Path<i64>,
    Query(q): Query<std::collections::HashMap<String, String>>,
    Json(b): Json<AboutBody>,
) -> Response {
    if let Some(no) = refuse_desk(&app, &headers, &q) {
        return no;
    }
    let root = match root_of(&app, id) {
        Ok(r) => r,
        Err(no) => return *no,
    };
    match org::about::write(&root, &b.text, &b.was) {
        Ok(()) => Json(json!({ "ok": true })).into_response(),
        Err(e) => org_err(e),
    }
}
