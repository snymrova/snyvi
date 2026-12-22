//! 2.4: a kind of record the business names itself (plan 990dd29c46, part 1).
//!
//! Until now every kind was written into snyvi (`KINDS`). A business keeps
//! things nobody here thought of: orders, posts, stock. Such a kind is one
//! file, `collections/orders.md`: its name is the file's, its records live in
//! the folder of that name (`orders/christmas-box.md`), its fields are the
//! lines `fields::parse` already reads, and under `## Stages` the stages a
//! record moves through, a line each. A stage marked `you` is the reader's:
//! an agent's move into it waits for their yes whatever the access table
//! says (`gate`).
//!
//! The rest of this crate takes a kind as `&'static Kind`, so a kind first
//! seen is kept for the life of the daemon (`intern`): a name and a row,
//! once, and at most `KINDS_MAX` of them. The names are the same for every
//! organization, and whether one organization *has* a kind is its file's to
//! say (`has`), asked at every write.
//!
//! All of them share one row of the access table, `records`.

use super::*;
use std::sync::Mutex;

/// The access table's row for every kind of the reader's own.
pub const FEATURE: &str = "records";
/// How many kinds are kept in one run of the daemon, across organizations.
const KINDS_MAX: usize = 256;
/// How many kinds of its own one organization has.
pub const PER_ORG: usize = 40;
/// How many stages one kind has.
const STAGES: usize = 12;
const NAME_CHARS: usize = 40;

static OWN: Mutex<Vec<&'static Kind>> = Mutex::new(Vec::new());

fn own() -> std::sync::MutexGuard<'static, Vec<&'static Kind>> {
    OWN.lock().unwrap_or_else(|e| e.into_inner())
}

/// Folders of an organization that are no kind's: snyvi's own, and a few
/// kept for what may come.
const KEPT: &[&str] = &["values", "scripts", "files", "media", "views", "packs"];

/// Whether a name can be a kind of the reader's: a slug, not a kind or a
/// folder snyvi has.
fn free(name: &str) -> bool {
    !name.is_empty()
        && slug(name) == name
        && name.chars().count() <= NAME_CHARS
        && !KEPT.contains(&name)
        && !KINDS.iter().any(|k| k.name == name || k.dir == name)
}

/// A kind of the reader's that this run has seen.
pub fn known(name: &str) -> Option<&'static Kind> {
    own().iter().find(|k| k.name == name).copied()
}

/// Every kind of the reader's this run has seen, in any organization.
pub fn registered() -> Vec<&'static Kind> {
    own().clone()
}

/// The kind of this name, kept from here on. `None` for a name that cannot
/// be one, or when the run already holds `KINDS_MAX`.
pub fn intern(name: &str) -> Option<&'static Kind> {
    if !free(name) {
        return None;
    }
    let mut own = own();
    if let Some(k) = own.iter().find(|k| k.name == name) {
        return Some(k);
    }
    if own.len() >= KINDS_MAX {
        return None;
    }
    let s: &'static str = Box::leak(name.to_string().into_boxed_str());
    let k: &'static Kind = Box::leak(Box::new(Kind {
        name: s,
        feature: FEATURE,
        dir: s,
        plural: s,
        agent: true,
    }));
    own.push(k);
    Some(k)
}

pub fn is_own(k: &Kind) -> bool {
    k.feature == FEATURE
}

/// The kinds an organization's folder defines: every `collections/<name>.md`
/// whose name can be one. Read from the folder, so a file dropped in by
/// hand is a kind at the next look.
pub fn names(root: &str) -> Vec<&'static Kind> {
    let Ok(dir) = fs::read_dir(Path::new(root).join("collections")) else {
        return Vec::new();
    };
    let mut stems: Vec<String> = dir
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().and_then(|e| e.to_str()) == Some("md") && p.is_file())
        .filter_map(|p| p.file_stem().and_then(|s| s.to_str()).map(str::to_string))
        .filter(|s| free(s))
        .collect();
    stems.sort();
    stems
        .iter()
        .take(PER_ORG)
        .filter_map(|s| intern(s))
        .collect()
}

/// Whether this organization has the kind: its file is there.
pub fn has(root: &str, k: &Kind) -> bool {
    !is_own(k) || key_path(root, &format!("collections/{}", k.name)).exists()
}

/// A proposed list of fields is for a kind there is, or names a new one that
/// can be: the refusal says which names are free.
pub fn may_define(root: &str, name: &str) -> Result<()> {
    if KINDS.iter().any(|k| k.name == name) {
        return Ok(());
    }
    if !free(name) {
        return refuse(format!(
            "\"{name}\" cannot name a kind: a name is lowercase letters, digits and hyphens, and not one snyvi uses for a folder of its own. Try the plural of what it holds: orders, posts, stock"
        ));
    }
    if known(name).is_none_or(|k| !has(root, k)) && names(root).len() >= PER_ORG {
        return refuse(format!(
            "this organization already has {PER_ORG} kinds of its own; a new one needs one of them gone first, which is the user's to do"
        ));
    }
    if intern(name).is_none() {
        return refuse("too many kinds were made since snyvi started; ask the user to restart it");
    }
    Ok(())
}

/// One stage a record of a kind moves through.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Stage {
    pub name: String,
    /// Only the reader moves a record into it.
    pub yours: bool,
}

/// The stages a kind's file names under `## Stages`: `- Quoted`, or
/// `- Confirmed: you` for one that is the reader's.
pub fn stages(body: &str) -> Vec<Stage> {
    let mut out: Vec<Stage> = Vec::new();
    let mut inside = false;
    for l in body.lines().map(str::trim) {
        if let Some(h) = l.strip_prefix("## ") {
            inside = h.trim().eq_ignore_ascii_case("stages");
            continue;
        }
        let Some(item) = l.strip_prefix("- ").filter(|_| inside) else {
            continue;
        };
        let (name, mark) = item.split_once(':').unwrap_or((item, ""));
        let name = one_line(name, STATE_CHARS);
        if name.is_empty() || out.iter().any(|s| s.name.eq_ignore_ascii_case(&name)) {
            continue;
        }
        let mark = mark.trim().to_lowercase();
        out.push(Stage {
            name,
            yours: ["you", "yours", "your yes", "me"].contains(&mark.as_str()),
        });
        if out.len() == STAGES {
            break;
        }
    }
    out
}

/// A kind's stages in one organization; none for a kind that has none.
pub fn stages_of(conn: &Connection, root: &str, org: i64, kind: &str) -> Result<Vec<Stage>> {
    Ok(read(conn, root, org, &format!("collections/{kind}"))?
        .map(|w| stages(&w.body))
        .unwrap_or_default())
}

/// What a draft's state is to be, and whether getting there is the
/// reader's. A kind with no stages keeps whatever state it is given.
#[derive(Debug, PartialEq)]
pub struct Gate {
    /// The state as it will be written: the stage's own spelling.
    pub state: String,
    /// The stage it moves into is the reader's, and it was not there.
    pub yours: bool,
}

/// Hold an agent's draft of a record to its kind's stages. A new record with
/// no stage named starts at the first; a stage that is not one is refused
/// with the ones there are.
pub fn gate(conn: &Connection, root: &str, org: i64, d: &Settled) -> Result<Gate> {
    let free = Gate {
        state: d.state.clone(),
        yours: false,
    };
    if !is_own(d.k) {
        return Ok(free);
    }
    let stages = stages_of(conn, root, org, d.k.name)?;
    if stages.is_empty() {
        return Ok(free);
    }
    let was = read(conn, root, org, &d.key)?
        .map(|w| w.record.state)
        .unwrap_or_default();
    let want = if d.state.is_empty() {
        if was.is_empty() {
            stages[0].name.clone()
        } else {
            was.clone()
        }
    } else {
        d.state.clone()
    };
    let Some(to) = stages.iter().find(|s| s.name.eq_ignore_ascii_case(&want)) else {
        let names: Vec<&str> = stages.iter().map(|s| s.name.as_str()).collect();
        return refuse(format!(
            "\"{want}\" is no stage of {}; its stages are {}",
            d.k.name,
            names.join(", ")
        ));
    };
    Ok(Gate {
        yours: to.yours && !to.name.eq_ignore_ascii_case(&was),
        state: to.name.clone(),
    })
}

/// A kind of the reader's as the page draws it: what it holds, its fields,
/// its stages and how many records there are.
#[derive(Serialize, Debug)]
pub struct Own {
    pub name: String,
    pub title: String,
    /// The first line of the file that is prose: what the kind is for.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub about: String,
    pub fields: Vec<fields::Field>,
    pub stages: Vec<Stage>,
    pub count: i64,
}

/// The first line of a kind's file that is neither a field, a heading nor
/// the line every list of fields opens with.
fn about(body: &str) -> String {
    body.lines()
        .map(str::trim)
        .find(|l| {
            !l.is_empty()
                && !l.starts_with('-')
                && !l.starts_with('#')
                && !l.starts_with("A line a field")
        })
        .map(|l| one_line(l, 200))
        .unwrap_or_default()
}

/// Every kind of its own an organization has, by name.
pub fn all(conn: &Connection, root: &str, org: i64) -> Result<Vec<Own>> {
    let mut out = Vec::new();
    for k in names(root) {
        let Some(w) = read(conn, root, org, &format!("collections/{}", k.name))? else {
            continue;
        };
        let count = conn.query_row(
            "SELECT COUNT(*) FROM org_records WHERE org_id = ?1 AND kind = ?2 AND removed_at = 0",
            params![org, k.name],
            |r| r.get(0),
        )?;
        out.push(Own {
            name: k.name.to_string(),
            title: w.record.title.clone(),
            about: about(&w.body),
            fields: fields::parse(&w.body),
            stages: stages(&w.body),
            count,
        });
    }
    Ok(out)
}

/// What a brief says of the organization's own kinds: a line each, its
/// count and its stages, the reader's marked.
pub fn brief(conn: &Connection, root: &str, org: i64) -> Result<Option<String>> {
    let kinds = all(conn, root, org)?;
    if kinds.is_empty() {
        return Ok(None);
    }
    let mut out = String::from("\nYOUR KINDS\n");
    for k in kinds.iter().take(12) {
        out.push_str(&format!("{} · {}", k.name, k.count));
        if !k.stages.is_empty() {
            let st: Vec<String> = k
                .stages
                .iter()
                .map(|s| {
                    if s.yours {
                        format!("{} (the user's)", s.name)
                    } else {
                        s.name.clone()
                    }
                })
                .collect();
            out.push_str(&format!(" · stages {}", st.join(" → ")));
        }
        out.push('\n');
    }
    out.push_str(
        "org_find with kind lists one; org_read collections/<kind> says its fields. Move a record with org_set, field Stage.\n",
    );
    Ok(Some(out))
}

/// An agent moves a record of one of the reader's kinds to a stage
/// (`org_set` with the field Stage). A stage that is the agent's is written
/// now and logged; one that is the reader's waits for their yes.
pub fn move_to(
    conn: &Connection,
    root: &str,
    org: i64,
    key: &str,
    stage: &str,
    from: &fields::Setter<'_>,
    now: i64,
) -> Result<Option<fields::Set>> {
    let Some((k, s)) = parse_key(key).filter(|(k, _)| is_own(k)) else {
        return Ok(None);
    };
    if stages_of(conn, root, org, k.name)?.is_empty() {
        return Ok(None);
    }
    let Some(w) = read(conn, root, org, key)? else {
        return refuse(format!("there is no record {key}"));
    };
    let d = Draft {
        kind: k.name.to_string(),
        slug: s.to_string(),
        title: w.record.title.clone(),
        state: one_line(stage, STATE_CHARS),
        body: w.body.clone(),
        facts: Some(w.record.facts.clone()),
    };
    let to = gate(conn, root, org, &settle(&d)?)?;
    if to.state.eq_ignore_ascii_case(&w.record.state) {
        return refuse(format!("{} is already at {}", w.record.title, to.state));
    }
    let source = one_line(from.source, 200);
    if source.is_empty() {
        return refuse("org_set needs `source`: what you read that moves it (a record's key, a message, a file)");
    }
    let why = format!(
        "{} → {} · {}from {source}",
        if w.record.state.is_empty() {
            "new"
        } else {
            &w.record.state
        },
        to.state,
        match one_line(from.why, 160) {
            w if w.is_empty() => String::new(),
            w => format!("{w} · "),
        }
    );
    if to.yours {
        let read_keys: Vec<String> = parse_key(&source)
            .map(|_| source.clone())
            .into_iter()
            .collect();
        let asker = propose::Asker {
            why: &why,
            read: &read_keys,
            by: from.by,
            pane: from.pane,
            wait: true,
        };
        let mut d = d;
        d.state = to.state;
        return Ok(Some(
            match propose::propose(conn, root, org, &d, &asker, now)? {
                propose::Outcome::Waiting(id) => fields::Set::Waiting(id),
                propose::Outcome::Written(rec) => fields::Set::Written(rec),
            },
        ));
    }
    // A stage that is the agent's is moved as an observed field is set:
    // written now and logged, held to the pause, the table and the hour.
    if run::paused(conn, org)? > 0 {
        return refuse(format!(
            "{} Nothing was moved. Tell the user what you would have moved; only they resume.",
            run::PAUSED
        ));
    }
    if access::level(conn, org, FEATURE)? < access::Level::Propose {
        return refuse(format!(
            "the access table has {FEATURE} at \"read\" for agents, so nothing is moved here; only the user changes a level"
        ));
    }
    if routine::first_run(conn, org, from.pane, now)? {
        return refuse(
            "this routine has not finished a run yet, so its first changes wait for the user: propose the record whole with org_propose",
        );
    }
    let sets: i64 = conn.query_row(
        "SELECT COUNT(*) FROM org_log WHERE org_id = ?1 AND who = 'agent' AND act = 'set' AND at > ?2",
        params![org, now - 3600],
        |r| r.get(0),
    )?;
    if sets >= fields::SETS_PER_HOUR {
        return refuse(format!(
            "{} fields were set here in the last hour; stop, and tell the user what is left",
            fields::SETS_PER_HOUR
        ));
    }
    let mut d = d;
    d.state = to.state;
    let wr = write(conn, root, org, &d, from.by, now)?;
    log::add(
        conn,
        &log::Entry {
            desk: org,
            who: "agent",
            by: from.by,
            act: "set",
            key: &wr.record.key,
            title: &wr.record.title,
            why: &why,
            before: wr.before.as_deref(),
            after: Some(&wr.after),
            ..Default::default()
        },
        now,
    )?;
    Ok(Some(fields::Set::Written(wr.record)))
}
