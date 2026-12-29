use super::*;

fn db() -> Connection {
    let conn = Connection::open_in_memory().unwrap();
    conn.execute_batch(crate::routine::SCHEMA).unwrap();
    conn.execute_batch(crate::routine::DRAFT_COLUMNS_1_53)
        .unwrap();
    conn.execute_batch(crate::desk::SCHEMA).unwrap();
    conn.execute_batch(crate::store::COLUMNS_1_58).unwrap();
    conn.execute_batch(crate::desk::POS_COLUMN).unwrap();
    conn.execute_batch(crate::desk::SENT_BY_COLUMN).unwrap();
    conn.execute_batch(crate::desk::LOOP_COLUMNS_1_37).unwrap();
    conn.execute_batch(crate::thread::THREAD_COLUMN).unwrap();
    conn.execute_batch(crate::links::COLUMN_1_43).unwrap();
    conn.execute_batch(crate::accounts::SCHEMA).unwrap();
    for c in crate::accounts::COLUMNS_1_30 {
        conn.execute_batch(c).unwrap();
    }
    conn.execute_batch(crate::thread::SCHEMA).unwrap();
    conn.execute_batch(crate::thread::TAKEN_COLUMN).unwrap();
    conn.execute_batch(crate::thread::PR_STATE_1_43).unwrap();
    conn.execute_batch(crate::thread::CMD_COLUMN).unwrap();
    conn.execute_batch(crate::thread::GROUP_COLUMN).unwrap();
    conn.execute_batch(crate::thread::AWAY_COLUMN_1_44).unwrap();
    conn.execute_batch(crate::thread::REMOVED_BY_1_53).unwrap();
    conn.execute_batch(crate::thread::ASKED_COLUMN_1_64)
        .unwrap();
    conn.execute_batch(crate::onyou::TURN_COLUMN_1_54).unwrap();
    for c in crate::thread::ON_YOU_1_36 {
        conn.execute_batch(c).unwrap();
    }
    for c in crate::peer::COLUMNS_1_23
        .iter()
        .filter(|c| c.starts_with("ALTER TABLE desk_notes"))
    {
        conn.execute_batch(c).unwrap();
    }
    conn.execute_batch(crate::due::COLUMNS_1_47).unwrap();
    conn.execute_batch(crate::onyou::NOTE_COLUMN_1_54).unwrap();
    conn.execute_batch(crate::due::TURN_COLUMN_1_47).unwrap();
    conn.execute_batch(crate::waiting::COLUMNS_1_47).unwrap();
    conn.execute_batch(crate::onyou::DESK_COLUMNS_1_54).unwrap();
    conn.execute_batch(crate::told::COLUMNS_1_48).unwrap();
    conn.execute_batch(COLUMNS_1_48).unwrap();
    conn.execute_batch(crate::onyou::HOME_COLUMNS_1_54).unwrap();
    // A plan's title is read from the documents (`waiting::rows`).
    conn.execute_batch("CREATE TABLE docs (id TEXT PRIMARY KEY, title TEXT NOT NULL)")
        .unwrap();
    crate::desk::groups::for_tests(&conn);
    conn
}

#[test]
fn two_reopens_in_a_week_suggest_a_rule_once() {
    let mut conn = db();
    let d = crate::desk::create(&conn, "/w", None, 0).unwrap().id;
    let a = crate::desk::add_note(&mut conn, d, "the tray", 0)
        .unwrap()
        .unwrap()
        .id;
    let b = crate::desk::add_note(&mut conn, d, "the corner", 0)
        .unwrap()
        .unwrap()
        .id;
    let now = 30 * 86_400;
    crate::desk::check_note(&conn, d, a, false, "broken in the dark theme", now).unwrap();
    assert_eq!(
        reopen_rule(&mut conn, d, now).unwrap(),
        None,
        "one is not a pattern"
    );
    crate::desk::check_note(&conn, d, b, false, "the dark theme again", now + 60).unwrap();
    let id = reopen_rule(&mut conn, d, now + 60)
        .unwrap()
        .expect("a rule");
    let n = crate::desk::notes(&conn, d)
        .unwrap()
        .into_iter()
        .find(|n| n.id == id)
        .unwrap();
    assert_eq!(n.suggested_by, "snyvi");
    assert!(
        n.text.starts_with("Before ticking: check dark"),
        "{}",
        n.text
    );
    assert_eq!(
        reopen_rule(&mut conn, d, now + 120).unwrap(),
        None,
        "once a week"
    );
}
