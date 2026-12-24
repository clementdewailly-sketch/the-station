//! Comptes et réglages.

use super::*;

impl Db {
    pub fn setting(&self, key: &str) -> Result<Option<String>> {
        Ok(self
            .conn
            .query_row("SELECT value FROM meta WHERE key = ?1", params![key], |r| r.get(0))
            .optional()?)
    }

    pub fn set_setting(&self, key: &str, value: &str) -> Result<()> {
        self.conn.execute(
            "INSERT INTO meta (key, value) VALUES (?1, ?2)
             ON CONFLICT (key) DO UPDATE SET value = excluded.value",
            params![key, value],
        )?;
        Ok(())
    }


    pub fn accounts(&self) -> Result<Vec<Account>> {
        let mut st = self
            .conn
            .prepare(&format!("SELECT {ACCOUNT_COLS} FROM accounts ORDER BY created_at"))?;
        let rows = st.query_map([], row_account)?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    pub fn account(&self, id: &str) -> Result<Account> {
        self.conn
            .query_row(
                &format!("SELECT {ACCOUNT_COLS} FROM accounts WHERE id = ?1"),
                params![id],
                row_account,
            )
            .optional()?
            .ok_or_else(|| Error::NotFound("compte".into()))
    }

    pub fn account_by_uid(&self, uid: &str) -> Result<Option<Account>> {
        Ok(self
            .conn
            .query_row(
                &format!("SELECT {ACCOUNT_COLS} FROM accounts WHERE uid = ?1"),
                params![uid],
                row_account,
            )
            .optional()?)
    }

    /// Renvoie le compte de cet UID, en le créant s'il n'existe pas.
    pub fn ensure_account(&mut self, uid: &str) -> Result<Account> {
        crate::enka::validate_uid(uid)?;
        if let Some(a) = self.account_by_uid(uid)? {
            return Ok(a);
        }
        let id = new_id();
        let now = now_secs();
        let tx = self.conn.transaction()?;
        tx.execute(
            "INSERT INTO accounts (id, uid, server, created_at, updated_at) VALUES (?1, ?2, ?3, ?4, ?4)",
            params![id, uid, crate::enka::server_of(uid), now],
        )?;
        journal(&tx, "account", &id, "create", Some(uid.to_string()))?;
        tx.commit()?;
        self.account(&id)
    }

    pub fn rename_account(&mut self, id: &str, nickname: &str) -> Result<()> {
        let tx = self.conn.transaction()?;
        tx.execute(
            "UPDATE accounts SET nickname = ?2, updated_at = ?3 WHERE id = ?1",
            params![id, nickname.trim(), now_secs()],
        )?;
        journal(&tx, "account", id, "rename", Some(nickname.to_string()))?;
        tx.commit()?;
        Ok(())
    }

    /// Nombre de succès affiché par le jeu ; ne coche rien.
    pub fn set_achievement_count(&mut self, id: &str, count: u32) -> Result<()> {
        self.conn.execute("UPDATE accounts SET achievement_count = ?2 WHERE id = ?1", params![id, count])?;
        Ok(())
    }

    pub fn delete_account(&mut self, id: &str) -> Result<()> {
        let tx = self.conn.transaction()?;
        tx.execute("DELETE FROM accounts WHERE id = ?1", params![id])?;
        journal(&tx, "account", id, "delete", None)?;
        tx.commit()?;
        Ok(())
    }
}

fn row_account(r: &rusqlite::Row) -> rusqlite::Result<Account> {
    Ok(Account {
        id: r.get(0)?,
        uid: r.get(1)?,
        server: r.get(2)?,
        nickname: r.get(3)?,
        level: r.get(4)?,
        world_level: r.get(5)?,
        signature: r.get(6)?,
        achievement_count: r.get(7)?,
        character_count: r.get(8)?,
        showcase_at: r.get(9)?,
        showcase_next_at: r.get(10)?,
        created_at: r.get(11)?,
        updated_at: r.get(12)?,
    })
}

const ACCOUNT_COLS: &str = "id, uid, server, nickname, level, world_level, signature, \
     achievement_count, character_count, showcase_at, showcase_next_at, created_at, updated_at";
