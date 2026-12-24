//! Noms du jeu reconnus à l'écran, en français et en anglais.

use std::collections::HashMap;

use serde::{Deserialize, Serialize};

use super::text::{best, normalize, similarity};
use crate::catalogue::{Catalogue, Slot};

/// Noms d'une autre langue du jeu (identifiant → nom).
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ExtraNames {
    #[serde(default)]
    characters: HashMap<String, String>,
    #[serde(default)]
    light_cones: HashMap<String, String>,
    #[serde(default)]
    relics: HashMap<String, String>,
    #[serde(default)]
    relic_sets: HashMap<String, String>,
    #[serde(default)]
    paths: HashMap<String, String>,
    #[serde(default)]
    achievements: HashMap<String, String>,
}

impl ExtraNames {
    /// Ajoute les noms d'une autre liste ; ceux déjà connus restent.
    pub fn extend(&mut self, other: &ExtraNames) {
        let pairs = [
            (&mut self.characters, &other.characters),
            (&mut self.light_cones, &other.light_cones),
            (&mut self.relics, &other.relics),
            (&mut self.relic_sets, &other.relic_sets),
            (&mut self.paths, &other.paths),
            (&mut self.achievements, &other.achievements),
        ];
        for (mine, theirs) in pairs {
            for (id, name) in theirs {
                mine.entry(id.clone()).or_insert_with(|| name.clone());
            }
        }
    }
}

impl ExtraNames {
    /// Ajoute les noms d'une autre liste ; ceux déjà connus restent.
    pub fn extend(&mut self, other: &ExtraNames) {
        let pairs = [
            (&mut self.characters, &other.characters),
            (&mut self.light_cones, &other.light_cones),
            (&mut self.relics, &other.relics),
            (&mut self.relic_sets, &other.relic_sets),
            (&mut self.paths, &other.paths),
        ];
        for (mine, theirs) in pairs {
            for (id, name) in theirs {
                mine.entry(id.clone()).or_insert_with(|| name.clone());
            }
        }
    }
}

/// Personnage désigné par l'en-tête de la fiche.
#[derive(Debug, Clone, PartialEq)]
pub enum Who {
    Character(u32),
    /// Voie jouable par le Pionnier, avec un nom qui n'est pas celui d'un
    /// autre personnage : sans doute le pseudo du joueur.
    MaybeTrailblazer { name: String, path: String },
}

pub struct Names {
    /// (nom normalisé, identifiant, voie)
    characters: Vec<(String, u32, String)>,
    light_cones: Vec<(String, u32)>,
    /// (nom normalisé, (ensemble, emplacement))
    relics: Vec<(String, (u32, Slot))>,
    relic_sets: Vec<(String, u32)>,
    paths: Vec<(String, String)>,
    /// Titres des succès, sans ceux que plusieurs succès partagent.
    achievements: HashMap<String, u32>,
    /// Identifiants du Pionnier : (identifiant, voie).
    trailblazers: Vec<(u32, String)>,
    /// Pseudos connus du joueur, normalisés.
    pub nicknames: Vec<String>,
}

fn push<T: PartialEq>(list: &mut Vec<(String, T)>, name: &str, value: T) {
    let entry = (normalize(name), value);
    if !entry.0.is_empty() && !list.contains(&entry) {
        list.push(entry);
    }
}

impl Names {
    pub fn new(cat: &Catalogue, extra: &ExtraNames) -> Self {
        let mut n = Names {
            characters: Vec::new(),
            light_cones: Vec::new(),
            relics: Vec::new(),
            relic_sets: Vec::new(),
            paths: Vec::new(),
            achievements: HashMap::new(),
            trailblazers: Vec::new(),
            nicknames: Vec::new(),
        };
        let of = |map: &HashMap<String, String>, id: u32| map.get(&id.to_string()).cloned().unwrap_or_default();
        for c in &cat.pack.characters {
            if c.id >= 8000 {
                n.trailblazers.push((c.id, c.path.clone()));
                continue;
            }
            for name in [c.name.clone(), of(&extra.characters, c.id)] {
                let entry = (normalize(&name), c.id, c.path.clone());
                if !entry.0.is_empty() && !n.characters.contains(&entry) {
                    n.characters.push(entry);
                }
            }
        }
        for l in &cat.pack.light_cones {
            push(&mut n.light_cones, &l.name, l.id);
            push(&mut n.light_cones, &of(&extra.light_cones, l.id), l.id);
        }
        // Les pièces portent le même nom à toutes les raretés : une entrée suffit.
        let mut seen = std::collections::HashSet::new();
        for r in &cat.pack.relics {
            for name in [r.name.clone(), of(&extra.relics, r.id)] {
                let key = normalize(&name);
                if !key.is_empty() && seen.insert((key.clone(), r.set_id, r.slot)) {
                    n.relics.push((key, (r.set_id, r.slot)));
                }
            }
        }
        for s in &cat.pack.relic_sets {
            push(&mut n.relic_sets, &s.name, s.id);
            push(&mut n.relic_sets, &of(&extra.relic_sets, s.id), s.id);
        }
        for p in &cat.pack.paths {
            for name in [&p.name, &p.text, &p.id] {
                push(&mut n.paths, name, p.id.clone());
            }
            if let Some(name) = extra.paths.get(&p.id) {
                push(&mut n.paths, name, p.id.clone());
            }
        }
        // Un titre porté par deux succès ne dit pas lequel est accompli.
        let mut shared = std::collections::HashSet::new();
        for a in &cat.pack.achievements {
            for name in [a.title.clone(), of(&extra.achievements, a.id)] {
                let key = normalize(&name);
                if key.is_empty() || shared.contains(&key) {
                    continue;
                }
                if n.achievements.insert(key.clone(), a.id).is_some_and(|other| other != a.id) {
                    n.achievements.remove(&key);
                    shared.insert(key);
                }
            }
        }
        n
    }

    /// Succès de ce titre. Il y en a deux mille, dont beaucoup se ressemblent :
    /// une seule faute de lecture est admise, dans un titre assez long.
    pub fn achievement(&self, title: &str) -> Option<u32> {
        let text = normalize(title);
        if let Some(id) = self.achievements.get(&text) {
            return Some(*id);
        }
        let len = text.chars().count();
        if len < 10 {
            return None;
        }
        let min = 1.0 - 1.01 / len as f32;
        let near = self.achievements.iter().filter(|(t, _)| t.len().abs_diff(text.len()) <= 2);
        let mut close = near.filter(|(t, _)| similarity(t, &text) >= min).map(|(_, id)| *id);
        let id = close.next()?;
        close.all(|other| other == id).then_some(id)
    }

    pub fn path(&self, text: &str) -> Option<&str> {
        best(text, self.paths.iter().map(|(n, p)| (n.as_str(), p.as_str())), 0.72)
    }

    /// Personnage d'une voie donnée. Le nom peut être coupé s'il est long.
    pub fn character(&self, path: &str, name: &str) -> Option<Who> {
        let text = normalize(name);
        if text.chars().count() < 2 {
            return None;
        }
        if self.nicknames.contains(&text) {
            if let Some(w) = self.trailblazer(path, name) {
                return Some(w);
            }
        }
        let same_path = || self.characters.iter().filter(|c| c.2 == path);
        if let Some(id) = best(name, same_path().map(|(n, id, _)| (n.as_str(), *id)), 0.7) {
            return Some(Who::Character(id));
        }
        if text.len() >= 8 {
            let mut cut = same_path().filter(|c| {
                c.0.len() > text.len() && c.0.is_char_boundary(text.len()) && similarity(&c.0[..text.len()], &text) > 0.85
            });
            if let (Some(c), None) = (cut.next(), cut.next()) {
                return Some(Who::Character(c.1));
            }
        }
        // Un nom lu presque juste n'est pas un pseudo : on attend une meilleure image.
        let close = same_path().any(|c| similarity(&c.0, &text) > 0.45);
        if close {
            None
        } else {
            self.trailblazer(path, name)
        }
    }

    fn trailblazer(&self, path: &str, name: &str) -> Option<Who> {
        self.trailblazers
            .iter()
            .any(|(_, p)| p == path)
            .then(|| Who::MaybeTrailblazer { name: name.trim().to_string(), path: path.to_string() })
    }

    /// Personnages qui portent ce nom dans la liste de l'équipe, où la voie
    /// n'est pas indiquée.
    pub fn on_team(&self, name: &str, female: bool) -> Option<Vec<u32>> {
        if self.nicknames.contains(&normalize(name)) {
            return Some(self.trailblazers.iter().filter(|(id, _)| (id % 2 == 0) == female).map(|t| t.0).collect());
        }
        // Un même nom peut désigner plusieurs personnages (March 7th) : ils ne
        // se font pas concurrence.
        let first = |n: &str| self.characters.iter().find(|c| c.0 == n).map_or(0, |c| c.1);
        let id = best(name, self.characters.iter().map(|(n, _, _)| (n.as_str(), first(n))), 0.8)?;
        let key = &self.characters.iter().find(|c| c.1 == id)?.0;
        let mut ids: Vec<u32> = self.characters.iter().filter(|c| c.0 == *key).map(|c| c.1).collect();
        ids.dedup();
        Some(ids)
    }

    /// Identifiant du Pionnier pour une voie. Les identifiants impairs sont le
    /// Pionnier, les pairs la Pionnière.
    pub fn trailblazer_id(&self, path: &str, female: bool) -> Option<u32> {
        self.trailblazers.iter().find(|(id, p)| p == path && (id % 2 == 0) == female).map(|(id, _)| *id)
    }

    pub fn light_cone(&self, name: &str) -> Option<u32> {
        best(name, self.light_cones.iter().map(|(n, id)| (n.as_str(), *id)), 0.72)
    }

    pub fn relic(&self, name: &str) -> Option<(u32, Slot)> {
        best(name, self.relics.iter().map(|(n, v)| (n.as_str(), *v)), 0.72)
    }

    pub fn relic_set(&self, name: &str) -> Option<u32> {
        best(name, self.relic_sets.iter().map(|(n, id)| (n.as_str(), *id)), 0.75)
    }
}
