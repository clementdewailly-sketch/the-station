//! Équipes vues, fin de jeu et modes à construction de partie.

use super::*;
use crate::screen::EndgameResult;

impl Db {
    /// Tranche entre les personnages de même nom : celui que le compte possède
    /// et qui a été vu le plus récemment, sinon le premier.
    pub fn resolve_lineup(&self, account_id: &str, team: &[Vec<u32>]) -> Result<Vec<u32>> {
        let mut st = self
            .conn
            .prepare("SELECT updated_at FROM characters WHERE account_id = ?1 AND character_id = ?2")?;
        let mut out = Vec::with_capacity(team.len());
        for candidates in team {
            let mut chosen: Option<(u32, Option<u64>)> = None;
            for id in candidates {
                let seen: Option<u64> = st.query_row(params![account_id, id], |r| r.get(0)).optional()?;
                if chosen.is_none_or(|(_, best)| seen > best) {
                    chosen = Some((*id, seen));
                }
            }
            out.extend(chosen.map(|c| c.0));
        }
        Ok(out)
    }

    /// Note une équipe vue en jeu. Renvoie vrai si elle est nouvelle.
    pub fn record_lineup(&mut self, account_id: &str, team: &[u32]) -> Result<bool> {
        let now = now_secs();
        let mut members = team.to_vec();
        members.sort_unstable();
        let members = serde_json::to_string(&members)?;
        let updated = self.conn.execute(
            "UPDATE lineups SET last_at = ?3, characters = ?4 WHERE account_id = ?1 AND members = ?2",
            params![account_id, members, now, serde_json::to_string(team)?],
        )?;
        if updated > 0 {
            return Ok(false);
        }
        self.conn.execute(
            "INSERT INTO lineups (account_id, members, characters, first_at, last_at) VALUES (?1, ?2, ?3, ?4, ?4)",
            params![account_id, members, serde_json::to_string(team)?, now],
        )?;
        Ok(true)
    }

    /// Équipes vues en jeu, de la plus récente à la plus ancienne.
    pub fn lineups(&self, account_id: &str) -> Result<Vec<SeenLineup>> {
        let mut st = self.conn.prepare(
            "SELECT members, characters, first_at, last_at FROM lineups WHERE account_id = ?1
             ORDER BY last_at DESC, members",
        )?;
        let rows = st.query_map(params![account_id], |r| {
            Ok((r.get(0)?, r.get::<_, String>(1)?, r.get(2)?, r.get(3)?))
        })?;
        rows.map(|row| {
            let (id, characters, first_at, last_at) = row?;
            Ok(SeenLineup { id, characters: serde_json::from_str(&characters)?, first_at, last_at })
        })
        .collect()
    }

    pub fn delete_lineup(&mut self, account_id: &str, id: &str) -> Result<()> {
        self.conn.execute("DELETE FROM lineups WHERE account_id = ?1 AND members = ?2", params![account_id, id])?;
        Ok(())
    }


    pub fn endgame_runs(&self, account_id: &str) -> Result<Vec<EndgameRun>> {
        let mut st = self.conn.prepare(
            "SELECT id, at, source, checked, data FROM endgame_runs WHERE account_id = ?1
             ORDER BY at DESC, id DESC",
        )?;
        let rows = st.query_map(params![account_id], |r| {
            Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get::<_, String>(4)?))
        })?;
        rows.map(|row| {
            let (id, at, source, checked, data) = row?;
            let RunData { result, stars, teams, detail } = serde_json::from_str(&data)?;
            Ok(EndgameRun { id, at, source, checked, result, stars, teams, detail })
        })
        .collect()
    }

    /// Ajoute un résultat lu à l'écran. Renvoie `None` s'il vient d'être
    /// enregistré (même écran affiché deux fois).
    pub fn add_endgame_run(
        &mut self,
        account_id: &str,
        result: &EndgameResult,
        teams: Vec<Vec<u32>>,
    ) -> Result<Option<String>> {
        let now = now_secs();
        let recent = self.endgame_runs(account_id)?;
        if recent.iter().any(|r| now.saturating_sub(r.at) < 120 && r.result == *result) {
            return Ok(None);
        }
        let run = EndgameRun {
            id: new_id(),
            at: now,
            source: Source::Ecran,
            checked: false,
            result: result.clone(),
            stars: None,
            teams,
            detail: None,
        };
        self.write_run(account_id, &run)?;
        Ok(Some(run.id))
    }

    /// Ajoute (identifiant vide) ou corrige un résultat à la main.
    pub fn save_endgame_run(&mut self, account_id: &str, run: &EndgameRun) -> Result<String> {
        if run.stars.is_some_and(|s| s > 9) || run.result.stage.is_some_and(|s| s > 99) || run.result.nodes.len() > 6 {
            return Err(Error::Invalid("résultat de fin de jeu : étoiles, étage ou nœuds hors limites".into()));
        }
        let mut run = run.clone();
        run.checked = true;
        if run.id.is_empty() {
            run.id = new_id();
            run.source = Source::Manuel;
        }
        if run.at == 0 {
            run.at = now_secs();
        }
        self.write_run(account_id, &run)?;
        Ok(run.id)
    }

    pub(super) fn write_run(&mut self, account_id: &str, run: &EndgameRun) -> Result<()> {
        let data = serde_json::to_string(&RunData {
            result: run.result.clone(),
            stars: run.stars,
            teams: run.teams.clone(),
            detail: run.detail.clone(),
        })?;
        let tx = self.conn.transaction()?;
        tx.execute(
            "INSERT INTO endgame_runs (id, account_id, at, mode, source, checked, data)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)
             ON CONFLICT (id) DO UPDATE SET at = excluded.at, mode = excluded.mode,
                 checked = excluded.checked, data = excluded.data
             WHERE account_id = excluded.account_id",
            params![run.id, account_id, run.at, run.result.mode.as_str(), run.source, run.checked, data],
        )?;
        journal(&tx, "endgame", &run.id, "save", Some(data))?;
        tx.commit()?;
        Ok(())
    }

    pub fn delete_endgame_run(&mut self, account_id: &str, id: &str) -> Result<()> {
        let tx = self.conn.transaction()?;
        tx.execute("DELETE FROM endgame_runs WHERE account_id = ?1 AND id = ?2", params![account_id, id])?;
        journal(&tx, "endgame", id, "delete", None)?;
        tx.commit()?;
        Ok(())
    }


    /// Ce que le joueur a noté pour un mode, du plus récent au plus ancien.
    pub fn mode_entries(&self, account_id: &str, mode: &str) -> Result<Vec<ModeEntry>> {
        let mut st = self.conn.prepare(
            "SELECT id, mode, kind, at, data FROM mode_entries WHERE account_id = ?1 AND mode = ?2
             ORDER BY at DESC, id DESC",
        )?;
        let rows = st.query_map(params![account_id, mode], |r| {
            Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get::<_, String>(4)?))
        })?;
        rows.map(|row| {
            let (id, mode, kind, at, data) = row?;
            Ok(ModeEntry { id, mode, kind, at, data: serde_json::from_str(&data)? })
        })
        .collect()
    }

    /// Ajoute (identifiant vide) ou remplace une entrée.
    pub fn save_mode_entry(&mut self, account_id: &str, entry: &ModeEntry) -> Result<String> {
        let kinds: &[&str] = match entry.mode.as_str() {
            "universe" | "currency" => &["run", "plan", "goal"],
            // Carte : les points trouvés, une entrée par zone.
            "map" => &["found"],
            _ => &[],
        };
        if !kinds.contains(&entry.kind.as_str()) {
            return Err(Error::Invalid("mode ou type d'entrée inconnu".into()));
        }
        let data = serde_json::to_string(&entry.data)?;
        if !entry.data.is_object() || data.len() > 20_000 {
            return Err(Error::Invalid("entrée illisible ou trop longue".into()));
        }
        let id = if entry.id.is_empty() { new_id() } else { entry.id.clone() };
        let at = if entry.at == 0 { now_secs() } else { entry.at };
        let tx = self.conn.transaction()?;
        tx.execute(
            "INSERT INTO mode_entries (id, account_id, mode, kind, at, data) VALUES (?1, ?2, ?3, ?4, ?5, ?6)
             ON CONFLICT (id) DO UPDATE SET at = excluded.at, data = excluded.data
             WHERE account_id = excluded.account_id",
            params![id, account_id, entry.mode, entry.kind, at, data],
        )?;
        journal(&tx, "mode", &id, "save", Some(data))?;
        tx.commit()?;
        Ok(id)
    }

    pub fn delete_mode_entry(&mut self, account_id: &str, id: &str) -> Result<()> {
        let tx = self.conn.transaction()?;
        tx.execute("DELETE FROM mode_entries WHERE account_id = ?1 AND id = ?2", params![account_id, id])?;
        journal(&tx, "mode", id, "delete", None)?;
        tx.commit()?;
        Ok(())
    }
}
