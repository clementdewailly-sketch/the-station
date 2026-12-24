//! Reliques, portées ou dans le sac.

use super::builds::{keep_first_build, record_build};
use super::characters::load_characters;
use super::*;
use crate::enka::{Relic, Stat};

impl Db {
    /// Reliques connues que personne ne porte, de la plus récente à la plus ancienne.
    pub fn bag(&self, account_id: &str) -> Result<Vec<OwnedRelic>> {
        load_bag(&self.conn, account_id, None)
    }

    /// Ajoute une relique que personne ne porte. Une relique déjà connue n'est
    /// pas ajoutée deux fois ; si elle a été montée depuis, elle est mise à jour.
    pub fn save_bag_relic(&mut self, account_id: &str, relic: &Relic, source: Source) -> Result<BagEffect> {
        let now = now_secs();
        let tx = self.conn.transaction()?;
        let worn = load_characters(&tx, account_id, None)?;
        if worn.iter().flat_map(|c| &c.relics).any(|r| same_relic(r, relic)) {
            return Ok(BagEffect::Known);
        }
        let bag = load_bag(&tx, account_id, Some(relic.piece_id))?;
        if let Some(b) = bag.iter().find(|b| same_relic(b, relic)) {
            tx.execute("UPDATE relics SET updated_at = ?2 WHERE id = ?1", params![b.id, now])?;
            tx.commit()?;
            return Ok(BagEffect::Known);
        }
        let older = bag.iter().find(|b| grew_into(b, relic));
        if let Some(b) = older {
            tx.execute("DELETE FROM relics WHERE id = ?1", params![b.id])?;
        }
        insert_relic(&tx, account_id, None, relic, Stamp::new(source, now))?;
        journal(&tx, "relic", account_id, "bag", Some(serde_json::to_string(relic)?))?;
        tx.commit()?;
        Ok(if older.is_some() { BagEffect::Updated } else { BagEffect::Added })
    }

    /// Oublie des reliques non portées (recyclées en jeu, ou mal lues).
    pub fn delete_bag_relics(&mut self, account_id: &str, ids: &[String]) -> Result<()> {
        let tx = self.conn.transaction()?;
        for id in ids {
            tx.execute(
                "DELETE FROM relics WHERE account_id = ?1 AND id = ?2 AND equipped_by IS NULL",
                params![account_id, id],
            )?;
        }
        journal(&tx, "relic", account_id, "forget", Some(serde_json::to_string(ids)?))?;
        tx.commit()?;
        Ok(())
    }

    /// Le joueur a équipé ces reliques en jeu. Comme en jeu, une relique prise à
    /// un autre personnage est échangée contre celle qu'elle remplace.
    pub fn wear_relics(&mut self, account_id: &str, character_id: u32, ids: &[String]) -> Result<()> {
        let now = now_secs();
        let tx = self.conn.transaction()?;
        let mut touched = vec![character_id];
        for id in ids {
            let (slot, from): (String, Option<u32>) = tx
                .query_row(
                    "SELECT slot, equipped_by FROM relics WHERE account_id = ?1 AND id = ?2",
                    params![account_id, id],
                    |r| Ok((r.get(0)?, r.get(1)?)),
                )
                .optional()?
                .ok_or_else(|| Error::Invalid("cette relique n'est plus dans l'app : relance le calcul".into()))?;
            if from == Some(character_id) {
                continue;
            }
            touched.extend(from);
            for c in from.into_iter().chain([character_id]) {
                keep_first_build(&tx, account_id, c)?;
            }
            tx.execute(
                "UPDATE relics SET equipped_by = ?4, updated_at = ?5
                 WHERE account_id = ?1 AND equipped_by = ?2 AND slot = ?3",
                params![account_id, character_id, slot, from, now],
            )?;
            tx.execute(
                "UPDATE relics SET equipped_by = ?2, updated_at = ?3 WHERE id = ?1",
                params![id, character_id, now],
            )?;
        }
        touched.sort_unstable();
        touched.dedup();
        for c in touched {
            // Les stats lues à l'écran ne correspondent plus.
            tx.execute(
                "UPDATE characters SET stats = NULL, stats_at = NULL WHERE account_id = ?1 AND character_id = ?2",
                params![account_id, c],
            )?;
            record_build(&tx, account_id, c, Stamp::new(Source::Manuel, now))?;
        }
        journal(&tx, "relic", account_id, "wear", Some(serde_json::to_string(&(character_id, ids))?))?;
        tx.commit()?;
        Ok(())
    }
}

pub(super) fn insert_relic(
    tx: &Transaction,
    account_id: &str,
    equipped_by: Option<u32>,
    r: &Relic,
    stamp: Stamp,
) -> Result<()> {
    tx.execute(
        "INSERT INTO relics (id, account_id, equipped_by, piece_id, set_id, slot, rarity, level,
             main_property, main_value, subs, source, updated_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13)",
        params![
            new_id(),
            account_id,
            equipped_by,
            r.piece_id,
            r.set_id,
            r.slot.as_str(),
            r.rarity,
            r.level,
            r.main.property,
            r.main.value,
            serde_json::to_string(&r.subs)?,
            stamp.source,
            stamp.updated_at
        ],
    )?;
    Ok(())
}

/// Même relique, aux décimales que le jeu n'affiche pas près : la vitrine
/// donne les paliers exacts, l'écran des valeurs tronquées.
pub(super) fn same_relic(owned: &OwnedRelic, seen: &Relic) -> bool {
    let near = |property: &str, a: f64, b: f64| {
        let unit = if matches!(property, "HPDelta" | "AttackDelta" | "DefenceDelta" | "SpeedDelta") { 1.0 } else { 0.001 };
        (a - b).abs() < unit
    };
    owned.piece_id == seen.piece_id
        && owned.level == seen.level
        && owned.main.property == seen.main.property
        && owned.subs.len() == seen.subs.len()
        && seen.subs.iter().all(|s| {
            owned.subs.iter().any(|o| o.property == s.property && near(&s.property, o.value, s.value))
        })
}

/// Vrai si `seen` est la relique `owned`, montée depuis : une amélioration
/// ajoute une sous-stat ou en augmente une, sans jamais rien retirer.
pub(super) fn grew_into(owned: &OwnedRelic, seen: &Relic) -> bool {
    owned.piece_id == seen.piece_id
        && owned.level < seen.level
        && owned.main.property == seen.main.property
        && owned.subs.len() <= seen.subs.len()
        && owned.subs.iter().all(|o| {
            let unit = if o.property.ends_with("Delta") { 1.0 } else { 0.001 };
            seen.subs.iter().any(|s| s.property == o.property && s.value > o.value - unit)
        })
        // Autant d'améliorations tombées que de paliers franchis, pas plus.
        && seen.subs.iter().map(|s| s.rolls).sum::<u32>()
            <= owned.subs.iter().map(|s| s.rolls).sum::<u32>() + (seen.level - owned.level).div_ceil(3) + 1
}

pub(super) fn load_bag(conn: &Connection, account_id: &str, piece: Option<u32>) -> Result<Vec<OwnedRelic>> {
    let mut st = conn.prepare(
        "SELECT id, piece_id, set_id, slot, rarity, level, main_property, main_value, subs, source, updated_at
         FROM relics WHERE account_id = ?1 AND equipped_by IS NULL AND (?2 IS NULL OR piece_id = ?2)
         ORDER BY updated_at DESC, id DESC",
    )?;
    let rows = st.query_map(params![account_id, piece], |r| {
        let subs: String = r.get(8)?;
        Ok(OwnedRelic {
            id: r.get(0)?,
            piece_id: r.get(1)?,
            set_id: r.get(2)?,
            slot: r.get(3)?,
            rarity: r.get(4)?,
            level: r.get(5)?,
            main: Stat { property: r.get(6)?, value: r.get(7)? },
            subs: serde_json::from_str(&subs).unwrap_or_default(),
            stamp: Stamp { source: r.get(9)?, updated_at: r.get(10)? },
        })
    })?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

/// Une relique qu'on vient de voir portée n'est plus dans le sac.
pub(super) fn leave_bag(tx: &Transaction, account_id: &str, relic: &Relic) -> Result<()> {
    for b in load_bag(tx, account_id, Some(relic.piece_id))? {
        if same_relic(&b, relic) || grew_into(&b, relic) {
            tx.execute("DELETE FROM relics WHERE id = ?1", params![b.id])?;
        }
    }
    Ok(())
}

/// Équipe une relique vue à l'écran ; faux si elle y était déjà.
pub(super) fn equip_relic(tx: &Transaction, account_id: &str, c: &OwnedCharacter, relic: &Relic, now: u64) -> Result<bool> {
    let slot = relic.slot.as_str();
    if c.relics.iter().any(|r| r.slot == slot && same_relic(r, relic)) {
        return Ok(false);
    }
    // Celle qu'elle remplace rejoint le sac, sauf si c'est la même, montée depuis.
    for old in c.relics.iter().filter(|r| r.slot == slot) {
        if grew_into(old, relic) {
            tx.execute("DELETE FROM relics WHERE id = ?1", params![old.id])?;
        } else {
            tx.execute("UPDATE relics SET equipped_by = NULL, updated_at = ?2 WHERE id = ?1", params![old.id, now])?;
        }
    }
    leave_bag(tx, account_id, relic)?;
    // La même relique ne peut pas être portée par deux personnages : si elle
    // vient d'un autre, elle le quitte (avec ses valeurs exactes).
    for other in load_characters(tx, account_id, None)? {
        if other.character_id == c.character_id {
            continue;
        }
        if let Some(r) = other.relics.iter().find(|r| r.slot == slot && same_relic(r, relic)) {
            keep_first_build(tx, account_id, other.character_id)?;
            tx.execute(
                "UPDATE characters SET stats = NULL, stats_at = NULL WHERE id = ?1",
                params![other.id],
            )?;
            tx.execute(
                "UPDATE relics SET equipped_by = ?2, updated_at = ?3 WHERE id = ?1",
                params![r.id, c.character_id, now],
            )?;
            record_build(tx, account_id, other.character_id, Stamp::new(Source::Ecran, now))?;
            return Ok(true);
        }
    }
    insert_relic(tx, account_id, Some(c.character_id), relic, Stamp::new(Source::Ecran, now))?;
    Ok(true)
}
