//! Historique des builds.

use super::characters::load_characters;
use super::*;

impl Db {
    /// Historique des builds d'un personnage, du plus récent au plus ancien.
    pub fn builds(&self, account_id: &str, character_id: u32) -> Result<Vec<BuildEntry>> {
        let mut st = self.conn.prepare(
            "SELECT id, started_at, updated_at, source, data FROM builds
             WHERE account_id = ?1 AND character_id = ?2 ORDER BY started_at DESC, id DESC",
        )?;
        let rows = st.query_map(params![account_id, character_id], |r| {
            Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get::<_, String>(4)?))
        })?;
        rows.map(|row| {
            let (id, started_at, updated_at, source, data) = row?;
            let stamp = Stamp { source, updated_at };
            Ok(BuildEntry { id, started_at, stamp, data: serde_json::from_str(&data)? })
        })
        .collect()
    }

    pub fn delete_build(&mut self, account_id: &str, id: &str) -> Result<()> {
        self.conn.execute("DELETE FROM builds WHERE account_id = ?1 AND id = ?2", params![account_id, id])?;
        Ok(())
    }
}

/// Durée d'une séance : les changements rapprochés forment une seule étape.
const BUILD_SESSION: u64 = 30 * 60;

pub(super) fn build_of(c: &OwnedCharacter) -> BuildData {
    let mut traces = c.traces.clone();
    traces.sort_unstable();
    BuildData {
        level: c.level,
        eidolon: c.eidolon,
        upgrades: c.upgrades,
        light_cone: c.light_cone.clone(),
        traces,
        relics: c
            .relics
            .iter()
            .map(|r| BuildRelic {
                piece_id: r.piece_id,
                set_id: r.set_id,
                slot: r.slot.clone(),
                rarity: r.rarity,
                level: r.level,
                main: r.main.clone(),
                subs: r.subs.clone(),
            })
            .collect(),
        stats: c.stats.clone(),
    }
}

/// Vrai si `new` ne fait que compléter `old` : rien de connu n'a changé.
fn completes(old: &BuildData, new: &BuildData) -> bool {
    old.level == new.level
        // E0 est aussi la valeur par défaut d'un personnage ajouté à l'écran.
        && (old.eidolon == new.eidolon || old.eidolon == 0)
        && old.upgrades.or(new.upgrades) == new.upgrades
        && (old.light_cone.is_none() || old.light_cone == new.light_cone)
        && old.traces.iter().all(|t| new.traces.contains(t))
        && old.relics.iter().all(|r| new.relics.contains(r))
        && old.stats.iter().flatten().all(|(k, v)| new.stats.as_ref().is_some_and(|s| s.get(k) == Some(v)))
}

struct LastBuild {
    id: String,
    stamp: Stamp,
    changed: bool,
    data: BuildData,
}

fn last_build(tx: &Transaction, account_id: &str, character_id: u32) -> Result<Option<LastBuild>> {
    let row = tx
        .query_row(
            "SELECT id, updated_at, source, changed, data FROM builds
             WHERE account_id = ?1 AND character_id = ?2 ORDER BY started_at DESC, id DESC LIMIT 1",
            params![account_id, character_id],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get::<_, String>(4)?)),
        )
        .optional()?;
    row.map(|(id, updated_at, source, changed, data)| {
        let stamp = Stamp { source, updated_at };
        Ok(LastBuild { id, stamp, changed, data: serde_json::from_str(&data)? })
    })
    .transpose()
}

fn insert_build(
    tx: &Transaction,
    account_id: &str,
    character_id: u32,
    stamp: Stamp,
    changed: bool,
    data: &BuildData,
) -> Result<()> {
    tx.execute(
        "INSERT INTO builds (id, account_id, character_id, started_at, updated_at, source, changed, data)
         VALUES (?1, ?2, ?3, ?4, ?4, ?5, ?6, ?7)",
        params![new_id(), account_id, character_id, stamp.updated_at, stamp.source, changed, serde_json::to_string(data)?],
    )?;
    Ok(())
}

/// Avant une première modification, garde l'état existant comme point de départ.
pub(super) fn keep_first_build(tx: &Transaction, account_id: &str, character_id: u32) -> Result<()> {
    if last_build(tx, account_id, character_id)?.is_none() {
        if let Some(c) = load_characters(tx, account_id, Some(character_id))?.pop() {
            insert_build(tx, account_id, character_id, c.stamp, false, &build_of(&c))?;
        }
    }
    Ok(())
}

/// Oublie les stats finales si le build a changé depuis qu'elles ont été vues.
/// Découvrir une relique déjà portée ne compte pas comme un changement.
pub(super) fn drop_stale_stats(tx: &Transaction, account_id: &str, before: &OwnedCharacter) -> Result<()> {
    if before.stats.is_none() {
        return Ok(());
    }
    if let Some(after) = load_characters(tx, account_id, Some(before.character_id))?.pop() {
        if !completes(&build_of(before), &build_of(&after)) {
            tx.execute(
                "UPDATE characters SET stats = NULL, stats_at = NULL WHERE id = ?1",
                params![before.id],
            )?;
        }
    }
    Ok(())
}

/// Note l'état actuel dans l'historique. Une séance de réglages (six reliques
/// changées à la suite) compte pour une étape, pas pour six.
pub(super) fn record_build(tx: &Transaction, account_id: &str, character_id: u32, stamp: Stamp) -> Result<()> {
    let Some(c) = load_characters(tx, account_id, Some(character_id))?.pop() else { return Ok(()) };
    // Passé par le JSON comme l'état enregistré : relus, certains nombres
    // changent au dernier chiffre et feraient croire à un changement.
    let data: BuildData = serde_json::from_str(&serde_json::to_string(&build_of(&c))?)?;
    let Some(last) = last_build(tx, account_id, character_id)? else {
        return insert_build(tx, account_id, character_id, stamp, false, &data);
    };
    if last.data == data {
        return Ok(());
    }
    // Apprendre seulement l'Ex-eidolon ou le Novaflare n'est pas une étape de plus.
    let known = last.data.upgrades.or(data.upgrades);
    let learned = BuildData { upgrades: known, ..last.data.clone() };
    if known == data.upgrades && learned == data {
        tx.execute("UPDATE builds SET data = ?2 WHERE id = ?1", params![last.id, serde_json::to_string(&data)?])?;
        return Ok(());
    }
    let recent = stamp.updated_at.saturating_sub(last.stamp.updated_at) < BUILD_SESSION && last.stamp.source == stamp.source;
    if recent && (last.changed || completes(&last.data, &data)) {
        tx.execute(
            "UPDATE builds SET updated_at = ?2, data = ?3 WHERE id = ?1",
            params![last.id, stamp.updated_at, serde_json::to_string(&data)?],
        )?;
        return Ok(());
    }
    insert_build(tx, account_id, character_id, stamp, true, &data)
}
