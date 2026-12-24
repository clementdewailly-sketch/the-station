//! Vœux et succès.

use super::*;
use crate::gacha::{sort_pulls, Pull};

impl Db {
    /// Ajoute des sauts ; ceux déjà connus (même identifiant) sont ignorés,
    /// on peut donc réimporter un fichier plus récent sans doublon.
    pub fn import_pulls(&mut self, account_id: &str, pulls: &[Pull]) -> Result<PullImportReport> {
        let mut report = PullImportReport::default();
        let tx = self.conn.transaction()?;
        {
            let mut st = tx.prepare_cached(
                "INSERT OR IGNORE INTO pulls
                     (account_id, id, gacha_type, gacha_id, item_id, name, item_type, rank, time)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
            )?;
            for p in pulls {
                let n = st.execute(params![
                    account_id, p.id, p.gacha_type, p.gacha_id, p.item_id, p.name, p.item_type, p.rank, p.time
                ])?;
                if n == 1 {
                    report.added += 1;
                } else {
                    report.already_known += 1;
                }
            }
        }
        journal(&tx, "pulls", account_id, "import", Some(report.added.to_string()))?;
        tx.commit()?;
        Ok(report)
    }

    /// Tous les sauts d'un compte, dans l'ordre chronologique.
    pub fn pulls(&self, account_id: &str) -> Result<Vec<Pull>> {
        let mut st = self.conn.prepare(
            "SELECT id, gacha_type, gacha_id, item_id, name, item_type, rank, time
             FROM pulls WHERE account_id = ?1",
        )?;
        let rows = st.query_map(params![account_id], |r| {
            Ok(Pull {
                id: r.get(0)?,
                gacha_type: r.get(1)?,
                gacha_id: r.get(2)?,
                item_id: r.get(3)?,
                name: r.get(4)?,
                item_type: r.get(5)?,
                rank: r.get(6)?,
                time: r.get(7)?,
            })
        })?;
        let mut list: Vec<Pull> = rows.collect::<rusqlite::Result<_>>()?;
        sort_pulls(&mut list);
        Ok(list)
    }


    /// Succès obtenus : (identifiant, date d'obtention).
    pub fn achievements(&self, account_id: &str) -> Result<Vec<(u32, u64)>> {
        let mut st = self
            .conn
            .prepare("SELECT achievement_id, done_at FROM achievements WHERE account_id = ?1")?;
        let rows = st.query_map(params![account_id], |r| Ok((r.get(0)?, r.get(1)?)))?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    pub fn set_achievements(&mut self, account_id: &str, ids: &[u32], done: bool) -> Result<()> {
        let now = now_secs();
        let tx = self.conn.transaction()?;
        {
            let mut add = tx.prepare_cached(
                "INSERT OR IGNORE INTO achievements (account_id, achievement_id, done_at) VALUES (?1, ?2, ?3)",
            )?;
            let mut del = tx
                .prepare_cached("DELETE FROM achievements WHERE account_id = ?1 AND achievement_id = ?2")?;
            for id in ids {
                if done {
                    add.execute(params![account_id, id, now])?;
                } else {
                    del.execute(params![account_id, id])?;
                }
            }
        }
        journal(
            &tx,
            "achievements",
            account_id,
            if done { "done" } else { "undone" },
            Some(serde_json::to_string(ids)?),
        )?;
        tx.commit()?;
        Ok(())
    }
}
