//! 2.4: a kind of the business's own, its stages, a batch, and what a
//! routine needs (`record::kind`, `record::batch`, `record::routine`).

use super::access::Level;
use super::batch::{self, Incoming, RowIn, Say};
use super::fields::{self, Setter};
use super::kind;
use super::propose::{self, Asker, Outcome};
use super::routine::{self, Mine};
use super::tests::desk;
use super::*;

const T: i64 = 20_000 * 86_400 + 12 * 3600;

const ORDERS: &str = "What a customer asked us to bake.\n\n- Customer: link, decided\n- What: text, decided\n- For when: date, decided\n- Price: money, decided\n- Paid: choice, observed\n\n## Stages\n- Quoted\n- Confirmed: you\n- Baked\n- Delivered\n";

fn refused<T: std::fmt::Debug>(r: Result<T>) -> String {
    let e = r.unwrap_err();
    e.downcast_ref::<Refused>()
        .unwrap_or_else(|| panic!("not a refusal: {e:#}"))
        .0
        .clone()
}

fn ask<'a>(why: &'a str) -> Asker<'a> {
    Asker {
        why,
        by: "claude-code",
        pane: "p1",
        ..Default::default()
    }
}

fn orders() -> Draft {
    Draft {
        kind: "collection".into(),
        slug: "orders".into(),
        title: "Orders".into(),
        body: ORDERS.into(),
        ..Default::default()
    }
}

fn order(title: &str, state: &str) -> Draft {
    Draft {
        kind: "orders".into(),
        title: title.into(),
        state: state.into(),
        body: String::new(),
        facts: Some(vec![("Price".into(), "1200".into())]),
        ..Default::default()
    }
}

#[test]
fn a_kinds_file_says_its_fields_and_its_stages() {
    let f = fields::parse(ORDERS);
    assert_eq!(
        f.len(),
        5,
        "a stage is no field: the fields end at the heading"
    );
    assert_eq!(
        (f[4].name.as_str(), f[4].fill),
        ("Paid", fields::Fill::Observed)
    );
    let st = kind::stages(ORDERS);
    assert_eq!(
        st.iter()
            .map(|s| (s.name.as_str(), s.yours))
            .collect::<Vec<_>>(),
        [
            ("Quoted", false),
            ("Confirmed", true),
            ("Baked", false),
            ("Delivered", false)
        ]
    );
    assert!(kind::stages("- Plan: text, decided\n").is_empty());
}

#[test]
fn a_kind_always_waits_and_is_a_kind_after_the_yes() {
    let (_d, root, c) = desk("kind-define");
    access::set(&c, 1, "knowledge", Level::Do, T).unwrap();
    // At Do, and still it waits: its stages say what waits from then on.
    let Outcome::Waiting(id) = propose::propose(
        &c,
        &root,
        1,
        &orders(),
        &ask("you keep orders in a sheet"),
        T,
    )
    .unwrap() else {
        panic!("a kind was written without a yes");
    };
    // Its records cannot come before it.
    assert!(refused(propose::propose(
        &c,
        &root,
        1,
        &order("Box of six", ""),
        &ask("an order"),
        T
    ))
    .contains("no kind"));
    propose::answer(&c, &root, 1, id, true, "", T + 1).unwrap();
    assert!(parse_key("orders/box-of-six").is_some());
    let all = kind::all(&c, &root, 1).unwrap();
    assert_eq!(
        (all.len(), all[0].name.as_str(), all[0].stages.len()),
        (1, "orders", 4)
    );
    assert_eq!(all[0].about, "What a customer asked us to bake.");
    // A name snyvi uses is none of the reader's.
    let people = Draft {
        slug: "people".into(),
        ..orders()
    };
    assert!(
        refused(propose::propose(&c, &root, 1, &people, &ask("x"), T + 2))
            .contains("cannot name a kind")
    );
    assert!(brief(&c, &root, 1, "Kaya Bakes", T + 3)
        .unwrap()
        .contains("orders · 0 · stages Quoted → Confirmed (the user's)"));
}

#[test]
fn another_organization_has_not_the_kind() {
    let (_d, root, c) = desk("kind-here");
    let (_e, other, _) = desk("kind-there");
    write(&c, &root, 1, &orders(), "you", T).unwrap();
    write(&c, &root, 1, &order("Box of six", "Quoted"), "you", T).unwrap();
    assert!(refused(write(
        &c,
        &other,
        2,
        &order("Box of six", "Quoted"),
        "you",
        T
    ))
    .contains("has no kind"));
}

#[test]
fn a_stage_of_the_readers_holds_an_agent_at_any_level() {
    let (_d, root, c) = desk("kind-gate");
    write(&c, &root, 1, &orders(), "you", T).unwrap();
    access::set(&c, 1, kind::FEATURE, Level::Do, T).unwrap();
    // New, no stage named: the first.
    let Outcome::Written(r) = propose::propose(
        &c,
        &root,
        1,
        &order("Box of six", ""),
        &ask("Meera asked"),
        T,
    )
    .unwrap() else {
        panic!("at Do a record in an agent's stage is written");
    };
    assert_eq!(
        (r.key.as_str(), r.state.as_str()),
        ("orders/box-of-six", "Quoted")
    );
    assert!(refused(propose::propose(
        &c,
        &root,
        1,
        &order("Box of six", "Shipped"),
        &ask("x"),
        T + 1
    ))
    .contains("its stages are Quoted, Confirmed, Baked, Delivered"));
    // Into Confirmed: the reader's, whatever the table says.
    assert!(matches!(
        propose::propose(
            &c,
            &root,
            1,
            &order("Box of six", "confirmed"),
            &ask("she said yes"),
            T + 2
        )
        .unwrap(),
        Outcome::Waiting(_)
    ));
    let set = |stage: &str, at: i64| {
        let from = Setter {
            source: "conversations/meera-1",
            why: "",
            by: "claude-code",
            pane: "p1",
        };
        fields::set(
            &c,
            &root,
            1,
            "orders/box-of-six",
            ("Stage", stage),
            &from,
            at,
        )
    };
    assert!(matches!(
        set("Confirmed", T + 3).unwrap(),
        fields::Set::Waiting(_)
    ));
    // The reader moves it; from there Baked is the agent's own.
    write(
        &c,
        &root,
        1,
        &order("Box of six", "Confirmed"),
        "you",
        T + 4,
    )
    .unwrap();
    let fields::Set::Written(r) = set("baked", T + 5).unwrap() else {
        panic!("a stage of the agent's is written");
    };
    assert_eq!(r.state, "Baked");
    assert!(refused(set("Baked", T + 6)).contains("already at Baked"));
}

fn sheet(n: usize) -> Incoming {
    let mut rows = vec![RowIn {
        kind: "collection".into(),
        slug: "orders".into(),
        title: "Orders".into(),
        body: ORDERS.into(),
        ..Default::default()
    }];
    for i in 0..n {
        rows.push(RowIn {
            row: (i + 2).to_string(),
            title: format!("Order {}", i + 1),
            facts: Some(vec![
                ("Price".into(), format!("{}", 500 + i)),
                ("Colour".into(), "red".into()),
            ]),
            ..Default::default()
        });
    }
    rows.push(RowIn {
        row: (n + 2).to_string(),
        title: "Cake for ?".into(),
        unreadable: "no date and two prices".into(),
        ..Default::default()
    });
    Incoming {
        kind: "orders".into(),
        source: "orders-2026.csv".into(),
        matched: "Total → Price\nName → title".into(),
        rows,
    }
}

#[test]
fn a_batch_is_ten_then_the_rest_then_one_undo() {
    let (_d, root, c) = desk("kind-batch");
    access::set(&c, 1, kind::FEATURE, Level::Do, T).unwrap();
    let id = batch::propose(
        &c,
        &root,
        1,
        &sheet(13),
        &ask("your orders so far this year"),
        T,
    )
    .unwrap();
    assert!(
        list(&c, 1).unwrap().is_empty(),
        "a batch waits at any level"
    );
    let w = &batch::waiting(&c, 1).unwrap()[0];
    assert_eq!(w.title, "13 orders from orders-2026.csv");
    assert_eq!(
        (
            w.total,
            w.unreadable,
            w.makes.len(),
            w.sample.len(),
            w.sampled
        ),
        (15, 1, 1, 10, false)
    );
    assert_eq!(w.sample[0].state, "Quoted");

    let said = batch::answer(&c, &root, 1, id, Say::Sample, "", T + 1)
        .unwrap()
        .unwrap();
    assert_eq!(said, "11 of 14 written as a sample");
    let of = |c: &Connection| {
        list(c, 1)
            .unwrap()
            .into_iter()
            .filter(|r| r.kind == "orders")
            .count()
    };
    assert_eq!(of(&c), 10);
    // Where a field came from: the file and the row.
    let r = read(&c, &root, 1, "orders/order-1").unwrap().unwrap();
    let price = fields::shown(&c, &root, 1, &r.record, T + 1)
        .unwrap()
        .into_iter()
        .find(|f| f.name == "Price")
        .unwrap();
    assert_eq!(
        (price.value.as_str(), price.source.as_str(), price.guess),
        ("500", "orders-2026.csv row 2", false)
    );

    let said = batch::answer(&c, &root, 1, id, Say::Rest, "", T + 2)
        .unwrap()
        .unwrap();
    assert_eq!(said, "14 written · 1 could not be read and are asked");
    assert_eq!(of(&c), 13);
    assert!(batch::waiting(&c, 1).unwrap().is_empty());
    let gaps = gap::open(&c, 1).unwrap();
    assert_eq!(gaps.len(), 1);
    assert!(gaps[0]
        .question
        .starts_with("Row 15 of orders-2026.csv could not be read: no date and two prices"));
    assert!(brief(&c, &root, 1, "Kaya Bakes", T + 3)
        .unwrap()
        .contains(&format!(
            "batch #{id} 13 orders from orders-2026.csv · yes · 14 written"
        )));

    // One line, one Undo; a record changed since stays.
    let lines: Vec<_> = log::recent(&c, 1, 50)
        .unwrap()
        .into_iter()
        .filter(|l| l.act == "batch")
        .collect();
    assert_eq!(lines.len(), 1);
    assert!(lines[0].can_undo);
    write(&c, &root, 1, &order("Order 3", "Baked"), "you", T + 4).unwrap();
    let done = undo::undo(&c, &root, 1, lines[0].id, T + 5)
        .unwrap()
        .unwrap();
    // The order changed by hand stays, and so its kind does.
    assert_eq!(done, "12 records are taken back, and kept; 2 changed since, or still in use, and stay as they are");
    assert!(kind::all(&c, &root, 1).unwrap().len() == 1);
    assert_eq!(of(&c), 1);
}

#[test]
fn a_batch_names_the_row_that_does_not_fit() {
    let (_d, root, c) = desk("kind-batch-no");
    let mut s = sheet(2);
    s.rows[1].state = "Shipped".into();
    assert!(refused(batch::propose(&c, &root, 1, &s, &ask("x"), T))
        .contains("row 2: \"Shipped\" is no stage of orders"));
    let mut s = sheet(2);
    s.rows.remove(0);
    assert!(refused(batch::propose(&c, &root, 1, &s, &ask("x"), T)).contains("no kind \"orders\""));
    assert!(refused(batch::propose(&c, &root, 1, &sheet(1), &ask(""), T)).contains("needs `why`"));
    // A no before any yes writes nothing.
    let id = batch::propose(&c, &root, 1, &sheet(1), &ask("x"), T).unwrap();
    assert_eq!(
        batch::answer(&c, &root, 1, id, Say::No, "wrong file", T + 1)
            .unwrap()
            .unwrap(),
        "Nothing of it was written."
    );
    assert!(list(&c, 1).unwrap().is_empty());
}

#[test]
fn a_routine_is_held_by_what_it_needs_and_by_a_guess() {
    let (_d, root, c) = desk("kind-needs");
    write(&c, &root, 1, &orders(), "you", T).unwrap();
    let job = |body: &str, needs: &str| Draft {
        kind: "routine".into(),
        slug: "take-an-order".into(),
        title: "Take an order".into(),
        state: routine::OFF.into(),
        body: body.into(),
        facts: Some(vec![
            ("When".into(), "on message".into()),
            ("Needs".into(), needs.into()),
        ]),
    };
    let steps = "1. Find the customer in People (lookup)\n2. Over 5000 [guess] goes to the owner (rule)\n3. Send the quote (your yes)\n";
    let w = write(
        &c,
        &root,
        1,
        &job(steps, "orders: Price, Colour; people; stock"),
        "you",
        T,
    )
    .unwrap();
    assert_eq!(
        routine::missing(&c, &root, 1, &w.record.facts).unwrap(),
        ["a field \"Colour\" on orders", "a kind \"stock\""]
    );
    let key = "routines/take-an-order";
    assert!(refused(routine::mine(&c, &root, 1, key, &Mine::On, T + 1)).contains("still a guess"));
    write(
        &c,
        &root,
        1,
        &job(&steps.replace(" [guess]", ""), "orders: Price, Colour"),
        "you",
        T + 2,
    )
    .unwrap();
    assert!(refused(routine::mine(&c, &root, 1, key, &Mine::On, T + 3))
        .contains("it needs a field \"Colour\" on orders"));
    write(
        &c,
        &root,
        1,
        &job(
            &steps.replace(" [guess]", ""),
            "orders: Price, Stage; people",
        ),
        "you",
        T + 4,
    )
    .unwrap();
    assert_eq!(
        routine::mine(&c, &root, 1, key, &Mine::On, T + 5)
            .unwrap()
            .state,
        routine::ON
    );
}
