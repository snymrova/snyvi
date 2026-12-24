//! Figures, their values, watches, dashboards and script routines
//! (`record::number`, `record::watch`, `record::dashboard`, `record::script`).

use super::number::{self, Who};
use super::tests::desk;
use super::*;

/// Noon, UTC, on Friday 4 October 2024 (day 20,000).
const T: i64 = 20_000 * 86_400 + 12 * 3600;

fn you() -> Who<'static> {
    Who {
        who: "you",
        by: "test",
    }
}

fn refused<T: std::fmt::Debug>(r: Result<T>) -> String {
    let e = r.unwrap_err();
    e.downcast_ref::<Refused>()
        .unwrap_or_else(|| panic!("not a refusal: {e:#}"))
        .0
        .clone()
}

fn vals(v: &[(&str, f64)]) -> Vec<(String, f64)> {
    v.iter().map(|(d, n)| (d.to_string(), *n)).collect()
}

fn set_facts(c: &Connection, root: &str, key: &str, facts: &[(&str, &str)]) {
    let w = read(c, root, 1, key).unwrap().unwrap();
    let (k, s) = parse_key(key).unwrap();
    let d = Draft {
        kind: k.name.into(),
        slug: s.into(),
        title: w.record.title.clone(),
        state: w.record.state.clone(),
        body: w.body.clone(),
        facts: Some(
            facts
                .iter()
                .map(|(a, b)| (a.to_string(), b.to_string()))
                .collect(),
        ),
    };
    write(c, root, 1, &d, "you", T).unwrap();
}

#[test]
fn dates_go_both_ways_and_a_plan_is_a_straight_line() {
    assert_eq!(number::date_of(20_000), "2024-10-04");
    assert_eq!(number::days_of("2024-10-04"), Some(20_000));
    assert!(
        number::date_ok("2024-02-29")
            && !number::date_ok("2023-02-29")
            && !number::date_ok("2024-13-01")
    );
    assert_eq!(number::days_before("2024-03-01", 1), "2024-02-29");
    let plan = vals(&[("2024-01-31", 100.0), ("2024-03-01", 400.0)]);
    assert_eq!(
        number::plan_at(&plan, "2024-01-01"),
        None,
        "nothing before the plan starts"
    );
    assert_eq!(number::plan_at(&plan, "2024-02-15"), Some(250.0));
    assert_eq!(
        number::plan_at(&plan, "2024-06-01"),
        Some(400.0),
        "its last value after its end"
    );
    assert_eq!(number::fmt(45210.0), "45,210");
    assert_eq!(number::fmt(-1234567.0), "-1,234,567");
    assert_eq!(number::fmt(0.125), "0.125");
    assert_eq!(number::number_in("1,00,000"), Some(100000.0));
}

#[test]
fn a_measure_makes_the_figure_appends_and_a_resend_of_a_date_wins() {
    let (_d, root, c) = desk("num-measure");
    let m = number::measure(
        &c,
        &root,
        1,
        "app-mau",
        &vals(&[("2024-10-03", 40.0), ("2024-10-04", 42.0)]),
        "counts API",
        &you(),
        true,
        T,
    )
    .unwrap();
    assert!(m.made && m.n == 2 && m.key == "numbers/app-mau");
    assert_eq!(m.latest.as_ref().unwrap().value, 42.0);
    number::measure(
        &c,
        &root,
        1,
        "numbers/app-mau",
        &vals(&[("2024-10-04", 45.0)]),
        "counts, API",
        &you(),
        true,
        T + 60,
    )
    .unwrap();
    let file = fs::read_to_string(format!("{root}/numbers/app-mau.csv")).unwrap();
    assert_eq!(
        file.lines().count(),
        4,
        "a head and three lines: both values of the 4th stay: {file}"
    );
    assert_eq!(
        file.matches(",counts API,").count(),
        3,
        "a comma in a source is no column: {file}"
    );
    let l = number::latest(&c, 1, "numbers/app-mau").unwrap().unwrap();
    assert_eq!((l.date.as_str(), l.value), ("2024-10-04", 45.0));
    // One `measured` line a call, holding what it added, no copy of a file.
    let logged: Vec<(String, Option<String>)> = c
        .prepare("SELECT act, before FROM org_log WHERE key = 'numbers/app-mau' ORDER BY id")
        .unwrap()
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))
        .unwrap()
        .map(|r| r.unwrap())
        .collect();
    assert_eq!(logged.iter().filter(|(a, _)| a == "measured").count(), 2);
    assert!(logged
        .iter()
        .filter(|(a, _)| a == "measured")
        .all(|(_, b)| b.is_none()));
    // The index is the file's: a hand edit is read back.
    fs::write(
        format!("{root}/numbers/app-mau.csv"),
        "date,value,source,at\n2024-10-04,7,hand,0\n",
    )
    .unwrap();
    reindex(&c, &root, 1, T + 120).unwrap();
    assert_eq!(
        number::latest(&c, 1, "numbers/app-mau")
            .unwrap()
            .unwrap()
            .value,
        7.0
    );
}

#[test]
fn a_measure_is_refused_in_words() {
    let (_d, root, c) = desk("num-refuse");
    assert!(refused(number::measure(
        &c,
        &root,
        1,
        "../x",
        &vals(&[("2024-10-04", 1.0)]),
        "s",
        &you(),
        true,
        T
    ))
    .contains("not a figure's name"));
    assert!(refused(number::measure(
        &c,
        &root,
        1,
        "a",
        &vals(&[("2024-10-32", 1.0)]),
        "s",
        &you(),
        true,
        T
    ))
    .contains("not a date"));
    assert!(refused(number::measure(
        &c,
        &root,
        1,
        "a",
        &vals(&[("2024-10-04", 1.0)]),
        " ",
        &you(),
        true,
        T
    ))
    .contains("source"));
    let agent = Who {
        who: "agent",
        by: "claude",
    };
    assert!(refused(number::measure(
        &c,
        &root,
        1,
        "a",
        &vals(&[("2024-10-04", 1.0)]),
        "s",
        &agent,
        false,
        T
    ))
    .contains("org_propose one"));
    run::pause(&c, 1, true, T).unwrap();
    assert!(refused(number::measure(
        &c,
        &root,
        1,
        "a",
        &vals(&[("2024-10-04", 1.0)]),
        "s",
        &you(),
        true,
        T
    ))
    .contains("Paused"));
    run::pause(&c, 1, false, T).unwrap();
    access::set(&c, 1, "numbers", access::Level::Read, T).unwrap();
    assert!(refused(number::measure(
        &c,
        &root,
        1,
        "a",
        &vals(&[("2024-10-04", 1.0)]),
        "s",
        &you(),
        true,
        T
    ))
    .contains("below propose"));
}

#[test]
fn an_agents_org_set_value_is_a_measure_and_undo_is_a_line_too() {
    let (_d, root, c) = desk("num-set");
    number::measure(
        &c,
        &root,
        1,
        "installs",
        &vals(&[("2024-10-03", 10.0)]),
        "stores",
        &you(),
        true,
        T,
    )
    .unwrap();
    let from = fields::Setter {
        source: "Play console",
        why: "",
        by: "claude",
        pane: "p1",
    };
    match fields::set(
        &c,
        &root,
        1,
        "numbers/installs",
        ("Value", "12 on 2024-10-04"),
        &from,
        T,
    )
    .unwrap()
    {
        fields::Set::Written(r) => assert_eq!(r.key, "numbers/installs"),
        other => panic!("{other:?}"),
    }
    assert_eq!(
        number::latest(&c, 1, "numbers/installs")
            .unwrap()
            .unwrap()
            .value,
        12.0
    );
    assert!(refused(fields::set(
        &c,
        &root,
        1,
        "numbers/installs",
        ("Value", "lots"),
        &from,
        T
    ))
    .contains("number alone"));
    // Undo the agent's line: the 4th has no value again, and the file grew.
    let line: i64 = c
        .query_row(
            "SELECT id FROM org_log WHERE act = 'measured' AND who = 'agent'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    undo::undo(&c, &root, 1, line, T + 10).unwrap().unwrap();
    let l = number::latest(&c, 1, "numbers/installs").unwrap().unwrap();
    assert_eq!(l.date, "2024-10-03");
    assert!(fs::read_to_string(format!("{root}/numbers/installs.csv"))
        .unwrap()
        .contains("2024-10-04,,undo,"));
}

#[test]
fn a_goal_that_measures_a_figure_fills_its_progress() {
    let (_d, root, c) = desk("num-goal");
    let g = Draft {
        kind: "goal".into(),
        title: "1 lakh MAU".into(),
        facts: Some(vec![
            ("Target".into(), "1,00,000".into()),
            ("Measure".into(), "numbers/app-mau".into()),
        ]),
        ..Default::default()
    };
    write(&c, &root, 1, &g, "you", T).unwrap();
    number::measure(
        &c,
        &root,
        1,
        "app-mau",
        &vals(&[("2024-10-04", 45210.0)]),
        "counts API",
        &you(),
        true,
        T,
    )
    .unwrap();
    let w = read(&c, &root, 1, "goals/1-lakh-mau").unwrap().unwrap();
    assert_eq!(
        task::fact(&w.record.facts, "Progress"),
        "45,210 of 100,000 (45%) on 2024-10-04"
    );
    let shown = fields::shown(&c, &root, 1, &w.record, T).unwrap();
    let p = shown.iter().find(|s| s.name == "Progress").unwrap();
    assert_eq!(
        (p.by.as_str(), p.source.as_str()),
        ("snyvi", "numbers/app-mau")
    );
}

#[test]
fn a_watch_crosses_once_and_clears() {
    let (_d, root, c) = desk("num-watch");
    number::measure(
        &c,
        &root,
        1,
        "followers",
        &vals(&[("2024-09-27", 1000.0)]),
        "Instagram",
        &you(),
        true,
        T,
    )
    .unwrap();
    set_facts(
        &c,
        &root,
        "numbers/followers",
        &[
            ("Goal", "1500"),
            ("Watch", "below goal, falls 20%, nonsense"),
        ],
    );
    assert_eq!(
        watch::unknown("below goal, falls 20%, nonsense"),
        vec!["nonsense".to_string()]
    );
    let m = number::measure(
        &c,
        &root,
        1,
        "followers",
        &vals(&[("2024-10-04", 700.0)]),
        "Instagram",
        &you(),
        true,
        T,
    )
    .unwrap();
    assert_eq!(m.crossed.len(), 2, "{:?}", m.crossed);
    assert!(m.crossed.iter().any(|l| l.contains("fell 30% in 7 days")));
    // Still true the next day: nothing more is written.
    let again = number::measure(
        &c,
        &root,
        1,
        "followers",
        &vals(&[("2024-10-05", 690.0)]),
        "Instagram",
        &you(),
        true,
        T + 86_400,
    )
    .unwrap();
    assert!(again.crossed.is_empty(), "{:?}", again.crossed);
    let brief = watch::brief(&c, 1, T + 86_400).unwrap().unwrap();
    assert_eq!(
        brief
            .lines()
            .filter(|l| l.contains("(numbers/followers"))
            .count(),
        2
    );
    assert!(brief.contains("proposed task"));
    // Back over the goal: below goal clears.
    number::measure(
        &c,
        &root,
        1,
        "followers",
        &vals(&[("2024-10-06", 1600.0)]),
        "Instagram",
        &you(),
        true,
        T + 2 * 86_400,
    )
    .unwrap();
    let open: i64 = c
        .query_row(
            "SELECT COUNT(*) FROM org_crossings WHERE cleared_at = 0",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(open, 0);
    // In the org brief, under NUMBERS, only while open.
    assert!(!brief_as(&c, &root, 1, "Ledger", None)
        .unwrap()
        .contains("NUMBERS"));
}

#[test]
fn stale_crosses_with_nobody_measuring() {
    let (_d, root, c) = desk("num-stale");
    number::measure(
        &c,
        &root,
        1,
        "reels",
        &vals(&[("2024-10-04", 3.0)]),
        "pipeline",
        &you(),
        true,
        T,
    )
    .unwrap();
    set_facts(&c, &root, "numbers/reels", &[("Watch", "stale 36h")]);
    assert_eq!(watch::check(&c, &root, 1, T + 3600).unwrap(), 0);
    assert_eq!(watch::check(&c, &root, 1, T + 40 * 3600).unwrap(), 1);
    assert!(brief_as(&c, &root, 1, "Ledger", Some(T + 40 * 3600))
        .unwrap()
        .contains("not been measured for"));
}

const BOARD: &str = "Where the app stands.\n\n```panel\nline: app-mau\ntitle: MAU\nplan: app-mau-plan\nevents: goals/launch\ndays: all\n```\n\nThe funnel.\n\n```panel\nfunnel: visits, installs, signups\nplan: 10%, 50%\nwatch: weakest\n```\n\n```panel\ntable: goals/launch\n```\n\n```panel\ntile: ghost\n```\n";

#[test]
fn a_dashboard_is_prose_and_panels_and_says_what_is_missing() {
    let (_d, root, c) = desk("num-board");
    let parts = dashboard::parse(BOARD);
    assert_eq!(parts.len(), 6);
    assert_eq!(parts[0].text, "Where the app stands.");
    let line = parts[1].panel.as_ref().unwrap();
    assert_eq!(
        (line.kind.as_str(), line.plan.as_str(), line.days),
        ("line", "numbers/app-mau-plan", 0)
    );
    assert_eq!(line.names, vec!["numbers/app-mau".to_string()]);
    for (k, v) in [
        ("visits", 1000.0),
        ("installs", 80.0),
        ("signups", 60.0),
        ("app-mau", 50.0),
        ("app-mau-plan", 40.0),
    ] {
        number::measure(
            &c,
            &root,
            1,
            k,
            &vals(&[("2024-10-04", v)]),
            "t",
            &you(),
            true,
            T,
        )
        .unwrap();
    }
    let goal = Draft {
        kind: "goal".into(),
        title: "Launch".into(),
        body: "- 2024-09-01: beta opened\n- [x] store page\n- [ ] press kit\n".into(),
        ..Default::default()
    };
    write(&c, &root, 1, &goal, "you", T).unwrap();
    let problems = dashboard::problems(&c, 1, BOARD).unwrap();
    assert_eq!(
        problems,
        vec!["panel 4: numbers/ghost is not a figure here".to_string()]
    );
    let steps = dashboard::funnel(&c, 1, &dashboard::panels(BOARD)[1], T).unwrap();
    assert!((steps[1].rate.unwrap() - 0.08).abs() < 1e-9);
    assert!(
        steps[1].weak,
        "8% against 10% is weaker than 75% against 50%"
    );
    let drawn = dashboard::draw(&c, &root, 1, BOARD, T).unwrap();
    let p = drawn[1].panel.as_ref().unwrap();
    assert_eq!(
        p.events,
        vec![("2024-09-01".to_string(), "beta opened".to_string())]
    );
    assert!(p.planned.is_some());
    let t = drawn[4].panel.as_ref().unwrap();
    assert_eq!(
        t.items.iter().map(|i| i.done).collect::<Vec<_>>(),
        vec![true, false]
    );
    let said = dashboard::say(&c, &root, 1, BOARD, T).unwrap();
    assert!(
        said.contains("weakest")
            && said.contains("waiting: numbers/ghost")
            && said.contains("1 of 2 done"),
        "{said}"
    );
    // The funnel's weakest step crosses once.
    let d = Draft {
        kind: "dashboard".into(),
        title: "App".into(),
        body: BOARD.into(),
        ..Default::default()
    };
    write(&c, &root, 1, &d, "you", T).unwrap();
    assert_eq!(watch::check(&c, &root, 1, T).unwrap(), 1);
    assert_eq!(watch::check(&c, &root, 1, T + 60).unwrap(), 0);
}

#[test]
fn a_script_routine_runs_only_as_allowed_and_never_for_an_agent() {
    let (d, root, c) = desk("num-script");
    let script = d.path.join("collect.sh");
    fs::write(&script, "#!/bin/sh\necho ok\n").unwrap();
    let r = Draft {
        kind: "routine".into(),
        title: "Collect".into(),
        state: "off".into(),
        facts: Some(vec![
            ("When".into(), "daily 09:00".into()),
            ("Script".into(), script.to_string_lossy().into()),
        ]),
        ..Default::default()
    };
    write(&c, &root, 1, &r, "you", T).unwrap();
    assert!(refused(routine::mine(
        &c,
        &root,
        1,
        "routines/collect",
        &routine::Mine::On,
        T
    ))
    .contains("allow its script first"));
    script::allow(&c, &root, 1, "routines/collect", T).unwrap();
    routine::mine(&c, &root, 1, "routines/collect", &routine::Mine::On, T).unwrap();
    routine::mine(&c, &root, 1, "routines/collect", &routine::Mine::Now, T).unwrap();
    // Due for snyvi, and in no agent's brief.
    assert_eq!(script::due(&c, 1, T + 1).unwrap().len(), 1);
    assert!(!routine::brief(&c, 1, "", T + 1)
        .unwrap()
        .unwrap_or_default()
        .contains("DUE NOW"));
    let rec = read(&c, &root, 1, "routines/collect")
        .unwrap()
        .unwrap()
        .record;
    let run = script::start(&c, 1, &rec, T, T + 1).unwrap();
    assert!(
        script::due(&c, 1, T + 2).unwrap().is_empty(),
        "one run at a time"
    );
    assert_eq!(
        script::end(&c, 1, run, &rec, false, "exit 2: boom", T + 3).unwrap(),
        1
    );
    // A changed file is held, said once.
    fs::write(&script, "#!/bin/sh\necho changed\n").unwrap();
    let script::Ready::Changed(h) = script::ready(&c, 1, &rec).unwrap() else {
        panic!("not changed")
    };
    assert!(script::hold(&c, 1, &rec, &h, T + 4).unwrap());
    assert!(!script::hold(&c, 1, &rec, &h, T + 5).unwrap());
    assert_eq!(
        script::fails(&c, 1, "routines/collect").unwrap(),
        1,
        "a held run is no failure"
    );
    let s = script::sheet(&c, 1, &rec).unwrap().unwrap();
    assert!(s.changed && !s.allowed && s.head.contains("echo changed"));
}

#[test]
fn a_panel_of_0_days_or_all_draws_every_value() {
    let days = |d: &str| dashboard::panels(&format!("```panel\nline: a\ndays: {d}\n```\n"))[0].days;
    assert_eq!(
        ["0", "all", "ALL", "30", "99999", "soon"].map(days),
        [0, 0, 0, 30, 3650, 90]
    );
}

#[test]
fn a_dashboard_that_would_not_draw_is_refused_when_it_is_proposed() {
    let (_d, root, c) = desk("num-unfit");
    let from = propose::Asker {
        why: "the user asked for renewals",
        by: "claude-code",
        pane: "p1",
        ..Default::default()
    };
    let board = |body: &str| Draft {
        kind: "dashboard".into(),
        title: "Renewals".into(),
        body: body.into(),
        ..Default::default()
    };
    // A kind there is not, and a figure that is not there: both are said,
    // with the kinds there are, and nothing waits for the reader.
    let no = refused(propose::propose(
        &c,
        &root,
        1,
        &board("Who renews.\n\n```panel\npie: members\n```\n\n```panel\nline: churn\n```\n"),
        &from,
        T,
    ));
    assert!(
        no.contains("panel 1")
            && no.contains("panel 2")
            && no.contains("numbers/churn")
            && no.contains("tile:, line:, bars:, funnel:, table:, text:"),
        "{no}"
    );
    assert!(propose::waiting(&c, 1).unwrap().is_empty());

    // A figure that is itself waiting for a yes may be named.
    let figure = Draft {
        kind: "number".into(),
        title: "Churn".into(),
        ..Default::default()
    };
    assert!(matches!(
        propose::propose(&c, &root, 1, &figure, &from, T).unwrap(),
        propose::Outcome::Waiting(_)
    ));
    assert!(matches!(
        propose::propose(
            &c,
            &root,
            1,
            &board("```panel\nline: churn\n```\n\nProse alone is fine too.\n"),
            &from,
            T,
        )
        .unwrap(),
        propose::Outcome::Waiting(_)
    ));
    // Once it is a record, the drawn page still says what waits.
    assert_eq!(
        dashboard::problems(&c, 1, "```panel\nline: churn\n```\n")
            .unwrap()
            .len(),
        1
    );
}

#[test]
fn a_measured_figure_is_titled_from_its_name() {
    assert_eq!(number::titled("app-back-day1"), "App back day1");
    assert_eq!(number::titled("mau"), "Mau");
    assert_eq!(number::titled(""), "");
}
