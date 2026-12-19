use super::*;
use crate::store::tempdir::Dir;
use crate::store::Store;

fn store(name: &str) -> (Store, Dir) {
    let dir = Dir::new(name);
    let paths = crate::config::Paths {
        data_dir: dir.path.clone(),
        config_dir: dir.path.clone(),
        docs_dir: dir.path.join("docs"),
        db_path: dir.path.join("t.db"),
        token_path: dir.path.join("token"),
    };
    (Store::open(&paths).unwrap(), dir)
}

/// A desk in `org`.
fn desk_in(s: &Store, name: &str, org: i64) -> i64 {
    let d = s
        .create_desk(&format!("/tmp/{name}"), Some(name))
        .unwrap()
        .id;
    s.clocked(|c, now| crate::org::place(c, d, org, now))
        .unwrap();
    d
}

fn org(s: &Store, name: &str) -> i64 {
    s.clocked(|c, now| crate::org::make(c, name, now)).unwrap()
}

/// Each name a desk gets, with how it reaches it and the key's label.
fn got(s: &Store, desk: i64) -> Vec<(String, String, String)> {
    s.desk_keys(desk)
        .unwrap()
        .into_iter()
        .map(|k| (k.name, k.reach, k.label))
        .collect()
}

fn names(s: &Store, desk: i64) -> Vec<String> {
    s.desk_keys(desk)
        .unwrap()
        .into_iter()
        .map(|k| k.name)
        .collect()
}

fn put(s: &Store, name: &str, label: &str, orgs: &[i64]) -> Result<i64> {
    s.clocked(|c, now| {
        add(
            c,
            &New {
                name,
                label,
                provider: "",
                every_org: false,
                orgs,
                only: None,
            },
            now,
        )
    })
    .map(|(id, _)| id)
}

fn refused<T: std::fmt::Debug>(r: Result<T>) -> String {
    let e = r.unwrap_err();
    e.downcast_ref::<crate::record::Refused>()
        .unwrap_or_else(|| panic!("not a refusal: {e:#}"))
        .0
        .clone()
}

/// The keys there were come into the vault reaching exactly the desks they
/// reached: a desk's own one its desk only, and first there; an
/// organization's every desk of it; an every-desk one every desk. Each keeps
/// the account its value was kept under, so no value moves.
#[test]
fn the_keys_there_were_keep_their_reach_in_the_vault() {
    let (s, _dir) = store("snyvi-vault-move");
    let a = org(&s, "OMD");
    let personal = s.clocked(|c, now| crate::org::personal(c, now)).unwrap();
    let site = desk_in(&s, "site", a);
    let shop = desk_in(&s, "shop", a);
    let ergo = desk_in(&s, "ergo", personal);
    s.clocked(|c, _| {
        c.execute_batch(&format!(
            "DROP TABLE vault_keys; DROP TABLE vault_grants; DROP TABLE vault_desks;
             INSERT INTO desk_keys (desk_id, name, created_at) VALUES
               (0, 'EVERY', 1), (0, 'MAIL_KEY', 1), (-{a}, 'MAIL_KEY', 2), (-{a}, 'SHARED', 2),
               ({site}, 'SHARED', 3), ({ergo}, 'OWN', 3);"
        ))?;
        c.execute_batch(SCHEMA_1_80)?;
        Ok(())
    })
    .unwrap();
    assert_eq!(
        got(&s, site),
        [
            ("EVERY".into(), "every".into(), "every organization".into()),
            ("MAIL_KEY".into(), "org".into(), "OMD".into()),
            ("SHARED".into(), "desk".into(), "site".into()),
        ]
    );
    assert_eq!(
        got(&s, shop),
        [
            ("EVERY".into(), "every".into(), "every organization".into()),
            ("MAIL_KEY".into(), "org".into(), "OMD".into()),
            ("SHARED".into(), "org".into(), "OMD".into()),
        ]
    );
    assert_eq!(
        got(&s, ergo),
        [
            ("EVERY".into(), "every".into(), "every organization".into()),
            (
                "MAIL_KEY".into(),
                "every".into(),
                "every organization".into()
            ),
            ("OWN".into(), "desk".into(), "ergo".into()),
        ]
    );
    let accounts: Vec<String> = s
        .desk_keys(site)
        .unwrap()
        .into_iter()
        .map(|k| k.account)
        .collect();
    assert_eq!(
        accounts,
        [
            "0/EVERY".to_string(),
            format!("-{a}/MAIL_KEY"),
            format!("{site}/SHARED")
        ]
    );
    // The clash it came with (SHARED on site, twice) is named, not refused.
    let clash = s.clocked(|c, _| clashes(c)).unwrap();
    assert!(
        clash.contains_key(&(site, "SHARED".to_string())),
        "{clash:?}"
    );
}

/// A key granted to an organization reaches every desk of it and none of
/// another's; narrowed, it reaches the desks picked; taken back, none.
#[test]
fn a_grant_reaches_all_an_organizations_desks_until_it_is_narrowed() {
    let (s, _dir) = store("snyvi-vault-grant");
    let omd = org(&s, "OMD");
    let personal = s.clocked(|c, now| crate::org::personal(c, now)).unwrap();
    let app = desk_in(&s, "app", omd);
    let pro = desk_in(&s, "pro", omd);
    let ergo = desk_in(&s, "ergo", personal);
    let k = put(&s, "PRINTROVE_USER", "Printrove", &[omd]).unwrap();
    assert_eq!(names(&s, app), ["PRINTROVE_USER"]);
    assert_eq!(names(&s, pro), ["PRINTROVE_USER"]);
    assert!(names(&s, ergo).is_empty(), "another organization's desk");
    assert_eq!(
        s.clocked(|c, _| names_for_org(c, omd)).unwrap(),
        ["PRINTROVE_USER"]
    );

    s.clocked(|c, now| grant(c, k, omd, Some((false, &[pro])), now))
        .unwrap();
    assert!(names(&s, app).is_empty());
    assert_eq!(got(&s, pro)[0].1, "desk");
    assert!(
        s.clocked(|c, _| names_for_org(c, omd)).unwrap().is_empty(),
        "narrowed, it is not every desk's"
    );
    let why = refused(s.clocked(|c, now| grant(c, k, omd, Some((false, &[ergo])), now)));
    assert!(why.contains("not in that organization"), "{why}");

    s.clocked(|c, now| grant(c, k, omd, None, now)).unwrap();
    assert!(names(&s, pro).is_empty());
}

/// One desk never gets two keys of one name: the grant that would do it is
/// refused, naming the desk and both keys, and kept nothing. Narrowed apart,
/// the two live side by side.
#[test]
fn a_desk_never_gets_two_keys_of_one_name() {
    let (s, _dir) = store("snyvi-vault-clash");
    let personal = s.clocked(|c, now| crate::org::personal(c, now)).unwrap();
    let game = desk_in(&s, "gameexp", personal);
    let snyvi = desk_in(&s, "snyvi", personal);
    let a = put(&s, "OPENROUTER_API_KEY", "OpenRouter, gameexp", &[personal]).unwrap();
    let why = refused(put(
        &s,
        "OPENROUTER_API_KEY",
        "OpenRouter, snyvi",
        &[personal],
    ));
    assert!(
        why.contains("gameexp")
            && why.contains("OPENROUTER_API_KEY")
            && why.contains("OpenRouter, snyvi"),
        "{why}"
    );
    assert_eq!(
        s.clocked(|c, _| all(c, true)).unwrap().len(),
        1,
        "the refused one is not kept"
    );
    s.clocked(|c, now| grant(c, a, personal, Some((false, &[game])), now))
        .unwrap();
    let b = s
        .clocked(|c, now| {
            add(
                c,
                &New {
                    name: "OPENROUTER_API_KEY",
                    label: "OpenRouter, snyvi",
                    provider: "",
                    every_org: false,
                    orgs: &[],
                    only: Some((personal, &[snyvi])),
                },
                now,
            )
        })
        .unwrap()
        .0;
    assert_eq!(s.desk_keys(game).unwrap()[0].id, a);
    assert_eq!(s.desk_keys(snyvi).unwrap()[0].id, b);
    // Widening either again would clash.
    let why = refused(s.clocked(|c, now| grant(c, b, personal, Some((true, &[])), now)));
    assert!(why.contains("gameexp"), "{why}");
}

/// A key for every organization reaches every desk, a new organization's
/// too, until one narrows it; a desk moved to another organization gets that
/// one's keys and leaves the first's behind.
#[test]
fn every_organization_and_a_moved_desk() {
    let (s, _dir) = store("snyvi-vault-every");
    let omd = org(&s, "OMD");
    let personal = s.clocked(|c, now| crate::org::personal(c, now)).unwrap();
    let app = desk_in(&s, "app", omd);
    let ergo = desk_in(&s, "ergo", personal);
    let all_k = put(&s, "SARVAM_KEY", "Sarvam", &[]).unwrap();
    assert!(names(&s, app).is_empty(), "granted nowhere yet");
    s.clocked(|c, _| edit(c, all_k, None, Some(true))).unwrap();
    assert_eq!(names(&s, app), ["SARVAM_KEY"]);
    assert_eq!(names(&s, ergo), ["SARVAM_KEY"]);
    let later = org(&s, "Later Co");
    let new_desk = desk_in(&s, "new", later);
    assert_eq!(names(&s, new_desk), ["SARVAM_KEY"]);
    // Personal narrows it to no desk.
    s.clocked(|c, now| grant(c, all_k, personal, Some((false, &[])), now))
        .unwrap();
    assert!(names(&s, ergo).is_empty());

    put(&s, "TELEGRAM_TOKEN", "Pro bot", &[omd]).unwrap();
    assert_eq!(names(&s, app), ["SARVAM_KEY", "TELEGRAM_TOKEN"]);
    s.clocked(|c, now| crate::org::place(c, app, personal, now))
        .unwrap();
    assert!(
        names(&s, app).is_empty(),
        "Personal's, which narrowed SARVAM away"
    );
}

/// A key out of the vault reaches no desk, and its account comes back for
/// the value to be forgotten; one kept as before the vault is new again.
#[test]
fn a_removed_key_reaches_nothing() {
    let (s, _dir) = store("snyvi-vault-remove");
    let omd = org(&s, "OMD");
    let app = desk_in(&s, "app", omd);
    let k = put(&s, "VIMEO_TOKEN", "", &[omd]).unwrap();
    let account = s.clocked(|c, now| remove(c, k, now)).unwrap();
    assert_eq!(account.as_deref(), Some(format!("vault/{k}").as_str()));
    assert!(names(&s, app).is_empty());
    assert_eq!(s.clocked(|c, now| remove(c, k, now)).unwrap(), None);
    s.add_desk_key(app, "GH_TOKEN", "github").unwrap();
    s.add_desk_key(app, "GH_TOKEN", "github").unwrap();
    assert_eq!(
        got(&s, app),
        [("GH_TOKEN".into(), "desk".into(), "app".into())]
    );
    assert_eq!(s.clocked(|c, _| all(c, false)).unwrap().len(), 1);
}
