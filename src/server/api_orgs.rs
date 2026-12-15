//! 1.77: organizations above desks, the window's side (`crate::org`, plan
//! d97a1140ca).
//!
//! Five routes, each behind the desk gate (the capability): the list the
//! left side draws, making one, naming it or giving it a folder, moving a
//! desk into it, and taking an empty one out of view. Its keys are the
//! vault's grants (`api_vault`, 1.80). They are the reader's
//! alone. No route an agent can reach makes an organization or moves a desk,
//! because a move hands that desk's agents the organization's records, its
//! keys by name and how far it may send: that is said to the reader before
//! the press (`hands` in the list) and written in the organization's log
//! after it.
//!
//! The routes about what an organization holds keep their
//! `/api/desks/{id}/org/...` paths (`api_org`): a desk names its
//! organization.

use super::*;
use crate::org;
use crate::record::log;

/// Every organization in view with its desks, what waits in it, and the
/// names of its keys: what a move into it would hand over.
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

/// Put one desk in an organization and write the move in its log, with the
/// keys it handed over by name. Nothing is written when it was there.
fn move_in(c: &rusqlite::Connection, org: i64, desk: i64, now: i64) -> anyhow::Result<bool> {
    let Some(d) = crate::desk::get(c, desk)? else {
        return crate::record::refuse(format!("there is no desk {desk}"));
    };
    if !org::place(c, desk, org, now)? {
        return Ok(false);
    }
    let keys = org::key_names(c, org)?;
    let why = if keys.is_empty() {
        "its agents read this organization's records".to_string()
    } else {
        format!(
            "its agents read this organization's records and can use its keys: {}",
            keys.join(", ")
        )
    };
    log::add(
        c,
        &log::Entry {
            desk: org,
            who: "you",
            act: "moved in",
            title: &d.name,
            why: &why,
            ..Default::default()
        },
        now,
    )?;
    Ok(true)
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
    /// A folder for its records, whole; empty goes back to snyvi's own.
    #[serde(default)]
    pub(crate) root: Option<String>,
    /// The reader was told the folder is inside a git repository and said
    /// yes: it is written into that repository's exclude file.
    #[serde(default)]
    pub(crate) in_repo: bool,
}

/// Name an organization, or give its records another folder.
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
        if let Some(root) = &b.root {
            org::set_root(c, id, root, b.in_repo)?;
        }
        org::get(c, &app.paths.data_dir, id)
    });
    match r {
        Ok(Some(o)) => {
            orgs_moved(&app);
            org_moved(&app, id);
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
/// files stay where they are, and the organization it left keeps its records.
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
            org_moved(&app, id);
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
