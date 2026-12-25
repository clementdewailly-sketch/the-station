//! Équipes enregistrées par le joueur ou relevées dans les emplacements du jeu.

use super::*;

const MAX_SLOT: u32 = 99;

/// Le Pionnier et March 7th existent sous plusieurs identifiants, mais ne vont
/// qu'une fois dans une équipe.
fn person(id: u32) -> u32 {
    match id {
        8000.. => 8000,
        1224 => 1001,
        _ => id,
    }
}

fn check(characters: &[u32]) -> Result<()> {
    let twice = (1..characters.len()).any(|i| characters[..i].iter().any(|c| person(*c) == person(characters[i])));
    if characters.is_empty() || characters.len() > 4 || twice {
        return Err(Error::Invalid("une équipe compte de un à quatre personnages différents".into()));
    }
    Ok(())
}

/// Texte saisi, sans espaces autour et de longueur bornée.
fn text(s: &str, max: usize) -> String {
    s.trim().chars().take(max).collect()
}

impl Db {
    /// Favorites d'abord, puis les emplacements du jeu dans l'ordre, puis les plus récentes.
    pub fn teams(&self, account_id: &str) -> Result<Vec<Team>> {
        let mut st = self.conn.prepare(
            "SELECT id, name, game_slot, game_name, characters, note, favorite, created_at, source, updated_at
             FROM teams WHERE account_id = ?1
             ORDER BY favorite DESC, game_slot IS NULL, game_slot, created_at DESC, id DESC",
        )?;
        let rows = st.query_map(params![account_id], |r| {
            Ok((
                Team {
                    id: r.get(0)?,
                    name: r.get(1)?,
                    game_slot: r.get(2)?,
                    game_name: r.get(3)?,
                    characters: Vec::new(),
                    note: r.get(5)?,
                    favorite: r.get(6)?,
                    created_at: r.get(7)?,
                    stamp: Stamp::new(r.get(8)?, r.get(9)?),
                },
                r.get::<_, String>(4)?,
            ))
        })?;
        rows.map(|row| {
            let (team, characters) = row?;
            Ok(Team { characters: serde_json::from_str(&characters)?, ..team })
        })
        .collect()
    }

    /// Ajoute (identifiant vide) ou modifie une équipe. Les membres d'une équipe
    /// du jeu ne changent que par une lecture du jeu.
    pub fn save_team(&mut self, account_id: &str, team: &Team) -> Result<String> {
        let now = now_secs();
        let mut out = if team.id.is_empty() {
            Team { id: new_id(), game_slot: None, game_name: String::new(), created_at: now, ..team.clone() }
        } else {
            let known = self.teams(account_id)?.into_iter().find(|t| t.id == team.id);
            known.ok_or_else(|| Error::Invalid("cette équipe n'existe plus".into()))?
        };
        if out.game_slot.is_none() {
            check(&team.characters)?;
            out.characters.clone_from(&team.characters);
            out.stamp = Stamp::new(Source::Manuel, now);
        }
        out.name = text(&team.name, 40);
        out.note = text(&team.note, 500);
        out.favorite = team.favorite;
        self.write_team(account_id, &out)?;
        Ok(out.id)
    }

    /// Range l'équipe lue dans un emplacement du jeu. Le nom, la note et le favori
    /// du joueur restent. Sans personnage, l'emplacement est vide : l'équipe est
    /// retirée. Renvoie vrai si quelque chose a changé.
    pub fn save_game_team(&mut self, account_id: &str, slot: u32, name: Option<&str>, characters: &[u32]) -> Result<bool> {
        if !(1..=MAX_SLOT).contains(&slot) {
            return Err(Error::Invalid("emplacement d'équipe inconnu".into()));
        }
        let known = self.teams(account_id)?.into_iter().find(|t| t.game_slot == Some(slot));
        if characters.is_empty() {
            return known.map_or(Ok(false), |t| self.delete_team(account_id, &t.id).map(|()| true));
        }
        check(characters)?;
        let now = now_secs();
        let before = known.clone();
        let mut team = known.unwrap_or_else(|| Team {
            id: new_id(),
            name: String::new(),
            game_slot: Some(slot),
            game_name: String::new(),
            characters: Vec::new(),
            note: String::new(),
            favorite: false,
            created_at: now,
            stamp: Stamp::new(Source::Ecran, now),
        });
        team.characters = characters.to_vec();
        if let Some(name) = name {
            team.game_name = text(name, 40);
        }
        let changed = before.as_ref() != Some(&team);
        team.stamp = Stamp::new(Source::Ecran, now);
        self.write_team(account_id, &team)?;
        Ok(changed)
    }

    fn write_team(&mut self, account_id: &str, team: &Team) -> Result<()> {
        let tx = self.conn.transaction()?;
        tx.execute(
            "INSERT INTO teams (id, account_id, name, game_slot, game_name, characters, note, favorite, source, created_at, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)
             ON CONFLICT (id) DO UPDATE SET name = excluded.name, game_name = excluded.game_name,
                 characters = excluded.characters, note = excluded.note, favorite = excluded.favorite,
                 source = excluded.source, updated_at = excluded.updated_at
             WHERE account_id = excluded.account_id",
            params![
                team.id,
                account_id,
                team.name,
                team.game_slot,
                team.game_name,
                serde_json::to_string(&team.characters)?,
                team.note,
                team.favorite,
                team.stamp.source,
                team.created_at,
                team.stamp.updated_at
            ],
        )?;
        journal(&tx, "team", &team.id, "save", Some(serde_json::to_string(team)?))?;
        tx.commit()?;
        Ok(())
    }

    pub fn delete_team(&mut self, account_id: &str, id: &str) -> Result<()> {
        let tx = self.conn.transaction()?;
        tx.execute("DELETE FROM teams WHERE account_id = ?1 AND id = ?2", params![account_id, id])?;
        journal(&tx, "team", id, "delete", None)?;
        tx.commit()?;
        Ok(())
    }
}
