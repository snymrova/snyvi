use super::*;

fn db() -> Connection {
    let conn = Connection::open_in_memory().unwrap();
    conn.execute_batch(SCHEMA).unwrap();
    conn
}

fn ids(v: &[&str]) -> Vec<String> {
    v.iter().map(|s| s.to_string()).collect()
}

#[test]
fn the_default_is_todays_order() {
    let l = Layout::default().normalize();
    assert_eq!(l.left, ids(&LEFT));
    assert_eq!(l.right, ids(&RIGHT));
    assert!(l.hidden.is_empty());
}

#[test]
fn normalize_keeps_the_readers_order_and_mends_the_rest() {
    let l = Layout {
        left: ids(&["desks", "nope", "inbox", "inbox"]),
        right: ids(&["notes", "turn", "docs"]),
        hidden: ids(&["desks", "turn", "bogus", "desks"]),
    }
    .normalize();
    // Unknown and repeated ids go.
    assert_eq!(l.left, ids(&["desks", "inbox"]));
    // Your turn left the rail in 1.32: a stored `turn` is dropped wherever
    // it was; notes stays before docs as the reader had it, and the missing
    // ones come back after the section they follow by default (1.68: panels
    // first, points after notes).
    assert_eq!(l.right, ids(&["panels", "notes", "points", "docs"]));
    // A hidden `turn` goes with it.
    assert_eq!(l.hidden, ids(&["desks"]));
}

#[test]
fn a_stored_folders_or_widgets_section_is_dropped() {
    // Folders left the sidebar in 1.56 (#214), the widgets' slots in 1.79.
    // A layout saved before, with them moved or hidden, draws without them
    // and keeps the rest of the reader's order.
    let l = Layout {
        left: ids(&["desks", "folders", "widgets", "inbox"]),
        right: ids(&["widgets", "notes", "panels", "docs", "points"]),
        hidden: ids(&[
            "folders",
            "left:widgets",
            "right:widgets",
            "widgets",
            "inbox",
        ]),
    }
    .normalize();
    assert_eq!(l.left, ids(&["desks", "inbox"]));
    assert_eq!(l.right, ids(&["notes", "panels", "docs", "points"]));
    assert_eq!(l.hidden, ids(&["inbox"]));
}

#[test]
fn a_section_from_a_later_version_lands_in_its_place() {
    // A layout saved before `points` existed, naming `rest`, which went in
    // 1.30 (#109), and `turn`, which left the rail in 1.32: the one arrives
    // in its place, the others are dropped.
    let l = Layout {
        left: ids(&LEFT),
        right: ids(&["turn", "docs", "panels", "rest", "notes"]),
        hidden: vec![],
    }
    .normalize();
    // `points` follows notes by default (1.68), so it lands after the notes,
    // wherever the reader put them.
    assert_eq!(l.right, ids(&["docs", "panels", "notes", "points"]));
}

#[test]
fn layout_round_trips_and_a_bad_row_reads_as_the_default() {
    let c = db();
    assert_eq!(layout(&c).unwrap(), Layout::default());
    let l = Layout {
        left: ids(&["desks", "inbox"]),
        hidden: ids(&["inbox"]),
        ..Layout::default()
    };
    let kept = set_layout(&c, &l, 1).unwrap();
    assert_eq!(layout(&c).unwrap(), kept);
    assert_eq!(kept.left[0], "desks");
    c.execute("UPDATE ui_layout SET json = 'not json'", [])
        .unwrap();
    assert_eq!(layout(&c).unwrap(), Layout::default());
}
