//! Personnages : liste, saisie à la main, vitrine.

use super::builds::{drop_stale_stats, keep_first_build, record_build};
use super::relics::{insert_relic, leave_bag};
use super::*;
use crate::enka::{Showcase, Stat, Upgrades};
use crate::screen::Stats;

impl Db {
    pub fn characters(&self, account_id: &str) -> Result<Vec<OwnedCharacter>> {
        load_characters(&self.conn, account_id, None)
    }

    /// Ajoute ou modifie un personnage à la main.
    pub fn save_character(&mut self, account_id: &str, input: &CharacterInput) -> Result<String> {
        if !(1..=80).contains(&input.level) {
            return Err(Error::Invalid("le niveau doit être compris entre 1 et 80".into()));
        }
        if input.eidolon > 6 {
            return Err(Error::Invalid("les eidolons vont de E0 à E6".into()));
        }
        if let Some(lc) = &input.light_cone {
            if !(1..=80).contains(&lc.level) || !(1..=5).contains(&lc.superimposition) {
                return Err(Error::Invalid(
                    "cône de lumière : niveau de 1 à 80, superposition de S1 à S5".into(),
                ));
            }
        }
        let stamp = Stamp::new(Source::Manuel, now_secs());
        let light_cone =
            input.light_cone.clone().map(|l| OwnedLightCone { promotion: promotion_for_level(l.level), ..l });
        let tx = self.conn.transaction()?;
        keep_first_build(&tx, account_id, input.character_id)?;
        let before = load_characters(&tx, account_id, Some(input.character_id))?.pop();
        let state = State {
            level: input.level,
            promotion: promotion_for_level(input.level),
            eidolon: input.eidolon,
            upgrades: input.upgrades,
            light_cone: light_cone.as_ref(),
            traces: before.as_ref().map_or(&[], |b| &b.traces),
        };
        let id = write_character(&tx, account_id, input.character_id, before.as_ref(), &state, stamp)?;
        journal(&tx, "character", &id, "save", Some(serde_json::to_string(input)?))?;
        if let Some(before) = &before {
            drop_stale_stats(&tx, account_id, before)?;
        }
        record_build(&tx, account_id, input.character_id, stamp)?;
        tx.commit()?;
        Ok(id)
    }

    pub fn delete_character(&mut self, account_id: &str, character_id: u32) -> Result<()> {
        let tx = self.conn.transaction()?;
        tx.execute(
            "DELETE FROM relics WHERE account_id = ?1 AND equipped_by = ?2",
            params![account_id, character_id],
        )?;
        tx.execute(
            "DELETE FROM characters WHERE account_id = ?1 AND character_id = ?2",
            params![account_id, character_id],
        )?;
        tx.execute(
            "DELETE FROM builds WHERE account_id = ?1 AND character_id = ?2",
            params![account_id, character_id],
        )?;
        journal(&tx, "character", &character_id.to_string(), "delete", Some(account_id.to_string()))?;
        tx.commit()?;
        Ok(())
    }

    /// Enregistre une vitrine Enka : profil, personnages affichés et leurs reliques.
    /// Les personnages absents de la vitrine ne sont pas touchés.
    pub fn apply_showcase(&mut self, account_id: &str, sc: &Showcase) -> Result<ShowcaseReport> {
        let now = now_secs();
        let stamp = Stamp::new(Source::Enka, now);
        let mut report = ShowcaseReport { skipped: sc.skipped, ..Default::default() };
        let tx = self.conn.transaction()?;
        tx.execute(
            "UPDATE accounts SET nickname = ?2, level = ?3, world_level = ?4, signature = ?5,
                 achievement_count = CASE WHEN ?6 > 0 THEN ?6 ELSE achievement_count END, character_count = ?7, showcase_at = ?8,
                 showcase_next_at = ?9, updated_at = ?8
             WHERE id = ?1",
            params![
                account_id,
                sc.nickname,
                sc.level,
                sc.world_level,
                sc.signature,
                sc.achievement_count,
                sc.character_count,
                now,
                now + sc.ttl,
            ],
        )?;
        for c in &sc.characters {
            keep_first_build(&tx, account_id, c.id)?;
            let before = load_characters(&tx, account_id, Some(c.id))?.pop();
            let light_cone = c.light_cone.as_ref().map(OwnedLightCone::from);
            let state = State {
                level: c.level,
                promotion: c.promotion,
                eidolon: c.eidolon,
                upgrades: c.upgrades,
                light_cone: light_cone.as_ref(),
                traces: &c.traces,
            };
            let row_id = write_character(&tx, account_id, c.id, before.as_ref(), &state, stamp)?;
            *if before.is_some() { &mut report.updated } else { &mut report.added } += 1;
            journal(&tx, "character", &row_id, "showcase", Some(c.id.to_string()))?;

            // Les reliques portées par ce personnage sont remplacées par celles de la vitrine.
            // Celles qui ont disparu rejoignent le sac.
            tx.execute(
                "UPDATE relics SET equipped_by = NULL, updated_at = ?3 WHERE account_id = ?1 AND equipped_by = ?2",
                params![account_id, c.id, now],
            )?;
            for r in &c.relics {
                insert_relic(&tx, account_id, Some(c.id), r, stamp)?;
                report.relics += 1;
            }
            if let Some(before) = &before {
                drop_stale_stats(&tx, account_id, before)?;
            }
            record_build(&tx, account_id, c.id, stamp)?;
        }
        // Une fois tout le monde habillé : une relique passée d'un personnage à
        // l'autre, ou restée en place, n'est pas dans le sac.
        for r in sc.characters.iter().flat_map(|c| &c.relics) {
            leave_bag(&tx, account_id, r)?;
        }
        tx.commit()?;
        Ok(report)
    }
}

/// Niveau d'ascension minimal correspondant à un niveau (palier 20, 30… 70).
pub fn promotion_for_level(level: u32) -> u32 {
    match level {
        0..=20 => 0,
        21..=30 => 1,
        31..=40 => 2,
        41..=50 => 3,
        51..=60 => 4,
        61..=70 => 5,
        _ => 6,
    }
}


/// Ce qui change d'un coup quand un personnage est relu en entier.
pub(super) struct State<'a> {
    pub level: u32,
    pub promotion: u32,
    pub eidolon: u32,
    /// Ce qui est inconnu ici laisse en place ce qui était connu.
    pub upgrades: Upgrades,
    pub light_cone: Option<&'a OwnedLightCone>,
    pub traces: &'a [(u32, u32)],
}

/// Ajoute un personnage, ou remplace son état ; rend son identifiant.
pub(super) fn write_character(
    tx: &Transaction,
    account_id: &str,
    character_id: u32,
    before: Option<&OwnedCharacter>,
    s: &State,
    stamp: Stamp,
) -> Result<String> {
    let id = before.map_or_else(new_id, |b| b.id.clone());
    let upgrades = s.upgrades.or(before.map(|b| b.upgrades).unwrap_or_default());
    tx.execute(
        "INSERT INTO characters (id, account_id, character_id, level, promotion, eidolon,
             lc_id, lc_level, lc_promotion, lc_superimposition, traces, source, updated_at,
             ex_eidolon, novaflare)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15)
         ON CONFLICT (id) DO UPDATE SET level = excluded.level, promotion = excluded.promotion,
             eidolon = excluded.eidolon, lc_id = excluded.lc_id, lc_level = excluded.lc_level,
             lc_promotion = excluded.lc_promotion, lc_superimposition = excluded.lc_superimposition,
             traces = excluded.traces, source = excluded.source, updated_at = excluded.updated_at,
             ex_eidolon = excluded.ex_eidolon, novaflare = excluded.novaflare",
        params![
            id,
            account_id,
            character_id,
            s.level,
            s.promotion,
            s.eidolon,
            s.light_cone.map(|l| l.id),
            s.light_cone.map(|l| l.level),
            s.light_cone.map(|l| l.promotion),
            s.light_cone.map(|l| l.superimposition),
            serde_json::to_string(s.traces)?,
            stamp.source,
            stamp.updated_at,
            upgrades.ex_eidolon,
            upgrades.novaflare
        ],
    )?;
    Ok(id)
}

fn slot_order(slot: &str) -> u8 {
    match slot {
        "head" => 0,
        "hands" => 1,
        "body" => 2,
        "feet" => 3,
        "sphere" => 4,
        "rope" => 5,
        _ => 6,
    }
}

/// Personnages d'un compte (ou un seul), avec leurs reliques.
pub(super) fn load_characters(conn: &Connection, account_id: &str, only: Option<u32>) -> Result<Vec<OwnedCharacter>> {
    let mut st = conn.prepare(
        "SELECT id, character_id, level, promotion, eidolon, lc_id, lc_level, lc_promotion,
                lc_superimposition, traces, source, updated_at, stats, stats_at,
                ex_eidolon, novaflare
         FROM characters WHERE account_id = ?1 AND (?2 IS NULL OR character_id = ?2)",
    )?;
    let rows = st.query_map(params![account_id, only], |r| {
        let lc_id: Option<u32> = r.get(5)?;
        let traces: String = r.get(9)?;
        Ok(OwnedCharacter {
            id: r.get(0)?,
            character_id: r.get(1)?,
            level: r.get(2)?,
            promotion: r.get(3)?,
            eidolon: r.get(4)?,
            upgrades: Upgrades { ex_eidolon: r.get(14)?, novaflare: r.get(15)? },
            light_cone: match lc_id {
                Some(id) => Some(OwnedLightCone {
                    id,
                    level: r.get::<_, Option<u32>>(6)?.unwrap_or(1),
                    promotion: r.get::<_, Option<u32>>(7)?.unwrap_or(0),
                    superimposition: r.get::<_, Option<u32>>(8)?.unwrap_or(1),
                }),
                None => None,
            },
            traces: serde_json::from_str(&traces).unwrap_or_default(),
            relics: Vec::new(),
            stamp: Stamp { source: r.get(10)?, updated_at: r.get(11)? },
            stats: r.get::<_, Option<String>>(12)?.and_then(|s| serde_json::from_str(&s).ok()),
            stats_at: r.get(13)?,
        })
    })?;
    let mut list: Vec<OwnedCharacter> = rows.collect::<rusqlite::Result<_>>()?;

    // Une seule requête pour toutes les reliques équipées, puis répartition.
    let mut st = conn.prepare(
        "SELECT id, equipped_by, piece_id, set_id, slot, rarity, level, main_property,
                main_value, subs, source, updated_at
         FROM relics WHERE account_id = ?1 AND equipped_by IS NOT NULL
             AND (?2 IS NULL OR equipped_by = ?2)",
    )?;
    let relics = st.query_map(params![account_id, only], |r| {
        let subs: String = r.get(9)?;
        Ok((
            r.get::<_, u32>(1)?,
            OwnedRelic {
                id: r.get(0)?,
                piece_id: r.get(2)?,
                set_id: r.get(3)?,
                slot: r.get(4)?,
                rarity: r.get(5)?,
                level: r.get(6)?,
                main: Stat { property: r.get(7)?, value: r.get(8)? },
                subs: serde_json::from_str(&subs).unwrap_or_default(),
                stamp: Stamp { source: r.get(10)?, updated_at: r.get(11)? },
            },
        ))
    })?;
    for row in relics {
        let (owner, relic) = row?;
        if let Some(c) = list.iter_mut().find(|c| c.character_id == owner) {
            c.relics.push(relic);
        }
    }
    for c in &mut list {
        c.relics.sort_by_key(|r| slot_order(&r.slot));
    }
    Ok(list)
}


pub(super) fn save_stats(tx: &Transaction, id: &str, stats: &Stats, now: u64) -> Result<()> {
    tx.execute(
        "UPDATE characters SET stats = ?2, stats_at = ?3 WHERE id = ?1",
        params![id, serde_json::to_string(stats)?, now],
    )?;
    Ok(())
}
