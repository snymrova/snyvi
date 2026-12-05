//! 1.71: an organization's records, the agent's side (`crate::record`).
//!
//! Five routes behind the token and a running pane (`agent_pane`), each
//! about the pane's own desk and no other: the brief, a search, one record,
//! what changed, and a proposal. Every one asks the access table first. A
//! feature below Read is left out of what an agent is shown, and said to be
//! left out, so a draft written without it can say so.
//!
//! The one write here is `propose`, and it is the table, not this file,
//! that decides whether it waits or lands (`record::propose`). Nothing here
//! answers a proposal, sets a level, or takes a path: a key is checked
//! against the kinds before it is a file name.

use super::*;
use crate::record::{self, access, propose};

#[derive(Deserialize, Default)]
pub(crate) struct OrgQ {
    #[serde(default)]
    pub(crate) q: String,
    #[serde(default)]
    pub(crate) key: String,
    /// Seconds since the epoch.
    #[serde(default)]
    pub(crate) since: i64,
}

#[derive(Deserialize, Default)]
pub(crate) struct ProposeBody {
    #[serde(flatten)]
    pub(crate) record: RecordBody,
    #[serde(default)]
    pub(crate) why: String,
    /// The keys read to write this.
    #[serde(default)]
    pub(crate) read: Vec<String>,
    /// The agent's name, as its MCP client gave it.
    #[serde(default)]
    pub(crate) by: String,
}

/// The kinds an agent may read on a desk, and the features it may not.
fn shown(
    c: &rusqlite::Connection,
    desk: i64,
) -> anyhow::Result<(Vec<&'static str>, Vec<&'static str>)> {
    let (mut kinds, mut hidden) = (Vec::new(), Vec::new());
    for k in record::KINDS {
        if access::level(c, desk, k.feature)? >= access::Level::Read {
            kinds.push(k.name);
        } else {
            hidden.push(k.feature);
        }
    }
    Ok((kinds, hidden))
}

/// What an agent is handed first (`record::brief`).
pub(crate) async fn pane_org_brief(
    State(app): S,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> Response {
    let placed = match agent_pane(&app, &headers, &id) {
        Ok(p) => p,
        Err(no) => return *no,
    };
    let r = app.store.clocked(|c, now| {
        record::reindex(c, &placed.root, placed.desk_id, now)?;
        record::brief(c, &placed.root, placed.desk_id, &placed.desk_name, now)
    });
    match r {
        Ok(text) => Json(json!({ "text": text })).into_response(),
        Err(e) => org_err(e),
    }
}

/// A search of the records an agent may read.
pub(crate) async fn pane_org_find(
    State(app): S,
    headers: HeaderMap,
    Path(id): Path<String>,
    Query(q): Query<OrgQ>,
) -> Response {
    let placed = match agent_pane(&app, &headers, &id) {
        Ok(p) => p,
        Err(no) => return *no,
    };
    let desk = placed.desk_id;
    let r = app.store.clocked(|c, now| {
        record::reindex(c, &placed.root, desk, now)?;
        let (kinds, hidden) = shown(c, desk)?;
        let hits: Vec<_> = record::find(c, desk, &q.q, 40)?
            .into_iter()
            .filter(|h| kinds.contains(&h.record.kind.as_str()))
            .take(20)
            .collect();
        Ok(json!({ "hits": hits, "not_read": hidden }))
    });
    match r {
        Ok(v) => Json(v).into_response(),
        Err(e) => org_err(e),
    }
}

/// One record whole, when its feature is at Read or above.
pub(crate) async fn pane_org_read(
    State(app): S,
    headers: HeaderMap,
    Path(id): Path<String>,
    Query(q): Query<OrgQ>,
) -> Response {
    let placed = match agent_pane(&app, &headers, &id) {
        Ok(p) => p,
        Err(no) => return *no,
    };
    let desk = placed.desk_id;
    let key = q.key.trim().to_string();
    let Some((kind, _)) = record::parse_key(&key) else {
        return (
            StatusCode::CONFLICT,
            Json(json!({ "error": format!("\"{key}\" is not a record's key; org_find gives keys, like people/meera-shah") })),
        )
            .into_response();
    };
    let r = app.store.clocked(|c, now| {
        if access::level(c, desk, kind.feature)? < access::Level::Read {
            return record::refuse(format!(
                "the access table gives agents no access to {}; say so in your answer rather than guess",
                kind.feature
            ));
        }
        record::reindex(c, &placed.root, desk, now)?;
        record::read(c, &placed.root, desk, &key)
    });
    match r {
        Ok(Some(w)) => Json(json!({ "record": w })).into_response(),
        Ok(None) => (
            StatusCode::CONFLICT,
            Json(json!({ "error": format!("there is no record {key}") })),
        )
            .into_response(),
        Err(e) => org_err(e),
    }
}

/// What changed after `since`, of what an agent may read.
pub(crate) async fn pane_org_changed(
    State(app): S,
    headers: HeaderMap,
    Path(id): Path<String>,
    Query(q): Query<OrgQ>,
) -> Response {
    let placed = match agent_pane(&app, &headers, &id) {
        Ok(p) => p,
        Err(no) => return *no,
    };
    let desk = placed.desk_id;
    let r = app.store.clocked(|c, now| {
        record::reindex(c, &placed.root, desk, now)?;
        let (kinds, hidden) = shown(c, desk)?;
        let changed: Vec<_> = record::changed_since(c, desk, q.since, 100)?
            .into_iter()
            .filter(|r| kinds.contains(&r.kind.as_str()))
            .take(50)
            .collect();
        Ok(json!({ "changed": changed, "not_read": hidden }))
    });
    match r {
        Ok(v) => Json(v).into_response(),
        Err(e) => org_err(e),
    }
}

/// An agent proposes a record, new or changed. The table says whether it
/// waits for the reader or is written; the answer says which.
pub(crate) async fn pane_org_propose(
    State(app): S,
    headers: HeaderMap,
    Path(id): Path<String>,
    Json(b): Json<ProposeBody>,
) -> Response {
    let placed = match agent_pane(&app, &headers, &id) {
        Ok(p) => p,
        Err(no) => return *no,
    };
    let desk = placed.desk_id;
    let d = b.record.draft();
    let from = propose::Asker {
        why: &b.why,
        read: &b.read,
        by: &b.by,
        pane: &id,
    };
    let r = app
        .store
        .clocked(|c, now| propose::propose(c, &placed.root, desk, &d, &from, now));
    match r {
        Ok(propose::Outcome::Waiting(n)) => {
            org_moved(&app, desk);
            (StatusCode::CREATED, Json(json!({ "waiting": n }))).into_response()
        }
        Ok(propose::Outcome::Written(rec)) => {
            org_moved(&app, desk);
            (StatusCode::CREATED, Json(json!({ "written": rec }))).into_response()
        }
        Err(e) => org_err(e),
    }
}
