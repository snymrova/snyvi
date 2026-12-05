//! 1.71: an organization's records, as an agent in a panel reaches them
//! (`crate::record`, plan 9a256f6332): the brief, a search, one record,
//! what changed, and a proposal. Five tools shaped like the job, not like
//! the tables: an agent starts from `org_brief`, finds by words, reads one
//! record at a time, and changes nothing except through `org_propose`,
//! which the access table turns into a wait for the user or a write.
//!
//! Listed only when `SNYVI_ORG` is set, until the screens are the default
//! (release 3): a session without it is offered what it was before.

use super::{arg, said, Session};
use crate::browse::urlencode;
use crate::client;
use serde_json::{json, Value};

const BRIEF: &str = "Read this desk's organization brief before any work on the business: what it is (About), how far you may go \
in each feature (the access table: read, propose or do), what the user answered to your earlier proposals, and \
what you are not shown. About 300 words. Everything past it is a call away: org_find, then org_read.";

const FIND: &str = "Search the organization's records (people, knowledge pages, About) by words. Answers one line a record: its \
key, title, state and the words around the match. Read the ones you need with org_read; do not answer from \
the line alone. A feature you have no access to is named as not read: say so instead of guessing.";

const READ: &str = "Read one record whole by its key (about, people/meera-shah, knowledge/night-routine): its text, the records \
it links to and the ones that link to it. Name every record you used in `read` when you propose.";

const CHANGED: &str = "List the records that changed in the last hours, newest first, with who changed each: the user, an agent by \
name, or a file edited outside snyvi. For a job that runs again: start from what moved since the last run.";

const PROPOSE: &str = "Propose a new record or a change to one. Send the record whole (the body as it should read after, not a \
patch) with `why`, one line the user reads before saying yes, and `read`, the keys you used. The access table \
decides: at propose it waits for the user's yes and your next org_brief tells you the answer; at do it is \
written now and logged. Pass `key` to change a record; without one a new record is named from its title. \
Link records as [[people/meera-shah]]. Never fill a field by guessing.";

pub(super) fn specs() -> Vec<Value> {
    let read_only = json!({ "readOnlyHint": true, "destructiveHint": false, "idempotentHint": true, "openWorldHint": false });
    vec![
        json!({
            "name": "org_brief", "title": "Read the organization brief", "description": BRIEF,
            "inputSchema": { "type": "object", "properties": {}, "additionalProperties": false },
            "annotations": read_only
        }),
        json!({
            "name": "org_find", "title": "Search the organization's records", "description": FIND,
            "inputSchema": { "type": "object", "properties": {
                "query": { "type": "string", "description": "A few words: a name, a topic. All must match." }
            }, "required": ["query"], "additionalProperties": false },
            "annotations": read_only
        }),
        json!({
            "name": "org_read", "title": "Read one record", "description": READ,
            "inputSchema": { "type": "object", "properties": {
                "key": { "type": "string", "description": "The record's key, from org_find or a [[link]]." }
            }, "required": ["key"], "additionalProperties": false },
            "annotations": read_only
        }),
        json!({
            "name": "org_changed", "title": "List what changed", "description": CHANGED,
            "inputSchema": { "type": "object", "properties": {
                "hours": { "type": "integer", "minimum": 1, "maximum": 720, "description": "How far back. Default 24." }
            }, "additionalProperties": false },
            "annotations": read_only
        }),
        json!({
            "name": "org_propose", "title": "Propose a record or a change", "description": PROPOSE,
            "inputSchema": { "type": "object", "properties": {
                "key": { "type": "string", "description": "The record to change. Leave out for a new one." },
                "kind": { "type": "string", "enum": ["about", "person", "page"],
                    "description": "For a new record: about (the one page about the business), person, or page (knowledge)." },
                "title": { "type": "string", "description": "One line, at most 160 characters." },
                "state": { "type": "string", "description": "Optional word or two: member, lead, quiet, draft." },
                "body": { "type": "string", "description": "The record's text in Markdown, whole, at most 64 KB." },
                "why": { "type": "string", "description": "One line for the user: what this changes and on what ground." },
                "read": { "type": "array", "maxItems": 30, "items": { "type": "string" },
                    "description": "The keys of the records you read to write this." }
            }, "required": ["title", "body", "why"], "additionalProperties": false },
            "annotations": { "readOnlyHint": false, "destructiveHint": false, "idempotentHint": false, "openWorldHint": false }
        }),
    ]
}

const NO_DESK: &str =
    "This session is not running in a snyvi desk, so there is no organization to read.";

/// One record as a line: `people/meera-shah · Meera Shah (member)`.
fn line(r: &Value) -> String {
    let s = |k: &str| r.get(k).and_then(Value::as_str).unwrap_or("");
    let state = match s("state") {
        "" => String::new(),
        st => format!(" ({st})"),
    };
    format!("{} · {}{state}", s("key"), s("title"))
}

/// The features left out of an answer, said so.
fn not_read(v: &Value) -> String {
    let hidden: Vec<&str> = v["not_read"]
        .as_array()
        .map(|a| a.iter().filter_map(Value::as_str).collect())
        .unwrap_or_default();
    if hidden.is_empty() {
        String::new()
    } else {
        format!(
            "\nNot read: {} (no access). Say so if the answer needed it.",
            hidden.join(", ")
        )
    }
}

impl Session {
    pub(super) fn org_brief(&self, _args: &Value) -> Value {
        let Some(p) = self.pane.as_deref() else {
            return said(NO_DESK, true);
        };
        match client::pane_org(&self.paths, p, "brief") {
            Ok(v) => said(v["text"].as_str().unwrap_or_default(), false),
            Err(e) => said(format!("snyvi did not give the brief: {e}"), true),
        }
    }

    pub(super) fn org_find(&self, args: &Value) -> Value {
        let Some(p) = self.pane.as_deref() else {
            return said(NO_DESK, true);
        };
        let q = arg(args, "query");
        if q.is_empty() {
            return said("org_find needs `query`: a few words to look for.", true);
        }
        match client::pane_org(&self.paths, p, &format!("find?q={}", urlencode(&q))) {
            Ok(v) => {
                let hits = v["hits"].as_array().cloned().unwrap_or_default();
                if hits.is_empty() {
                    return said(
                        format!(
                            "No record matches \"{q}\". That is a gap, not an answer: say you did not find it.{}",
                            not_read(&v)
                        ),
                        false,
                    );
                }
                let lines: Vec<String> = hits
                    .iter()
                    .map(|h| format!("{}\n    {}", line(h), h["line"].as_str().unwrap_or("")))
                    .collect();
                said(format!("{}{}", lines.join("\n"), not_read(&v)), false)
            }
            Err(e) => said(format!("snyvi did not search: {e}"), true),
        }
    }

    pub(super) fn org_read(&self, args: &Value) -> Value {
        let Some(p) = self.pane.as_deref() else {
            return said(NO_DESK, true);
        };
        let key = arg(args, "key");
        if key.is_empty() {
            return said("org_read needs `key`, from org_find.", true);
        }
        match client::pane_org(&self.paths, p, &format!("read?key={}", urlencode(&key))) {
            Ok(v) => {
                let r = &v["record"];
                let keys = |k: &str| {
                    r[k].as_array()
                        .map(|a| {
                            a.iter()
                                .filter_map(Value::as_str)
                                .collect::<Vec<_>>()
                                .join(", ")
                        })
                        .filter(|s| !s.is_empty())
                };
                let mut out = line(r);
                let by = r["updated_by"].as_str().unwrap_or("");
                let at = r["updated_at"].as_i64().unwrap_or(0);
                if at > 0 {
                    out.push_str(&format!(
                        "\nchanged {}{}",
                        crate::text::ago(crate::store::now() - at),
                        if by.is_empty() {
                            String::new()
                        } else {
                            format!(" by {by}")
                        }
                    ));
                }
                if let Some(l) = keys("links") {
                    out.push_str(&format!("\nlinks to: {l}"));
                }
                if let Some(l) = keys("linked_from") {
                    out.push_str(&format!("\nlinked from: {l}"));
                }
                out.push_str(&format!("\n\n{}", r["body"].as_str().unwrap_or("")));
                said(out, false)
            }
            Err(e) => said(format!("{e}"), true),
        }
    }

    pub(super) fn org_changed(&self, args: &Value) -> Value {
        let Some(p) = self.pane.as_deref() else {
            return said(NO_DESK, true);
        };
        let hours = args
            .get("hours")
            .and_then(Value::as_i64)
            .unwrap_or(24)
            .clamp(1, 720);
        let since = crate::store::now() - hours * 3600;
        match client::pane_org(&self.paths, p, &format!("changed?since={since}")) {
            Ok(v) => {
                let rows = v["changed"].as_array().cloned().unwrap_or_default();
                if rows.is_empty() {
                    return said(
                        format!("Nothing changed in the last {hours} hours.{}", not_read(&v)),
                        false,
                    );
                }
                let lines: Vec<String> = rows
                    .iter()
                    .map(|r| {
                        let by = r["updated_by"].as_str().unwrap_or("");
                        let at = r["updated_at"].as_i64().unwrap_or(0);
                        format!(
                            "{} · {}{}",
                            line(r),
                            crate::text::ago(crate::store::now() - at),
                            if by.is_empty() {
                                String::new()
                            } else {
                                format!(" by {by}")
                            }
                        )
                    })
                    .collect();
                said(format!("{}{}", lines.join("\n"), not_read(&v)), false)
            }
            Err(e) => said(format!("snyvi did not list the changes: {e}"), true),
        }
    }

    pub(super) fn org_propose(&self, args: &Value) -> Value {
        let Some(p) = self.pane.as_deref() else {
            return said(NO_DESK, true);
        };
        let key = arg(args, "key");
        // A change names its record by key; the kind and the file's name are the key's.
        let (kind, slug) = if key.is_empty() {
            (arg(args, "kind"), String::new())
        } else {
            match crate::record::parse_key(&key) {
                Some((k, s)) => (k.name.to_string(), s.to_string()),
                None => {
                    return said(
                        format!("\"{key}\" is not a record's key; org_find gives keys, like people/meera-shah."),
                        true,
                    )
                }
            }
        };
        if kind.is_empty() {
            return said(
                "org_propose needs `kind` for a new record (about, person or page), or `key` to change one.",
                true,
            );
        }
        let body = json!({
            "kind": kind, "slug": slug,
            "title": arg(args, "title"), "state": arg(args, "state"),
            "body": args.get("body").and_then(Value::as_str).unwrap_or(""),
            "why": arg(args, "why"),
            "read": args.get("read").cloned().unwrap_or_else(|| json!([])),
            "by": self.by(),
        });
        match client::pane_thread(&self.paths, p, "org/propose", body) {
            Ok(r) => match (r.get("waiting").and_then(Value::as_i64), r.get("written")) {
                (Some(n), _) => said(
                    format!(
                        "Proposed as #{n}. It waits for the user's yes; nothing is written yet, so do not build on it as a fact. Your next org_brief says what they answered."
                    ),
                    false,
                ),
                (_, Some(w)) => said(
                    format!("Written and logged, with what it said before: {}.", line(w)),
                    false,
                ),
                _ => said("snyvi took it, and did not say how.", false),
            },
            Err(e) => said(format!("Not proposed: {e}"), true),
        }
    }
}
