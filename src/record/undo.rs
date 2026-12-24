//! Undo, from the log (screen 12): a line's change taken back.
//!
//! A record changes and its history does not, so an undo is a new line and
//! a new write, never a line removed: the file is made to say again what
//! the line's `before` holds, and the line is marked undone. A record that
//! the line made is put away, out of the list and kept: its file moves to
//! `org/.away/`, where no index looks, and its words stay in the log.
//!
//! Only the latest change to a record can be taken back this way: when the
//! file no longer says what the line wrote, the undo is refused in words,
//! and the reader edits the record instead. A level the reader set is put
//! back the same way. The reader's alone: no route behind the token is here.

use super::*;

/// A record's file made to say `text` again, as the log kept it.
pub(super) fn restore(
    conn: &Connection,
    root: &str,
    desk: i64,
    key: &str,
    text: &str,
    now: i64,
) -> Result<Written> {
    let Some((k, s)) = parse_key(key) else {
        return refuse(format!("\"{key}\" is not a record's key"));
    };
    let (pairs, at) = head(text);
    let get = |name: &str| pairs.iter().find(|(k, _)| *k == name).map(|(_, v)| *v);
    let d = Draft {
        kind: k.name.to_string(),
        slug: s.to_string(),
        title: get("title").unwrap_or(s).to_string(),
        state: get("state").unwrap_or("").to_string(),
        body: text[at..].to_string(),
        facts: Some(facts_in(text)),
    };
    write(conn, root, desk, &d, "you", now)
}

/// A record taken out of the list and kept: its file moves under
/// `org/.away/`, named by when, and its row is marked removed.
pub(super) fn put_away(
    conn: &Connection,
    root: &str,
    desk: i64,
    key: &str,
    now: i64,
) -> Result<()> {
    if parse_key(key).is_none() {
        return refuse(format!("\"{key}\" is not a record's key"));
    }
    let from = key_path(root, key);
    let dir = Path::new(root).join(".away");
    fs::create_dir_all(&dir).with_context(|| format!("making {}", dir.display()))?;
    let to = dir.join(format!("{}-{}.md", key.replace('/', "-"), stamp(now)));
    fs::rename(&from, &to).with_context(|| format!("putting away {}", from.display()))?;
    conn.execute(
        "UPDATE org_records SET removed_at = ?3 WHERE org_id = ?1 AND key = ?2",
        params![desk, key, now],
    )?;
    Ok(())
}

/// Take back what line `id` of a desk's log did. What was done, in a few
/// words; `None` when the desk has no such line.
pub fn undo(conn: &Connection, root: &str, desk: i64, id: i64, now: i64) -> Result<Option<String>> {
    #[allow(clippy::type_complexity)]
    let row: Option<(
        String,
        String,
        String,
        String,
        Option<String>,
        Option<String>,
        i64,
        i64,
    )> = conn
        .query_row(
            "SELECT act, key, title, why, before, after, undone_at, proposal FROM org_log
             WHERE id = ?1 AND org_id = ?2",
            params![id, desk],
            |r| {
                Ok((
                    r.get(0)?,
                    r.get(1)?,
                    r.get(2)?,
                    r.get(3)?,
                    r.get(4)?,
                    r.get(5)?,
                    r.get(6)?,
                    r.get(7)?,
                ))
            },
        )
        .optional()?;
    let Some((act, key, title, why, before, after, undone_at, proposal)) = row else {
        return Ok(None);
    };
    if undone_at > 0 {
        return refuse("that line was already undone");
    }
    let done = match (act.as_str(), after) {
        ("wrote" | "accepted" | "closed" | "set", Some(after)) => {
            let now_says = fs::read_to_string(key_path(root, &key)).ok();
            if now_says.as_deref() != Some(after.as_str()) {
                return refuse(format!(
                    "{title} has changed since that line, so it cannot be put back whole; open the record and edit it"
                ));
            }
            let said = match &before {
                Some(text) => {
                    restore(conn, root, desk, &key, text, now)?;
                    format!("{title} says what it said before")
                }
                None => {
                    put_away(conn, root, desk, &key, now)?;
                    format!("{title} is out of the list, and kept")
                }
            };
            log::add(
                conn,
                &log::Entry {
                    desk,
                    who: "you",
                    act: "undid",
                    key: &key,
                    title: &title,
                    why: &why,
                    before: Some(&after),
                    after: before.as_deref(),
                    proposal,
                    ..Default::default()
                },
                now,
            )?;
            said
        }
        // 1.78: what a `measured` line added is taken back by a line of
        // its own; the values file only grows.
        // 1.78: what a `measured` line added is taken back by a line of
        // its own; the values file only grows.
        // 2.4: a batch is one line, and its Undo is every record it wrote.
        ("batch", _) => batched(conn, root, desk, (id, &title), now)?,
        ("measured", Some(after)) => measured(conn, root, desk, (&key, &title, &why), &after, now)?,
        ("level", _) => {
            // A level line's why is "propose to do": what it was, what it became.
            let Some(was) = why
                .split_once(" to ")
                .and_then(|(was, _)| access::Level::named(was))
            else {
                return refuse("that line does not say what the level was");
            };
            let Some(from) = access::set(conn, desk, &title, was, now)? else {
                return refuse(format!("there is no feature {title}"));
            };
            log::add(
                conn,
                &log::Entry {
                    desk,
                    who: "you",
                    act: "level",
                    title: &title,
                    why: &format!("{} to {}", from.name(), was.name()),
                    ..Default::default()
                },
                now,
            )?;
            format!("{title} is back at {}", was.name())
        }
        _ => return refuse("there is nothing on that line to undo"),
    };
    conn.execute(
        "UPDATE org_log SET undone_at = ?2 WHERE id = ?1",
        params![id, now],
    )?;
    Ok(Some(done))
}

/// A batch's line taken back (`batch::undo`), and the undo logged. What the
/// reader is told.
fn batched(
    conn: &Connection,
    root: &str,
    desk: i64,
    (id, title): (i64, &str),
    now: i64,
) -> Result<String> {
    let said = batch::undo(conn, root, desk, id, now)?;
    log::add(
        conn,
        &log::Entry {
            desk,
            who: "you",
            act: "undid",
            title,
            why: &said,
            ..Default::default()
        },
        now,
    )?;
    Ok(said)
}

/// What a `measured` line added, taken back by a line of the values file's
/// own, and the undo logged. What the reader is told.
fn measured(
    conn: &Connection,
    root: &str,
    desk: i64,
    (key, title, why): (&str, &str, &str),
    after: &str,
    now: i64,
) -> Result<String> {
    number::undo(conn, root, desk, key, after, now)?;
    log::add(
        conn,
        &log::Entry {
            desk,
            who: "you",
            act: "undid",
            key,
            title,
            why,
            ..Default::default()
        },
        now,
    )?;
    Ok(format!("{title}: those values are taken back"))
}
