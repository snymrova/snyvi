//! What leaves the organization (screens 11, 25 and 26): the services it
//! can reach, and how far a reply may go through each.
//!
//! snyvi makes no outside call. A **service** is a record (`services/
//! telegram.md`, feature `integrations`) that says what an agent brings in
//! through it with its own tool, what may go out, the *name* of the key it
//! uses, and when it last worked. The value of a key is the desk's
//! (`crate::secrets`), typed by the reader and never in a record.
//!
//! A service that sends has a row here: **nothing**, **when I ask** (the
//! reader's press on Send, one message at a time), or **on its own**, with
//! the limits the reader set. Nothing an agent can reach calls `set`: the
//! row is the reader's, like a level. A service starts at "when I ask".
//!
//! "On its own" is narrow on purpose. A reply goes out without a press only
//! when the daemon can see all of it: the row is on and inside its trial,
//! the person is already in People, a Knowledge page was read, there is no
//! gap and no guess, the hour is inside the window and the day's count is
//! under its limit. What the daemon cannot see (money, a complaint) is the
//! handbook's and the skill's to hand back.

use super::task::{fact, set as put};
use super::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Out {
    Nothing = 0,
    Ask = 1,
    Own = 2,
}

impl Out {
    pub fn name(self) -> &'static str {
        match self {
            Out::Nothing => "nothing",
            Out::Ask => "ask",
            Out::Own => "own",
        }
    }

    /// As a sentence says it.
    pub fn words(self) -> &'static str {
        match self {
            Out::Nothing => "nothing",
            Out::Ask => "when I ask",
            Out::Own => "on its own",
        }
    }

    pub fn named(s: &str) -> Option<Out> {
        [Out::Nothing, Out::Ask, Out::Own]
            .into_iter()
            .find(|l| l.name() == s)
    }

    fn of(n: i64) -> Out {
        match n {
            0 => Out::Nothing,
            2 => Out::Own,
            _ => Out::Ask,
        }
    }
}

/// A service's states.
pub const ASKED: &str = "asked for";
pub const WORKING: &str = "working";
pub const BROKEN: &str = "not working";

/// One service's row: what the record says and how far a reply may go.
#[derive(Serialize, Debug, PartialEq)]
pub struct Row {
    /// The service's name in a key: `telegram` of `services/telegram`.
    pub service: String,
    pub title: String,
    /// What it may send, as its record says; empty when it sends nothing.
    pub sends: String,
    pub level: Out,
    pub per_day: i64,
    pub from_hour: i64,
    pub to_hour: i64,
    pub back_after: i64,
    /// When a trial of "on its own" ends; 0 for none.
    pub until: i64,
    /// A trial ran out and the row went back to asking: the reader is asked.
    pub ended: bool,
    pub regrets: i64,
    /// Replies sent through it in the last 30 days, and on their own today.
    pub sent_month: i64,
    pub own_today: i64,
}

struct Kept {
    level: Out,
    per_day: i64,
    from_hour: i64,
    to_hour: i64,
    back_after: i64,
    until: i64,
    regrets: i64,
}

const DEFAULT: Kept = Kept {
    level: Out::Ask,
    per_day: 20,
    from_hour: 8,
    to_hour: 21,
    back_after: 1,
    until: 0,
    regrets: 0,
};

fn kept(conn: &Connection, desk: i64, service: &str) -> Result<Kept> {
    Ok(conn
        .query_row(
            "SELECT level, per_day, from_hour, to_hour, back_after, until, regrets FROM org_out
             WHERE desk_id = ?1 AND service = ?2",
            params![desk, service],
            |r| {
                Ok(Kept {
                    level: Out::of(r.get(0)?),
                    per_day: r.get(1)?,
                    from_hour: r.get(2)?,
                    to_hour: r.get(3)?,
                    back_after: r.get(4)?,
                    until: r.get(5)?,
                    regrets: r.get(6)?,
                })
            },
        )
        .optional()?
        .unwrap_or(DEFAULT))
}

/// A channel's name as a service is keyed by it: `Telegram` is `telegram`.
pub fn name_of(channel: &str) -> String {
    slug(channel)
}

/// The service a channel goes through, when there is one.
pub fn service(conn: &Connection, desk: i64, channel: &str) -> Result<Option<Record>> {
    let key = format!("services/{}", name_of(channel));
    Ok(list(conn, desk)?.into_iter().find(|r| r.key == key))
}

fn sends(r: &Record) -> String {
    let s = fact(&r.facts, "Sends");
    if s.eq_ignore_ascii_case("nothing") {
        String::new()
    } else {
        s.to_string()
    }
}

/// How far a reply may go through a channel now. Nothing when there is no
/// such service, when it sends nothing, or when it is not working; a trial
/// that ran out reads as asking.
pub fn level(conn: &Connection, desk: i64, channel: &str, now: i64) -> Result<Out> {
    let Some(r) = service(conn, desk, channel)? else {
        return Ok(Out::Nothing);
    };
    if sends(&r).is_empty() || r.state == BROKEN || r.state == ASKED {
        return Ok(Out::Nothing);
    }
    let k = kept(conn, desk, &name_of(channel))?;
    Ok(if k.level == Out::Own && k.until > 0 && now >= k.until {
        Out::Ask
    } else {
        k.level
    })
}

fn epoch(r: &Record, name: &str) -> i64 {
    fact(&r.facts, name).parse().unwrap_or(0)
}

/// The hour of the day where the reader is.
fn hour(now: i64) -> i64 {
    let off = i64::from(crate::due::offset().whole_seconds());
    (now + off).rem_euclid(86_400) / 3600
}

/// The start of the reader's day.
fn midnight(now: i64) -> i64 {
    let off = i64::from(crate::due::offset().whole_seconds());
    now - (now + off).rem_euclid(86_400)
}

/// The rows of "what leaves the organization": every service that sends.
pub fn table(conn: &Connection, desk: i64, now: i64) -> Result<Vec<Row>> {
    let all = list(conn, desk)?;
    let mut out = Vec::new();
    for r in all.iter().filter(|r| r.kind == "service") {
        let sends = sends(r);
        if sends.is_empty() {
            continue;
        }
        let name = r.key.trim_start_matches("services/").to_string();
        let k = kept(conn, desk, &name)?;
        let through = |m: &&Record| {
            m.kind == "message"
                && m.state == super::talk::SENT
                && name_of(fact(&m.facts, "Channel")) == name
        };
        let ended = k.level == Out::Own && k.until > 0 && now >= k.until;
        out.push(Row {
            title: r.title.clone(),
            sends,
            level: if ended { Out::Ask } else { k.level },
            per_day: k.per_day,
            from_hour: k.from_hour,
            to_hour: k.to_hour,
            back_after: k.back_after,
            until: k.until,
            ended,
            regrets: k.regrets,
            sent_month: all
                .iter()
                .filter(through)
                .filter(|m| epoch(m, "Sent") > now - 30 * 86_400)
                .count() as i64,
            own_today: all
                .iter()
                .filter(through)
                .filter(|m| fact(&m.facts, "Own") == "yes" && epoch(m, "Sent") >= midnight(now))
                .count() as i64,
            service: name,
        });
    }
    Ok(out)
}

/// What the reader sets on a row. A field left out stays.
#[derive(Debug, Default)]
pub struct Set {
    pub level: Option<Out>,
    pub per_day: Option<i64>,
    pub from_hour: Option<i64>,
    pub to_hour: Option<i64>,
    pub back_after: Option<i64>,
    /// "On its own" for a week, then ask again.
    pub trial: bool,
}

/// The reader sets a row. What its level was and is, for the log; `None`
/// when there is no such service or it sends nothing.
pub fn set(
    conn: &Connection,
    desk: i64,
    service_name: &str,
    s: &Set,
    now: i64,
) -> Result<Option<(Out, Out)>> {
    let name = name_of(service_name);
    let Some(r) = service(conn, desk, &name)? else {
        return Ok(None);
    };
    if sends(&r).is_empty() {
        return Ok(None);
    }
    let was = kept(conn, desk, &name)?;
    let to = s.level.unwrap_or(was.level);
    let until = match (s.level, s.trial) {
        (Some(Out::Own), true) => now + 7 * 86_400,
        (Some(_), _) => 0,
        (None, _) => was.until,
    };
    // A row turned on again starts with a clean count of what was regretted.
    let regrets = if s.level == Some(Out::Own) {
        0
    } else {
        was.regrets
    };
    conn.execute(
        "INSERT INTO org_out(desk_id, service, level, per_day, from_hour, to_hour, back_after, until, regrets, set_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)
         ON CONFLICT(desk_id, service) DO UPDATE SET level = ?3, per_day = ?4, from_hour = ?5,
           to_hour = ?6, back_after = ?7, until = ?8, regrets = ?9, set_at = ?10",
        params![
            desk,
            name,
            to as i64,
            s.per_day.unwrap_or(was.per_day).clamp(1, 500),
            s.from_hour.unwrap_or(was.from_hour).clamp(0, 23),
            s.to_hour.unwrap_or(was.to_hour).clamp(1, 24),
            s.back_after.unwrap_or(was.back_after).clamp(1, 20),
            until,
            regrets,
            now
        ],
    )?;
    Ok(Some((was.level, to)))
}

/// Whether a drafted reply may go out without the reader's press, and when
/// not, the first reason: what the reader is shown beside the draft.
pub fn qualifies(
    conn: &Connection,
    desk: i64,
    m: &[(String, String)],
    reply: &str,
    read: &[String],
    now: i64,
) -> Result<std::result::Result<(), &'static str>> {
    let channel = fact(m, "Channel");
    if level(conn, desk, channel, now)? != Out::Own {
        return Ok(Err("the service sends when asked"));
    }
    let k = kept(conn, desk, &name_of(channel))?;
    let all = list(conn, desk)?;
    let person = fact(m, "Person");
    if person.is_empty() || !all.iter().any(|r| r.kind == "person" && r.key == person) {
        return Ok(Err("the sender is not in People yet"));
    }
    if !read
        .iter()
        .any(|k| all.iter().any(|r| r.kind == "page" && &r.key == k))
    {
        return Ok(Err("no Knowledge page was read for it"));
    }
    if !fact(m, "Gap").is_empty() || reply.contains(GUESS) {
        return Ok(Err("it has a gap or a guess"));
    }
    let h = hour(now);
    if h < k.from_hour || h >= k.to_hour {
        return Ok(Err("it is outside the hours you set"));
    }
    let today = all
        .iter()
        .filter(|r| {
            r.kind == "message"
                && fact(&r.facts, "Own") == "yes"
                && name_of(fact(&r.facts, "Channel")) == name_of(channel)
                && epoch(r, "Pressed") >= midnight(now)
        })
        .count() as i64;
    if today >= k.per_day {
        return Ok(Err("the day's limit is reached"));
    }
    Ok(Ok(()))
}

/// The reader says a reply that went out on its own should not have. At the
/// count they set, the row goes back to asking. Whether it did.
pub fn regret(conn: &Connection, desk: i64, channel: &str, now: i64) -> Result<bool> {
    let name = name_of(channel);
    let k = kept(conn, desk, &name)?;
    let regrets = k.regrets + 1;
    let back = k.level == Out::Own && regrets >= k.back_after;
    conn.execute(
        "UPDATE org_out SET regrets = ?3, level = ?4, until = CASE WHEN ?5 THEN 0 ELSE until END, set_at = ?6
         WHERE desk_id = ?1 AND service = ?2",
        params![
            desk,
            name,
            regrets,
            if back { Out::Ask } else { k.level } as i64,
            back,
            now
        ],
    )?;
    Ok(back)
}

/// A service was reached just now: its record says so, and that it works.
/// Written at most once in ten minutes, and not logged: it is a clock, not
/// a change anyone made.
pub fn worked(conn: &Connection, root: &str, desk: i64, channel: &str, now: i64) -> Result<()> {
    let Some(r) = service(conn, desk, channel)? else {
        return Ok(());
    };
    if now - epoch(&r, "Worked") < 600 && r.state == WORKING {
        return Ok(());
    }
    let Some(w) = read(conn, root, desk, &r.key)? else {
        return Ok(());
    };
    let mut facts = r.facts.clone();
    put(&mut facts, "Worked", &now.to_string());
    let d = Draft {
        kind: "service".into(),
        slug: name_of(channel),
        title: r.title.clone(),
        state: WORKING.into(),
        body: w.body,
        facts: Some(facts),
    };
    write(conn, root, desk, &d, &r.updated_by, now)?;
    Ok(())
}

/// An agent tried a service with its own tool and says how it went (screen
/// 25): the steps it took, and in plain words what the service answered.
/// The record then reads working or not working, and nothing is brought in
/// or sent through one that is not.
pub fn tested(
    conn: &Connection,
    root: &str,
    desk: i64,
    service_name: &str,
    (ok, said): (bool, &str),
    by: &str,
    now: i64,
) -> Result<String> {
    if run::paused(conn, desk)? > 0 {
        return refuse(format!("{} Nothing was noted.", run::PAUSED));
    }
    if access::level(conn, desk, "integrations")? < access::Level::Propose {
        return refuse(
            "the access table has integrations below propose: you may not report on a service. Only the user changes a level",
        );
    }
    let Some(r) = service(conn, desk, service_name)? else {
        return refuse(format!(
            "there is no service \"{service_name}\"; org_find with kind service lists them. To ask for a new one, org_propose with kind service"
        ));
    };
    let said = one_line(said, FACT_CHARS);
    if !ok && said.is_empty() {
        return refuse(
            "a test that failed needs `why`: what you tried and what the service answered, in plain words",
        );
    }
    let w = read(conn, root, desk, &r.key)?.context("a service's file")?;
    let mut facts = r.facts.clone();
    put(&mut facts, "Tested", &now.to_string());
    put(&mut facts, "Test", &said);
    if ok {
        put(&mut facts, "Worked", &now.to_string());
    }
    let by = if by.is_empty() { "agent" } else { by };
    let d = Draft {
        kind: "service".into(),
        slug: name_of(service_name),
        title: r.title.clone(),
        state: if ok { WORKING } else { BROKEN }.into(),
        body: w.body.clone(),
        facts: Some(facts),
    };
    let wr = write(conn, root, desk, &d, by, now)?;
    log::add(
        conn,
        &log::Entry {
            desk,
            who: "agent",
            by,
            act: "tested",
            key: &wr.record.key,
            title: &wr.record.title,
            why: &if ok {
                format!("it works. {said}")
            } else {
                format!("failed: {said}")
            },
            before: wr.before.as_deref(),
            after: Some(&wr.after),
            ..Default::default()
        },
        now,
    )?;
    Ok(if ok {
        format!("{} is noted as working.", r.title)
    } else {
        format!(
            "{} is noted as not working, with what you said. Nothing is brought in or sent through it until a test passes; the user sees the reason in Integrations.",
            r.title
        )
    })
}

/// A reply that went out through a service, as the record of "on its own"
/// reads it (screen 26): whether the reader sent it as drafted.
#[derive(Serialize, Debug, PartialEq)]
pub struct Went {
    pub key: String,
    pub title: String,
    pub at: i64,
    pub changed: bool,
    pub own: bool,
}

/// The last replies sent through a service, newest first.
pub fn went(conn: &Connection, desk: i64, service_name: &str, limit: usize) -> Result<Vec<Went>> {
    let name = name_of(service_name);
    let mut rows: Vec<Went> = list(conn, desk)?
        .into_iter()
        .filter(|m| {
            m.kind == "message"
                && m.state == super::talk::SENT
                && name_of(fact(&m.facts, "Channel")) == name
        })
        .map(|m| Went {
            at: epoch(&m, "Sent"),
            changed: fact(&m.facts, "Changed") == "yes",
            own: fact(&m.facts, "Own") == "yes",
            key: m.key,
            title: m.title,
        })
        .collect();
    rows.sort_by_key(|w| -w.at);
    rows.truncate(limit);
    Ok(rows)
}

/// Integrations in a brief: the services, a line each. `None` with none.
pub fn brief(conn: &Connection, desk: i64, now: i64) -> Result<Option<String>> {
    let all: Vec<Record> = list(conn, desk)?
        .into_iter()
        .filter(|r| r.kind == "service")
        .collect();
    if all.is_empty() {
        return Ok(None);
    }
    let mut out = String::new();
    for r in &all {
        let name = r.key.trim_start_matches("services/");
        let key = fact(&r.facts, "Key");
        let goes = match level(conn, desk, name, now)? {
            Out::Nothing => "sends nothing",
            Out::Ask => "sends when the user asks",
            Out::Own => "may send on its own, inside the user's limits",
        };
        out.push_str(&format!(
            "{name} ({}) · {goes}{}\n",
            if r.state.is_empty() {
                "not tested"
            } else {
                &r.state
            },
            if key.is_empty() {
                String::new()
            } else {
                format!(" · key by name: {key}")
            }
        ));
    }
    out.push_str(
        "You reach a service with your own tool; snyvi calls nothing. A key is used by its name, never read or printed. org_read services/<name> says what to bring in.\n",
    );
    Ok(Some(out))
}
