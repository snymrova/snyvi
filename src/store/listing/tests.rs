use super::*;
use crate::store::tempdir;
use crate::store::tests::{temp_store, version_of};

fn desk(id: i64) -> Origin {
    Origin {
        id,
        name: "d".into(),
        slot: 1,
        grp: 0,
    }
}

/// A store of 620 documents on one desk, every seventeenth an HTML page,
/// with a few of everything else: more than any page of them.
fn many() -> (Store, tempdir::Dir, usize) {
    let (s, d) = temp_store();
    let here = desk(7);
    let mut html = 0;
    for i in 0..620 {
        let page = i % 17 == 0;
        html += usize::from(page);
        let (path, title) = (
            format!("/tmp/x/file-{i}.{}", if page { "html" } else { "md" }),
            format!("Doc {i}"),
        );
        let mut n = version_of(&path, &title, &path, "w");
        n.desk = Some(&here);
        n.quiet = i % 2 == 0;
        if page {
            n.kind = Kind::Code;
            n.lang = Some("html");
        }
        s.insert(&format!("m{i:04}"), n).unwrap();
    }
    (s, d, html)
}

fn walk(s: &Store, mut ask: Ask) -> (Vec<String>, i64) {
    let (mut ids, mut total) = (vec![], None);
    loop {
        let p = s.documents(&ask).unwrap();
        total.get_or_insert(p.total);
        ids.extend(p.items.into_iter().map(|d| d.id));
        let Some(next) = p.next else { break };
        let (at, row) = next.split_once('.').unwrap();
        ask.after = Some((at.parse().unwrap(), row.parse().unwrap()));
    }
    (ids, total.unwrap())
}

/// The list reaches every document it counts, whatever narrows it: a page
/// at a time, none twice, though hundreds came in the same second.
#[test]
fn every_document_is_reached_and_the_count_is_the_list() {
    let (s, _d, html) = many();
    let ask = |kind: &str, words: &str, tab, desk| Ask {
        kind: kind.into(),
        words: words.into(),
        tab,
        desk,
        limit: 90,
        ..Ask::default()
    };
    for (a, want) in [
        (ask("", "", Tab::All, 0), 620),
        (ask("", "", Tab::All, 7), 620),
        (ask("html", "", Tab::All, 7), html),
        (ask("markdown", "", Tab::All, 0), 620 - html),
        (ask("", "", Tab::Waiting, 7), 310),
        (ask("", "", Tab::Pinned, 0), 0),
        (ask("", "file-60", Tab::All, 0), 11),
        (ask("", "doc 61", Tab::All, 7), 16),
        (ask("", "", Tab::All, 8), 0),
    ] {
        let said = format!("{a:?}");
        let (mut ids, total) = walk(&s, a);
        assert_eq!((ids.len(), total as usize), (want, want), "{said}");
        ids.sort();
        ids.dedup();
        assert_eq!(ids.len(), want, "none twice: {said}");
    }
    let p = s.documents(&ask("html", "", Tab::All, 7)).unwrap();
    assert_eq!(p.types["html"] as usize, html, "and the chips say the same");
    assert_eq!(p.types["markdown"] as usize, 620 - html);
    let away = Ask {
        away: vec![p.items[0].project_id],
        limit: 9,
        ..Ask::default()
    };
    assert_eq!(s.documents(&away).unwrap().total, 0, "a hidden project");
}

/// The rail's list: as many as it asks for, what waits first, and the true
/// number of them whatever it was sent.
#[test]
fn a_desks_list_says_how_many_there_are() {
    let (s, _d, html) = many();
    let l = s.desk_list(7, "", "", 40).unwrap();
    assert_eq!((l.docs.len(), l.total, l.all), (40, 620, 620));
    assert_eq!(l.waiting, 310);
    assert!(l.docs.iter().all(|d| d.unread), "what waits comes first");
    let pages = s.desk_list(7, "html", "", 500).unwrap();
    assert_eq!((pages.docs.len(), pages.total as usize), (html, html));
    assert!(pages.docs.iter().all(|d| d.doc_type == "html"));
    assert_eq!(s.desk_list(7, "", "FILE-34.", 40).unwrap().total, 1);
    assert_eq!(s.desk_list(7, "", "tmp", 40).unwrap().total, 0, "a name");

    // Off the desk's list, a document is still the library's.
    s.set_desk_doc_off(7, &l.docs[0].id, true).unwrap();
    let l = s.desk_list(7, "", "", 40).unwrap();
    assert_eq!((l.total, l.all), (619, 620));
}

/// The type is worked out twice, in the view and as a document arrives, and
/// is the same both times. The file's name is the path's last part.
#[test]
fn a_document_has_one_type_wherever_it_is_read() {
    let (s, _d) = temp_store();
    let cases = [
        (Kind::Code, Some("html"), "/p/a.html", "html"),
        (Kind::Code, Some("HTM"), "/p/b.HTM", "html"),
        (Kind::Code, Some("rs"), "/p/c.rs", "code"),
        (Kind::Binary, None, "/p/d.PDF", "pdf"),
        (Kind::Binary, None, "/p/e.zip", "file"),
        (Kind::Markdown, None, "C:\\docs\\f.md", "markdown"),
        (Kind::Image, None, "g.png", "image"),
        (Kind::Video, None, "/p/h.mp4", "video"),
        (Kind::Audio, None, "/p/i.mp3", "audio"),
        (Kind::Table, None, "/p/j.csv", "table"),
        (Kind::Diff, None, "/p/k.diff", "diff"),
        (Kind::Text, None, "/p/100%_l.txt", "text"),
    ];
    for (kind, lang, path, want) in cases {
        let mut n = version_of(path, "T", "x", "w");
        (n.kind, n.lang) = (kind, lang);
        let d = s.insert(&new_id(path), n).unwrap();
        assert_eq!(d.doc_type, want, "{path} as it arrives");
        assert_eq!(s.get(&d.id).unwrap().unwrap().doc_type, want, "{path} read");
        let name = path.rsplit(['/', '\\']).next().unwrap();
        let found = s.documents(&Ask {
            words: name.into(),
            limit: 9,
            ..Ask::default()
        });
        let found = found.unwrap().items;
        assert_eq!((found.len(), &found[0].id), (1, &d.id), "{name}");
        let f: String = s
            .conn
            .lock()
            .unwrap()
            .query_row("SELECT file FROM live_docs WHERE id = ?1", [&d.id], |r| {
                r.get(0)
            })
            .unwrap();
        assert_eq!(f, name);
    }
}

/// ⌘K: by type, by a file's name, and a file once however often it was sent.
#[test]
fn search_finds_a_type_and_a_file_and_lists_it_once() {
    let (s, _d) = temp_store();
    let put = |id: &str, path: &str, title: &str, text: &str| {
        let mut n = version_of(path, title, text, "w");
        if path.ends_with("html") {
            (n.kind, n.lang) = (Kind::Code, Some("html"));
        }
        s.insert(id, n).unwrap().id
    };
    put("z1", "/p/zen-prototype.html", "Zen", "one ring");
    let zen = put("z2", "/p/zen-prototype.html", "Zen", "two rings");
    let rs = put("r1", "/p/limit.rs.md", "Notes", "nothing of it");
    let says = put("s1", "/p/other.md", "Other", "see limit.rs for it");
    let ids =
        |q: &str| -> Vec<String> { s.search(q, 10).unwrap().into_iter().map(|h| h.id).collect() };
    assert_eq!(ids("kind:html"), [zen.as_str()]);
    assert_eq!(ids("kind:HTML ring"), [zen.as_str()]);
    assert_eq!(ids("prototype"), [zen.as_str()], "by its file's name");
    assert_eq!(ids("limit.rs"), [rs.as_str(), says.as_str()], "file first");
    assert_eq!(ids("kind:html limit.rs"), Vec::<String>::new());
    assert_eq!(ids("p:p kind:md").len(), 2);
    assert_eq!(ids("p:nope kind:md").len(), 0);
}
