use super::access::Level;
use super::propose::{Asker, Outcome};
use super::*;
use crate::store::tempdir::Dir;

fn db() -> Connection {
    let conn = Connection::open_in_memory().unwrap();
    conn.execute_batch(SCHEMA_1_71).unwrap();
    conn
}

fn desk(name: &str) -> (Dir, String, Connection) {
    let dir = Dir::new(name);
    let root = dir.path.to_string_lossy().into_owned();
    (dir, root, db())
}

fn person(title: &str, body: &str) -> Draft {
    Draft {
        kind: "person".into(),
        title: title.into(),
        body: body.into(),
        ..Default::default()
    }
}

fn from<'a>(why: &'a str) -> Asker<'a> {
    Asker {
        why,
        by: "claude-code",
        pane: "p1",
        ..Default::default()
    }
}

fn refused<T: std::fmt::Debug>(r: Result<T>) -> String {
    let e = r.unwrap_err();
    e.downcast_ref::<Refused>()
        .unwrap_or_else(|| panic!("not a refusal: {e}"))
        .0
        .clone()
}

#[test]
fn a_record_is_a_file_with_a_head_and_reads_back_whole() {
    let (_d, root, c) = desk("snyvi-rec-file");
    let mut d = person(
        "Meera Shah",
        "Joined in March.\nSee [[knowledge/night-routine]].",
    );
    d.state = "member".into();
    let w = write(&c, &root, 1, &d, "you", 100).unwrap();
    assert_eq!(w.record.key, "people/meera-shah");
    assert!(w.before.is_none());
    let text = fs::read_to_string(Path::new(&root).join("org/people/meera-shah.md")).unwrap();
    assert_eq!(
        text,
        "---\nkind: person\ntitle: Meera Shah\nstate: member\n---\nJoined in March.\nSee [[knowledge/night-routine]].\n"
    );
    let whole = read(&c, &root, 1, "people/meera-shah").unwrap().unwrap();
    assert_eq!(whole.record.title, "Meera Shah");
    assert_eq!(whole.record.state, "member");
    assert_eq!(
        whole.body,
        "Joined in March.\nSee [[knowledge/night-routine]].\n"
    );
    assert_eq!(whole.links, vec!["knowledge/night-routine"]);
    // Another desk has none of it.
    assert!(read(&c, &root, 2, "people/meera-shah").unwrap().is_none());
    assert!(list(&c, 2).unwrap().is_empty());
}

#[test]
fn a_second_write_keeps_the_key_and_says_what_was_there() {
    let (_d, root, c) = desk("snyvi-rec-again");
    write(&c, &root, 1, &person("Meera Shah", "one"), "you", 100).unwrap();
    let mut d = person("Meera S. Shah", "two");
    d.slug = "meera-shah".into();
    let w = write(&c, &root, 1, &d, "you", 200).unwrap();
    assert_eq!(w.record.key, "people/meera-shah");
    assert!(w.before.unwrap().ends_with("one\n"));
    assert_eq!(list(&c, 1).unwrap().len(), 1);
    assert_eq!(list(&c, 1).unwrap()[0].title, "Meera S. Shah");
}

#[test]
fn a_key_is_a_kind_and_a_slug_and_nothing_that_leaves_the_folder() {
    assert!(parse_key("about").is_some());
    assert!(parse_key("people/meera-shah").is_some());
    assert!(parse_key("knowledge/रात-की-दिनचर्या").is_some());
    for bad in [
        "",
        "people",
        "people/",
        "people/../about",
        "people/a/b",
        "../people/a",
        "people/A",
        "people/a.md",
        "people/.hidden",
        "nope/a",
        "/etc/passwd",
        "people\\a",
    ] {
        assert!(parse_key(bad).is_none(), "{bad}");
    }
    assert_eq!(slug("  Meera  Shah!! "), "meera-shah");
    assert_eq!(slug("../../etc/passwd"), "etc-passwd");
    assert_eq!(slug("CON"), "con-1");
    assert_eq!(slug("com1"), "com1-1");
    assert_eq!(slug("!!!"), "");
    assert_eq!(slug("रात की दिनचर्या"), "रात-की-दिनचर्या");
    assert_eq!(slug("a\u{3000}b／c"), "a-b／c");
}

#[test]
fn a_draft_with_no_kind_no_title_or_too_much_is_refused_in_words() {
    let (_d, root, c) = desk("snyvi-rec-refuse");
    let mut d = person("x", "");
    d.kind = "invoice".into();
    assert!(refused(write(&c, &root, 1, &d, "you", 1)).contains("no kind \"invoice\""));
    assert!(refused(write(&c, &root, 1, &person("  ", ""), "you", 1)).contains("title"));
    assert!(refused(write(&c, &root, 1, &person("!!!", ""), "you", 1)).contains("letter"));
    let big = person("Big", &"x".repeat(BODY_BYTES + 1));
    assert!(refused(write(&c, &root, 1, &big, "you", 1)).contains("at most"));
    assert!(list(&c, 1).unwrap().is_empty());
}

#[test]
fn the_index_follows_the_files() {
    let (_d, root, c) = desk("snyvi-rec-reindex");
    write(&c, &root, 1, &person("Meera Shah", "one"), "you", 100).unwrap();
    assert_eq!(reindex(&c, &root, 1, 150).unwrap(), 0, "nothing moved");
    // A file written by hand, with no head: its folder is its kind.
    let people = Path::new(&root).join("org/people");
    fs::write(
        people.join("aman-gill.md"),
        "# Aman Gill\n\nAsked about leads.\n",
    )
    .unwrap();
    // One edited by hand, to a different size.
    fs::write(
        people.join("meera-shah.md"),
        "---\nkind: person\ntitle: Meera Shah\nstate: quiet\n---\nNot heard from since June.\n",
    )
    .unwrap();
    // Things that are not records.
    fs::write(people.join("notes.txt"), "x").unwrap();
    fs::write(people.join(".meera-shah.md.tmp"), "x").unwrap();
    fs::write(people.join("Bad Name.md"), "x").unwrap();
    assert_eq!(reindex(&c, &root, 1, 200).unwrap(), 2);
    let all = list(&c, 1).unwrap();
    assert_eq!(
        all.iter().map(|r| r.key.as_str()).collect::<Vec<_>>(),
        ["people/aman-gill", "people/meera-shah"]
    );
    assert_eq!(all[0].title, "Aman Gill");
    assert_eq!(all[0].updated_by, "file");
    assert_eq!(all[1].state, "quiet");
    assert_eq!(find(&c, 1, "june", 10).unwrap().len(), 1);
    // A file taken away is off the list, and back when it is.
    fs::rename(
        people.join("aman-gill.md"),
        people.join("aman-gill.md.away"),
    )
    .unwrap();
    assert_eq!(reindex(&c, &root, 1, 300).unwrap(), 1);
    assert_eq!(list(&c, 1).unwrap().len(), 1);
    assert!(read(&c, &root, 1, "people/aman-gill").unwrap().is_none());
    fs::rename(
        people.join("aman-gill.md.away"),
        people.join("aman-gill.md"),
    )
    .unwrap();
    reindex(&c, &root, 1, 400).unwrap();
    assert_eq!(list(&c, 1).unwrap().len(), 2);
}

#[test]
fn a_search_matches_words_by_prefix_and_takes_no_query_language() {
    let (_d, root, c) = desk("snyvi-rec-find");
    write(
        &c,
        &root,
        1,
        &person("Meera Shah", "Her puppy cries at night."),
        "you",
        1,
    )
    .unwrap();
    write(
        &c,
        &root,
        1,
        &person("Aman Gill", "Loose lead walking."),
        "you",
        2,
    )
    .unwrap();
    let keys = |q: &str| -> Vec<String> {
        find(&c, 1, q, 10)
            .unwrap()
            .into_iter()
            .map(|h| h.record.key)
            .collect()
    };
    assert_eq!(keys("pupp"), ["people/meera-shah"]);
    assert_eq!(keys("meera night"), ["people/meera-shah"]);
    assert_eq!(keys("meera lead"), Vec::<String>::new());
    assert_eq!(keys("\" OR title:* --"), Vec::<String>::new());
    assert_eq!(keys("(aman) AND"), Vec::<String>::new());
    assert_eq!(keys("(aman"), ["people/aman-gill"]);
    assert!(keys("").is_empty());
    assert!(find(&c, 2, "meera", 10).unwrap().is_empty());
}

#[test]
fn links_are_read_both_ways() {
    let (_d, root, c) = desk("snyvi-rec-links");
    let page = Draft {
        kind: "page".into(),
        title: "Night routine".into(),
        body: "Wind down at nine.".into(),
        ..Default::default()
    };
    write(&c, &root, 1, &page, "you", 1).unwrap();
    write(
        &c,
        &root,
        1,
        &person(
            "Meera Shah",
            "See [[knowledge/night-routine]] and [[not a key]] and [[knowledge/night-routine]].",
        ),
        "you",
        2,
    )
    .unwrap();
    let w = read(&c, &root, 1, "knowledge/night-routine")
        .unwrap()
        .unwrap();
    assert_eq!(w.linked_from, vec!["people/meera-shah"]);
    let w = read(&c, &root, 1, "people/meera-shah").unwrap().unwrap();
    assert_eq!(w.links, vec!["knowledge/night-routine"]);
}

#[test]
fn what_changed_is_newest_first_and_after_the_time_asked() {
    let (_d, root, c) = desk("snyvi-rec-changed");
    write(&c, &root, 1, &person("A", ""), "you", 100).unwrap();
    write(&c, &root, 1, &person("B", ""), "claude-code", 200).unwrap();
    let keys: Vec<String> = changed_since(&c, 1, 100, 10)
        .unwrap()
        .into_iter()
        .map(|r| r.key)
        .collect();
    assert_eq!(keys, ["people/b"]);
    assert_eq!(changed_since(&c, 1, 0, 10).unwrap()[0].key, "people/b");
}

#[test]
fn the_table_starts_at_propose_and_only_set_moves_it() {
    let c = db();
    let t = access::table(&c, 1).unwrap();
    assert_eq!(
        t.iter().map(|r| r.feature.as_str()).collect::<Vec<_>>(),
        ["about", "people", "knowledge"]
    );
    assert!(t.iter().all(|r| r.level == Level::Propose));
    assert_eq!(
        access::set(&c, 1, "people", Level::Do, 5).unwrap(),
        Some(Level::Propose)
    );
    assert_eq!(access::level(&c, 1, "people").unwrap(), Level::Do);
    assert_eq!(
        access::level(&c, 2, "people").unwrap(),
        Level::Propose,
        "a desk's own"
    );
    assert_eq!(access::set(&c, 1, "money", Level::Do, 5).unwrap(), None);
    assert_eq!(Level::named("do"), Some(Level::Do));
    assert_eq!(Level::named("admin"), None);
}

#[test]
fn at_propose_a_change_waits_and_a_yes_writes_it() {
    let (_d, root, c) = desk("snyvi-rec-propose");
    let read = vec!["about".to_string(), "../x".to_string()];
    let f = Asker {
        read: &read,
        ..from("She wrote in on Telegram")
    };
    let out =
        propose::propose(&c, &root, 1, &person("Meera Shah", "New member."), &f, 100).unwrap();
    let Outcome::Waiting(id) = out else {
        panic!("{out:?}")
    };
    assert!(list(&c, 1).unwrap().is_empty(), "nothing is written yet");
    assert!(!Path::new(&root).join("org").exists());
    let w = propose::waiting(&c, 1).unwrap();
    assert_eq!(w.len(), 1);
    assert!(w[0].new);
    assert_eq!(w[0].read, vec!["about"], "only keys are kept as read");
    assert_eq!(w[0].why, "She wrote in on Telegram");
    // Another desk cannot answer it.
    assert!(propose::answer(&c, &root, 2, id, true, "", 150)
        .unwrap()
        .is_none());
    let rec = propose::answer(&c, &root, 1, id, true, "", 200)
        .unwrap()
        .unwrap()
        .unwrap();
    assert_eq!(rec.key, "people/meera-shah");
    assert_eq!(rec.updated_by, "claude-code");
    assert!(propose::waiting(&c, 1).unwrap().is_empty());
    assert!(
        propose::answer(&c, &root, 1, id, true, "", 300)
            .unwrap()
            .is_none(),
        "once"
    );
    let acts: Vec<String> = log::recent(&c, 1, 10)
        .unwrap()
        .into_iter()
        .map(|l| l.act)
        .collect();
    assert_eq!(acts, ["accepted", "proposed"]);
}

#[test]
fn a_no_writes_nothing_and_the_agent_is_told_once() {
    let (_d, root, c) = desk("snyvi-rec-no");
    let Outcome::Waiting(id) =
        propose::propose(&c, &root, 1, &person("Meera Shah", "x"), &from("why"), 100).unwrap()
    else {
        panic!()
    };
    assert_eq!(
        propose::answer(&c, &root, 1, id, false, "wrong person", 200).unwrap(),
        Some(None)
    );
    assert!(list(&c, 1).unwrap().is_empty());
    let told = propose::tell(&c, 1, 300).unwrap();
    assert_eq!(told.len(), 1);
    assert_eq!(
        (told[0].answer.as_str(), told[0].said.as_str()),
        ("no", "wrong person")
    );
    assert!(propose::tell(&c, 1, 400).unwrap().is_empty());
}

#[test]
fn below_propose_an_agent_cannot_propose_and_a_proposal_needs_a_reason() {
    let (_d, root, c) = desk("snyvi-rec-read-only");
    assert!(refused(propose::propose(
        &c,
        &root,
        1,
        &person("A", ""),
        &from("  "),
        1
    ))
    .contains("why"));
    for level in [Level::Read, Level::None] {
        access::set(&c, 1, "people", level, 1).unwrap();
        let said = refused(propose::propose(
            &c,
            &root,
            1,
            &person("A", ""),
            &from("why"),
            2,
        ));
        assert!(said.contains(level.name()), "{said}");
    }
    assert!(propose::waiting(&c, 1).unwrap().is_empty());
    assert!(log::recent(&c, 1, 10).unwrap().is_empty());
    // The other features are as they were.
    let about = Draft {
        kind: "about".into(),
        title: "About".into(),
        body: "Dog training.".into(),
        ..Default::default()
    };
    assert!(matches!(
        propose::propose(&c, &root, 1, &about, &from("why"), 3).unwrap(),
        Outcome::Waiting(_)
    ));
}

#[test]
fn at_do_a_change_is_written_and_logged_and_past_the_cap_it_waits() {
    let (_d, root, c) = desk("snyvi-rec-do");
    access::set(&c, 1, "people", Level::Do, 1).unwrap();
    for n in 0..propose::DO_PER_HOUR {
        let out = propose::propose(
            &c,
            &root,
            1,
            &person(&format!("P {n}"), "x"),
            &from("tidy"),
            100,
        )
        .unwrap();
        assert!(matches!(out, Outcome::Written(_)), "{n}: {out:?}");
    }
    assert_eq!(list(&c, 1).unwrap().len() as i64, propose::DO_PER_HOUR);
    let l = &log::recent(&c, 1, 1).unwrap()[0];
    assert_eq!(
        (l.who.as_str(), l.act.as_str(), l.why.as_str()),
        ("agent", "wrote", "tidy")
    );
    // One more inside the hour waits; an hour on, it writes again.
    assert!(matches!(
        propose::propose(&c, &root, 1, &person("One more", "x"), &from("tidy"), 200).unwrap(),
        Outcome::Waiting(_)
    ));
    assert!(matches!(
        propose::propose(
            &c,
            &root,
            1,
            &person("Later", "x"),
            &from("tidy"),
            100 + 3601
        )
        .unwrap(),
        Outcome::Written(_)
    ));
    // A change at Do keeps what the file said.
    let mut d = person("P 0 renamed", "y");
    d.slug = "p-0".into();
    propose::propose(&c, &root, 1, &d, &from("fix"), 100 + 3602).unwrap();
    assert!(log::recent(&c, 1, 1).unwrap()[0].changed);
}

#[test]
fn the_brief_says_the_business_the_levels_and_what_was_left_out() {
    let (_d, root, c) = desk("snyvi-rec-brief");
    let b = brief(&c, &root, 1, "OhMyDog", 10).unwrap();
    assert!(b.starts_with("OhMyDog · organization brief"));
    assert!(b.contains("There is no About page yet"));
    assert!(b.contains("about: propose · people: propose · knowledge: propose"));
    assert!(!b.contains("NOT READ"));
    let about = Draft {
        kind: "about".into(),
        title: "About".into(),
        body: "word ".repeat(200),
        ..Default::default()
    };
    write(&c, &root, 1, &about, "you", 20).unwrap();
    write(&c, &root, 1, &person("Meera Shah", "x"), "you", 21).unwrap();
    access::set(&c, 1, "knowledge", Level::None, 22).unwrap();
    let Outcome::Waiting(id) =
        propose::propose(&c, &root, 1, &person("Aman Gill", "x"), &from("why"), 23).unwrap()
    else {
        panic!()
    };
    let b = brief(&c, &root, 1, "OhMyDog", 30).unwrap();
    assert!(b.contains("org_read about has the rest"));
    assert!(b.contains("1 people"));
    assert!(!b.contains("0 knowledge"));
    assert!(b.contains("NOT READ\nknowledge: no access"));
    assert!(b.contains("WAITING FOR THE USER\n1 proposed"));
    propose::answer(&c, &root, 1, id, false, "not yet", 40).unwrap();
    let b = brief(&c, &root, 1, "OhMyDog", 50).unwrap();
    assert!(b.contains(&format!("#{id} people/aman-gill · no: \"not yet\"")));
    assert!(!brief(&c, &root, 1, "OhMyDog", 60)
        .unwrap()
        .contains("ANSWERED"));
    assert!(
        b.split_whitespace().count() < 320,
        "{}",
        b.split_whitespace().count()
    );
}

#[test]
fn a_reset_empties_every_table_and_leaves_the_files() {
    let (_d, root, c) = desk("snyvi-rec-clear");
    write(&c, &root, 1, &person("Meera Shah", "x"), "you", 1).unwrap();
    propose::propose(&c, &root, 1, &person("Aman", "x"), &from("why"), 2).unwrap();
    clear(&c).unwrap();
    assert!(list(&c, 1).unwrap().is_empty());
    assert!(propose::waiting(&c, 1).unwrap().is_empty());
    assert!(log::recent(&c, 1, 10).unwrap().is_empty());
    assert!(Path::new(&root).join("org/people/meera-shah.md").exists());
}
