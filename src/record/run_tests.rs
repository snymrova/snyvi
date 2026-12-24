//! Routines, skills, the weekly review and learned rules (`record::routine`,
//! `record::review`).

use super::access::Level;
use super::propose::{self, Asker, Outcome};
use super::review;
use super::routine::{self, next_at, when, Act, Mine, When};
use super::talk::{self, Came};
use super::task::Agent;
use super::tests::desk;
use super::*;

/// Noon, UTC, on Thursday 4 October 2024 (day 20,000 was a Friday: see below).
const T: i64 = 20_000 * 86_400 + 12 * 3600;

fn refused<T: std::fmt::Debug>(r: Result<T>) -> String {
    let e = r.unwrap_err();
    e.downcast_ref::<Refused>()
        .unwrap_or_else(|| panic!("not a refusal: {e:#}"))
        .0
        .clone()
}

fn agent(pane: &'static str) -> Agent<'static> {
    Agent {
        by: "claude-code",
        pane,
        gone: false,
        desk: "",
    }
}

fn state(c: &Connection, key: &str) -> String {
    list(c, 1)
        .unwrap()
        .into_iter()
        .find(|r| r.key == key)
        .unwrap()
        .state
}

#[test]
fn a_when_reads_as_one_of_the_forms_and_says_when_it_is_next() {
    assert_eq!(when("every 30 min"), Some(When::Every(30)));
    assert_eq!(when("Daily at 08:00"), Some(When::Daily(480)));
    assert_eq!(when("weekdays 8"), Some(When::Weekdays(480)));
    assert_eq!(when("weekly fri 07:00"), Some(When::Weekly(4, 420)));
    assert_eq!(when("monthly 1 08:00"), Some(When::Monthly(1, 480)));
    assert_eq!(when("on message"), Some(When::Message));
    assert_eq!(when(""), Some(When::ByHand));
    for no in [
        "every 2 min",
        "daily 25:00",
        "weekly someday 07:00",
        "monthly 31 08:00",
        "soon",
    ] {
        assert_eq!(when(no), None, "{no}");
    }
    // Day 20,000 is 4 October 2024, a Friday.
    assert_eq!(routine::civil(20_000), (2024, 10, 4));
    let day = 20_000 * 86_400;
    assert_eq!(next_at(When::Every(30), T, 0), T + 1800);
    assert_eq!(next_at(When::Daily(480), T, 0), day + 86_400 + 8 * 3600);
    assert_eq!(next_at(When::Daily(13 * 60), T, 0), day + 13 * 3600);
    // Where the reader is five and a half hours ahead, 08:00 is 02:30 UTC.
    assert_eq!(
        next_at(When::Daily(480), T, 19_800),
        day + 86_400 + 8 * 3600 - 19_800
    );
    // From Friday noon: the next weekday morning is Monday's.
    assert_eq!(
        next_at(When::Weekdays(480), T, 0),
        day + 3 * 86_400 + 8 * 3600
    );
    assert_eq!(
        next_at(When::Weekly(4, 420), T, 0),
        day + 7 * 86_400 + 7 * 3600
    );
    assert_eq!(
        next_at(When::Monthly(1, 480), T, 0),
        day + 28 * 86_400 + 8 * 3600
    );
    assert_eq!(next_at(When::ByHand, T, 0), 0);
}

fn tidy() -> Draft {
    Draft {
        kind: "routine".into(),
        title: "Tidy People".into(),
        state: "on".into(),
        body: "1. Find people who look like the same person.\n\n## Done means\n- No two share a phone.".into(),
        facts: Some(vec![("When".into(), "every 30 min".into())]),
        ..Default::default()
    }
}

#[test]
fn a_routine_is_proposed_off_switched_on_by_the_reader_and_run_only_when_due() {
    let (_d, root, c) = desk("run-routine");
    access::set(&c, 1, "routines", Level::Do, T).unwrap();
    let ask = Asker {
        why: "you tidy People by hand each morning",
        by: "claude-code",
        pane: "p1",
        ..Default::default()
    };
    // At Do, and asking for "on": it waits all the same, and a yes writes it off.
    let Outcome::Waiting(id) = propose::propose(&c, &root, 1, &tidy(), &ask, T).unwrap() else {
        panic!("a routine was written without a yes");
    };
    propose::answer(&c, &root, 1, id, true, "", T + 1).unwrap();
    let key = "routines/tidy-people";
    assert_eq!(state(&c, key), routine::OFF);
    let a = agent("p1");
    let start = Act::Start { key };
    assert!(
        refused(routine::act(&c, &root, 1, &start, &a, T + 2)).contains("only the user switches")
    );
    assert_eq!(
        routine::act(&c, &root, 1, &Act::Start { key: "" }, &a, T + 2).unwrap(),
        "No routine is due."
    );

    routine::mine(&c, &root, 1, key, &Mine::On, T + 10).unwrap();
    assert_eq!(state(&c, key), routine::ON);
    let row = &routine::table(&c, &root, 1, T + 11).unwrap()[0];
    assert_eq!((row.next_at, row.due, row.valid), (T + 10 + 1800, 0, true));
    assert!(refused(routine::act(&c, &root, 1, &start, &a, T + 20)).contains("not due"));
    assert!(routine::brief(&c, 1, "", T + 20)
        .unwrap()
        .unwrap()
        .contains("snyvi starts each at its time"));
    let at = |now: i64| {
        routine::standing(&c, 1, now)
            .unwrap()
            .into_iter()
            .find(|(r, _)| r.key == "routines/tidy-people")
            .map(|(_, at)| at)
            .unwrap()
    };
    assert_eq!(at(T + 20), T + 10 + 1800, "its next time, for the clock");

    // Its time comes: the one clock sees it due (2.5; the brief said DUE
    // NOW until then), one panel takes it, another cannot.
    let due = T + 10 + 1800 + 5;
    assert_eq!(at(due), T + 10 + 1800, "due since its time");
    assert!(!routine::brief(&c, 1, "", due)
        .unwrap()
        .unwrap()
        .contains("DUE NOW"));
    let told = routine::act(&c, &root, 1, &Act::Start { key: "" }, &a, due).unwrap();
    assert!(
        told.contains("1. Find people who look like the same person."),
        "{told}"
    );
    assert!(!told.contains("late"), "{told}");
    assert!(
        refused(routine::act(&c, &root, 1, &start, &agent("p2"), due + 1))
            .contains("another panel")
    );
    let done = |line: &'static str, ok| Act::Done { key, line, ok };
    assert!(refused(routine::act(
        &c,
        &root,
        1,
        &done("x", true),
        &agent("p2"),
        due + 2
    ))
    .contains("another panel runs"));
    assert!(
        refused(routine::act(&c, &root, 1, &done("", true), &a, due + 2)).contains("needs `line`")
    );
    routine::act(
        &c,
        &root,
        1,
        &done("3 merged, 1 left to you", true),
        &a,
        due + 60,
    )
    .unwrap();
    let row = &routine::table(&c, &root, 1, due + 61).unwrap()[0];
    assert_eq!(row.runs[0].state, "done");
    assert_eq!(row.runs[0].line, "3 merged, 1 left to you");
    assert_eq!((row.due, row.running, row.next_at), (0, false, due + 1800));

    // A time that passed with no agent here runs once, late, and says so.
    let late = due + 1800 + 5 * 3600;
    let told = routine::act(&c, &root, 1, &start, &a, late).unwrap();
    assert!(told.contains("late: its time passed"), "{told}");
    routine::act(
        &c,
        &root,
        1,
        &done("could not reach People", false),
        &a,
        late + 5,
    )
    .unwrap();
    let row = &routine::table(&c, &root, 1, late + 6).unwrap()[0];
    assert!(row.runs[0].late && row.runs[0].state == "failed");
    assert_eq!(row.due, 0, "nothing queued for the hours it missed");
}

#[test]
fn run_now_makes_one_due_paused_agents_start_none_and_an_agent_may_only_pause() {
    let (_d, root, c) = desk("run-now");
    let key = "routines/tidy-people";
    write(&c, &root, 1, &tidy(), "you", T).unwrap();
    routine::mine(&c, &root, 1, key, &Mine::On, T).unwrap();
    let (a, late) = (agent("p1"), T);
    let start = Act::Start { key };
    let ask = Asker {
        why: "the steps changed",
        by: "claude-code",
        pane: "p1",
        ..Default::default()
    };
    // "Run now" makes it due whatever its time; paused agents start nothing.
    routine::mine(&c, &root, 1, key, &Mine::Now, late + 10).unwrap();
    run::pause(&c, 1, true, late + 11).unwrap();
    assert!(
        refused(routine::act(&c, &root, 1, &start, &a, late + 12)).contains("Paused by the owner")
    );
    assert!(routine::brief(&c, 1, "", late + 12)
        .unwrap()
        .unwrap()
        .contains("paused, so none runs"));
    run::pause(&c, 1, false, late + 13).unwrap();
    routine::act(&c, &root, 1, &start, &a, late + 14).unwrap();
    // A run nobody reports on is over after a while, and says so.
    routine::mine(&c, &root, 1, key, &Mine::Now, late + 3600).unwrap();
    routine::act(&c, &root, 1, &start, &agent("p2"), late + 3601).unwrap();
    assert_eq!(
        routine::table(&c, &root, 1, late + 3602).unwrap()[0].runs[1].state,
        "no report"
    );

    // An agent may pause one, with why; only the reader resumes.
    let pause = Act::Pause {
        key,
        why: "People is at none",
    };
    routine::act(&c, &root, 1, &pause, &a, late + 3700).unwrap();
    assert_eq!(state(&c, key), routine::PAUSED);
    routine::mine(&c, &root, 1, key, &Mine::Resume, late + 3800).unwrap();
    assert_eq!(state(&c, key), routine::ON);
    assert!(refused(routine::mine(
        &c,
        &root,
        1,
        key,
        &Mine::When("soon"),
        late + 3900
    ))
    .contains("not a time"));
    routine::mine(&c, &root, 1, key, &Mine::When("daily 08:00"), late + 3900).unwrap();
    // A change an agent proposes keeps the switch where the reader left it.
    let mut d = tidy();
    d.state = "off".into();
    d.slug = "tidy-people".into();
    let Outcome::Waiting(id) = propose::propose(&c, &root, 1, &d, &ask, late + 4000).unwrap()
    else {
        panic!("a change to a routine was written without a yes");
    };
    propose::answer(&c, &root, 1, id, true, "", late + 4001).unwrap();
    assert_eq!(state(&c, key), routine::ON);
    access::set(&c, 1, "routines", Level::Read, late + 4002).unwrap();
    assert!(refused(routine::act(&c, &root, 1, &start, &a, late + 4003)).contains("below propose"));
}

#[test]
fn a_message_with_no_draft_makes_its_routine_due_and_the_starting_set_is_written_once() {
    let (_d, root, c) = desk("run-starters");
    assert_eq!(routine::starters(&c, &root, 1, "routine", T).unwrap(), 4);
    assert_eq!(
        routine::starters(&c, &root, 1, "routine", T + 1).unwrap(),
        0
    );
    assert_eq!(routine::starters(&c, &root, 1, "skill", T + 1).unwrap(), 6);
    let all = list(&c, 1).unwrap();
    assert!(all
        .iter()
        .filter(|r| r.kind == "routine")
        .all(|r| r.state == routine::OFF));
    assert!(all
        .iter()
        .filter(|r| r.kind == "skill")
        .all(|r| r.state == routine::ON));
    assert!(routine::table(&c, &root, 1, T + 2)
        .unwrap()
        .iter()
        .all(|r| r.valid));

    // A brief carries a skill's one sentence and no more; reading it is counted.
    let brief = routine::brief(&c, 1, "", T + 2).unwrap().unwrap();
    assert!(
        brief.contains("skills/reply · a message needs an answer"),
        "{brief}"
    );
    assert!(!brief.contains("ROUTINES"), "{brief}");
    routine::mine(&c, &root, 1, "skills/send", &Mine::Off, T + 3).unwrap();
    assert!(!routine::brief(&c, 1, "", T + 4)
        .unwrap()
        .unwrap()
        .contains("skills/send"));
    routine::used(&c, 1, "skills/reply", T + 5).unwrap();
    routine::used(&c, 1, "skills/reply", T + 6).unwrap();
    assert_eq!(
        routine::uses(&c, 1).unwrap(),
        [("skills/reply".to_string(), 2, T + 6)]
    );

    let key = "routines/draft-a-reply";
    routine::mine(&c, &root, 1, key, &Mine::On, T + 10).unwrap();
    assert_eq!(
        routine::table(&c, &root, 1, T + 11)
            .unwrap()
            .iter()
            .find(|r| r.key == key)
            .unwrap()
            .due,
        0
    );
    let m = Came {
        from: "Meera Shah",
        channel: "Telegram",
        text: "can you close our books?",
        ..Default::default()
    };
    talk::paste(&c, &root, 1, &m, T + 20).unwrap();
    assert!(
        routine::standing(&c, 1, T + 21)
            .unwrap()
            .iter()
            .any(|(r, at)| r.key == key && *at > 0 && *at <= T + 21),
        "a message with no draft makes it due, for the clock"
    );
    let told = routine::act(&c, &root, 1, &Act::Start { key: "" }, &agent("p1"), T + 22).unwrap();
    assert!(
        told.contains("skills/reply") && !told.contains("late"),
        "{told}"
    );
}

/// Bring a message in, draft it, change the draft as the reader, and say it
/// went out. The conversation's key.
fn corrected(c: &Connection, root: &str, text: &str, draft: &str, sent: &str, at: i64) -> String {
    let a = agent("p1");
    let m = talk::Act::Bring(Came {
        from: "Ritu Verma",
        channel: "Telegram",
        text,
        ..Default::default()
    });
    talk::act(c, root, 1, "", &m, &a, at).unwrap();
    let key = list(c, 1)
        .unwrap()
        .into_iter()
        .filter(|r| r.kind == "message")
        .max_by_key(|r| r.id)
        .unwrap()
        .key;
    let d = talk::Act::Draft {
        text: draft,
        read: &[],
        gap: "",
    };
    talk::act(c, root, 1, &key, &d, &a, at + 1).unwrap();
    if draft != sent {
        talk::mine(c, root, 1, &key, &talk::Mine::Change { text: sent }, at + 2).unwrap();
    }
    talk::mine(c, root, 1, &key, &talk::Mine::Myself, at + 3).unwrap();
    key
}

#[test]
fn two_corrections_make_a_rule_that_waits_for_a_yes_and_is_not_asked_twice() {
    let (_d, root, c) = desk("run-rule");
    access::set(&c, 1, "knowledge", Level::Do, T).unwrap();
    let a = agent("p1");
    let k1 = corrected(
        &c,
        &root,
        "how long until he stops crying?",
        "A calm night within two weeks.",
        "Most puppies settle in a few weeks.",
        T,
    );
    let same = corrected(
        &c,
        &root,
        "is the class on?",
        "Yes, at 6.",
        "Yes, at 6.",
        T + 10,
    );
    let fixes = review::corrections(&c, &root, 1, T + 20).unwrap();
    assert_eq!(fixes.len(), 1);
    assert_eq!(
        (fixes[0].before.as_str(), fixes[0].after.as_str()),
        (
            "A calm night within two weeks.",
            "Most puppies settle in a few weeks."
        )
    );
    let line = "Never promise a result by a date.";
    let one = [k1.clone(), same];
    let no = refused(review::rule(
        &c,
        &root,
        1,
        (line, "a dated promise removed"),
        &one,
        &a,
        T + 21,
    ));
    assert!(no.contains("One change is only a change"), "{no}");

    let k2 = corrected(
        &c,
        &root,
        "when will he walk on a lead?",
        "By next Friday.",
        "Most dogs get there with daily practice.",
        T + 30,
    );
    let both = [k1.clone(), k2.clone()];
    // Knowledge is at Do, and the line still waits.
    review::rule(
        &c,
        &root,
        1,
        (line, "a dated promise removed twice"),
        &both,
        &a,
        T + 40,
    )
    .unwrap();
    assert!(read(&c, &root, 1, "handbook").unwrap().is_none());
    let r = &review::rules(&c, 1).unwrap()[0];
    assert_eq!(
        (r.state, r.line.as_str(), r.from.len()),
        ("waiting", line, 2)
    );
    assert!(review::corrections(&c, &root, 1, T + 41)
        .unwrap()
        .is_empty());
    assert!(refused(review::rule(
        &c,
        &root,
        1,
        (line, "again"),
        &both,
        &a,
        T + 42
    ))
    .contains("two replies"));

    propose::answer(&c, &root, 1, r.proposal, true, "", T + 50).unwrap();
    let book = read(&c, &root, 1, "handbook").unwrap().unwrap();
    assert!(book.body.contains("- Never promise a result by a date."));
    let r = &review::rules(&c, 1).unwrap()[0];
    assert_eq!(r.state, "added");
    assert!(r.log > 0);
    undo::undo(&c, &root, 1, r.log, T + 60).unwrap();
    assert_eq!(review::rules(&c, 1).unwrap()[0].state, "undone");

    // "Not a rule" is remembered: the replies it named are not offered again.
    let k3 = corrected(&c, &root, "a", "Team OhMyDog", "Sunny", T + 70);
    let k4 = corrected(&c, &root, "b", "Team OhMyDog.", "Sunny.", T + 80);
    let two = [k3, k4];
    review::rule(
        &c,
        &root,
        1,
        ("Sign off as Sunny.", "the sign-off changed twice"),
        &two,
        &a,
        T + 90,
    )
    .unwrap();
    let r = &review::rules(&c, 1).unwrap()[0];
    propose::answer(&c, &root, 1, r.proposal, false, "", T + 91).unwrap();
    assert_eq!(review::rules(&c, 1).unwrap()[0].state, "refused");
    assert!(review::corrections(&c, &root, 1, T + 92)
        .unwrap()
        .is_empty());
}

#[test]
fn a_review_is_the_weeks_figures_and_the_agents_words_and_changes_nothing() {
    let (_d, root, c) = desk("run-review");
    let a = agent("p1");
    corrected(&c, &root, "one", "Draft one.", "Sent one.", T);
    corrected(&c, &root, "two", "Draft two.", "Draft two.", T + 10);
    gap::report(
        &c,
        1,
        "What do we charge for a late filing?",
        "",
        "claude-code",
        "p1",
        T + 20,
    )
    .unwrap();
    let w = review::week(&c, 1, T + 100).unwrap();
    assert_eq!(
        (w.came, w.sent, w.unchanged, w.gaps, w.answered),
        (2, 2, 1, 1, 0)
    );
    assert_eq!(review::week(&c, 1, T + 100 + 8 * 86_400).unwrap().came, 0);

    let told = review::material(&c, &root, 1, T + 100).unwrap();
    assert!(
        told.contains("2 messages came in · 2 replies sent, 1 as drafted · 1 gaps raised"),
        "{told}"
    );
    assert!(
        told.contains("drafted: Draft one.") && told.contains("sent:    Sent one."),
        "{told}"
    );
    assert!(
        refused(review::write_up(&c, &root, 1, ("", " "), &a, T + 101))
            .contains("needs `well` or `wrong`")
    );
    let said = review::write_up(
        &c,
        &root,
        1,
        (
            "Replies went out the same morning.",
            "One reply promised a date.",
        ),
        &a,
        T + 102,
    )
    .unwrap();
    let key = list(&c, 1)
        .unwrap()
        .into_iter()
        .find(|r| r.kind == "review")
        .unwrap()
        .key;
    assert!(said.contains(&key), "{said}");
    let rec = read(&c, &root, 1, &key).unwrap().unwrap();
    assert!(rec
        .body
        .contains("## What went wrong\nOne reply promised a date."));
    assert!(rec
        .record
        .facts
        .contains(&("Sent".to_string(), "2".to_string())));
    // A review is the agent's through this door only: never a proposal.
    let d = Draft {
        kind: "review".into(),
        title: "Week".into(),
        body: "x".into(),
        ..Default::default()
    };
    let ask = Asker {
        why: "w",
        ..Default::default()
    };
    assert!(
        refused(propose::propose(&c, &root, 1, &d, &ask, T + 103)).contains("no agent writes one")
    );
    run::pause(&c, 1, true, T + 104).unwrap();
    assert!(refused(review::material(&c, &root, 1, T + 105)).contains("Paused"));
}

#[test]
fn an_organization_out_of_view_is_off_until_it_is_opened_again_and_keeps_everything() {
    let (_d, root, c) = desk("run-leave");
    // 1.77: a named organization is on from the day it is made.
    assert!(run::on(&c, 1).unwrap());
    run::open(&c, 1, T).unwrap();
    routine::starters(&c, &root, 1, "skill", T).unwrap();
    gap::report(
        &c,
        1,
        "What is the refund rule?",
        "",
        "claude-code",
        "p1",
        T + 1,
    )
    .unwrap();
    let card = review::card(&c, 1, "Ledger", &root).unwrap().unwrap();
    assert_eq!((card.gaps, card.waiting, card.left), (1, 0, false));
    assert_eq!(card.lines, ["Gap: What is the refund rule?"]);
    assert_eq!(review::holds(&root).0, 6);

    // 1.77: an organization taken out of view (`org::remove`, once its
    // desks are moved out) hands its agents nothing and has no card.
    c.execute(
        "UPDATE orgs SET removed_at = ?1 WHERE id = 1",
        params![T + 10],
    )
    .unwrap();
    assert!(!run::on(&c, 1).unwrap());
    assert!(review::card(&c, 1, "Ledger", &root).unwrap().is_none());
    assert_eq!(list(&c, 1).unwrap().len(), 6, "nothing is deleted");
}

#[test]
fn a_rule_the_reader_reworded_is_listed_in_their_words() {
    let (_d, root, c) = desk("run-reword");
    let a = agent("p1");
    let k1 = corrected(&c, &root, "q one", "By Friday.", "It varies.", T);
    let k2 = corrected(&c, &root, "q two", "By Monday.", "It varies a lot.", T + 10);
    let line = "Never promise a result by a date.";
    review::rule(&c, &root, 1, (line, "twice"), &[k1, k2], &a, T + 20).unwrap();
    let id = review::rules(&c, 1).unwrap()[0].proposal;
    let mine = "- Say what usually happens, never a date.\n";
    propose::answer_with(&c, &root, 1, id, true, "", Some(mine), T + 30).unwrap();
    let r = &review::rules(&c, 1).unwrap()[0];
    assert_eq!(
        (r.state, r.line.as_str()),
        ("added", "Say what usually happens, never a date.")
    );
    let book = read(&c, &root, 1, "handbook").unwrap().unwrap();
    assert!(!book.body.contains(line));
}

/// 2.5: the one clock starts a session for a routine that is due
/// (`routine::begin`), and that panel's `org_routine start` is handed the
/// steps; another panel is not, and the time is not due a second time.
#[test]
fn a_run_snyvi_began_is_handed_its_steps_in_its_panel() {
    let (_d, root, c) = desk("run-begun");
    access::set(&c, 1, "routines", Level::Do, T).unwrap();
    routine::starters(&c, &root, 1, "routine", T).unwrap();
    let key = "routines/tidy-people";
    assert!(
        !routine::begin(&c, 1, key, "p7", T + 1).unwrap(),
        "it is off"
    );
    routine::mine(&c, &root, 1, key, &Mine::On, T + 10).unwrap();
    let due = routine::standing(&c, 1, T + 11)
        .unwrap()
        .into_iter()
        .find(|(r, _)| r.key == key)
        .unwrap()
        .1;
    assert!(due > T + 11, "armed for its next time");
    assert!(routine::begin(&c, 1, key, "p7", due + 5).unwrap());
    let after = routine::standing(&c, 1, due + 6).unwrap();
    let at = after.iter().find(|(r, _)| r.key == key).unwrap().1;
    assert!(at > due + 6, "armed again, not due twice: {at}");
    let told = routine::act(&c, &root, 1, &Act::Start { key: "" }, &agent("p7"), due + 7).unwrap();
    assert!(
        told.contains("1. Find people who look like the same person.") && !told.contains("late"),
        "{told}"
    );
    assert!(refused(routine::act(
        &c,
        &root,
        1,
        &Act::Start { key },
        &agent("p2"),
        due + 8
    ))
    .contains("running in another panel"));
    let done = Act::Done {
        key,
        line: "nothing: nobody to tidy",
        ok: true,
    };
    routine::act(&c, &root, 1, &done, &agent("p7"), due + 9).unwrap();
}
