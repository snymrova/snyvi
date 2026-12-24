//! 1.78: dashboards (plan f25cf31d68, part 3).
//!
//! A dashboard is a record, `dashboards/<name>.md`, kind `dashboard`,
//! feature `numbers`: prose, with panels between it. A panel is a fenced
//! block whose word is `panel`, a `name: value` line each:
//!
//! ````text
//! ```panel
//! line: app-mau, app-mau-plan
//! title: MAU against plan
//! plan: app-mau-plan
//! events: goals/1-lakh-mau
//! days: 180
//! ```
//! ````
//!
//! The first line names the panel's kind and what it draws: `tile`, `line`,
//! `bars`, `funnel`, `table` (figures, or a goal's key for its tasks and
//! checklist) or `text`. Then, as each kind takes them: `title`, `plan` (a
//! plan figure for a line; for a funnel, each step's planned rate after the
//! first, as `30%, 12%`), `events` (a goal whose `- 2026-11-02: …` lines
//! are drawn as grey lines), `days` (how far back; `all`), `by` (`day`,
//! `week`, `month`, for bars of one figure), `how` (`last` or `sum`), and
//! `watch: weakest` on a funnel.
//!
//! An agent writes one from a sentence with `org_propose`, and it waits for
//! the reader's yes like any record. `problems` says what a panel names that
//! is not there, and the page draws such a panel as waiting.

use super::number::{self, Figure};
use super::task::fact;
use super::*;

/// The kinds of panel.
pub const PANELS: &[&str] = &["tile", "line", "bars", "funnel", "table", "text"];
/// How many panels one dashboard has, at most.
const MOST: usize = 40;
/// How far back a panel looks unless it says.
const DAYS: i64 = 90;

/// One panel as its block says it.
#[derive(Serialize, Debug, Clone, Default, PartialEq)]
pub struct Panel {
    pub kind: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub title: String,
    /// What it draws: figure keys, or one goal's key for a table of its work.
    pub names: Vec<String>,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub plan: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub events: String,
    /// 0 for all.
    pub days: i64,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub by: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub how: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub watch: String,
    /// A text panel's words, and any line of a block that is no `name: value`.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub text: String,
}

/// A dashboard's body in order: prose, and panels between it.
#[derive(Serialize, Debug, Clone, PartialEq)]
pub struct Part {
    #[serde(skip_serializing_if = "String::is_empty")]
    pub text: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub panel: Option<Panel>,
}

/// What a name in a panel is: a figure's key, a goal's, or itself.
fn name_key(n: &str) -> String {
    let n = n.trim();
    if n.starts_with("goals/") || n.starts_with("[[goals/") {
        return n
            .trim_start_matches("[[")
            .trim_end_matches("]]")
            .to_string();
    }
    number::key_of_figure(n).unwrap_or_else(|| n.to_string())
}

fn split_names(v: &str) -> Vec<String> {
    v.split(',')
        .map(name_key)
        .filter(|n| !n.is_empty())
        .collect()
}

fn block(lines: &[&str]) -> Panel {
    let mut p = Panel {
        days: DAYS,
        ..Default::default()
    };
    let mut text: Vec<&str> = Vec::new();
    for l in lines {
        let Some((k, v)) = l.split_once(':') else {
            text.push(l.trim());
            continue;
        };
        let (k, v) = (k.trim().to_lowercase(), v.trim());
        if p.kind.is_empty() && PANELS.contains(&k.as_str()) {
            p.kind = k.clone();
            if k == "text" {
                text.push(v);
            } else {
                p.names = split_names(v);
            }
            continue;
        }
        match k.as_str() {
            "title" => p.title = one_line(v, 120),
            "plan" => p.plan = v.to_string(),
            "events" => p.events = name_key(v),
            "days" => {
                // `all`, or 0, is every value there is.
                p.days = match v.parse::<i64>() {
                    _ if v.eq_ignore_ascii_case("all") => 0,
                    Ok(0) => 0,
                    Ok(n) => n.clamp(1, 3650),
                    Err(_) => DAYS,
                }
            }
            "by" => p.by = v.to_lowercase(),
            "how" => p.how = v.to_lowercase(),
            "watch" => p.watch = v.to_lowercase(),
            _ => text.push(l.trim()),
        }
    }
    p.text = text.join("\n").trim().to_string();
    if p.kind == "line" && !p.plan.is_empty() {
        p.plan = name_key(&p.plan);
    }
    p
}

/// A dashboard's body read: prose and panels, in order.
pub fn parse(body: &str) -> Vec<Part> {
    let mut out = Vec::new();
    let mut prose = String::new();
    let mut lines = body.lines();
    let mut panels = 0;
    while let Some(l) = lines.next() {
        if l.trim_start().starts_with("```panel") && panels < MOST {
            let mut inner = Vec::new();
            for m in lines.by_ref() {
                if m.trim_start().starts_with("```") {
                    break;
                }
                inner.push(m);
            }
            if !prose.trim().is_empty() {
                out.push(Part {
                    text: prose.trim().to_string(),
                    panel: None,
                });
            }
            prose.clear();
            out.push(Part {
                text: String::new(),
                panel: Some(block(&inner)),
            });
            panels += 1;
        } else {
            prose.push_str(l);
            prose.push('\n');
        }
    }
    if !prose.trim().is_empty() {
        out.push(Part {
            text: prose.trim().to_string(),
            panel: None,
        });
    }
    out
}

/// The panels alone.
pub fn panels(body: &str) -> Vec<Panel> {
    parse(body).into_iter().filter_map(|p| p.panel).collect()
}

/// What is wrong with one panel, in words: a kind there is not, a name
/// that is no figure here, a funnel of one step.
pub fn problem(conn: &Connection, org: i64, p: &Panel) -> Result<String> {
    problem_in(conn, org, p, false)
}

/// `problem`, and with `proposed` a figure that waits for the reader's yes
/// counts as one: an agent may propose a figure and its dashboard together.
fn problem_in(conn: &Connection, org: i64, p: &Panel, proposed: bool) -> Result<String> {
    if p.kind.is_empty() {
        return Ok(format!(
            "a panel starts with its kind: {}",
            PANELS.join(", ")
        ));
    }
    if p.kind == "text" {
        return Ok(String::new());
    }
    if p.names.is_empty() {
        return Ok(format!("a {} panel names what it draws", p.kind));
    }
    if p.kind == "funnel" && p.names.len() < 2 {
        return Ok("a funnel has two steps at least".into());
    }
    let have = |key: &str, kind: &str| -> Result<bool> {
        if conn
            .query_row(
                "SELECT 1 FROM org_records WHERE org_id = ?1 AND key = ?2 AND kind = ?3 AND removed_at = 0",
                params![org, key, kind],
                |_| Ok(()),
            )
            .optional()?
            .is_some()
        {
            return Ok(true);
        }
        Ok(proposed
            && conn
                .query_row(
                    "SELECT 1 FROM org_proposals WHERE org_id = ?1 AND key = ?2 AND kind = ?3 AND answered_at = 0",
                    params![org, key, kind],
                    |_| Ok(()),
                )
                .optional()?
                .is_some())
    };
    for n in &p.names {
        let ok = if n.starts_with("goals/") {
            p.kind == "table" && have(n, "goal")?
        } else {
            have(n, "number")?
        };
        if !ok {
            return Ok(format!("{n} is not a figure here"));
        }
    }
    if p.kind == "line" && !p.plan.is_empty() && !have(&p.plan, "number")? {
        return Ok(format!("the plan {} is not a figure here", p.plan));
    }
    Ok(String::new())
}

/// Why a proposed dashboard is not taken, or nothing: each panel that
/// could never draw, and the kinds there are. Said to the agent when it
/// proposes (2.2), where before the reader found it after their yes.
pub fn unfit(conn: &Connection, org: i64, body: &str) -> Result<String> {
    let mut out = Vec::new();
    for (i, p) in panels(body).iter().enumerate() {
        let why = problem_in(conn, org, p, true)?;
        if !why.is_empty() {
            out.push(format!("panel {}: {why}", i + 1));
        }
    }
    if out.is_empty() {
        return Ok(String::new());
    }
    Ok(format!(
        "this dashboard would not draw, so nothing was proposed. {}. A panel is a fenced block named panel whose first line is one of {} and then figure names (org_find kind number lists them); propose a figure first if it is not there yet.",
        out.join("; "),
        PANELS.iter().map(|k| format!("{k}:")).collect::<Vec<_>>().join(", ")
    ))
}

/// Every problem of a dashboard, a line each.
pub fn problems(conn: &Connection, org: i64, body: &str) -> Result<Vec<String>> {
    let mut out = Vec::new();
    for (i, p) in panels(body).iter().enumerate() {
        let why = problem(conn, org, p)?;
        if !why.is_empty() {
            out.push(format!("panel {}: {why}", i + 1));
        }
    }
    Ok(out)
}

/// One step of a funnel.
#[derive(Serialize, Debug, Clone, PartialEq)]
pub struct Step {
    pub key: String,
    pub title: String,
    pub value: Option<f64>,
    /// This step against the one before; none for the first.
    pub rate: Option<f64>,
    pub plan: Option<f64>,
    /// The step furthest under its plan rate (under the others' rates, with
    /// no plan).
    pub weak: bool,
}

/// The rates a funnel's `plan` gives, after the first step: `30%, 0.12`.
fn rates(plan: &str) -> Vec<Option<f64>> {
    plan.split(',')
        .map(|r| {
            let r = r.trim();
            let pct = r.ends_with('%');
            number::number_in(r).map(|v| if pct || v > 1.0 { v / 100.0 } else { v })
        })
        .collect()
}

/// A figure's value in a panel's window: its newest, or with `how: sum` the
/// sum of its values in `days`.
fn window_value(
    conn: &Connection,
    org: i64,
    key: &str,
    p: &Panel,
    now: i64,
) -> Result<Option<f64>> {
    if p.how == "sum" {
        let from = if p.days > 0 {
            number::days_before(&number::today(now), p.days)
        } else {
            String::new()
        };
        let s = number::series(conn, org, key, &from)?;
        return Ok((!s.is_empty()).then(|| s.iter().map(|(_, v)| v).sum()));
    }
    Ok(number::latest(conn, org, key)?.map(|v| v.value))
}

/// A funnel's steps, with their rates and the weakest marked.
pub fn funnel(conn: &Connection, org: i64, p: &Panel, now: i64) -> Result<Vec<Step>> {
    let plans = rates(&p.plan);
    let mut steps: Vec<Step> = Vec::new();
    for (i, key) in p.names.iter().enumerate() {
        let title = conn
            .query_row(
                "SELECT title FROM org_records WHERE org_id = ?1 AND key = ?2",
                params![org, key],
                |r| r.get::<_, String>(0),
            )
            .optional()?
            .unwrap_or_else(|| key.clone());
        let value = window_value(conn, org, key, p, now)?;
        let rate = match (i, steps.last().and_then(|s| s.value), value) {
            (0, ..) => None,
            (_, Some(prev), Some(v)) if prev > 0.0 => Some(v / prev),
            _ => None,
        };
        let plan = if i == 0 {
            None
        } else {
            plans.get(i - 1).copied().flatten()
        };
        steps.push(Step {
            key: key.clone(),
            title,
            value,
            rate,
            plan,
            weak: false,
        });
    }
    let score = |s: &Step| match (s.rate, s.plan) {
        (Some(r), Some(pl)) if pl > 0.0 => Some(r / pl),
        (Some(r), None) if steps.iter().all(|x| x.plan.is_none()) => Some(r),
        _ => None,
    };
    let weakest = steps
        .iter()
        .enumerate()
        .filter_map(|(i, s)| score(s).map(|v| (i, v)))
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(i, _)| i);
    if let Some(i) = weakest {
        steps[i].weak = true;
    }
    Ok(steps)
}

/// A goal's dated lines, `- 2026-11-02: what happened`: `(date, words)`.
pub fn events(body: &str) -> Vec<(String, String)> {
    body.lines()
        .filter_map(|l| {
            let l = l.trim().trim_start_matches(['-', '*']).trim();
            let (date, rest) = (l.get(..10)?, l.get(10..)?);
            number::date_ok(date).then(|| {
                (
                    date.to_string(),
                    rest.trim_start_matches([':', ' ', '—', '-'])
                        .trim()
                        .to_string(),
                )
            })
        })
        .take(200)
        .collect()
}

/// One row of a goal's table: a task, or a checkbox line of its body.
#[derive(Serialize, Debug, Clone, PartialEq)]
pub struct Item {
    pub title: String,
    pub done: bool,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub key: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub state: String,
}

fn work_of(conn: &Connection, root: &str, org: i64, goal: &str) -> Result<Vec<Item>> {
    let mut out: Vec<Item> = Vec::new();
    if let Some(w) = read(conn, root, org, goal)? {
        for l in w.body.lines() {
            let t = l.trim();
            let (done, rest) =
                if let Some(r) = t.strip_prefix("- [x]").or_else(|| t.strip_prefix("- [X]")) {
                    (true, r)
                } else if let Some(r) = t.strip_prefix("- [ ]") {
                    (false, r)
                } else {
                    continue;
                };
            out.push(Item {
                title: one_line(rest, 200),
                done,
                key: String::new(),
                state: String::new(),
            });
        }
    }
    for t in list(conn, org)?
        .into_iter()
        .filter(|r| r.kind == "task" && name_key(fact(&r.facts, "Goal")) == goal)
    {
        out.push(Item {
            done: t.state == task::DONE,
            title: t.title,
            key: t.key,
            state: t.state,
        });
    }
    Ok(out)
}

/// A panel with what it draws, as the page takes it.
#[derive(Serialize, Debug)]
pub struct Drawn {
    #[serde(flatten)]
    pub panel: Panel,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub problem: String,
    /// Each figure it names, with its values in the panel's window.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub figures: Vec<Figure>,
    /// A line's plan figure, with its values in the window.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub planned: Option<Figure>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub events: Vec<(String, String)>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub steps: Vec<Step>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub items: Vec<Item>,
}

/// A part of a dashboard, drawn.
#[derive(Serialize, Debug)]
pub struct DrawnPart {
    #[serde(skip_serializing_if = "String::is_empty")]
    pub text: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub panel: Option<Drawn>,
}

fn with_window(
    conn: &Connection,
    org: i64,
    key: &str,
    days: i64,
    now: i64,
) -> Result<Option<Figure>> {
    let Some(r) = conn
        .query_row(
            &format!("SELECT {RECORD_COLS} FROM org_records WHERE org_id = ?1 AND key = ?2 AND removed_at = 0"),
            params![org, key],
            record_row,
        )
        .optional()?
    else {
        return Ok(None);
    };
    let mut f = number::figure(conn, org, &r, 0, now)?;
    let from = if days > 0 {
        number::days_before(&number::today(now), days)
    } else {
        String::new()
    };
    f.series = number::series(conn, org, key, &from)?;
    Ok(Some(f))
}

/// One panel drawn.
pub fn draw_panel(conn: &Connection, root: &str, org: i64, p: &Panel, now: i64) -> Result<Drawn> {
    let problem = problem(conn, org, p)?;
    let mut d = Drawn {
        panel: p.clone(),
        problem: problem.clone(),
        figures: Vec::new(),
        planned: None,
        events: Vec::new(),
        steps: Vec::new(),
        items: Vec::new(),
    };
    if !problem.is_empty() || p.kind == "text" {
        return Ok(d);
    }
    if p.kind == "table" && p.names.len() == 1 && p.names[0].starts_with("goals/") {
        d.items = work_of(conn, root, org, &p.names[0])?;
        return Ok(d);
    }
    let days = match p.kind.as_str() {
        "tile" => 30,
        "table" => 8,
        _ => p.days,
    };
    for n in &p.names {
        d.figures.extend(with_window(conn, org, n, days, now)?);
    }
    if p.kind == "line" && !p.plan.is_empty() {
        d.planned = with_window(conn, org, &p.plan, days, now)?;
    }
    if !p.events.is_empty() {
        if let Some(w) = read(conn, root, org, &p.events)? {
            d.events = events(&w.body);
        }
    }
    if p.kind == "funnel" {
        d.steps = funnel(conn, org, p, now)?;
    }
    Ok(d)
}

/// A dashboard drawn whole.
pub fn draw(
    conn: &Connection,
    root: &str,
    org: i64,
    body: &str,
    now: i64,
) -> Result<Vec<DrawnPart>> {
    parse(body)
        .into_iter()
        .map(|part| {
            Ok(DrawnPart {
                text: part.text,
                panel: match part.panel {
                    Some(p) => Some(draw_panel(conn, root, org, &p, now)?),
                    None => None,
                },
            })
        })
        .collect()
}

/// What an agent is handed under a dashboard it reads: a line a panel, with
/// each figure's line, and what is wrong.
pub fn say(conn: &Connection, root: &str, org: i64, body: &str, now: i64) -> Result<String> {
    let mut out = String::from("\n\npanels:");
    let ps = panels(body);
    if ps.is_empty() {
        out.push_str(
            " none. A panel is a ```panel block; the skill's org.md, Numbers, shows each kind.",
        );
        return Ok(out);
    }
    for (i, p) in ps.iter().enumerate() {
        let d = draw_panel(conn, root, org, p, now)?;
        let name = if p.title.is_empty() {
            String::new()
        } else {
            format!(" \"{}\"", p.title)
        };
        out.push_str(&format!(
            "\n{}. {}{name}",
            i + 1,
            if p.kind.is_empty() { "?" } else { &p.kind }
        ));
        if !d.problem.is_empty() {
            out.push_str(&format!(" · waiting: {}", d.problem));
            continue;
        }
        for f in &d.figures {
            out.push_str(&format!("\n   {}", number::say_line(f, now)));
        }
        for s in &d.steps {
            if let Some(r) = s.rate {
                out.push_str(&format!(
                    "\n   step {}: {:.1}%{}{}",
                    s.title,
                    r * 100.0,
                    s.plan
                        .map(|p| format!(" (plan {:.1}%)", p * 100.0))
                        .unwrap_or_default(),
                    if s.weak { " · weakest" } else { "" }
                ));
            }
        }
        if !d.items.is_empty() {
            let done = d.items.iter().filter(|i| i.done).count();
            out.push_str(&format!("\n   {done} of {} done", d.items.len()));
            for it in d.items.iter().filter(|i| !i.done).take(8) {
                out.push_str(&format!("\n   [ ] {}", it.title));
            }
        }
    }
    Ok(out)
}
