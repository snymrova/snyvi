use super::*;
use crate::record::tests::DESKS;
use crate::record::{SCHEMA_1_71, SCHEMA_1_72, SCHEMA_1_73, SCHEMA_1_75, SCHEMA_1_76};
use crate::store::tempdir::Dir;

/// A database as 1.76 left it, with no organization yet.
fn db_1_76() -> Connection {
    let conn = Connection::open_in_memory().unwrap();
    conn.execute_batch(DESKS).unwrap();
    for s in [
        SCHEMA_1_71,
        SCHEMA_1_72,
        SCHEMA_1_73,
        SCHEMA_1_75,
        SCHEMA_1_76,
    ] {
        conn.execute_batch(s).unwrap();
    }
    conn
}

fn desk(conn: &Connection, id: i64, name: &str, closed: i64) {
    conn.execute(
        "INSERT INTO desks (id, name, root, created_at, closed_at) VALUES (?1, ?2, ?3, 10, ?4)",
        params![id, name, format!("/p/{name}"), closed],
    )
    .unwrap();
}

fn refused<T: std::fmt::Debug>(r: Result<T>) -> String {
    let e = r.unwrap_err();
    e.downcast_ref::<Refused>()
        .unwrap_or_else(|| panic!("not a refusal: {e}"))
        .0
        .clone()
}

fn place_of(conn: &Connection, desk: i64) -> i64 {
    id_of(conn, desk).unwrap()
}

/// Migration 48 on a 1.76 database: an organization that was opened, one
/// that only holds a record, one that was taken out of view, a plain desk
/// and a closed one.
#[test]
fn a_1_76_database_is_carried_into_organizations() {
    let c = db_1_76();
    desk(&c, 1, "OMD", 0);
    desk(&c, 2, "left", 0);
    desk(&c, 3, "records", 0);
    desk(&c, 4, "plain", 0);
    desk(&c, 5, "closed", 99);
    c.execute_batch(
        "INSERT INTO org_state (desk_id, opened_at) VALUES (1, 50);
         INSERT INTO org_state (desk_id, opened_at, left_at) VALUES (2, 60, 70);
         INSERT INTO org_records (desk_id, key, kind, title, updated_at) VALUES (3, 'about', 'about', 'About', 80);
         INSERT INTO org_proposals (desk_id, key, kind, title, body, why, created_at) VALUES (1, 'people/a', 'person', 'A', '', 'w', 90);",
    )
    .unwrap();
    c.execute_batch(SCHEMA_1_77).unwrap();
    let data = Path::new("/data");

    // The opened one and the one with a record are organizations with their
    // desk's id, their files where they were, their desk in them.
    let omd = get(&c, data, 1).unwrap().unwrap();
    assert_eq!(
        (omd.name.as_str(), omd.root.as_str()),
        ("OMD", "/p/OMD/org")
    );
    assert!(!omd.personal && !omd.own_folder);
    assert_eq!(place_of(&c, 1), 1);
    assert_eq!(place_of(&c, 3), 3);
    // Its rows are still its own, under the new column's name.
    assert_eq!(waiting(&c, 1).unwrap(), 1);

    // The one taken out of view is kept, removed, and its desk is in Personal.
    assert!(get(&c, data, 2).unwrap().is_none());
    let kept: i64 = c
        .query_row("SELECT removed_at FROM orgs WHERE id = 2", [], |r| r.get(0))
        .unwrap();
    assert_eq!(kept, 70);

    // Personal is past every desk's id and holds the rest, the closed desk too.
    let p = personal(&c, 0).unwrap();
    assert_eq!(p, 6);
    assert_eq!(
        (place_of(&c, 2), place_of(&c, 4), place_of(&c, 5)),
        (p, p, p)
    );
    let personal = get(&c, data, p).unwrap().unwrap();
    assert!(personal.personal && personal.own_folder);
    assert_eq!(Path::new(&personal.root), data.join("orgs").join("6"));

    // Named organizations first, the oldest before the newer (the desk with
    // only a record took its desk's date, 10; OMD was opened at 50), and
    // Personal last.
    let names: Vec<String> = list(&c, data, 100)
        .unwrap()
        .into_iter()
        .map(|l| l.org.name)
        .collect();
    assert_eq!(names, ["records", "OMD", "Personal"]);
}

/// A new install has no desks, so the migration makes nothing; the first
/// desk that asks is put in a Personal made on the spot.
#[test]
fn with_no_desks_nothing_is_made_and_a_desk_lands_in_personal() {
    let c = db_1_76();
    c.execute_batch(SCHEMA_1_77).unwrap();
    let data = Path::new("/data");
    assert!(list(&c, data, 100).unwrap().is_empty());
    desk(&c, 1, "first", 0);
    let o = of(&c, data, 1, 100).unwrap();
    assert!(o.personal);
    assert_eq!(o.name, PERSONAL);
    assert_eq!(
        of(&c, data, 1, 200).unwrap().id,
        o.id,
        "asked twice, one Personal"
    );
    assert!(
        !live(&c, o.id).unwrap(),
        "Personal hands its agents nothing"
    );

    // A desk made later, that no route has asked about yet, is listed in
    // Personal all the same, not in no organization.
    desk(&c, 2, "later", 0);
    let listed = list(&c, data, 300).unwrap();
    assert_eq!(listed.len(), 1);
    assert_eq!(listed[0].desks, [1, 2]);
}

#[test]
fn an_organization_is_made_named_moved_into_and_removed() {
    let c = db_1_76();
    c.execute_batch(SCHEMA_1_77).unwrap();
    let data = Path::new("/data");
    desk(&c, 1, "everything.dog", 0);
    desk(&c, 2, "snyvi", 0);
    let dog = make(&c, "  OhMyDog  ", 100).unwrap();
    assert_eq!(get(&c, data, dog).unwrap().unwrap().name, "OhMyDog");
    assert!(live(&c, dog).unwrap());
    assert!(refused(make(&c, "ohmydog", 101)).contains("already"));
    // No name is Personal, and there is one of it.
    let p = make(&c, "", 102).unwrap();
    assert_eq!(make(&c, "personal", 103).unwrap(), p);

    assert!(place(&c, 1, dog, 110).unwrap());
    assert!(!place(&c, 1, dog, 111).unwrap(), "already there");
    assert_eq!(of(&c, data, 1, 112).unwrap().id, dog);
    assert_eq!(desks(&c, dog).unwrap(), [1]);

    // A desk is in exactly one: moved, it has left the other.
    assert!(place(&c, 1, p, 120).unwrap());
    assert!(desks(&c, dog).unwrap().is_empty());
    assert!(place(&c, 1, dog, 121).unwrap());

    // Only an empty one goes, and never Personal. A closed desk still counts.
    assert!(refused(remove(&c, dog, 130)).contains("1 desk,"));
    c.execute("UPDATE desks SET closed_at = 125 WHERE id = 1", [])
        .unwrap();
    assert!(refused(remove(&c, dog, 131)).contains("1 desk,"));
    assert!(refused(remove(&c, p, 132)).contains("Personal stays"));
    place(&c, 1, p, 133).unwrap();
    remove(&c, dog, 134).unwrap();
    assert!(get(&c, data, dog).unwrap().is_none());
    // Its name is free again, and a desk whose organization went is in Personal.
    c.execute(
        "UPDATE org_desks SET org_id = ?1 WHERE desk_id = 2",
        params![dog],
    )
    .unwrap();
    assert_eq!(of(&c, data, 2, 140).unwrap().id, p);
    make(&c, "OhMyDog", 141).unwrap();

    // Naming Personal makes it an organization like any other.
    rename(&c, p, "mRova").unwrap();
    assert!(live(&c, p).unwrap());
    assert!(refused(rename(&c, p, " ")).contains("needs a name"));
}

#[test]
fn a_folder_in_a_repository_is_refused_until_said_and_then_excluded() {
    let c = db_1_76();
    c.execute_batch(SCHEMA_1_77).unwrap();
    let d = Dir::new("snyvi-org-exclude");
    std::fs::create_dir_all(d.path.join(".git")).unwrap();
    let inside = d.path.join("org");
    let root = inside.to_string_lossy().into_owned();
    let id = make(&c, "OhMyDog", 1).unwrap();

    assert!(refused(set_root(&c, id, "people", false)).contains("whole path"));
    assert!(refused(set_root(&c, id, &root, false)).contains("git repository"));
    set_root(&c, id, &root, true).unwrap();
    let org = get(&c, Path::new("/data"), id).unwrap().unwrap();
    assert_eq!(org.root, root);
    assert!(!org.own_folder);

    let file = d.path.join(".git/info/exclude");
    let text = std::fs::read_to_string(&file).unwrap();
    assert!(text.lines().any(|l| l == "/org/"), "{text}");
    // Said again, the line is not written twice.
    exclude_all(&c).unwrap();
    assert_eq!(std::fs::read_to_string(&file).unwrap(), text);

    // Back to the default folder, and outside a repository nothing is written.
    set_root(&c, id, "", false).unwrap();
    assert!(get(&c, Path::new("/data"), id).unwrap().unwrap().own_folder);
    let plain = Dir::new("snyvi-org-plain");
    exclude(&plain.path.join("org")).unwrap();
    assert!(!plain.path.join(".git").exists());
}

/// A desk's panels start with its organization's keys beside its own: the
/// desk's wins on a name, the organization's wins over an every-desk one,
/// and a desk of another organization gets none of them.
#[test]
fn an_organizations_keys_reach_its_desks_and_a_desks_own_wins() {
    let c = db_1_76();
    c.execute_batch(
        "CREATE TABLE desk_keys (desk_id INTEGER NOT NULL, name TEXT NOT NULL, provider TEXT NOT NULL DEFAULT '', created_at INTEGER NOT NULL DEFAULT 0, used_at INTEGER NOT NULL DEFAULT 0, PRIMARY KEY(desk_id, name));",
    )
    .unwrap();
    desk(&c, 1, "site", 0);
    desk(&c, 2, "other", 0);
    c.execute_batch(SCHEMA_1_77).unwrap();
    let org = make(&c, "OMD", 10).unwrap();
    assert!(place(&c, 1, org, 11).unwrap());
    let key = |owner: i64, name: &str| DeskKey {
        desk_id: owner,
        name: name.into(),
        provider: String::new(),
        created_at: 0,
        used_at: 0,
    };
    for name in ["MAIL_KEY", "SHARED", "EVERY"] {
        c.execute(
            "INSERT INTO desk_keys (desk_id, name) VALUES (?1, ?2)",
            params![key_owner(org), name],
        )
        .unwrap();
    }
    assert_eq!(key_names(&c, org).unwrap(), ["EVERY", "MAIL_KEY", "SHARED"]);
    let own = vec![key(1, "SHARED"), key(crate::desk::EVERY_DESK, "EVERY")];
    let got: Vec<(String, i64)> = keys_for(&c, 1, own)
        .unwrap()
        .into_iter()
        .map(|k| (k.name, k.desk_id))
        .collect();
    assert_eq!(
        got,
        [
            ("EVERY".to_string(), key_owner(org)),
            ("MAIL_KEY".to_string(), key_owner(org)),
            ("SHARED".to_string(), 1),
        ]
    );
    // Desk 2 is in Personal, which has no keys.
    assert!(keys_for(&c, 2, Vec::new()).unwrap().is_empty());
}

/// What an agent files is tagged with the desk its panel is on, once, and
/// the reader's own lines are left alone.
#[test]
fn what_a_panel_files_is_tagged_with_its_desk() {
    let c = db_1_76();
    desk(&c, 1, "site", 0);
    desk(&c, 2, "app", 0);
    c.execute_batch(SCHEMA_1_77).unwrap();
    let org = make(&c, "OMD", 10).unwrap();
    place(&c, 1, org, 11).unwrap();
    place(&c, 2, org, 11).unwrap();
    c.execute(
        "INSERT INTO org_proposals (org_id, key, kind, title, body, why, pane, created_at) VALUES (?1, 'people/a', 'person', 'A', '', 'w', 'p1', 20)",
        params![org],
    )
    .unwrap();
    let id = c.last_insert_rowid();
    tag(&c, org, "p1", 2, 20).unwrap();
    assert_eq!(tags(&c, org).unwrap(), [("p", id, 2)]);
    // A later call from the panel, moved to another desk, does not retag it.
    tag(&c, org, "p1", 1, 30).unwrap();
    assert_eq!(tags(&c, org).unwrap(), [("p", id, 2)]);
}
