//! Ce qui vient du compte HoYoLAB.

use super::builds::{build_of, drop_stale_stats, keep_first_build, record_build};
use super::characters::{load_characters, save_stats, write_character, State};
use super::relics::{grew_into, insert_relic, load_bag, same_relic};
use super::*;
use crate::hoyolab::chests::Chests;
use crate::hoyolab::{Characters, ReadCharacter, ReadRun, WarpRead};
use crate::screen::Stats;

fn warps_key(account_id: &str) -> String {
    format!("hoyolab.warps.{account_id}")
}

/// Hors de `hoyolab.*`, qui ne quitte pas ce PC : l'iPhone montre aussi ces nombres.
fn chests_key(account_id: &str) -> String {
    format!("map.chests.{account_id}")
}

impl Db {
    /// Coffres ouverts, zone par zone. L'interface lit le même réglage.
    pub fn chests(&self, account_id: &str) -> Result<Chests> {
        let saved = self.setting(&chests_key(account_id))?;
        Ok(saved.and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default())
    }

    pub fn set_chests(&self, account_id: &str, chests: &Chests) -> Result<()> {
        self.set_setting(&chests_key(account_id), &serde_json::to_string(chests)?)
    }

    /// Vœux lus sur HoYoLAB, par bannière.
    pub fn hoyolab_warps(&self, account_id: &str) -> Result<Vec<WarpRead>> {
        let saved = self.setting(&warps_key(account_id))?;
        Ok(saved.and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default())
    }

    /// Remplace les bannières lues ; les autres gardent leur dernière lecture.
    pub fn apply_hoyolab_warps(&mut self, account_id: &str, reads: &[WarpRead]) -> Result<()> {
        if reads.is_empty() {
            return Ok(());
        }
        let mut all = self.hoyolab_warps(account_id)?;
        all.retain(|w| !reads.iter().any(|r| r.pool == w.pool));
        all.extend_from_slice(reads);
        self.set_setting(&warps_key(account_id), &serde_json::to_string(&all)?)
    }

    /// Coche les succès obtenus d'après HoYoLAB et renvoie combien sont
    /// nouveaux. Ne décoche jamais rien, et garde les dates déjà notées.
    pub fn apply_hoyolab_achievements(&mut self, account_id: &str, done: &[u32]) -> Result<u32> {
        let known: std::collections::HashSet<u32> = self.achievements(account_id)?.into_iter().map(|a| a.0).collect();
        let fresh: Vec<u32> = done.iter().copied().filter(|id| !known.contains(id)).collect();
        if !fresh.is_empty() {
            self.set_achievements(account_id, &fresh, true)?;
        }
        Ok(fresh.len() as u32)
    }

    /// Enregistre les personnages lus sur HoYoLAB. Ceux qui n'y sont pas ne
    /// sont pas touchés, et rien n'est noté pour ceux qui n'ont pas changé.
    pub fn apply_hoyolab(&mut self, account_id: &str, read: &Characters) -> Result<ShowcaseReport> {
        let now = now_secs();
        let stamp = Stamp::new(Source::Hoyolab, now);
        let mut report = ShowcaseReport { skipped: read.skipped, ..Default::default() };
        let tx = self.conn.transaction()?;
        let before = load_characters(&tx, account_id, None)?;
        for c in &read.list {
            keep_first_build(&tx, account_id, c.state.id)?;
        }

        // Reliques : chacune est cherchée parmi celles déjà connues, dont les
        // valeurs peuvent être plus précises (vitrine).
        let seen: Vec<u32> = read.list.iter().map(|c| c.state.id).collect();
        let mut known: Vec<(Option<u32>, OwnedRelic)> = before
            .iter()
            .flat_map(|c| c.relics.iter().map(|r| (Some(c.character_id), r.clone())))
            .chain(load_bag(&tx, account_id, None)?.into_iter().map(|b| (None, b)))
            .collect();
        let mut fresh = Vec::new();
        for c in &read.list {
            for r in &c.state.relics {
                // De préférence celle que ce personnage porte déjà.
                let found = known
                    .iter()
                    .enumerate()
                    .filter(|(_, (_, k))| same_relic(k, r))
                    .max_by_key(|(_, (by, _))| *by == Some(c.state.id))
                    .map(|(i, _)| i);
                match found {
                    Some(i) => {
                        let (by, k) = known.swap_remove(i);
                        if by != Some(c.state.id) {
                            tx.execute(
                                "UPDATE relics SET equipped_by = ?2, updated_at = ?3 WHERE id = ?1",
                                params![k.id, c.state.id, now],
                            )?;
                        }
                    }
                    None => fresh.push((c.state.id, r)),
                }
                report.relics += 1;
            }
        }
        for (id, r) in fresh {
            // La même, montée depuis, remplace l'ancienne.
            if let Some(i) = known.iter().position(|(_, k)| grew_into(k, r)) {
                tx.execute("DELETE FROM relics WHERE id = ?1", params![known.swap_remove(i).1.id])?;
            }
            insert_relic(&tx, account_id, Some(id), r, stamp)?;
        }
        // Ce que ces personnages ne portent plus rejoint le sac, sauf un
        // emplacement que HoYoLAB n'a pas su donner.
        for (by, k) in known {
            let Some(by) = by.filter(|b| seen.contains(b)) else { continue };
            let state = &read.list.iter().find(|c| c.state.id == by).expect("personnage lu").state;
            if state.relics.iter().any(|r| r.slot.as_str() == k.slot) {
                tx.execute(
                    "UPDATE relics SET equipped_by = NULL, updated_at = ?2 WHERE id = ?1",
                    params![k.id, now],
                )?;
            }
        }

        for ReadCharacter { state: c, stats } in &read.list {
            let old = before.iter().find(|o| o.character_id == c.id);
            // L'ascension n'est pas donnée : au palier exact, on garde celle connue.
            let promotion = |level: u32, known: Option<(u32, u32)>| match known {
                Some((l, p)) if l == level => p,
                _ => promotion_for_level(level),
            };
            let level = promotion(c.level, old.map(|o| (o.level, o.promotion)));
            let lc = c.light_cone.as_ref().map(|l| OwnedLightCone {
                id: l.id,
                level: l.level,
                promotion: promotion(
                    l.level,
                    old.and_then(|o| o.light_cone.as_ref()).filter(|k| k.id == l.id).map(|k| (k.level, k.promotion)),
                ),
                superimposition: l.superimposition,
            });
            let mut traces = old.map(|o| o.traces.clone()).unwrap_or_default();
            for (point, lv) in &c.traces {
                match traces.iter_mut().find(|t| t.0 == *point) {
                    Some(t) => t.1 = *lv,
                    None => traces.push((*point, *lv)),
                }
            }
            let same = old.is_some_and(|o| {
                c.upgrades.or(o.upgrades) == o.upgrades
                    && (o.level, o.promotion, o.eidolon) == (c.level, level, c.eidolon) && o.light_cone == lc && o.traces == traces
            });
            let row_id = match old {
                Some(o) if same => o.id.clone(),
                _ => {
                    let state = State {
                        level: c.level,
                        promotion: level,
                        eidolon: c.eidolon,
                        upgrades: c.upgrades,
                        light_cone: lc.as_ref(),
                        traces: &traces,
                    };
                    write_character(&tx, account_id, c.id, old, &state, stamp)?
                }
            };
            // Aux arrondis près, les stats déjà vues à l'écran restent.
            let close = |known: &Stats| {
                stats.iter().all(|(k, v)| known.get(k).is_some_and(|o| (o - v).abs() < if *v > 20.0 { 1.0 } else { 0.0015 }))
            };
            match old {
                Some(o) if stats.is_empty() => drop_stale_stats(&tx, account_id, o)?,
                Some(o) if o.stats.as_ref().is_some_and(close) => {}
                _ if stats.is_empty() => {}
                _ => save_stats(&tx, &row_id, stats, now)?,
            }
            let after = load_characters(&tx, account_id, Some(c.id))?.pop();
            match (old, after) {
                (None, _) => report.added += 1,
                (Some(o), Some(a)) if build_of(o) != build_of(&a) => report.updated += 1,
                _ => continue,
            }
            tx.execute(
                "UPDATE characters SET source = ?2, updated_at = ?3 WHERE id = ?1",
                params![row_id, stamp.source, now],
            )?;
            journal(&tx, "character", &row_id, stamp.source.as_str(), Some(c.id.to_string()))?;
            record_build(&tx, account_id, c.id, stamp)?;
        }
        // Un personnage absent de la lecture a pu prêter une relique.
        for o in before.iter().filter(|o| !seen.contains(&o.character_id)) {
            drop_stale_stats(&tx, account_id, o)?;
            record_build(&tx, account_id, o.character_id, stamp)?;
        }
        tx.commit()?;
        Ok(report)
    }

    /// Enregistre les résultats lus sur HoYoLAB : un par étage et par rotation,
    /// remplacé s'il s'est amélioré. Renvoie le nombre de résultats nouveaux.
    pub fn apply_hoyolab_runs(&mut self, account_id: &str, read: &[ReadRun]) -> Result<u32> {
        let known = self.endgame_runs(account_id)?;
        let mut count = 0;
        for r in read {
            let mode = r.result.mode.as_str();
            let id = format!("hoyolab:{account_id}:{mode}:{}:{}", r.detail.season, r.detail.maze);
            let run = EndgameRun {
                id: id.clone(),
                at: r.at,
                source: Source::Hoyolab,
                checked: true,
                result: r.result.clone(),
                stars: Some(r.stars),
                teams: r.detail.nodes.iter().map(|n| n.team.iter().map(|f| f.id).collect()).collect(),
                detail: Some(r.detail.clone()),
            };
            // Inchangé, ou corrigé depuis par le joueur : on n'y touche pas.
            if known.iter().any(|k| k.id == id && k.detail == run.detail) {
                continue;
            }
            // Le même défi, déjà lu à l'écran quand il s'est terminé.
            let same = known.iter().find(|k| {
                k.source == Source::Ecran
                    && k.at.abs_diff(r.at) < 1800
                    && k.result.mode == r.result.mode
                    && (k.result.stage.is_none() || k.result.stage == r.result.stage)
                    && (k.result.cycles, k.result.score) == (r.result.cycles, r.result.score)
            });
            if let Some(k) = same {
                self.delete_endgame_run(account_id, &k.id)?;
            }
            self.write_run(account_id, &run)?;
            count += 1;
        }
        Ok(count)
    }
}
