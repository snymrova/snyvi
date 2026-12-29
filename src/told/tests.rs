use super::*;

/// The threads shipped before 1.48 are stamped by the migration: no card.
#[test]
fn old_threads_stay_quiet() {
    let conn = Connection::open_in_memory().unwrap();
    conn.execute_batch(crate::desk::SCHEMA).unwrap();
    conn.execute_batch(crate::store::COLUMNS_1_58).unwrap();
    conn.execute_batch(crate::thread::SCHEMA).unwrap();
    conn.execute(
        "INSERT INTO desks(id, name, root, created_at) VALUES(1, 'w', '/w', 0)",
        [],
    )
    .unwrap();
    conn.execute(
        "INSERT INTO threads(desk_id, name, stage, merged_at, created_at, moved_at) VALUES(1, 'old', 'shipped', 5, 1, 1)",
        [],
    )
    .unwrap();
    conn.execute_batch(COLUMNS_1_48).unwrap();
    let asked: i64 = conn
        .query_row("SELECT ask_told_at FROM threads", [], |r| r.get(0))
        .unwrap();
    assert_eq!(asked, 1);
}

#[test]
fn a_lines_kind_is_read_from_its_own_words() {
    // The three shapes snyvi's own card wrote, until 2.6.
    for (t, kind) in [
        ("post murmur 0.4 (X · HN · the blog)", "post"),
        ("write the release note for murmur 0.4", "release note"),
        ("tell Trapti murmur 0.4 is out", "friend"),
    ] {
        assert_eq!(kind_of(t), Some(kind), "{t}");
    }
    // A channel by its name, as a whole word.
    for t in [
        "Show HN for 0.4, tue 15:00",
        "post on Hacker News",
        "r/rust thread",
        "answer the Reddit comments",
        "Product Hunt listing",
    ] {
        assert_eq!(kind_of(t), Some("post"), "{t}");
    }
    // "post" alone, or a word that only starts like one, is not a post.
    for t in [
        "post office hours",
        "postgres backup",
        "repost the logo",
        "the hnsw index",
        "write the tests",
    ] {
        assert_eq!(kind_of(t), None, "{t}");
    }
}

#[test]
fn a_desks_health_is_counted_from_its_threads() {
    let conn = Connection::open_in_memory().unwrap();
    conn.execute_batch(crate::desk::SCHEMA).unwrap();
    conn.execute_batch(crate::store::COLUMNS_1_58).unwrap();
    conn.execute_batch(crate::thread::SCHEMA).unwrap();
    conn.execute(
        "INSERT INTO desks(id, name, root, created_at) VALUES(1, 'w', '/w', 0)",
        [],
    )
    .unwrap();
    // Three merged, and one open.
    for (name, merged) in [("a", 1_000), ("b", 2_000), ("c", 3_000), ("d", 0)] {
        conn.execute(
            "INSERT INTO threads(desk_id, name, stage, merged_at, created_at, moved_at) VALUES(1, ?1, 'shipped', ?2, 1, 1)",
            params![name, merged],
        )
        .unwrap();
    }
    let h = health(&conn, 1).unwrap();
    assert_eq!(h.shipped, 3);
    assert_eq!(
        h.last.iter().map(|t| t.name.as_str()).collect::<Vec<_>>(),
        ["c", "b", "a"]
    );
    assert_eq!(health(&conn, 2).unwrap(), Health::default());
}
