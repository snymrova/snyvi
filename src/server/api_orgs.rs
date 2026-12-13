//! 1.77: organizations above desks, the window's side (`crate::org`, plan
//! d97a1140ca).
//!
//! Seven routes, each behind the desk gate (the capability): the list the
//! left side draws, making one, naming it or giving it a folder, moving a
//! desk into it, taking an empty one out of view, and keeping or removing a
//! key of its own. They are the reader's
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

/// Keep a key for an organization: every desk in it is started with it, by
/// name, unless the desk has its own of that name. The value goes where a
/// desk's does (`crate::secrets`) and is in no log, event or response.
/// 1.78: Personal keeps keys as any organization does.
pub(crate) async fn add_org_key(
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
    let owner = org::key_owner(id);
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
    orgs_moved(&app);
    Json(json!({ "ok": true, "kept": kept })).into_response()
}

/// Take a key off an organization: the name from the store, the value from
/// wherever it was kept.
pub(crate) async fn remove_org_key(
    State(app): S,
    headers: HeaderMap,
    Path((id, name)): Path<(i64, String)>,
    Query(q): Query<std::collections::HashMap<String, String>>,
) -> Response {
    if let Some(no) = refuse_desk(&app, &headers, &q) {
        return no;
    }
    let owner = org::key_owner(id);
    match app.store.remove_desk_key(owner, &name) {
        Ok(true) => {
            let secrets = app.secrets.clone();
            let _ = tokio::task::spawn_blocking(move || secrets.forget(owner, &name)).await;
            orgs_moved(&app);
            Json(json!({ "ok": true })).into_response()
        }
        Ok(false) => StatusCode::NOT_FOUND.into_response(),
        Err(e) => err(e),
    }
}

/// A key's value for a widget on a desk: the desk's own, else its
/// organization's of the same name, as a panel is started with
/// (`org::keys_for`). A widget of every desk (`desk` 0) is in no
/// organization.
pub(crate) fn widget_key(app: &App, desk: i64, name: &str) -> Option<String> {
    app.secrets.value(desk, name).or_else(|| {
        let org = app
            .store
            .clocked(|c, _| crate::org::id_of(c, desk))
            .ok()
            .filter(|o| *o != 0 && desk != 0)?;
        app.secrets.value(crate::org::key_owner(org), name)
    })
}

/// 1.78: where a key named for a desk is kept: every desk's (0), or the
/// desk's organization's, Personal included. With `own`, a name the desk
/// still holds itself (it differed from its organization's and stayed) is
/// the desk's.
pub(crate) fn key_home(
    app: &App,
    desk: i64,
    every: bool,
    own: Option<&str>,
) -> anyhow::Result<i64> {
    if every {
        return Ok(crate::desk::EVERY_DESK);
    }
    app.store.clocked(|c, now| {
        if let Some(name) = own {
            if org::own_keys(c, desk)?.iter().any(|n| n == name) {
                return Ok(desk);
            }
        }
        Ok(org::key_owner(
            org::of(c, &app.paths.data_dir, desk, now)?.id,
        ))
    })
}

/// 1.78: a key a desk still holds of its own, because it differs from its
/// organization's, becomes the organization's on the reader's word
/// (`org::share_key`).
pub(crate) async fn share_desk_key(
    State(app): S,
    headers: HeaderMap,
    Path((id, name)): Path<(i64, String)>,
    Query(q): Query<std::collections::HashMap<String, String>>,
) -> Response {
    if let Some(no) = refuse_desk(&app, &headers, &q) {
        return no;
    }
    let app2 = app.clone();
    let done =
        tokio::task::spawn_blocking(move || org::share_key(&app2.store, &app2.secrets, id, &name))
            .await;
    match done {
        Ok(Ok(true)) => {
            desks_moved(&app);
            Json(json!({ "ok": true })).into_response()
        }
        Ok(Ok(false)) => StatusCode::NOT_FOUND.into_response(),
        Ok(Err(e)) => err(e),
        Err(e) => err(anyhow::anyhow!("moving the key: {e}")),
    }
}
