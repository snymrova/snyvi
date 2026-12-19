//! 1.80: one key vault (plan c1a25954f1). Every key is kept once, here, and
//! reaches desks only through a grant: the vault grants a key to an
//! organization, and every desk of that organization gets it, unless the
//! organization narrows it to some of its desks. A key marked for every
//! organization reaches every desk, until an organization narrows it too.
//!
//! 1.78 had pooled each desk's own keys into its organization at every
//! start, so Personal, which holds unrelated side projects, handed every one
//! of them every key. Here nothing moves by itself: a key is where it was
//! granted, and a desk moving to another organization gets that one's.
//!
//! The names and grants are rows; a value is in the keychain or snyvi's 0600
//! file (`crate::secrets`) under the key's `account`: `vault/<id>` for a key
//! kept since 1.80, and the account it already had (`<owner>/<NAME>`) for
//! one that was there before, so the move to the vault copied no value.
//!
//! One desk never gets two keys of one name from two grants made here: a
//! change that would do that is refused before it is kept (`guarded`). A
//! clash already there when the vault was made (a desk's own key beside its
//! organization's) is settled as 1.78 settled it -- the key picked for the
//! desk first, then the one for all the organization's desks, then the one
//! for every organization -- and the vault page names it.

use std::collections::{BTreeMap, BTreeSet, HashMap};

use anyhow::Result;
use rusqlite::{params, Connection, OptionalExtension};
use serde::Serialize;

use crate::desk::DeskKey;
use crate::record::refuse;

/// Version 51 (1.80): the vault, its grants and the desks a grant is
/// narrowed to, made from the keys there were. Each keeps the reach it had:
/// an every-desk key is for every organization, an organization's is granted
/// to it for all its desks, and a desk's own is granted to the desk's
/// organization for that desk only. `desk_keys` stays, unread.
pub const SCHEMA_1_80: &str = "
CREATE TABLE vault_keys (
  id INTEGER PRIMARY KEY,
  name TEXT NOT NULL,
  label TEXT NOT NULL DEFAULT '',
  provider TEXT NOT NULL DEFAULT '',
  account TEXT NOT NULL DEFAULT '',
  every_org INTEGER NOT NULL DEFAULT 0,
  created_at INTEGER NOT NULL DEFAULT 0,
  used_at INTEGER NOT NULL DEFAULT 0,
  removed_at INTEGER NOT NULL DEFAULT 0
);
CREATE TABLE vault_grants (
  key_id INTEGER NOT NULL,
  org_id INTEGER NOT NULL,
  all_desks INTEGER NOT NULL DEFAULT 1,
  granted_at INTEGER NOT NULL DEFAULT 0,
  PRIMARY KEY (key_id, org_id)
);
CREATE TABLE vault_desks (
  key_id INTEGER NOT NULL,
  org_id INTEGER NOT NULL,
  desk_id INTEGER NOT NULL,
  PRIMARY KEY (key_id, org_id, desk_id)
);
INSERT INTO vault_keys (name, label, provider, account, every_org, created_at, used_at)
  SELECT name, 'every organization', provider, '0/' || name, 1, created_at, used_at
  FROM desk_keys WHERE desk_id = 0 ORDER BY name;
INSERT INTO vault_keys (name, label, provider, account, created_at, used_at)
  SELECT k.name, COALESCE((SELECT o.name FROM orgs o WHERE o.id = -k.desk_id), ''), k.provider,
         k.desk_id || '/' || k.name, k.created_at, k.used_at
  FROM desk_keys k WHERE k.desk_id < 0 ORDER BY k.desk_id DESC, k.name;
INSERT INTO vault_grants (key_id, org_id, all_desks, granted_at)
  SELECT v.id, -k.desk_id, 1, v.created_at
  FROM vault_keys v JOIN desk_keys k ON v.account = k.desk_id || '/' || k.name
  WHERE k.desk_id < 0;
INSERT INTO vault_keys (name, label, provider, account, created_at, used_at)
  SELECT k.name, COALESCE((SELECT d.name FROM desks d WHERE d.id = k.desk_id), ''), k.provider,
         k.desk_id || '/' || k.name, k.created_at, k.used_at
  FROM desk_keys k WHERE k.desk_id > 0 ORDER BY k.desk_id, k.name;
INSERT INTO vault_grants (key_id, org_id, all_desks, granted_at)
  SELECT v.id, od.org_id, 0, v.created_at
  FROM vault_keys v JOIN desk_keys k ON v.account = k.desk_id || '/' || k.name
  JOIN org_desks od ON od.desk_id = k.desk_id
  WHERE k.desk_id > 0;
INSERT INTO vault_desks (key_id, org_id, desk_id)
  SELECT v.id, od.org_id, k.desk_id
  FROM vault_keys v JOIN desk_keys k ON v.account = k.desk_id || '/' || k.name
  JOIN org_desks od ON od.desk_id = k.desk_id
  WHERE k.desk_id > 0;
";

/// A key in the vault, as its page lists it: no value, ever.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Key {
    pub id: i64,
    /// The environment variable a panel sees, `[A-Z][A-Z0-9_]*`. Two keys
    /// may share one; one desk never gets both.
    pub name: String,
    /// What tells two of one name apart: "OpenRouter, gameexp".
    pub label: String,
    pub provider: String,
    /// It reaches every organization, unless one narrows it.
    pub every_org: bool,
    pub created_at: i64,
    pub used_at: i64,
    #[serde(skip_serializing_if = "is_zero")]
    pub removed_at: i64,
    pub grants: Vec<Grant>,
    #[serde(skip)]
    pub account: String,
}

fn is_zero(n: &i64) -> bool {
    *n == 0
}

/// A key granted to an organization: for all its desks, or for `desks`.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Grant {
    pub org: i64,
    pub all: bool,
    pub desks: Vec<i64>,
}

/// How a key reaches a desk, the nearest first: picked for it, granted to
/// all its organization's desks, kept for every organization.
const PICKED: u8 = 0;
const ALL: u8 = 1;
const EVERY: u8 = 2;

fn reach_word(rank: u8) -> &'static str {
    match rank {
        PICKED => "desk",
        ALL => "org",
        _ => "every",
    }
}

/// Every key, with its grants; the removed ones only when asked.
pub fn all(conn: &Connection, removed: bool) -> Result<Vec<Key>> {
    let mut stmt = conn.prepare(
        "SELECT id, name, label, provider, account, every_org, created_at, used_at, removed_at
         FROM vault_keys WHERE ?1 OR removed_at = 0 ORDER BY name, id",
    )?;
    let mut keys: Vec<Key> = stmt
        .query_map(params![removed], |r| {
            Ok(Key {
                id: r.get(0)?,
                name: r.get(1)?,
                label: r.get(2)?,
                provider: r.get(3)?,
                account: r.get(4)?,
                every_org: r.get::<_, i64>(5)? != 0,
                created_at: r.get(6)?,
                used_at: r.get(7)?,
                removed_at: r.get(8)?,
                grants: Vec::new(),
            })
        })?
        .collect::<rusqlite::Result<_>>()?;
    let mut grants: HashMap<i64, Vec<Grant>> = HashMap::new();
    let mut stmt =
        conn.prepare("SELECT key_id, org_id, all_desks FROM vault_grants ORDER BY org_id")?;
    for g in stmt.query_map([], |r| {
        Ok((
            r.get::<_, i64>(0)?,
            r.get::<_, i64>(1)?,
            r.get::<_, i64>(2)?,
        ))
    })? {
        let (k, org, all) = g?;
        grants.entry(k).or_default().push(Grant {
            org,
            all: all != 0,
            desks: Vec::new(),
        });
    }
    let mut stmt =
        conn.prepare("SELECT key_id, org_id, desk_id FROM vault_desks ORDER BY desk_id")?;
    for p in stmt.query_map([], |r| {
        Ok((
            r.get::<_, i64>(0)?,
            r.get::<_, i64>(1)?,
            r.get::<_, i64>(2)?,
        ))
    })? {
        let (k, org, desk) = p?;
        if let Some(g) = grants
            .get_mut(&k)
            .and_then(|gs| gs.iter_mut().find(|g| g.org == org))
        {
            g.desks.push(desk);
        }
    }
    for k in &mut keys {
        k.grants = grants.remove(&k.id).unwrap_or_default();
    }
    Ok(keys)
}

/// How `k` reaches a desk of `org` (`desk`), or `None`.
fn rank(k: &Key, org: i64, desk: i64) -> Option<u8> {
    match k.grants.iter().find(|g| g.org == org) {
        Some(g) if g.all => Some(ALL),
        Some(g) => g.desks.contains(&desk).then_some(PICKED),
        None if k.every_org => Some(EVERY),
        None => None,
    }
}

/// Every key that reaches the desk, each with how, by name and nearest first.
fn candidates(keys: &[Key], org: i64, desk: i64) -> BTreeMap<String, Vec<(u8, &Key)>> {
    let mut by: BTreeMap<String, Vec<(u8, &Key)>> = BTreeMap::new();
    for k in keys {
        if let Some(r) = rank(k, org, desk) {
            by.entry(k.name.clone()).or_default().push((r, k));
        }
    }
    for v in by.values_mut() {
        // Nearest first; of two as near, the one kept last.
        v.sort_by(|a, b| {
            a.0.cmp(&b.0)
                .then(b.1.created_at.cmp(&a.1.created_at))
                .then(b.1.id.cmp(&a.1.id))
        });
    }
    by
}

/// The keys a desk of `org` gets, one of each name.
fn resolve(keys: &[Key], org: i64, desk: i64) -> Vec<DeskKey> {
    candidates(keys, org, desk)
        .into_values()
        .filter_map(|v| v.into_iter().next())
        .map(|(r, k)| DeskKey {
            id: k.id,
            name: k.name.clone(),
            provider: k.provider.clone(),
            label: k.label.clone(),
            reach: reach_word(r).to_string(),
            created_at: k.created_at,
            used_at: k.used_at,
            account: k.account.clone(),
        })
        .collect()
}

/// The keys a desk's panels start with: every reader that starts a program
/// with keys comes through here (a panel's environment, `snyvi key NAME`, a
/// routine's gate) by `Store::desk_keys`.
pub fn for_desk(conn: &Connection, desk: i64) -> Result<Vec<DeskKey>> {
    let org = crate::org::id_of(conn, desk)?;
    Ok(resolve(&all(conn, false)?, org, desk))
}

/// Each desk's keys, read once for the lot.
pub fn fill(conn: &Connection, desks: &mut [crate::desk::Desk]) -> Result<()> {
    let keys = all(conn, false)?;
    for d in desks {
        let org = crate::org::id_of(conn, d.id)?;
        d.keys = resolve(&keys, org, d.id);
    }
    Ok(())
}

/// The keys every desk of an organization gets, the ones narrowed to some
/// of its desks left out: what its own routines' scripts run with, and what
/// a desk moved into it would be handed.
pub fn for_org(conn: &Connection, org: i64) -> Result<Vec<DeskKey>> {
    // No desk is -1: only a key for all its desks, or every organization's.
    Ok(resolve(&all(conn, false)?, org, -1))
}

/// Those keys' names.
pub fn names_for_org(conn: &Connection, org: i64) -> Result<Vec<String>> {
    Ok(for_org(conn, org)?.into_iter().map(|k| k.name).collect())
}

/// Open desks and their organizations, for the clash check and the page.
fn open_desks(conn: &Connection) -> Result<Vec<(i64, i64, String)>> {
    let mut stmt = conn.prepare(
        "SELECT d.id, COALESCE(od.org_id, 0), d.name FROM desks d
         LEFT JOIN org_desks od ON od.desk_id = d.id
         WHERE d.closed_at = 0 ORDER BY d.id",
    )?;
    let rows = stmt
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?
        .collect::<rusqlite::Result<_>>()?;
    Ok(rows)
}

/// Where one open desk gets two keys of one name: (desk, name) and the
/// keys' ids, nearest first.
pub fn clashes(conn: &Connection) -> Result<BTreeMap<(i64, String), Vec<i64>>> {
    let keys = all(conn, false)?;
    let mut out = BTreeMap::new();
    for (desk, org, _) in open_desks(conn)? {
        for (name, v) in candidates(&keys, org, desk) {
            if v.len() > 1 {
                out.insert((desk, name), v.iter().map(|(_, k)| k.id).collect());
            }
        }
    }
    Ok(out)
}

/// Make a change, and keep it only if it gives no desk a second key of a
/// name it already gets: the refusal names the desk and both keys.
fn guarded<T>(conn: &Connection, change: impl FnOnce(&Connection) -> Result<T>) -> Result<T> {
    let before: BTreeSet<(i64, String)> = clashes(conn)?.into_keys().collect();
    conn.execute_batch("SAVEPOINT vault")?;
    let done = change(conn).and_then(|t| {
        let after = clashes(conn)?;
        match after.iter().find(|(at, _)| !before.contains(*at)) {
            None => Ok(t),
            Some(((desk, name), ids)) => {
                let label = |id: &i64| -> Result<String> {
                    Ok(conn.query_row(
                        "SELECT CASE WHEN label = '' THEN name ELSE label END FROM vault_keys WHERE id = ?1",
                        params![id],
                        |r| r.get(0),
                    )?)
                };
                let desk_name: String = conn
                    .query_row("SELECT name FROM desks WHERE id = ?1", params![desk], |r| {
                        r.get(0)
                    })
                    .unwrap_or_default();
                let (a, b) = (label(&ids[0])?, label(&ids[1])?);
                refuse(format!(
                    "{desk_name} would get {name} twice, from “{a}” and “{b}”: narrow one of them to other desks first"
                ))
            }
        }
    });
    match done {
        Ok(t) => {
            conn.execute_batch("RELEASE vault")?;
            Ok(t)
        }
        Err(e) => {
            conn.execute_batch("ROLLBACK TO vault; RELEASE vault")?;
            Err(e)
        }
    }
}

fn exists(conn: &Connection, id: i64) -> Result<bool> {
    Ok(conn.query_row(
        "SELECT EXISTS (SELECT 1 FROM vault_keys WHERE id = ?1 AND removed_at = 0)",
        params![id],
        |r| r.get(0),
    )?)
}

fn org_exists(conn: &Connection, org: i64) -> Result<bool> {
    Ok(conn.query_row(
        "SELECT EXISTS (SELECT 1 FROM orgs WHERE id = ?1 AND removed_at = 0)",
        params![org],
        |r| r.get(0),
    )?)
}

/// What a new key is: its name, what tells it apart, and where it goes.
pub struct New<'a> {
    pub name: &'a str,
    pub label: &'a str,
    pub provider: &'a str,
    pub every_org: bool,
    /// Granted for all their desks.
    pub orgs: &'a [i64],
    /// Or granted to one organization for these of its desks only.
    pub only: Option<(i64, &'a [i64])>,
}

/// Keep a new key's row and grants; its account, `vault/<id>`, is where the
/// caller keeps the value, after this, so a refused one leaves no value.
pub fn add(conn: &Connection, n: &New, now: i64) -> Result<(i64, String)> {
    if let Err(why) = crate::secrets::valid_name(n.name) {
        return refuse(why);
    }
    for o in n.orgs.iter().chain(n.only.iter().map(|(o, _)| o)) {
        if !org_exists(conn, *o)? {
            return refuse(format!("there is no organization {o}"));
        }
    }
    guarded(conn, |c| {
        c.execute(
            "INSERT INTO vault_keys (name, label, provider, every_org, created_at) VALUES (?1, ?2, ?3, ?4, ?5)",
            params![n.name, n.label.trim(), n.provider.trim(), n.every_org, now],
        )?;
        let id = c.last_insert_rowid();
        let account = format!("vault/{id}");
        c.execute(
            "UPDATE vault_keys SET account = ?2 WHERE id = ?1",
            params![id, account],
        )?;
        for o in n.orgs {
            set_grant(c, id, *o, Some(&[]), true, now)?;
        }
        if let Some((o, desks)) = n.only {
            set_grant(c, id, o, Some(desks), false, now)?;
        }
        Ok((id, account))
    })
}

/// A grant as it is to be: `on` none for no grant, `all` for every desk of
/// the organization, or else the desks in `desks`.
fn set_grant(
    conn: &Connection,
    id: i64,
    org: i64,
    desks: Option<&[i64]>,
    all: bool,
    now: i64,
) -> Result<()> {
    conn.execute(
        "DELETE FROM vault_desks WHERE key_id = ?1 AND org_id = ?2",
        params![id, org],
    )?;
    let Some(desks) = desks else {
        conn.execute(
            "DELETE FROM vault_grants WHERE key_id = ?1 AND org_id = ?2",
            params![id, org],
        )?;
        return Ok(());
    };
    conn.execute(
        "INSERT INTO vault_grants (key_id, org_id, all_desks, granted_at) VALUES (?1, ?2, ?3, ?4)
         ON CONFLICT (key_id, org_id) DO UPDATE SET all_desks = excluded.all_desks",
        params![id, org, all, now],
    )?;
    if !all {
        for d in desks {
            conn.execute(
                "INSERT OR IGNORE INTO vault_desks (key_id, org_id, desk_id) VALUES (?1, ?2, ?3)",
                params![id, org, d],
            )?;
        }
    }
    Ok(())
}

/// What the reader says of a key and one organization: granted to all its
/// desks, to some (`desks`), or not at all. A desk named must be in it.
pub fn grant(
    conn: &Connection,
    id: i64,
    org: i64,
    to: Option<(bool, &[i64])>,
    now: i64,
) -> Result<()> {
    if !exists(conn, id)? {
        return refuse(format!("there is no key {id} in the vault"));
    }
    if !org_exists(conn, org)? {
        return refuse(format!("there is no organization {org}"));
    }
    if let Some((false, desks)) = to {
        let inside = crate::org::desks(conn, org)?;
        if let Some(d) = desks.iter().find(|d| !inside.contains(d)) {
            return refuse(format!("desk {d} is not in that organization"));
        }
    }
    guarded(conn, |c| match to {
        None => set_grant(c, id, org, None, false, now),
        Some((all, desks)) => set_grant(c, id, org, Some(desks), all, now),
    })
}

/// A key's label, or whether it is for every organization.
pub fn edit(
    conn: &Connection,
    id: i64,
    label: Option<&str>,
    every_org: Option<bool>,
) -> Result<()> {
    if !exists(conn, id)? {
        return refuse(format!("there is no key {id} in the vault"));
    }
    guarded(conn, |c| {
        if let Some(l) = label {
            c.execute(
                "UPDATE vault_keys SET label = ?2 WHERE id = ?1",
                params![id, l.trim()],
            )?;
        }
        if let Some(e) = every_org {
            c.execute(
                "UPDATE vault_keys SET every_org = ?2 WHERE id = ?1",
                params![id, e],
            )?;
        }
        Ok(())
    })
}

/// The account a key's value is kept under, for a key in view.
pub fn account(conn: &Connection, id: i64) -> Result<Option<String>> {
    Ok(conn
        .query_row(
            "SELECT account FROM vault_keys WHERE id = ?1 AND removed_at = 0",
            params![id],
            |r| r.get(0),
        )
        .optional()?)
}

/// A key out of the vault: out of view, its grants kept for an Undo that
/// comes before the value is forgotten (the window waits, as it did for a
/// desk's key). Its account, for the caller to forget; `None` when there was
/// no such key in view.
pub fn remove(conn: &Connection, id: i64, now: i64) -> Result<Option<String>> {
    let account = account(conn, id)?;
    if account.is_some() {
        conn.execute(
            "UPDATE vault_keys SET removed_at = ?2 WHERE id = ?1",
            params![id, now],
        )?;
    }
    Ok(account)
}

/// A panel started with these: say when.
pub fn touch(conn: &Connection, keys: &[DeskKey], now: i64) -> Result<()> {
    for k in keys {
        conn.execute(
            "UPDATE vault_keys SET used_at = ?2 WHERE id = ?1",
            params![k.id, now],
        )?;
    }
    Ok(())
}

/// Every account a value may be kept under: what a reset forgets.
pub fn accounts(conn: &Connection) -> Result<Vec<String>> {
    let mut stmt = conn.prepare("SELECT account FROM vault_keys WHERE account != ''")?;
    let rows = stmt
        .query_map([], |r| r.get(0))?
        .collect::<rusqlite::Result<_>>()?;
    Ok(rows)
}

/// A key kept the way a key was before the vault, for its owner: a desk
/// (granted to its organization for that desk only), every desk
/// (`desk::EVERY_DESK`, for every organization) or an organization
/// (`-id`, for all its desks), its value under `<owner>/<NAME>` as before.
/// Kept again, it is new again. Not guarded: it is how the keys there were
/// came into the vault, clashes and all. Tests keep keys this way.
#[cfg(test)]
pub fn keep_owned(
    conn: &Connection,
    owner: i64,
    name: &str,
    provider: &str,
    now: i64,
) -> Result<()> {
    let account = format!("{owner}/{name}");
    let found: Option<i64> = conn
        .query_row(
            "SELECT id FROM vault_keys WHERE account = ?1",
            params![account],
            |r| r.get(0),
        )
        .optional()?;
    if let Some(id) = found {
        conn.execute(
            "UPDATE vault_keys SET provider = ?2, created_at = ?3, used_at = 0, removed_at = 0 WHERE id = ?1",
            params![id, provider, now],
        )?;
        return Ok(());
    }
    let label = match owner {
        0 => "every organization".to_string(),
        o if o < 0 => conn
            .query_row("SELECT name FROM orgs WHERE id = ?1", params![-o], |r| {
                r.get(0)
            })
            .optional()?
            .unwrap_or_default(),
        d => conn
            .query_row("SELECT name FROM desks WHERE id = ?1", params![d], |r| {
                r.get(0)
            })
            .optional()?
            .unwrap_or_default(),
    };
    conn.execute(
        "INSERT INTO vault_keys (name, label, provider, account, every_org, created_at) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
        params![name, label, provider, account, owner == 0, now],
    )?;
    let id = conn.last_insert_rowid();
    match owner {
        0 => {}
        o if o < 0 => set_grant(conn, id, -o, Some(&[]), true, now)?,
        d => {
            let mut org = crate::org::id_of(conn, d)?;
            if org == 0 {
                org = crate::org::personal(conn, now)?;
                crate::org::place(conn, d, org, now)?;
            }
            set_grant(conn, id, org, Some(&[d]), false, now)?;
        }
    }
    Ok(())
}

/// The page's lot: every key in view with its grants, the clashes there
/// are, and each organization with its open desks, to grant and pick from.
pub fn page(conn: &Connection) -> Result<serde_json::Value> {
    let keys = all(conn, false)?;
    let mut orgs: Vec<serde_json::Value> = Vec::new();
    let desks = open_desks(conn)?;
    let mut stmt = conn.prepare(
        "SELECT id, name, personal FROM orgs WHERE removed_at = 0 ORDER BY personal DESC, id",
    )?;
    for o in stmt.query_map([], |r| {
        Ok((
            r.get::<_, i64>(0)?,
            r.get::<_, String>(1)?,
            r.get::<_, i64>(2)? != 0,
        ))
    })? {
        let (id, name, personal) = o?;
        let ds: Vec<serde_json::Value> = desks
            .iter()
            .filter(|(_, org, _)| *org == id)
            .map(|(d, _, n)| serde_json::json!({ "id": d, "name": n }))
            .collect();
        orgs.push(serde_json::json!({ "id": id, "name": name, "personal": personal, "desks": ds }));
    }
    let clash: Vec<serde_json::Value> = clashes(conn)?
        .into_iter()
        .map(|((desk, name), ids)| serde_json::json!({ "desk": desk, "name": name, "keys": ids }))
        .collect();
    Ok(serde_json::json!({ "keys": keys, "orgs": orgs, "clashes": clash }))
}

#[cfg(test)]
mod tests;
