//! 1.76: routines, skills, the weekly review, learned rules, settings and
//! the page of all organizations (`record::routine`, `record::review`).
//!
//! Four routes are the window's, behind the capability: what the Routines
//! screens show, the reader's presses on a routine or a skill, taking an
//! organization out of view, and what needs the reader in each one. Two are
//! an agent's, behind the token and a running pane: start the routine that
//! is due and report on it, and read the week, write its review or propose
//! a rule. Nothing an agent can reach switches a routine on, answers a
//! rule, or reads another desk's organization: a pane's desk is its own.
//! The daemon starts no agent and runs no step; it says what is due.

use super::*;
use crate::record::{self, review, routine, script, task};

/// 1.77: the organization of the desk a route names, and its folder.
fn folder_of(app: &App, desk: i64) -> Result<(i64, String), Box<Response>> {
    let id = org_id(app, desk)?;
    match app
        .store
        .clocked(|c, _| crate::org::get(c, &app.paths.data_dir, id))
    {
        Ok(Some(o)) => Ok((id, o.root)),
        Ok(None) => Err(Box::new(StatusCode::NOT_FOUND.into_response())),
        Err(e) => Err(Box::new(err(e))),
    }
}

/// What Routines, Skills, the review, the rules and Settings show.
pub(crate) async fn org_run(
    State(app): S,
    headers: HeaderMap,
    Path(id): Path<i64>,
    Query(q): Query<std::collections::HashMap<String, String>>,
) -> Response {
    if let Some(no) = refuse_desk(&app, &headers, &q) {
        return no;
    }
    let (id, root) = match folder_of(&app, id) {
        Ok(r) => r,
        Err(no) => return *no,
    };
    let (files, bytes) = review::holds(&root);
    let r = app.store.clocked(|c, now| {
        Ok(json!({
            "routines": routine::table(c, &root, id, now)?,
            // 1.78: each script routine's file, whether it is allowed as it is, and its first lines.
            "scripts": record::list(c, id)?
                .iter()
                .filter(|r| r.kind == "routine")
                .filter_map(|r| script::sheet(c, id, r).transpose().map(|s| s.map(|s| (r.key.clone(), s))))
                .collect::<anyhow::Result<std::collections::BTreeMap<_, _>>>()?,
            "uses": routine::uses(c, id)?,
            "rules": review::rules(c, id)?,
            "fixes": review::corrections(c, &root, id, now)?.len(),
            "week": review::week(c, id, now)?,
            "folder": root,
            "files": files,
            "bytes": bytes,
            "now": now,
        }))
    });
    match r {
        Ok(v) => Json(v).into_response(),
        Err(e) => org_err(e),
    }
}

#[derive(Deserialize, Default)]
pub(crate) struct RoutineBody {
    /// on, off, pause, resume, now, when, starters, and 1.78 allow (a script routine's file).
    #[serde(default)]
    pub(crate) act: String,
    #[serde(default)]
    pub(crate) key: String,
    /// With when: `daily 08:00` and the like.
    #[serde(default)]
    pub(crate) when: String,
    /// With starters: `routine` or `skill`.
    #[serde(default)]
    pub(crate) what: String,
}

/// The reader's presses on a routine or a skill: the switch, pause, "Run
/// now", when it is due, and the starting set.
pub(crate) async fn org_routine(
    State(app): S,
    headers: HeaderMap,
    Path(id): Path<i64>,
    Query(q): Query<std::collections::HashMap<String, String>>,
    Json(b): Json<RoutineBody>,
) -> Response {
    if let Some(no) = refuse_desk(&app, &headers, &q) {
        return no;
    }
    let (id, root) = match folder_of(&app, id) {
        Ok(r) => r,
        Err(no) => return *no,
    };
    let act = match b.act.as_str() {
        "starters" | "allow" => None,
        "on" => Some(routine::Mine::On),
        "off" => Some(routine::Mine::Off),
        "pause" => Some(routine::Mine::Pause),
        "resume" => Some(routine::Mine::Resume),
        "now" => Some(routine::Mine::Now),
        "when" => Some(routine::Mine::When(&b.when)),
        _ => return StatusCode::BAD_REQUEST.into_response(),
    };
    let r = app.store.clocked(|c, now| {
        record::reindex(c, &root, id, now)?;
        let Some(act) = &act else {
            if b.act == "allow" {
                return Ok(json!({ "record": script::allow(c, &root, id, b.key.trim(), now)? }));
            }
            let n = routine::starters(c, &root, id, b.what.trim(), now)?;
            return Ok(json!({ "added": n }));
        };
        let rec = routine::mine(c, &root, id, b.key.trim(), act, now)?;
        Ok(json!({ "record": rec }))
    });
    match r {
        Ok(v) => {
            org_moved(&app, id);
            Json(v).into_response()
        }
        Err(e) => org_err(e),
    }
}

/// The reader takes this desk's organization out of view (screen 31).
/// 1.77: that is `org::remove`, which lets only an empty one go, and the
/// desk named here is in it, so this answers in words with what to do first.
/// `POST /api/orgs/{id}/remove` is the route the window uses.
pub(crate) async fn org_leave(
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
    match app.store.clocked(|c, now| crate::org::remove(c, id, now)) {
        Ok(()) => {
            org_moved(&app, id);
            Json(json!({ "ok": true })).into_response()
        }
        Err(e) => org_err(e),
    }
}

/// What needs the reader in each organization (screen 15): a card a named
/// organization.
pub(crate) async fn org_all(
    State(app): S,
    headers: HeaderMap,
    Query(q): Query<std::collections::HashMap<String, String>>,
) -> Response {
    if let Some(no) = refuse_desk(&app, &headers, &q) {
        return no;
    }
    let r = app.store.clocked(|c, now| {
        let mut out = Vec::new();
        for o in crate::org::list(c, &app.paths.data_dir, now)? {
            if let Some(card) = review::card(c, o.org.id, &o.org.name, &o.org.root)? {
                out.push(card);
            }
        }
        Ok(out)
    });
    match r {
        Ok(orgs) => Json(json!({ "orgs": orgs })).into_response(),
        Err(e) => org_err(e),
    }
}

#[derive(Deserialize, Default)]
pub(crate) struct PaneRoutineBody {
    /// start, done, pause.
    #[serde(default)]
    pub(crate) act: String,
    #[serde(default)]
    pub(crate) key: String,
    /// With done: what came of it, one sentence.
    #[serde(default)]
    pub(crate) line: String,
    /// With done: false when it could not be done. Left out, it was.
    #[serde(default)]
    pub(crate) ok: Option<bool>,
    /// With pause: why.
    #[serde(default)]
    pub(crate) why: String,
    #[serde(default)]
    pub(crate) by: String,
}

/// An agent starts the routine that is due, says how it went, or pauses
/// one. It cannot switch one on, and it runs none that is not due.
pub(crate) async fn pane_org_routine(
    State(app): S,
    headers: HeaderMap,
    Path(id): Path<String>,
    Json(b): Json<PaneRoutineBody>,
) -> Response {
    let (placed, from_desk) = match org_pane(&app, &headers, &id) {
        Ok(p) => p,
        Err(no) => return *no,
    };
    let desk = placed.desk_id;
    let act = match b.act.as_str() {
        "start" => routine::Act::Start { key: &b.key },
        "done" => routine::Act::Done {
            key: b.key.trim(),
            line: &b.line,
            ok: b.ok.unwrap_or(true),
        },
        "pause" => routine::Act::Pause {
            key: b.key.trim(),
            why: &b.why,
        },
        other => {
            return (
                StatusCode::CONFLICT,
                Json(json!({ "error": format!("there is no act \"{other}\"; start hands you the routine that is due, done says how it went, pause stops one with why (start, done, pause)") })),
            )
                .into_response()
        }
    };
    let r = app.store.clocked(|c, now| {
        org_opened(c, desk)?;
        record::reindex(c, &placed.root, desk, now)?;
        let on = desk_name(c, from_desk)?;
        let from = task::Agent {
            by: &b.by,
            pane: &id,
            gone: false,
            desk: &on,
        };
        let out = routine::act(c, &placed.root, desk, &act, &from, now)?;
        crate::org::tag(c, desk, &id, from_desk, now)?;
        Ok(out)
    });
    match r {
        Ok(text) => {
            org_moved(&app, desk);
            Json(json!({ "text": text })).into_response()
        }
        Err(e) => org_err(e),
    }
}

#[derive(Deserialize, Default)]
pub(crate) struct ReviewBody {
    /// week, write, rule.
    #[serde(default)]
    pub(crate) act: String,
    /// With write: what went well, and what went wrong.
    #[serde(default)]
    pub(crate) well: String,
    #[serde(default)]
    pub(crate) wrong: String,
    /// With rule: the handbook line, the conversations it comes from, why.
    #[serde(default)]
    pub(crate) line: String,
    #[serde(default)]
    pub(crate) from: Vec<String>,
    #[serde(default)]
    pub(crate) why: String,
    #[serde(default)]
    pub(crate) by: String,
}

/// An agent is handed the week, writes its review, or proposes one handbook
/// line from two replies the reader changed in the same way. The line waits
/// for a yes at any level.
pub(crate) async fn pane_org_review(
    State(app): S,
    headers: HeaderMap,
    Path(id): Path<String>,
    Json(b): Json<ReviewBody>,
) -> Response {
    let (placed, from_desk) = match org_pane(&app, &headers, &id) {
        Ok(p) => p,
        Err(no) => return *no,
    };
    let desk = placed.desk_id;
    if !matches!(b.act.as_str(), "week" | "write" | "rule") {
        return (
            StatusCode::CONFLICT,
            Json(json!({ "error": format!("there is no act \"{}\"; week hands you the week, write keeps its review, rule proposes a handbook line from two corrections (week, write, rule)", b.act) })),
        )
            .into_response();
    }
    let r = app.store.clocked(|c, now| {
        org_opened(c, desk)?;
        record::reindex(c, &placed.root, desk, now)?;
        let on = desk_name(c, from_desk)?;
        let from = task::Agent {
            by: &b.by,
            pane: &id,
            gone: false,
            desk: &on,
        };
        let out = match b.act.as_str() {
            "week" => review::material(c, &placed.root, desk, now),
            "write" => review::write_up(c, &placed.root, desk, (&b.well, &b.wrong), &from, now),
            _ => review::rule(
                c,
                &placed.root,
                desk,
                (&b.line, &b.why),
                &b.from,
                &from,
                now,
            ),
        }?;
        crate::org::tag(c, desk, &id, from_desk, now)?;
        Ok(out)
    });
    match r {
        Ok(text) => {
            if b.act != "week" {
                org_moved(&app, desk);
            }
            Json(json!({ "text": text })).into_response()
        }
        Err(e) => org_err(e),
    }
}
