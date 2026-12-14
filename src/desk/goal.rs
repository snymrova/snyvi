//! A desk's goal, one line in the reader's words, and the guard that keeps a
//! note one panel's. Both outlived the line (1.67, gone in 1.79): its queue,
//! claims, Start next and `next_work` went; Welcome and "Another project…"
//! still write the goal, Home's pick-up card shows it (`api_desk`), and a
//! second agent still may not take a note another open panel is working.
//! The goal's column is `store::COLUMNS_1_67`; the queue's stay unread.

use super::*;

/// A goal is one line.
pub const GOAL_CHARS: usize = 120;

/// The reader's goal for the desk, as one line with nothing a row would trip
/// on; an empty line clears it. False when there is no such desk.
pub fn set_goal(conn: &Connection, desk_id: i64, text: &str) -> Result<bool> {
    let s: String = text
        .chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .filter(|c| !is_bidi(*c))
        .collect();
    let line: String = s
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .chars()
        .take(GOAL_CHARS)
        .collect();
    Ok(conn.execute(
        "UPDATE desks SET goal = ?2 WHERE id = ?1",
        params![desk_id, line],
    )? > 0)
}

/// The panel working on note `id`, when it is still open and is not `pane`:
/// why a second agent may not mark it working.
pub fn held_by_other(
    conn: &Connection,
    desk_id: i64,
    id: i64,
    pane: &str,
) -> Result<Option<String>> {
    let holder: Option<String> = conn
        .query_row(
            "SELECT n.stage_pane FROM desk_notes n
             WHERE n.desk_id = ?1 AND n.id = ?2 AND n.removed_at = 0 AND n.done_at = 0
               AND n.stage = 'working' AND n.stage_pane != ''
               AND EXISTS(SELECT 1 FROM panes p WHERE p.id = n.stage_pane)",
            params![desk_id, id],
            |r| r.get(0),
        )
        .optional()?;
    Ok(holder.filter(|h| h != pane))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_goal_is_one_line_and_a_working_note_is_its_panels() {
        let mut conn = crate::desk::tests::db();
        conn.execute_batch(crate::store::COLUMNS_1_67).unwrap();
        let d = create(&conn, "/tmp/goal", None, 1).unwrap();
        assert!(set_goal(&conn, d.id, "  Home is\nthe floor  ").unwrap());
        let goal: String = conn
            .query_row("SELECT goal FROM desks WHERE id = ?1", [d.id], |r| r.get(0))
            .unwrap();
        assert_eq!(goal, "Home is the floor");
        assert!(!set_goal(&conn, d.id + 99, "no such desk").unwrap());

        let note = add_note(&mut conn, d.id, "a piece", 10)
            .unwrap()
            .unwrap()
            .id;
        let pane = |conn: &mut Connection| match open_pane(
            conn,
            d.id,
            "/tmp/goal",
            "",
            false,
            (0, false),
            5,
        )
        .unwrap()
        {
            Opened::Pane(p) => p.id,
            _ => panic!("the desk has room"),
        };
        let (a, b) = (pane(&mut conn), pane(&mut conn));
        assert_eq!(
            held_by_other(&conn, d.id, note, &b).unwrap(),
            None,
            "nobody yet"
        );
        let mark = Mark {
            stage: "working".into(),
            pane: a.clone(),
            ..Mark::default()
        };
        assert!(mark_note(&conn, d.id, note, &mark, 20).unwrap());
        assert_eq!(
            held_by_other(&conn, d.id, note, &b).unwrap(),
            Some(a.clone())
        );
        assert_eq!(held_by_other(&conn, d.id, note, &a).unwrap(), None);
        // A panel closed frees its note with no sweep.
        conn.execute("DELETE FROM panes WHERE id = ?1", params![a])
            .unwrap();
        assert_eq!(held_by_other(&conn, d.id, note, &b).unwrap(), None);
    }
}
