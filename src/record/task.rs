//! Work (screens 8 and 23): a task, who holds it, and what done means.
//!
//! A task is a record like any other (`work/<slug>.md`, feature `work`),
//! with three things the others do not have. Its **holder**, a fact: `you`,
//! an agent by name with the panel it works in, or nobody. Its **state**:
//! open, held, handed back, to check, done. And its **done-means lines**,
//! written before the work starts, a checkbox each in its body:
//!
//! ```text
//! - [ ] Every new member has a module fact
//! - [x] The fact comes from their last lesson :: each links the message
//! - [!] Nobody is tagged who has left :: 3 people look gone, I cannot tell
//! ```
//!
//! What follows ` :: ` is the proof, or why the line is not met.
//!
//! An agent takes a task, shows proof a line at a time, and then says it is
//! finished or hands it back with the reason. It never closes one: done is
//! the reader's word, as a tick is on a note. Two agents never hold the
//! same task: a take is refused while another panel holds it, unless that
//! panel is gone. All of it needs Work at propose or above, and none of it
//! happens while the reader has paused.
//!
//! Every change here goes through `record::write` and leaves a line in the
//! log with the file before and after, as every write does.

use super::*;

pub const OPEN: &str = "open";
pub const HELD: &str = "held";
pub const BACK: &str = "handed back";
pub const CHECK: &str = "to check";
pub const DONE: &str = "done";

const PROOF_CHARS: usize = 200;
/// Between a done-means line and its proof.
const SEP: &str = " :: ";

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Mark {
    Open,
    Met,
    Unmet,
}

/// One done-means line of a task's body.
#[derive(Debug, PartialEq)]
pub struct Line {
    pub mark: Mark,
    pub text: String,
    pub proof: String,
}

fn parse(l: &str) -> Option<Line> {
    let t = l.trim_start();
    let rest = t.strip_prefix("- [").or_else(|| t.strip_prefix("* ["))?;
    let mut cs = rest.chars();
    let mark = match cs.next()? {
        ' ' => Mark::Open,
        'x' | 'X' => Mark::Met,
        '!' => Mark::Unmet,
        _ => return None,
    };
    let rest = cs.as_str().strip_prefix("] ")?;
    let (text, proof) = rest.split_once(SEP).unwrap_or((rest, ""));
    Some(Line {
        mark,
        text: text.trim().to_string(),
        proof: proof.trim().to_string(),
    })
}

/// A task's done-means lines, in the body's order.
pub fn lines(body: &str) -> Vec<Line> {
    body.lines().filter_map(parse).collect()
}

/// The body with its `n`th done-means line (from 1) marked; `None` when it
/// has no such line.
fn mark_line(body: &str, n: usize, met: bool, proof: &str) -> Option<String> {
    let proof = one_line(&proof.replace("::", ":"), PROOF_CHARS);
    let (mut seen, mut hit) = (0, false);
    let mut out: Vec<String> = Vec::new();
    for l in body.lines() {
        if let Some(line) = parse(l) {
            seen += 1;
            if seen == n {
                hit = true;
                let tail = if proof.is_empty() {
                    String::new()
                } else {
                    format!("{SEP}{proof}")
                };
                out.push(format!(
                    "- [{}] {}{tail}",
                    if met { 'x' } else { '!' },
                    line.text
                ));
                continue;
            }
        }
        out.push(l.to_string());
    }
    hit.then(|| format!("{}\n", out.join("\n")))
}

pub(crate) fn fact<'a>(facts: &'a [(String, String)], name: &str) -> &'a str {
    facts
        .iter()
        .find(|(n, _)| n.eq_ignore_ascii_case(name))
        .map_or("", |(_, v)| v.as_str())
}

/// Set a fact, or with no value take it off.
pub(super) fn set(facts: &mut Vec<(String, String)>, name: &str, value: &str) {
    facts.retain(|(n, _)| !n.eq_ignore_ascii_case(name));
    if !value.trim().is_empty() {
        facts.push((name.to_string(), value.to_string()));
    }
}

fn task(conn: &Connection, root: &str, desk: i64, key: &str) -> Result<Whole> {
    if !matches!(parse_key(key), Some((k, _)) if k.name == "task") {
        return refuse(format!(
            "\"{key}\" is not a task's key; org_find with kind task lists them, like work/call-meera"
        ));
    }
    match read(conn, root, desk, key)? {
        Some(w) => Ok(w),
        None => refuse(format!("there is no task {key}")),
    }
}

/// The panel that holds a task, as its record says; empty when none does.
pub fn panel(conn: &Connection, desk: i64, key: &str) -> Result<String> {
    Ok(list(conn, desk)?
        .into_iter()
        .find(|r| r.key == key)
        .map(|r| fact(&r.facts, "Panel").to_string())
        .unwrap_or_default())
}

struct Change<'a> {
    state: &'a str,
    facts: Vec<(String, String)>,
    body: String,
    /// `you` or `agent`.
    who: &'a str,
    by: &'a str,
    act: &'a str,
    why: &'a str,
}

fn save(
    conn: &Connection,
    root: &str,
    desk: i64,
    w: &Whole,
    ch: Change<'_>,
    now: i64,
) -> Result<Record> {
    let (_, s) = parse_key(&w.record.key).context("a task's key")?;
    let d = Draft {
        kind: "task".into(),
        slug: s.to_string(),
        title: w.record.title.clone(),
        state: ch.state.to_string(),
        body: ch.body,
        facts: Some(ch.facts),
    };
    let mine = ch.who == "you";
    let wr = write(conn, root, desk, &d, if mine { "you" } else { ch.by }, now)?;
    log::add(
        conn,
        &log::Entry {
            desk,
            who: ch.who,
            by: if mine { "" } else { ch.by },
            act: ch.act,
            key: &wr.record.key,
            title: &wr.record.title,
            why: ch.why,
            before: wr.before.as_deref(),
            after: Some(&wr.after),
            ..Default::default()
        },
        now,
    )?;
    Ok(wr.record)
}

/// What an agent does with a task.
#[derive(Debug)]
pub enum Act<'a> {
    Take,
    /// Proof for one done-means line, counted from 1, or why it is not met.
    Check {
        line: usize,
        met: bool,
        proof: &'a str,
    },
    /// Every line is met: it goes to the reader to check.
    Done,
    HandBack {
        why: &'a str,
    },
}

/// The agent that asks.
#[derive(Debug, Default)]
pub struct Agent<'a> {
    pub by: &'a str,
    pub pane: &'a str,
    /// The panel the task says holds it is no longer there.
    pub gone: bool,
    /// 1.77: the name of the desk its panel is on, for work that names one
    /// (`route`). Empty when nobody knows.
    pub desk: &'a str,
}

fn numbered(body: &str) -> String {
    let ls = lines(body);
    if ls.is_empty() {
        return "It has no done-means line. Ask the user what done means before you start.".into();
    }
    ls.iter()
        .enumerate()
        .map(|(i, l)| {
            let mark = match l.mark {
                Mark::Open => "to show",
                Mark::Met => "met",
                Mark::Unmet => "not met",
            };
            format!("{}. {} ({mark})", i + 1, l.text)
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// An agent takes a task, shows proof, finishes or hands back. What it is
/// told.
pub fn act(
    conn: &Connection,
    root: &str,
    desk: i64,
    key: &str,
    act: &Act<'_>,
    from: &Agent<'_>,
    now: i64,
) -> Result<String> {
    if run::paused(conn, desk)? > 0 {
        return refuse(format!("{} The task is as it was.", run::PAUSED));
    }
    if access::level(conn, desk, "work")? < access::Level::Propose {
        return refuse(
            "the access table has work below propose: you may not take or change a task. Only the user changes a level",
        );
    }
    let w = task(conn, root, desk, key)?;
    let mut facts = w.record.facts.clone();
    let holder = fact(&facts, "Holder").to_string();
    let mine = !holder.is_empty() && fact(&facts, "Panel") == from.pane;
    let title = w.record.title.clone();
    let by = if from.by.is_empty() { "agent" } else { from.by };
    let change = |state: &'static str,
                  facts: Vec<(String, String)>,
                  body: String,
                  act: &'static str,
                  why: &str| {
        save(
            conn,
            root,
            desk,
            &w,
            Change {
                state,
                facts,
                body,
                who: "agent",
                by,
                act,
                why,
            },
            now,
        )
    };
    if let Act::Take = act {
        if w.record.state == DONE {
            return refuse(format!("{title} is done"));
        }
        if mine && w.record.state == HELD {
            return Ok(format!(
                "You already hold {key}. Done means:\n{}",
                numbered(&w.body)
            ));
        }
        if holder == "you" {
            return refuse(format!(
                "{title} is the user's own task; pick a free one (org_find with kind task)"
            ));
        }
        if !holder.is_empty() && !mine && !from.gone {
            return refuse(format!(
                "{title} is held by {holder} in another panel; pick a free one (org_find with kind task)"
            ));
        }
        if let Some(other) = route::held(conn, desk, &facts, from.desk)? {
            return refuse(format!(
                "{title} is for the desk {other}, and you are on {}; pick one that names no desk or yours (org_find with kind task)",
                from.desk
            ));
        }
        set(&mut facts, "Holder", by);
        set(&mut facts, "Panel", from.pane);
        set(&mut facts, "Handed back", "");
        change(HELD, facts, w.body.clone(), "took", "")?;
        return Ok(format!(
            "You hold {key}. Done means:\n{}\nShow proof for each line (org_task check), then org_task done. If you cannot finish, org_task hand_back with why and how far you got.",
            numbered(&w.body)
        ));
    }
    if !mine {
        return refuse(format!("you do not hold {title}; org_task take it first"));
    }
    match act {
        Act::Take => unreachable!("handled above"),
        Act::Check { line, met, proof } => {
            if *met && proof.trim().is_empty() {
                return refuse(
                    "a line that is met needs `proof`: what the user can look at to see it",
                );
            }
            let Some(body) = mark_line(&w.body, *line, *met, proof) else {
                return refuse(format!(
                    "{title} has {} done-means lines; `line` counts from 1",
                    lines(&w.body).len()
                ));
            };
            let why = format!(
                "line {line} {}: {}",
                if *met { "met" } else { "not met" },
                one_line(proof, PROOF_CHARS)
            );
            let said = numbered(&body);
            change(HELD, facts, body, "checked", &why)?;
            Ok(said)
        }
        Act::Done => {
            if let Some((i, l)) = lines(&w.body)
                .into_iter()
                .enumerate()
                .find(|(_, l)| l.mark != Mark::Met)
            {
                return refuse(format!(
                    "line {} is not shown as met: \"{}\". Show its proof with org_task check, or hand the task back with why",
                    i + 1,
                    l.text
                ));
            }
            change(CHECK, facts, w.body.clone(), "finished", "")?;
            Ok(
                "It waits for the user's check on Today. Done is their word; do not call it done before they do."
                    .into(),
            )
        }
        Act::HandBack { why } => {
            let why = one_line(why, FACT_CHARS);
            if why.is_empty() {
                return refuse(
                    "handing a task back needs `why`: what stopped you, and how far you got",
                );
            }
            set(&mut facts, "Handed back", &why);
            change(BACK, facts, w.body.clone(), "handed back", &why)?;
            Ok(
                "Handed back. It waits for the user with your reason; leave it until they answer."
                    .into(),
            )
        }
    }
}

/// What the reader does with a task from its page.
#[derive(Debug)]
pub enum Mine<'a> {
    /// Done, whatever its lines say: the log names the ones not met.
    Accept,
    /// Theirs to do now.
    Take,
    /// Nobody's: an agent may take it.
    Free,
    /// Back to whoever holds it, with what they said.
    Back { say: &'a str },
}

pub fn mine(
    conn: &Connection,
    root: &str,
    desk: i64,
    key: &str,
    act: &Mine<'_>,
    now: i64,
) -> Result<Record> {
    let w = task(conn, root, desk, key)?;
    let mut facts = w.record.facts.clone();
    let (state, name, why) = match act {
        Mine::Accept => {
            let unmet: Vec<String> = lines(&w.body)
                .into_iter()
                .filter(|l| l.mark != Mark::Met)
                .map(|l| l.text)
                .collect();
            set(&mut facts, "Handed back", "");
            set(&mut facts, "You said", "");
            let why = if unmet.is_empty() {
                String::new()
            } else {
                one_line(&format!("with not met: {}", unmet.join(" · ")), 400)
            };
            (DONE, "closed", why)
        }
        Mine::Take => {
            set(&mut facts, "Holder", "you");
            set(&mut facts, "Panel", "");
            set(&mut facts, "Handed back", "");
            (HELD, "took", String::new())
        }
        Mine::Free => {
            set(&mut facts, "Holder", "");
            set(&mut facts, "Panel", "");
            set(&mut facts, "Handed back", "");
            (OPEN, "freed", String::new())
        }
        Mine::Back { say } => {
            let say = one_line(say, FACT_CHARS);
            if say.is_empty() {
                return refuse("say what is still wrong, so whoever holds it knows");
            }
            set(&mut facts, "You said", &say);
            set(&mut facts, "Handed back", "");
            let state = if fact(&facts, "Holder").is_empty() {
                OPEN
            } else {
                HELD
            };
            (state, "sent back", say)
        }
    };
    save(
        conn,
        root,
        desk,
        &w,
        Change {
            state,
            facts,
            body: w.body.clone(),
            who: "you",
            by: "",
            act: name,
            why: &why,
        },
        now,
    )
}

/// The first done-means line of each task not done, and how many lines it
/// has: what Work's rows say under a title.
pub fn means(conn: &Connection, root: &str, desk: i64) -> Result<Vec<(String, String, usize)>> {
    Ok(list(conn, desk)?
        .into_iter()
        .filter(|r| r.kind == "task" && r.state != DONE)
        .take(200)
        .filter_map(|r| {
            let text = fs::read_to_string(key_path(root, &r.key)).ok()?;
            let ls = lines(&text[head(&text).1..]);
            let first = ls.first().map(|l| l.text.clone()).unwrap_or_default();
            Some((r.key, first, ls.len()))
        })
        .collect())
}

/// Work in a brief: how many tasks there are and where they stand. `None`
/// when there is none.
pub fn brief(conn: &Connection, desk: i64, me: &str) -> Result<Option<String>> {
    let mut tasks: Vec<Record> = Vec::new();
    let mut elsewhere = 0;
    for r in list(conn, desk)? {
        if r.kind != "task" || r.state == DONE {
            continue;
        }
        // One for another desk is not this agent's to take, so it is not
        // counted as free here.
        if route::held(conn, desk, &r.facts, me)?.is_some() {
            elsewhere += 1;
        } else {
            tasks.push(r);
        }
    }
    if tasks.is_empty() {
        return Ok((elsewhere > 0).then(|| {
            format!("{elsewhere} open tasks, each for another desk of this organization. None is yours here.\n")
        }));
    }
    let n = |f: &dyn Fn(&Record) -> bool| tasks.iter().filter(|r| f(r)).count();
    let free = n(&|r| fact(&r.facts, "Holder").is_empty());
    let back = n(&|r| r.state == BACK);
    let check = n(&|r| r.state == CHECK);
    let other = if elsewhere > 0 {
        format!("{elsewhere} more are for another desk (their Desk fact names it); leave those.\n")
    } else {
        String::new()
    };
    Ok(Some(format!(
        "{} open tasks: {free} free, {back} handed back, {check} waiting for the user's check.\norg_find with kind task lists them. Take one with org_task before you work on it; never work on one another holds.\n{other}",
        tasks.len()
    )))
}
