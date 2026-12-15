//! 1.80: the key vault, the window's side (`crate::vault`, plan c1a25954f1).
//!
//! Every key is kept here once and granted to organizations; an
//! organization narrows a key to some of its desks. These routes are the
//! reader's alone, behind the desk gate (the capability): no route an agent
//! can reach keeps a key, grants one or reads a value. An agent's token
//! reads only a value its desk was given (`/api/panes/{id}/keys/{name}`).
//!
//! A value goes from the paste to the keychain (or the 0600 file) and is in
//! no row, log, event or response; `kept` says where it went.

use super::*;
use crate::vault;

/// The vault's page: every key in view with its grants, the clashes there
/// are, and each organization with its open desks.
pub(crate) async fn vault_page(
    State(app): S,
    headers: HeaderMap,
    Query(q): Query<std::collections::HashMap<String, String>>,
) -> Response {
    if let Some(no) = refuse_desk(&app, &headers, &q) {
        return no;
    }
    match app.store.clocked(|c, _| vault::page(c)) {
        Ok(v) => Json(v).into_response(),
        Err(e) => err(e),
    }
}

/// The keys changed: every window reads its desks, its organizations and
/// the vault again.
fn vault_moved(app: &App) {
    emit(app, "orgs", json!({}));
    desks_moved(app);
}

fn bad(why: impl Into<String>) -> Response {
    (
        StatusCode::UNPROCESSABLE_ENTITY,
        Json(json!({ "error": why.into() })),
    )
        .into_response()
}

/// A value as pasted: one line, up to 4 KB.
fn value_of(v: &str) -> Result<String, &'static str> {
    let v = v.trim().to_string();
    if v.is_empty() || v.len() > 4096 {
        return Err("a key is one line, up to 4 KB");
    }
    Ok(v)
}

/// Keep a new key: its row and grants first, refused before any value is
/// kept when a desk would get two of its name, then the value under its
/// account. A key an agent asked for by name is in now: its turns are
/// settled on every desk it reaches, and each agent hears it at its next
/// prompt (audit e0a854b732, B5).
pub(crate) async fn keep_new(app: &App, n: &vault::New<'_>, value: String) -> Response {
    let made = app.store.clocked(|c, now| vault::add(c, n, now));
    let (id, account) = match made {
        Ok(m) => m,
        Err(e) => return org_err(e),
    };
    let secrets = app.secrets.clone();
    let kept =
        match tokio::task::spawn_blocking(move || secrets.keep_account(&account, &value)).await {
            Ok(Ok(kept)) => kept,
            Ok(Err(e)) => {
                let _ = app.store.clocked(|c, now| vault::remove(c, id, now));
                return err(e);
            }
            Err(e) => {
                let _ = app.store.clocked(|c, now| vault::remove(c, id, now));
                return err(anyhow::anyhow!("keeping the key: {e}"));
            }
        };
    let name = n.name.to_string();
    let settled = app.store.clocked(|c, now| {
        let mut desks = Vec::new();
        for d in crate::desk::list(c)? {
            if vault::for_desk(c, d.id)?.iter().any(|k| k.id == id)
                && crate::thread::settle_key(c, d.id, &name, now)? > 0
            {
                desks.push(d.id);
            }
        }
        Ok(desks)
    });
    for d in settled.unwrap_or_default() {
        notes_moved(app, d);
    }
    vault_moved(app);
    Json(json!({ "ok": true, "id": id, "kept": kept })).into_response()
}

#[derive(Deserialize)]
pub(crate) struct NewKeyBody {
    name: String,
    value: String,
    #[serde(default)]
    label: String,
    #[serde(default)]
    provider: String,
    #[serde(default)]
    every_org: bool,
    /// Granted for all their desks.
    #[serde(default)]
    orgs: Vec<i64>,
}

/// Keep a key in the vault, granted to the organizations named.
pub(crate) async fn add_vault_key(
    State(app): S,
    headers: HeaderMap,
    Query(q): Query<std::collections::HashMap<String, String>>,
    Json(b): Json<NewKeyBody>,
) -> Response {
    if let Some(no) = refuse_desk(&app, &headers, &q) {
        return no;
    }
    let name = b.name.trim();
    if let Err(why) = crate::secrets::valid_name(name) {
        return bad(why);
    }
    let value = match value_of(&b.value) {
        Ok(v) => v,
        Err(why) => return bad(why),
    };
    let n = vault::New {
        name,
        label: &b.label,
        provider: &b.provider,
        every_org: b.every_org,
        orgs: &b.orgs,
        only: None,
    };
    keep_new(&app, &n, value).await
}

#[derive(Deserialize, Default)]
pub(crate) struct EditKeyBody {
    #[serde(default)]
    label: Option<String>,
    /// A new value, kept where the old one was.
    #[serde(default)]
    value: Option<String>,
    #[serde(default)]
    every_org: Option<bool>,
}

/// A key's label, its value replaced, or whether it is for every
/// organization.
pub(crate) async fn edit_vault_key(
    State(app): S,
    headers: HeaderMap,
    Path(id): Path<i64>,
    Query(q): Query<std::collections::HashMap<String, String>>,
    Json(b): Json<EditKeyBody>,
) -> Response {
    if let Some(no) = refuse_desk(&app, &headers, &q) {
        return no;
    }
    let value = match b.value.as_deref().map(value_of).transpose() {
        Ok(v) => v,
        Err(why) => return bad(why),
    };
    if let Err(e) = app
        .store
        .clocked(|c, _| vault::edit(c, id, b.label.as_deref(), b.every_org))
    {
        return org_err(e);
    }
    let mut kept = None;
    if let Some(value) = value {
        let Ok(Some(account)) = app.store.clocked(|c, _| vault::account(c, id)) else {
            return StatusCode::NOT_FOUND.into_response();
        };
        let secrets = app.secrets.clone();
        kept = match tokio::task::spawn_blocking(move || secrets.keep_account(&account, &value))
            .await
        {
            Ok(Ok(k)) => Some(k),
            Ok(Err(e)) => return err(e),
            Err(e) => return err(anyhow::anyhow!("keeping the key: {e}")),
        };
    }
    vault_moved(&app);
    Json(json!({ "ok": true, "kept": kept })).into_response()
}

/// A key out of the vault, and its value forgotten. The window held the row
/// for its Undo before asking, so this is the end of it.
pub(crate) async fn remove_vault_key(
    State(app): S,
    headers: HeaderMap,
    Path(id): Path<i64>,
    Query(q): Query<std::collections::HashMap<String, String>>,
) -> Response {
    if let Some(no) = refuse_desk(&app, &headers, &q) {
        return no;
    }
    match app.store.clocked(|c, now| vault::remove(c, id, now)) {
        Ok(Some(account)) => {
            let secrets = app.secrets.clone();
            let _ = tokio::task::spawn_blocking(move || secrets.forget_account(&account)).await;
            vault_moved(&app);
            Json(json!({ "ok": true })).into_response()
        }
        Ok(None) => StatusCode::NOT_FOUND.into_response(),
        Err(e) => err(e),
    }
}

#[derive(Deserialize)]
pub(crate) struct GrantBody {
    org: i64,
    /// Off takes the grant back.
    on: bool,
    /// For all the organization's desks; otherwise `desks`.
    #[serde(default = "yes")]
    all: bool,
    #[serde(default)]
    desks: Vec<i64>,
}

fn yes() -> bool {
    true
}

/// A key granted to an organization (for all its desks or some), or taken
/// back from it.
pub(crate) async fn grant_vault_key(
    State(app): S,
    headers: HeaderMap,
    Path(id): Path<i64>,
    Query(q): Query<std::collections::HashMap<String, String>>,
    Json(b): Json<GrantBody>,
) -> Response {
    if let Some(no) = refuse_desk(&app, &headers, &q) {
        return no;
    }
    let to = b.on.then_some((b.all, b.desks.as_slice()));
    match app
        .store
        .clocked(|c, now| vault::grant(c, id, b.org, to, now))
    {
        Ok(()) => {
            vault_moved(&app);
            Json(json!({ "ok": true })).into_response()
        }
        Err(e) => org_err(e),
    }
}
