//! Every document, a page at a time (2.10.0): what Documents and a desk's
//! rail list, narrowed by desk, project, type, words and tab where the rows
//! are, with the true count beside them. Until then the page was handed the
//! newest 500 and narrowed those, so a desk of 682 showed 9, and the rail
//! counted the 40 rows it was sent and called them all.
//!
//! Beside the store rather than in it, which is long enough.

use super::*;
use rusqlite::{params_from_iter, ToSql};
use std::collections::BTreeMap;

/// What a document is to a reader, which `kind` -- how it is drawn -- does
/// not say: an HTML page is drawn as code, and a PDF as bytes. Worked out
/// from what is stored, so a document from before this has one too. One
/// expression, in the view every list reads (`views`), and `type_of` for the
/// one moment a document is not read back: its arrival. A test holds the two
/// together.
const TYPE_SQL: &str = "CASE
    WHEN kind = 'code' AND LOWER(lang) IN ('html', 'htm', 'xhtml') THEN 'html'
    WHEN kind = 'binary' AND (LOWER(lang) = 'pdf' OR LOWER(source_path) LIKE '%.pdf') THEN 'pdf'
    WHEN kind = 'binary' THEN 'file'
    ELSE kind END";

/// The file's own name, off the end of the path it was sent from: what a
/// reader remembers of a file, where the folders above it would match a
/// search for the reader's own login. `RTRIM` takes off every character that
/// is not a slash, which leaves the folder.
const FILE_SQL: &str = "SUBSTR(source_path, 1 + LENGTH(RTRIM(REPLACE(source_path, '\\', '/'), REPLACE(REPLACE(source_path, '\\', '/'), '/', ''))))";

pub fn type_of(kind: Kind, lang: Option<&str>, path: Option<&str>) -> &'static str {
    let is = |l: &str| lang.is_some_and(|x| x.eq_ignore_ascii_case(l));
    match kind {
        Kind::Code if is("html") || is("htm") || is("xhtml") => "html",
        Kind::Binary
            if is("pdf") || path.is_some_and(|p| p.to_ascii_lowercase().ends_with(".pdf")) =>
        {
            "pdf"
        }
        Kind::Binary => "file",
        k => k.as_str(),
    }
}

/// The two views every read of the library goes through, made again at each
/// start (`Store::open` says why).
pub(super) fn views() -> String {
    format!(
        "DROP VIEW IF EXISTS live_docs;
         CREATE VIEW live_docs AS SELECT rowid AS rowid, *, {TYPE_SQL} AS type, {FILE_SQL} AS file
           FROM docs WHERE deleted_at = 0;
         DROP VIEW IF EXISTS head_docs;
         CREATE VIEW head_docs AS SELECT * FROM live_docs d WHERE d.is_head = 1;"
    )
}

/// A file's row on a desk: the newest version the desk's own panels sent,
/// which is not always the library's newest (`Store::desk_docs`).
const DESK_HEAD: &str = "(d.source_path IS NULL
     OR d.rowid = (SELECT d2.rowid FROM live_docs d2
                   WHERE d2.desk_id = d.desk_id AND d2.project_id = d.project_id
                     AND d2.source_path = d.source_path
                   ORDER BY d2.received_at DESC, d2.rowid DESC LIMIT 1))";

/// A type as a reader writes it, after `kind:` in the palette.
pub(super) fn type_named(word: &str) -> String {
    match word.to_ascii_lowercase().as_str() {
        "md" => "markdown",
        "txt" => "text",
        "htm" | "page" => "html",
        "img" | "picture" | "png" | "jpg" => "image",
        "film" | "movie" | "mp4" => "video",
        "song" | "sound" | "mp3" => "audio",
        "csv" | "tsv" => "table",
        "bin" | "binary" => "file",
        other => return other.to_string(),
    }
    .to_string()
}

/// A word as a `LIKE` finds it anywhere, its own `%` and `_` meaning
/// themselves (`ESCAPE '\'`).
pub(super) fn like(word: &str) -> String {
    let mut out = String::from("%");
    for c in word.chars() {
        if matches!(c, '%' | '_' | '\\') {
            out.push('\\');
        }
        out.push(c);
    }
    out.push('%');
    out
}

/// A `WHERE` being written, and what its `?`s stand for.
#[derive(Default)]
struct Where {
    sql: String,
    args: Vec<Box<dyn ToSql>>,
}

impl Where {
    fn and(&mut self, sql: &str) {
        self.sql
            .push_str(if self.sql.is_empty() { "" } else { " AND " });
        self.sql.push_str(sql);
    }
    fn with(&mut self, sql: &str, arg: impl ToSql + 'static) {
        self.and(sql);
        self.args.push(Box::new(arg));
    }
    /// Every word, each in one of `cols`.
    fn words(&mut self, words: &str, cols: &[&str]) {
        for w in words.split_whitespace() {
            let any: Vec<String> = cols
                .iter()
                .map(|c| format!("{c} LIKE ? ESCAPE '\\'"))
                .collect();
            self.and(&format!("({})", any.join(" OR ")));
            for _ in cols {
                self.args.push(Box::new(like(w)));
            }
        }
    }
    fn refs(&self) -> impl Iterator<Item = &dyn ToSql> {
        self.args.iter().map(|a| a.as_ref())
    }
}

#[derive(Clone, Copy, Default, PartialEq, Eq, Debug)]
pub enum Tab {
    #[default]
    All,
    Waiting,
    Pinned,
}

/// What Documents asks for. Nothing set is everything.
#[derive(Default, Debug)]
pub struct Ask {
    pub desk: i64,
    pub project: i64,
    /// A type's name (`type_of`), or "".
    pub kind: String,
    /// Each in the title, the project's name or the file's.
    pub words: String,
    pub tab: Tab,
    /// Projects the reader hid from the list.
    pub away: Vec<i64>,
    /// Where the page before this one ended (`Page::next`).
    pub after: Option<(i64, i64)>,
    pub limit: usize,
}

#[derive(Debug, Serialize)]
pub struct Page {
    pub items: Vec<Doc>,
    /// Every document that answers, and not only this page of them. This and
    /// the counts below are the first page's to say, and 0 on those after it.
    pub total: i64,
    /// How many of them wait to be read, and are pinned, whichever tab is up.
    pub waiting: i64,
    pub pinned: i64,
    /// How many of each type there are to narrow to, on this tab.
    pub types: BTreeMap<String, i64>,
    /// What `after` takes for the next page; none when this is the last.
    pub next: Option<String>,
}

/// A desk's list for its rail (`Store::desk_list`).
#[derive(Debug, Serialize)]
pub struct DeskList {
    /// What waits to be read first, then the newest.
    pub docs: Vec<DeskDoc>,
    /// How many the list holds, and how many of them wait to be read.
    pub total: i64,
    pub waiting: i64,
    /// And with the ones the reader took off it, which Documents still has
    /// under this desk: what the way there says.
    pub all: i64,
    pub types: BTreeMap<String, i64>,
}

impl Store {
    pub fn documents(&self, ask: &Ask) -> Result<Page> {
        let mut w = Where::default();
        w.and("d.origin != 'board'");
        if ask.desk != 0 {
            w.with("d.desk_id = ?", ask.desk);
            w.and(DESK_HEAD);
        } else {
            w.and("d.is_head = 1");
        }
        if ask.project != 0 {
            w.with("d.project_id = ?", ask.project);
        }
        if !ask.away.is_empty() {
            // Numbers, parsed as such: nothing to quote.
            let ids: Vec<String> = ask.away.iter().map(i64::to_string).collect();
            w.and(&format!("d.project_id NOT IN ({})", ids.join(",")));
        }
        w.words(&ask.words, &["d.title", "p.name", "d.file"]);

        let conn = self.conn.lock().unwrap();
        // Counted by type before the type and the tab narrow it, so one pass
        // says what every choice in the bar would show. Only for the first
        // page: the ones after it are the same list, already counted.
        let mut page = Page {
            items: vec![],
            total: 0,
            waiting: 0,
            pinned: 0,
            types: BTreeMap::new(),
            next: None,
        };
        if ask.after.is_none() {
            let mut st = conn.prepare(&format!(
                "SELECT d.type, COUNT(*), SUM(d.unread != 0), SUM(d.pinned != 0) {DOC_FROM} WHERE {} GROUP BY d.type",
                w.sql
            ))?;
            let mut rows = st.query(params_from_iter(w.refs()))?;
            while let Some(r) = rows.next()? {
                let (t, all, waiting, pinned): (String, i64, i64, i64) =
                    (r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?);
                let here = match ask.tab {
                    Tab::All => all,
                    Tab::Waiting => waiting,
                    Tab::Pinned => pinned,
                };
                if ask.kind.is_empty() || ask.kind == t {
                    page.total += here;
                    page.waiting += waiting;
                    page.pinned += pinned;
                }
                if here > 0 {
                    page.types.insert(t, here);
                }
            }
        }
        if !ask.kind.is_empty() {
            w.with("d.type = ?", ask.kind.clone());
        }
        match ask.tab {
            Tab::All => {}
            Tab::Waiting => w.and("d.unread != 0"),
            Tab::Pinned => w.and("d.pinned != 0"),
        }
        if let Some((at, rowid)) = ask.after {
            w.with("(d.received_at, d.rowid) < (?,", at);
            w.sql.push_str(" ?)");
            w.args.push(Box::new(rowid));
        }
        w.args.push(Box::new(ask.limit as i64));
        let mut st = conn.prepare(&format!(
            "SELECT {DOC_COLS}, d.rowid {DOC_FROM} WHERE {} ORDER BY d.received_at DESC, d.rowid DESC LIMIT ?",
            w.sql
        ))?;
        let rows: Vec<(Doc, i64)> = st
            .query_map(params_from_iter(w.refs()), |r| {
                Ok((row_to_doc(r)?, r.get(25)?))
            })?
            .collect::<rusqlite::Result<_>>()?;
        page.next = rows
            .last()
            .filter(|_| rows.len() == ask.limit)
            .map(|(d, rowid)| format!("{}.{rowid}", d.received_at));
        page.items = rows.into_iter().map(|(d, _)| d).collect();
        Ok(page)
    }

    /// A desk's list, as its rail draws it: of one type, or with every word
    /// in the title or the file's name, when the reader is finding one.
    pub fn desk_list(
        &self,
        desk_id: i64,
        kind: &str,
        words: &str,
        limit: usize,
    ) -> Result<DeskList> {
        let mut w = Where::default();
        w.with("d.desk_id = ?", desk_id);
        w.and("d.origin != 'board'");
        w.and(DESK_HEAD);
        w.words(words, &["d.title", "d.file"]);
        let mut out = DeskList {
            docs: vec![],
            total: 0,
            waiting: 0,
            all: 0,
            types: BTreeMap::new(),
        };
        let conn = self.conn.lock().unwrap();
        {
            let mut st = conn.prepare(&format!(
                "SELECT d.type, COUNT(*), SUM(d.desk_off = 0), SUM(d.desk_off = 0 AND d.unread != 0) FROM live_docs d WHERE {} GROUP BY d.type",
                w.sql
            ))?;
            let mut rows = st.query(params_from_iter(w.refs()))?;
            while let Some(r) = rows.next()? {
                let (t, all, here): (String, i64, i64) = (r.get(0)?, r.get(1)?, r.get(2)?);
                let waiting: i64 = r.get(3)?;
                if kind.is_empty() || kind == t {
                    out.all += all;
                    out.total += here;
                    out.waiting += waiting;
                }
                if here > 0 {
                    out.types.insert(t, here);
                }
            }
        }
        if !kind.is_empty() {
            w.with("d.type = ?", kind.to_string());
        }
        w.and("d.desk_off = 0");
        w.args.push(Box::new(limit as i64));
        out.docs = conn
            .prepare(&format!(
                "SELECT {DESK_DOC_COLS} FROM live_docs d JOIN projects p ON p.id = d.project_id
                 WHERE {} ORDER BY d.unread DESC, d.received_at DESC, d.rowid DESC LIMIT ?",
                w.sql
            ))?
            .query_map(params_from_iter(w.refs()), row_to_desk_doc)?
            .collect::<rusqlite::Result<_>>()?;
        Ok(out)
    }

    /// Search: the words in a document's text and title, its project and
    /// type by `p:name` and `kind:x`. A file is one answer, its newest
    /// version, as it is one row in every list. A file is found by its name
    /// too: first when the words look like one (`limit.rs`, `06-rail`), else
    /// after what the text answers.
    pub fn search(&self, q: &str, limit: usize) -> Result<Vec<Hit>> {
        let mut only = Where::default();
        only.and("d.is_head = 1");
        let (mut terms, mut narrowed) = (vec![], false);
        for t in q.split_whitespace() {
            let after = |names: [&str; 2]| names.iter().find_map(|n| t.strip_prefix(n));
            if let Some(v) = after(["p:", "project:"]) {
                only.with("p.name LIKE ?", format!("{v}%"));
                narrowed = true;
            } else if let Some(v) = after(["k:", "kind:"]) {
                only.with("d.type = ?", type_named(v));
                narrowed = true;
            } else {
                terms.push(t);
            }
        }
        if terms.is_empty() && !narrowed {
            return Ok(vec![]);
        }
        let conn = self.conn.lock().unwrap();
        // No word: everything of that project, or type, newest first, as
        // Documents lists it. A board's sections are found by what they say.
        if terms.is_empty() {
            only.and("d.origin != 'board'");
            return hits(&conn, "", "", &only, NEWEST, limit);
        }
        let mut text = Where::default();
        // Each word quoted, so punctuation in it cannot break FTS's syntax.
        let quoted: Vec<String> = terms
            .iter()
            .map(|t| format!("\"{}\"*", t.replace('"', "\"\"")))
            .collect();
        text.with("docs_fts MATCH ?", quoted.join(" "));
        text.and(&only.sql);
        text.args.append(&mut only.args);
        let found = hits(
            &conn,
            "snippet(docs_fts, 2, '<mark>', '</mark>', '…', 14)",
            "JOIN docs_fts ON docs_fts.rowid = d.rowid",
            &text,
            "bm25(docs_fts, 4.0, 1.0)",
            limit,
        )?;
        // The same narrowing again, for the names: its arguments moved into
        // the text's, past the words.
        text.args.remove(0);
        only.args = text.args;
        only.words(&terms.join(" "), &["d.file"]);
        let named = hits(&conn, "", "", &only, NEWEST, limit)?;
        let a_name = terms.iter().any(|t| t.contains(['.', '-', '_']));
        let (first, then) = if a_name {
            (named, found)
        } else {
            (found, named)
        };
        let mut out: Vec<Hit> = first;
        for h in then {
            if !out.iter().any(|x| x.id == h.id) {
                out.push(h);
            }
        }
        out.truncate(limit);
        Ok(out)
    }
}

const NEWEST: &str = "d.received_at DESC, d.rowid DESC";

fn hits(
    conn: &Connection,
    snippet: &str,
    join: &str,
    w: &Where,
    order: &str,
    limit: usize,
) -> Result<Vec<Hit>> {
    let snippet = if snippet.is_empty() { "''" } else { snippet };
    let sql = format!(
        "SELECT d.id, d.title, p.name, w.title, d.kind, d.type, d.received_at, {snippet} {DOC_FROM} {join}
         WHERE {} ORDER BY {order} LIMIT {limit}",
        w.sql
    );
    let rows = conn
        .prepare(&sql)?
        .query_map(params_from_iter(w.refs()), |r| {
            Ok(Hit {
                id: r.get(0)?,
                title: r.get(1)?,
                project: r.get(2)?,
                workflow_title: r.get(3)?,
                kind: Kind::parse(&r.get::<_, String>(4)?).unwrap_or(Kind::Text),
                doc_type: r.get(5)?,
                received_at: r.get(6)?,
                snippet: r.get(7)?,
            })
        })?
        .collect::<rusqlite::Result<_>>()?;
    Ok(rows)
}

#[cfg(test)]
mod tests;
