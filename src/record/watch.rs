//! 1.78: what a figure is watched for, and when it crossed (plan
//! f25cf31d68, part 5).
//!
//! A figure's `Watch` field names what to watch, comma between: `below
//! goal`, `behind plan` (its `Plan` figure, as a straight line between the
//! plan's values), `falls 20%` (against the value 7 days before), `stale
//! 36h` (no value measured in that long). A dashboard's funnel panel may say
//! `watch: weakest`: which step is weakest against its plan rate.
//!
//! A **crossing** is the moment a watch goes from not true to true. It is
//! one row of `org_crossings`, and one line on Today under Watched, once:
//! while it stays true nothing more is written, and when it is no longer
//! true the row is cleared. The brief carries the crossings still open, two
//! lines at most, so the next agent answers one with a proposed task.

use super::number::{self, fmt, Figure};
use super::task::fact;
use super::*;

/// How many crossings a brief carries.
pub const BRIEF_LINES: usize = 2;
/// How old a crossing may be and still be in a brief.
const BRIEF_SECS: i64 = 14 * 86_400;
const LINE_CHARS: usize = 200;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Watch {
    BelowGoal,
    BehindPlan,
    /// Falls by this share, 0 to 1, in 7 days.
    Falls(f64),
    /// No value measured in this many seconds.
    Stale(i64),
}

impl Watch {
    pub fn name(&self) -> String {
        match self {
            Watch::BelowGoal => "below goal".into(),
            Watch::BehindPlan => "behind plan".into(),
            Watch::Falls(p) => format!("falls {}%", (p * 100.0).round()),
            Watch::Stale(s) if s % 86_400 == 0 => format!("stale {}d", s / 86_400),
            Watch::Stale(s) => format!("stale {}h", s / 3600),
        }
    }
}

/// A `Watch` field read. What is not one of the forms is left out, and said
/// by `unknown`.
pub fn parse(text: &str) -> Vec<Watch> {
    text.split([',', ';'])
        .filter_map(|w| one(w.trim()))
        .collect()
}

/// The parts of a `Watch` field that are none of the forms.
pub fn unknown(text: &str) -> Vec<String> {
    text.split([',', ';'])
        .map(str::trim)
        .filter(|w| !w.is_empty() && one(w).is_none())
        .map(String::from)
        .collect()
}

fn one(w: &str) -> Option<Watch> {
    let w = w.to_lowercase();
    let parts: Vec<&str> = w.split_whitespace().collect();
    Some(match parts.as_slice() {
        ["below", "goal"] => Watch::BelowGoal,
        ["behind", "plan"] => Watch::BehindPlan,
        ["falls", p] | ["falls", p, ..] => {
            let p: f64 = p.trim_end_matches('%').parse().ok()?;
            ((1.0..=100.0).contains(&p)).then_some(Watch::Falls(p / 100.0))?
        }
        ["stale", t] => {
            let (n, unit) = t.split_at(t.find(|c: char| !c.is_ascii_digit())?);
            let n: i64 = n.parse().ok().filter(|n| *n > 0)?;
            Watch::Stale(match unit {
                "h" => n * 3600,
                "d" => n * 86_400,
                _ => return None,
            })
        }
        _ => return None,
    })
}

/// Whether a watch holds of a figure now, and the line that says so.
fn holds(w: Watch, f: &Figure, unit: &str, now: i64) -> Option<String> {
    let u = |v: f64| {
        format!(
            "{}{}",
            fmt(v),
            if unit.is_empty() {
                String::new()
            } else {
                format!(" {unit}")
            }
        )
    };
    match w {
        Watch::Stale(secs) => {
            let at = f.latest.as_ref().map_or(0, |l| l.at);
            let ok = f
                .latest
                .as_ref()
                .is_some_and(|l| l.at == 0 || now - l.at <= secs);
            (!ok).then(|| match &f.latest {
                None => format!("{} has no value yet", f.title),
                Some(_) => format!(
                    "{} has not been measured for {}",
                    f.title,
                    crate::text::ago(now - at).trim_end_matches(" ago")
                ),
            })
        }
        _ => {
            let l = f.latest.as_ref()?;
            match w {
                Watch::BelowGoal => {
                    let g = f.goal?;
                    (l.value < g).then(|| {
                        format!(
                            "{} is below its goal: {} against {}",
                            f.title,
                            u(l.value),
                            u(g)
                        )
                    })
                }
                Watch::BehindPlan => {
                    let p = f.planned?;
                    (l.value < p).then(|| {
                        format!(
                            "{} is behind plan: {} against {} planned for {}",
                            f.title,
                            u(l.value),
                            u(p),
                            l.date
                        )
                    })
                }
                Watch::Falls(share) => {
                    let was = f.week_ago?;
                    (was > 0.0 && (was - l.value) / was >= share).then(|| {
                        format!(
                            "{} fell {:.0}% in 7 days: {} to {}",
                            f.title,
                            (was - l.value) / was * 100.0,
                            u(was),
                            u(l.value)
                        )
                    })
                }
                Watch::Stale(_) => None,
            }
        }
    }
}

/// Mark a watch as holding or not. A new crossing writes its row and is
/// `true`; one still open is left as it is; one no longer holding is cleared.
fn mark(
    conn: &Connection,
    org: i64,
    key: &str,
    watch: &str,
    line: Option<&str>,
    now: i64,
) -> Result<bool> {
    let open: Option<i64> = conn
        .query_row(
            "SELECT id FROM org_crossings WHERE org_id = ?1 AND key = ?2 AND watch = ?3 AND cleared_at = 0",
            params![org, key, watch],
            |r| r.get(0),
        )
        .optional()?;
    match (open, line) {
        (None, Some(line)) => {
            conn.execute(
                "INSERT INTO org_crossings(org_id, key, watch, line, at) VALUES (?1, ?2, ?3, ?4, ?5)",
                params![org, key, watch, one_line(line, LINE_CHARS), now],
            )?;
            Ok(true)
        }
        (Some(id), None) => {
            conn.execute(
                "UPDATE org_crossings SET cleared_at = ?2 WHERE id = ?1",
                params![id, now],
            )?;
            Ok(false)
        }
        _ => Ok(false),
    }
}

/// Check one figure's watches. The lines of those that crossed now.
pub fn check_one(
    conn: &Connection,
    _root: &str,
    org: i64,
    r: &Record,
    now: i64,
) -> Result<Vec<String>> {
    let f = number::figure(conn, org, r, 0, now)?;
    let unit = fact(&r.facts, "Unit");
    let watches = parse(&f.watch);
    let mut crossed = Vec::new();
    for w in &watches {
        let line = holds(*w, &f, unit, now);
        if mark(conn, org, &r.key, &w.name(), line.as_deref(), now)? {
            crossed.extend(line);
        }
    }
    // A watch taken off the field is no longer open.
    let names: Vec<String> = watches.iter().map(Watch::name).collect();
    let open: Vec<(i64, String)> = {
        let mut st = conn.prepare_cached(
            "SELECT id, watch FROM org_crossings WHERE org_id = ?1 AND key = ?2 AND cleared_at = 0",
        )?;
        let rows = st.query_map(params![org, r.key], |r| Ok((r.get(0)?, r.get(1)?)))?;
        rows.collect::<rusqlite::Result<_>>()?
    };
    for (id, w) in open.into_iter().filter(|(_, w)| !names.contains(w)) {
        conn.execute(
            "UPDATE org_crossings SET cleared_at = ?2 WHERE id = ?1",
            params![id, now],
        )?;
        let _ = w;
    }
    Ok(crossed)
}

/// Check every figure and every funnel that watches its weakest step: what
/// a clock asks, for `stale`, and a brief before it is written. How many
/// crossed now.
pub fn check(conn: &Connection, root: &str, org: i64, now: i64) -> Result<usize> {
    let all = list(conn, org)?;
    let mut n = 0;
    for r in all.iter().filter(|r| r.kind == "number") {
        n += check_one(conn, root, org, r, now)?.len();
    }
    for d in all.iter().filter(|r| r.kind == "dashboard") {
        let Some(w) = read(conn, root, org, &d.key)? else {
            continue;
        };
        for (i, p) in dashboard::panels(&w.body).iter().enumerate() {
            if p.kind != "funnel" || !p.watch.eq_ignore_ascii_case("weakest") {
                continue;
            }
            let steps = dashboard::funnel(conn, org, p, now)?;
            let Some(weak) = steps.iter().find(|s| s.weak) else {
                continue;
            };
            let watch = format!("weakest {i}: {}", weak.key);
            // Another step that was the weakest no longer is.
            conn.execute(
                "UPDATE org_crossings SET cleared_at = ?4 WHERE org_id = ?1 AND key = ?2 AND watch LIKE ?3
                   AND watch != ?5 AND cleared_at = 0",
                params![org, d.key, format!("weakest {i}: %"), now, watch],
            )?;
            let name = if p.title.is_empty() {
                d.title.clone()
            } else {
                p.title.clone()
            };
            let line = match (weak.rate, weak.plan) {
                (Some(r), Some(pl)) => format!(
                    "{name}: the weakest step is now {} at {:.1}% against {:.1}% planned",
                    weak.title,
                    r * 100.0,
                    pl * 100.0
                ),
                (Some(r), None) => format!(
                    "{name}: the weakest step is now {} at {:.1}%",
                    weak.title,
                    r * 100.0
                ),
                _ => continue,
            };
            if mark(conn, org, &d.key, &watch, Some(&line), now)? {
                n += 1;
            }
        }
    }
    Ok(n)
}

/// One crossing, as Today and the Numbers screen list it.
#[derive(Serialize, Debug, Clone, PartialEq)]
pub struct Crossing {
    pub id: i64,
    pub key: String,
    pub watch: String,
    pub line: String,
    pub at: i64,
    pub cleared_at: i64,
}

/// The crossings since `since`, newest first.
pub fn since(conn: &Connection, org: i64, since: i64) -> Result<Vec<Crossing>> {
    let mut st = conn.prepare_cached(
        "SELECT id, key, watch, line, at, cleared_at FROM org_crossings WHERE org_id = ?1 AND at > ?2
         ORDER BY at DESC, id DESC LIMIT 50",
    )?;
    let rows = st.query_map(params![org, since], |r| {
        Ok(Crossing {
            id: r.get(0)?,
            key: r.get(1)?,
            watch: r.get(2)?,
            line: r.get(3)?,
            at: r.get(4)?,
            cleared_at: r.get(5)?,
        })
    })?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

/// The NUMBERS part of a brief: the crossings still open, newest first, two
/// at most, and what an agent does with one. `None` when nothing crossed.
pub fn brief(conn: &Connection, org: i64, now: i64) -> Result<Option<String>> {
    let open: Vec<Crossing> = since(conn, org, now - BRIEF_SECS)?
        .into_iter()
        .filter(|c| c.cleared_at == 0)
        .collect();
    if open.is_empty() {
        return Ok(None);
    }
    let mut out = String::from("NUMBERS\n");
    for c in open.iter().take(BRIEF_LINES) {
        out.push_str(&format!(
            "{} ({}, {})\n",
            c.line,
            c.key,
            crate::text::ago(now - c.at)
        ));
    }
    if open.len() > BRIEF_LINES {
        out.push_str(&format!(
            "{} more crossed; org_find kind number lists every figure.\n",
            open.len() - BRIEF_LINES
        ));
    }
    out.push_str("org_read the figure first. Answer a watch with a proposed task (org_propose kind task, its Goal set) saying what you would do and why, never by changing the figure, its goal or its plan.\n");
    Ok(Some(out))
}
