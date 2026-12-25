//! Ce qui est lu à l'écran du jeu.

use super::builds::{drop_stale_stats, keep_first_build, record_build};
use super::characters::{load_characters, save_stats};
use super::relics::equip_relic;
use super::*;
use crate::screen::Reading;

impl Db {
    /// Enregistre une lecture confirmée. Seul ce qui a été vu est modifié.
    pub fn apply_reading(&mut self, account_id: &str, character_id: u32, reading: &Reading) -> Result<ReadingEffect> {
        let now = now_secs();
        let stamp = Stamp::new(Source::Ecran, now);
        let tx = self.conn.transaction()?;
        let current = load_characters(&tx, account_id, Some(character_id))?.pop();
        let Some(current) = current else {
            // Un personnage n'est ajouté que si son niveau est connu.
            let Reading::Summary { level, promotion, stats } = reading else {
                return Ok(ReadingEffect::NeedsSummary);
            };
            let id = new_id();
            tx.execute(
                "INSERT INTO characters (id, account_id, character_id, level, promotion, eidolon, source,
                     updated_at, stats, stats_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, 0, ?6, ?7, ?8, ?7)",
                params![id, account_id, character_id, level, promotion, stamp.source, now, serde_json::to_string(stats)?],
            )?;
            journal(&tx, "character", &id, "screen", Some(serde_json::to_string(reading)?))?;
            record_build(&tx, account_id, character_id, stamp)?;
            tx.commit()?;
            return Ok(ReadingEffect::Added);
        };

        keep_first_build(&tx, account_id, character_id)?;
        let id = &current.id;
        let changed = match reading {
            Reading::Summary { level, promotion, stats } => {
                // Les stats du résumé remplacent les précédentes ; celles qui ne
                // viennent que de la fenêtre détaillée ne valent plus si l'une
                // des autres a bougé.
                let known = current.stats.clone().unwrap_or_default();
                let same = stats.iter().all(|(k, v)| known.get(k) == Some(v));
                if !same {
                    save_stats(&tx, id, stats, now)?;
                }
                let raised = (current.level, current.promotion) != (*level, *promotion);
                if raised {
                    tx.execute(
                        "UPDATE characters SET level = ?2, promotion = ?3 WHERE id = ?1",
                        params![id, level, promotion],
                    )?;
                }
                raised || !same
            }
            Reading::Stats { stats } => {
                let mut merged = current.stats.clone().unwrap_or_default();
                merged.extend(stats.iter().map(|(k, v)| (k.clone(), *v)));
                let new = current.stats.as_ref() != Some(&merged);
                if new {
                    save_stats(&tx, id, &merged, now)?;
                }
                new
            }
            Reading::LightCone { light_cone } => {
                let new = light_cone.as_ref().map(OwnedLightCone::from);
                let lc = new.as_ref();
                tx.execute(
                    "UPDATE characters SET lc_id = ?2, lc_level = ?3, lc_promotion = ?4,
                         lc_superimposition = ?5
                     WHERE id = ?1",
                    params![
                        id,
                        lc.map(|l| l.id),
                        lc.map(|l| l.level),
                        lc.map(|l| l.promotion),
                        lc.map(|l| l.superimposition)
                    ],
                )?;
                current.light_cone != new
            }
            Reading::Eidolon { eidolon } => {
                tx.execute("UPDATE characters SET eidolon = ?2 WHERE id = ?1", params![id, eidolon])?;
                current.eidolon != *eidolon
            }
            Reading::ExEidolon { unlocked } => {
                tx.execute("UPDATE characters SET ex_eidolon = ?2 WHERE id = ?1", params![id, unlocked])?;
                current.upgrades.ex_eidolon != Some(*unlocked)
            }
            Reading::Traces { traces } => {
                // La vitrine donne aussi les petites traces : on les garde.
                let mut merged = current.traces.clone();
                for (point, level) in traces {
                    match merged.iter_mut().find(|t| t.0 == *point) {
                        Some(t) => t.1 = *level,
                        None => merged.push((*point, *level)),
                    }
                }
                tx.execute(
                    "UPDATE characters SET traces = ?2 WHERE id = ?1",
                    params![id, serde_json::to_string(&merged)?],
                )?;
                current.traces != merged
            }
            Reading::Relic { relic } => equip_relic(&tx, account_id, &current, relic, now)?,
        };
        if !changed {
            return Ok(ReadingEffect::Unchanged);
        }
        tx.execute(
            "UPDATE characters SET source = ?2, updated_at = ?3 WHERE id = ?1",
            params![id, stamp.source, now],
        )?;
        journal(&tx, "character", id, "screen", Some(serde_json::to_string(reading)?))?;
        if !matches!(reading, Reading::Summary { .. } | Reading::Stats { .. }) {
            drop_stale_stats(&tx, account_id, &current)?;
        }
        record_build(&tx, account_id, character_id, stamp)?;
        tx.commit()?;
        Ok(ReadingEffect::Updated)
    }
}
