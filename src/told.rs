//! What is left of telling (1.48-2.5). Until 2.6 a thread's end went one step
//! past its merge: snyvi raised "Shipped: <name>. Who should know?" and kept
//! where the world heard of it. Nobody answered it (audit d027acc933), so
//! the card, the stage and the brief's "not told" went (plan e7ba646c34).
//!
//! Two things stay: a line that reads as a post still tells its agent how to
//! draft it (`kind_of`, for `crate::brief`), and a live frame on a board
//! still draws what the desk shipped (`health`). The columns stay as well:
//! nothing is deleted, and an older snyvi reads them.

use anyhow::Result;
use rusqlite::{params, Connection};

/// 1.48's columns on a thread: when it was told, where, how (`release`,
/// `post`, `friend`, `none`), and when its card rose. The threads shipped
/// before 1.48 are stamped as asked, so the old ones stay quiet. Version 29
/// of `store::MIGRATIONS`, never in `thread::SCHEMA`.
pub const COLUMNS_1_48: &str = "ALTER TABLE threads ADD COLUMN told_at INTEGER NOT NULL DEFAULT 0;
ALTER TABLE threads ADD COLUMN told_url TEXT NOT NULL DEFAULT '';
ALTER TABLE threads ADD COLUMN told_how TEXT NOT NULL DEFAULT '';
ALTER TABLE threads ADD COLUMN ask_told_at INTEGER NOT NULL DEFAULT 0;
UPDATE threads SET ask_told_at = 1 WHERE stage = 'shipped' OR merged_at != 0;";

/// snyvi's own card after a merge, until 2.6: a row left open from then is
/// put away (`thread::retire`).
pub const KIND: &str = "tell";

/// What kind of telling a line on the desk is (1.61, C5), so the brief can
/// say how to draft it: the three shapes the card wrote, and a channel by
/// its name as a whole word (Show HN, HN, Hacker News, Reddit, r/<name>,
/// Product Hunt). Nothing is stored: it reads its own words. "post" alone
/// is not enough -- "post office hours", "postgres backup" stay plain.
pub fn kind_of(text: &str) -> Option<&'static str> {
    let t = text.trim().to_lowercase();
    if t.starts_with("write the release note for ") {
        return Some("release note");
    }
    if t.starts_with("post ") && t.ends_with("(x · hn · the blog)") {
        return Some("post");
    }
    if t.starts_with("tell ") && t.ends_with(" is out") {
        return Some("friend");
    }
    let words: Vec<&str> = t
        .split(|c: char| !(c.is_alphanumeric() || c == '/'))
        .filter(|w| !w.is_empty())
        .collect();
    let pair = |a: &str, b: &str| words.windows(2).any(|p| p[0] == a && p[1] == b);
    let channel = words
        .iter()
        .any(|w| *w == "hn" || *w == "reddit" || (w.starts_with("r/") && w.len() > 2))
        || pair("hacker", "news")
        || pair("product", "hunt");
    channel.then_some("post")
}

/// The numbers a live frame on the Board draws from this desk's threads
/// (1.61, C7): how many shipped, and the last eight with when. Only numbers
/// snyvi already holds; nothing is fetched.
#[derive(Clone, Debug, Default, serde::Serialize, PartialEq)]
pub struct Health {
    pub shipped: i64,
    pub last: Vec<Shipped>,
}

#[derive(Clone, Debug, Default, serde::Serialize, PartialEq)]
pub struct Shipped {
    pub name: String,
    pub merged_at: i64,
}

pub fn health(conn: &Connection, desk_id: i64) -> Result<Health> {
    let rows: Vec<Shipped> = conn
        .prepare_cached(
            "SELECT name, merged_at FROM threads WHERE desk_id = ?1 AND removed_at = 0
               AND merged_at != 0 ORDER BY merged_at DESC, id DESC",
        )?
        .query_map(params![desk_id], |r| {
            Ok(Shipped {
                name: r.get(0)?,
                merged_at: r.get(1)?,
            })
        })?
        .collect::<rusqlite::Result<_>>()?;
    Ok(Health {
        shipped: rows.len() as i64,
        last: rows.into_iter().take(8).collect(),
    })
}

/// The sources a frame may name in `board.json`, and what each one is.
pub const SOURCES: &[&str] = &["threads"];

#[cfg(test)]
mod tests;
