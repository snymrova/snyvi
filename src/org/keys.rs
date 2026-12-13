//! 1.78: integrations are the organization's (plan 2c25de63f7, P6). A key a
//! desk held of its own moves to the organization the desk is in, Personal
//! included, so every desk of it starts with the same ones.
//!
//! The value moves first and is read back; only then does the name move and
//! the desk's copy go. A key the organization already has under that name
//! with another value is left on its desk (where it still wins for that
//! desk, `keys_for`), for the reader to settle. Nothing is dropped, and a
//! keychain that does not answer leaves everything as it was.

use super::*;
use crate::secrets::Secrets;
use crate::store::Store;

/// A desk's own key, and the organization the desk is in.
#[derive(Debug, PartialEq)]
struct Loose {
    desk: i64,
    org: i64,
    name: String,
}

/// Every key a desk holds of its own, the one used last first: of two
/// desks' keys of one name, that is the one the organization gets.
fn loose(conn: &Connection) -> Result<Vec<Loose>> {
    let mut stmt = conn.prepare(
        "SELECT k.desk_id, od.org_id, k.name FROM desk_keys k
         JOIN org_desks od ON od.desk_id = k.desk_id
         JOIN orgs o ON o.id = od.org_id AND o.removed_at = 0
         WHERE k.desk_id > 0 ORDER BY k.used_at DESC, k.created_at DESC, k.desk_id",
    )?;
    let rows = stmt
        .query_map([], |r| {
            Ok(Loose {
                desk: r.get(0)?,
                org: r.get(1)?,
                name: r.get(2)?,
            })
        })?
        .collect::<rusqlite::Result<_>>()?;
    Ok(rows)
}

fn has(conn: &Connection, owner: i64, name: &str) -> Result<bool> {
    Ok(conn.query_row(
        "SELECT EXISTS (SELECT 1 FROM desk_keys WHERE desk_id = ?1 AND name = ?2)",
        params![owner, name],
        |r| r.get(0),
    )?)
}

/// The name moves: the desk's row becomes the organization's, or goes when
/// the organization has that name already.
fn renamed(conn: &Connection, desk: i64, owner: i64, name: &str) -> Result<()> {
    if has(conn, owner, name)? {
        conn.execute(
            "DELETE FROM desk_keys WHERE desk_id = ?1 AND name = ?2",
            params![desk, name],
        )?;
    } else {
        conn.execute(
            "UPDATE desk_keys SET desk_id = ?3 WHERE desk_id = ?1 AND name = ?2",
            params![desk, name, owner],
        )?;
    }
    Ok(())
}

/// What became of the desks' own keys.
#[derive(Debug, Default, PartialEq)]
pub struct Moved {
    pub moved: usize,
    /// Left on their desks: the organization's of that name says otherwise.
    pub differ: usize,
    /// Left on their desks: the value could not be read or kept.
    pub failed: usize,
}

/// One key from its desk to the desk's organization. `over`: it takes the
/// place of the organization's own of that name (the reader said so).
fn one(store: &Store, secrets: &Secrets, l: &Loose, over: bool) -> Result<Option<bool>> {
    let owner = key_owner(l.org);
    let Some(value) = secrets.value(l.desk, &l.name) else {
        return Ok(None);
    };
    let theirs = if store.clocked(|c, _| has(c, owner, &l.name))? {
        secrets.value(owner, &l.name)
    } else {
        None
    };
    match theirs {
        Some(t) if t == value => {}
        Some(_) if !over => return Ok(Some(false)),
        _ => {
            secrets.keep(owner, &l.name, &value)?;
            if secrets.value(owner, &l.name).as_deref() != Some(value.as_str()) {
                return Ok(None);
            }
        }
    }
    store.clocked(|c, _| renamed(c, l.desk, owner, &l.name))?;
    secrets.forget(l.desk, &l.name);
    Ok(Some(true))
}

/// Move every desk's own keys to its organization. Blocking, as every
/// `Secrets` call is: the daemon runs it once at its start, off the runtime.
pub fn move_keys(store: &Store, secrets: &Secrets) -> Result<Moved> {
    let mut out = Moved::default();
    for l in store.clocked(|c, _| loose(c))? {
        match one(store, secrets, &l, false) {
            Ok(Some(true)) => out.moved += 1,
            Ok(Some(false)) => out.differ += 1,
            Ok(None) | Err(_) => out.failed += 1,
        }
    }
    Ok(out)
}

/// The reader's word on a key a desk still holds of its own: it becomes the
/// organization's, over the one there. Whether there was such a key.
pub fn share_key(store: &Store, secrets: &Secrets, desk: i64, name: &str) -> Result<bool> {
    let found = store
        .clocked(|c, _| loose(c))?
        .into_iter()
        .find(|l| l.desk == desk && l.name == name);
    match found {
        Some(l) => Ok(one(store, secrets, &l, true)?.is_some()),
        None => Ok(false),
    }
}

/// The names a desk still holds of its own: each differs from its
/// organization's, or could not be moved.
pub fn own_keys(conn: &Connection, desk: i64) -> Result<Vec<String>> {
    Ok(loose(conn)?
        .into_iter()
        .filter(|l| l.desk == desk)
        .map(|l| l.name)
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::tempdir::Dir;

    fn world(name: &str) -> (Store, Secrets, Dir) {
        let dir = Dir::new(name);
        let paths = crate::config::Paths {
            data_dir: dir.path.clone(),
            config_dir: dir.path.clone(),
            docs_dir: dir.path.join("docs"),
            db_path: dir.path.join("t.db"),
            token_path: dir.path.join("token"),
        };
        let store = Store::open(&paths).unwrap();
        let secrets = Secrets::file_only(dir.path.join("keys.json"));
        (store, secrets, dir)
    }

    /// A desk in the organization `org`, holding `name` of its own.
    fn desk_with(
        store: &Store,
        secrets: &Secrets,
        dir: &Dir,
        org: i64,
        name: &str,
        value: &str,
        used: i64,
    ) -> i64 {
        let root = dir.path.join(format!("d{used}"));
        std::fs::create_dir_all(&root).unwrap();
        let d = store.create_desk(&root.to_string_lossy(), None).unwrap().id;
        store.clocked(|c, now| place(c, d, org, now)).unwrap();
        store.add_desk_key(d, name, "").unwrap();
        store
            .clocked(|c, _| {
                c.execute(
                    "UPDATE desk_keys SET used_at = ?2 WHERE desk_id = ?1",
                    params![d, used],
                )?;
                Ok(())
            })
            .unwrap();
        secrets.keep(d, name, value).unwrap();
        d
    }

    fn names(store: &Store, desk: i64) -> Vec<(i64, String)> {
        store
            .desk_keys(desk)
            .unwrap()
            .into_iter()
            .map(|k| (k.desk_id, k.name))
            .collect()
    }

    #[test]
    fn a_desks_key_becomes_its_organizations_and_every_desk_of_it_gets_it() {
        let (store, secrets, dir) = world("snyvi-keys-move");
        let org = store.clocked(|c, now| make(c, "Ledger Co", now)).unwrap();
        let a = desk_with(&store, &secrets, &dir, org, "GH_TOKEN", "ghp_a", 5);
        let b = desk_with(&store, &secrets, &dir, org, "OTHER", "o", 4);
        assert_eq!(
            move_keys(&store, &secrets).unwrap(),
            Moved {
                moved: 2,
                differ: 0,
                failed: 0
            }
        );
        let owner = key_owner(org);
        assert_eq!(secrets.value(owner, "GH_TOKEN").as_deref(), Some("ghp_a"));
        assert_eq!(secrets.value(a, "GH_TOKEN"), None);
        assert_eq!(
            names(&store, b),
            [
                (owner, "GH_TOKEN".to_string()),
                (owner, "OTHER".to_string())
            ]
        );
        // Again, nothing is left to move.
        assert_eq!(move_keys(&store, &secrets).unwrap(), Moved::default());
    }

    #[test]
    fn two_values_of_one_name_keep_both_until_the_reader_says() {
        let (store, secrets, dir) = world("snyvi-keys-differ");
        let org = store.clocked(|c, now| make(c, "Ledger Co", now)).unwrap();
        let old = desk_with(&store, &secrets, &dir, org, "GH_TOKEN", "ghp_old", 3);
        let new = desk_with(&store, &secrets, &dir, org, "GH_TOKEN", "ghp_new", 9);
        let same = desk_with(&store, &secrets, &dir, org, "GH_TOKEN", "ghp_new", 1);
        // The one used last is the organization's; the same value folds in;
        // the other stays on its desk, and wins there.
        assert_eq!(
            move_keys(&store, &secrets).unwrap(),
            Moved {
                moved: 2,
                differ: 1,
                failed: 0
            }
        );
        let owner = key_owner(org);
        assert_eq!(secrets.value(owner, "GH_TOKEN").as_deref(), Some("ghp_new"));
        assert_eq!(names(&store, new), [(owner, "GH_TOKEN".to_string())]);
        assert_eq!(names(&store, same), [(owner, "GH_TOKEN".to_string())]);
        assert_eq!(names(&store, old), [(old, "GH_TOKEN".to_string())]);
        assert_eq!(secrets.value(old, "GH_TOKEN").as_deref(), Some("ghp_old"));
        assert_eq!(
            store.clocked(|c, _| own_keys(c, old)).unwrap(),
            ["GH_TOKEN"]
        );
        // The reader makes the old one the organization's.
        assert!(share_key(&store, &secrets, old, "GH_TOKEN").unwrap());
        assert_eq!(secrets.value(owner, "GH_TOKEN").as_deref(), Some("ghp_old"));
        assert_eq!(names(&store, old), [(owner, "GH_TOKEN".to_string())]);
        assert!(!share_key(&store, &secrets, old, "GH_TOKEN").unwrap());
    }

    #[test]
    fn a_key_with_no_value_to_read_stays_where_it_is() {
        let (store, secrets, dir) = world("snyvi-keys-fail");
        let org = store.clocked(|c, now| make(c, "Ledger Co", now)).unwrap();
        let d = desk_with(&store, &secrets, &dir, org, "GH_TOKEN", "x", 1);
        secrets.forget(d, "GH_TOKEN");
        assert_eq!(
            move_keys(&store, &secrets).unwrap(),
            Moved {
                moved: 0,
                differ: 0,
                failed: 1
            }
        );
        assert_eq!(names(&store, d), [(d, "GH_TOKEN".to_string())]);
    }
}
