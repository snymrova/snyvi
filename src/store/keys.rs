//! A desk's keys (`crate::vault`) and the Claude accounts (`crate::accounts`):
//! names and labels here, values in `crate::secrets`, which is why a reset
//! hands back what it took. Beside the store rather than in it, as `talk` is.
//! A desk's links (`crate::links`) are here too: the desk's, and thin.

use super::*;

impl Store {
    /// Pin a link on a desk (`links::pin_on`); `None` for no such desk.
    pub fn pin_desk_link(
        &self,
        desk_id: i64,
        link: (&str, &str, &str),
        by: &str,
    ) -> Result<Option<crate::links::Pinned>> {
        crate::links::pin_on(&self.conn.lock().unwrap(), desk_id, link, by, now())
    }

    /// The reader's ✕ on a desk's link, or its Undo (`links::hide_on`).
    pub fn hide_desk_link(&self, desk_id: i64, id: i64, hidden: bool) -> Result<bool> {
        crate::links::hide_on(&self.conn.lock().unwrap(), desk_id, id, hidden)
    }

    /// A desk's keys by name, as the vault grants them (`vault::for_desk`).
    /// Every reader that starts a program with keys comes through here: a
    /// panel's environment, `snyvi key NAME`, a routine's gate.
    pub fn desk_keys(&self, desk_id: i64) -> Result<Vec<desk::DeskKey>> {
        crate::vault::for_desk(&self.conn.lock().unwrap(), desk_id)
    }

    /// Keep a key for a desk, every desk or an organization, the way one
    /// was kept before the vault (`vault::keep_owned`).
    #[cfg(test)]
    pub fn add_desk_key(&self, desk_id: i64, name: &str, provider: &str) -> Result<()> {
        desk::add_key(&self.conn.lock().unwrap(), desk_id, name, provider, now())
    }

    pub fn touch_desk_keys(&self, keys: &[desk::DeskKey]) -> Result<()> {
        desk::touch_keys(&self.conn.lock().unwrap(), keys, now())
    }

    /// Claude accounts, by label (`crate::accounts`). Thin, like the keys.
    pub fn claude_accounts(&self) -> Result<Vec<accounts::Account>> {
        accounts::list(&self.conn.lock().unwrap())
    }

    pub fn claude_account(&self, id: i64) -> Result<Option<accounts::Account>> {
        accounts::get(&self.conn.lock().unwrap(), id)
    }

    pub fn claude_account_exists(&self, id: i64) -> Result<bool> {
        accounts::exists(&self.conn.lock().unwrap(), id)
    }

    pub fn add_claude_account(&self, label: &str) -> Result<accounts::Account> {
        accounts::add(&self.conn.lock().unwrap(), label, now())
    }

    pub fn rename_claude_account(&self, id: i64, label: &str) -> Result<bool> {
        accounts::rename(&self.conn.lock().unwrap(), id, label)
    }

    pub fn renewed_claude_account(&self, id: i64) -> Result<bool> {
        accounts::renewed(&self.conn.lock().unwrap(), id, now())
    }

    pub fn remove_claude_account(&self, id: i64) -> Result<bool> {
        accounts::remove(&mut self.conn.lock().unwrap(), id)
    }

    pub fn set_desk_account(&self, desk: i64, account: i64) -> Result<bool> {
        accounts::set_desk(&self.conn.lock().unwrap(), desk, account)
    }

    pub fn set_pane_account(&self, pane: &str, account: Option<i64>) -> Result<bool> {
        accounts::set_pane(&self.conn.lock().unwrap(), pane, account)
    }

    pub fn panes_following_desk(&self, desk: i64) -> Result<Vec<String>> {
        accounts::following(&self.conn.lock().unwrap(), desk)
    }

    pub fn touch_claude_account(&self, id: i64) -> Result<()> {
        accounts::touch(&self.conn.lock().unwrap(), id, now())
    }
}

/// What a reset took whose values live outside the database: the vault's
/// accounts (`vault::accounts`), and the Claude accounts' ids.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Held {
    pub keys: Vec<String>,
    pub accounts: Vec<i64>,
}

impl Held {
    /// What the database holds of them now.
    pub(super) fn of(conn: &Connection) -> Result<Held> {
        let keys = crate::vault::accounts(conn)?;
        let accounts = accounts::list(conn)?.into_iter().map(|a| a.id).collect();
        Ok(Held { keys, accounts })
    }

    /// Each value, gone from wherever it was kept. Blocking, as every
    /// `Secrets` call is.
    pub fn forget(&self, secrets: &crate::secrets::Secrets) {
        for account in &self.keys {
            secrets.forget_account(account);
        }
        for id in &self.accounts {
            secrets.forget_claude(*id);
        }
    }
}
