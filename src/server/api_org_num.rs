//! 1.78: Numbers, the window's and a collector's (`record::number`,
//! `record::dashboard`, `record::watch`).
//!
//! Two routes. `GET /api/desks/{id}/org/numbers` is the window's, behind the
//! capability: every figure with its last 30 days, the dashboards, the
//! crossings of the week; with `key`, one dashboard drawn or one figure
//! whole. `POST /api/org/measure` is behind the token: `snyvi measure`, which
//! a collector the reader allowed runs, adds values through the one door
//! (`number::measure`). An agent in a panel adds a value with `org_set` and
//! the field Value, which reaches the same door by its own route.

use super::*;
use crate::record::{self, dashboard, number, watch};
use serde::Serialize;

/// One dashboard as Numbers lists it.
#[derive(Serialize)]
struct Board {
    key: String,
    title: String,
    problems: Vec<String>,
}

/// Every figure, the dashboards and the week's crossings; or with `key`,
/// one dashboard drawn or one figure whole.
pub(crate) async fn org_numbers(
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
    let Ok(Some(org)) = app
        .store
        .clocked(|c, _| crate::org::get(c, &app.paths.data_dir, id))
    else {
        return StatusCode::NOT_FOUND.into_response();
    };
    let root = org.root;
    let key = q
        .get("key")
        .map(|k| k.trim().to_string())
        .unwrap_or_default();
    // 2.2: a dashboard an agent proposed, drawn before the reader's yes.
    let proposed = q.get("proposal").and_then(|p| p.parse::<i64>().ok());
    let r = app.store.clocked(|c, now| {
        record::reindex(c, &root, id, now)?;
        if let Some(pid) = proposed {
            use rusqlite::OptionalExtension;
            let found: Option<(String, String, String)> = c
                .query_row(
                    "SELECT key, title, body FROM org_proposals WHERE id = ?1 AND org_id = ?2 AND kind = 'dashboard'",
                    rusqlite::params![pid, id],
                    |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
                )
                .optional()?;
            let Some((key, title, body)) = found else {
                return Ok(None);
            };
            return Ok(Some(json!({
                "key": key,
                "title": title,
                "parts": dashboard::draw(c, &root, id, &body, now)?,
                "problems": dashboard::problems(c, id, &body)?,
                "now": now,
            })));
        }
        if key.starts_with("dashboards/") {
            let Some(w) = record::read(c, &root, id, &key)? else {
                return Ok(None);
            };
            return Ok(Some(json!({
                "key": key,
                "title": w.record.title,
                "parts": dashboard::draw(c, &root, id, &w.body, now)?,
                "problems": dashboard::problems(c, id, &w.body)?,
                "now": now,
            })));
        }
        if key.starts_with("numbers/") {
            let Some(w) = record::read(c, &root, id, &key)? else {
                return Ok(None);
            };
            let mut f = number::figure(c, id, &w.record, 0, now)?;
            f.series = number::series(c, id, &key, "")?;
            return Ok(Some(json!({
                "figure": f,
                "unknown": watch::unknown(&f.watch),
                "crossings": watch::since(c, id, 0)?.into_iter().filter(|x| x.key == key).take(20).collect::<Vec<_>>(),
                "now": now,
            })));
        }
        let boards: Vec<Board> = record::list(c, id)?
            .into_iter()
            .filter(|r| r.kind == "dashboard")
            .map(|r| {
                let body = record::read(c, &root, id, &r.key)?.map(|w| w.body).unwrap_or_default();
                Ok(Board {
                    problems: dashboard::problems(c, id, &body)?,
                    key: r.key,
                    title: r.title,
                })
            })
            .collect::<anyhow::Result<_>>()?;
        Ok(Some(json!({
            "figures": number::figures(c, id, 30, now)?,
            "dashboards": boards,
            "crossings": watch::since(c, id, now - 7 * 86_400)?,
            "now": now,
        })))
    });
    match r {
        Ok(Some(v)) => Json(v).into_response(),
        Ok(None) => StatusCode::NOT_FOUND.into_response(),
        Err(e) => org_err(e),
    }
}

#[derive(Deserialize, Default)]
pub(crate) struct MeasureBody {
    /// The organization by id or by name; empty for the one whose desk's
    /// folder holds `cwd`.
    #[serde(default)]
    pub(crate) org: String,
    #[serde(default)]
    pub(crate) cwd: String,
    /// The figure: `app-mau` or `numbers/app-mau`.
    #[serde(default)]
    pub(crate) key: String,
    /// `(date, value)`, oldest first or not.
    #[serde(default)]
    pub(crate) values: Vec<(String, f64)>,
    #[serde(default)]
    pub(crate) source: String,
    /// Who sent it: a routine's key, a script's name.
    #[serde(default)]
    pub(crate) by: String,
}

/// The named organization a measure is for. Personal keeps no records.
fn measure_org(
    c: &rusqlite::Connection,
    data: &std::path::Path,
    b: &MeasureBody,
    now: i64,
) -> anyhow::Result<crate::org::Org> {
    let named: Vec<crate::org::Org> = crate::org::list(c, data, now)?
        .into_iter()
        .map(|l| l.org)
        .filter(|o| !o.personal)
        .collect();
    let want = b.org.trim();
    let found = if !want.is_empty() {
        named
            .iter()
            .find(|o| o.id.to_string() == want || o.name.eq_ignore_ascii_case(want))
            .cloned()
    } else {
        let desks = crate::desk::list(c)?;
        let desk = desks
            .into_iter()
            .filter(|d| !d.root.is_empty() && std::path::Path::new(&b.cwd).starts_with(&d.root))
            .max_by_key(|d| d.root.len());
        match desk {
            Some(d) => {
                let id = crate::org::id_of(c, d.id)?;
                named.iter().find(|o| o.id == id).cloned()
            }
            None if named.len() == 1 => named.first().cloned(),
            None => None,
        }
    };
    match found {
        Some(o) => Ok(o),
        None if want.is_empty() => record::refuse(
            "which organization? Run it in a folder of one of its desks, or pass --org with its name",
        ),
        None => record::refuse(format!("there is no named organization \"{want}\"")),
    }
}

/// `snyvi measure`: values for a figure, behind the token.
pub(crate) async fn org_measure(
    State(app): S,
    headers: HeaderMap,
    Json(b): Json<MeasureBody>,
) -> Response {
    if !authorized(&app, &headers) {
        return StatusCode::UNAUTHORIZED.into_response();
    }
    let r = app.store.clocked(|c, now| {
        let org = measure_org(c, &app.paths.data_dir, &b, now)?;
        record::reindex(c, &org.root, org.id, now)?;
        let by = if b.by.trim().is_empty() {
            "snyvi measure"
        } else {
            b.by.trim()
        };
        let from = number::Who { who: "you", by };
        let m = number::measure(
            c, &org.root, org.id, &b.key, &b.values, &b.source, &from, true, now,
        )?;
        Ok((org.id, org.name, m))
    });
    match r {
        Ok((org, name, m)) => {
            org_moved(&app, org);
            Json(json!({ "org": name, "measured": m })).into_response()
        }
        Err(e) => org_err(e),
    }
}
