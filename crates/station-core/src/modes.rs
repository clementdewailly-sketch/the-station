//! Univers parallèle et Guerres des monnaies : paquet de la saison en cours.
//!
//! Construit par `tools/modes/construire.mjs`, embarqué puis tenu à jour comme
//! les kits. L'interface lit le paquet tel quel ; le cœur vérifie seulement
//! qu'il est cohérent avant de le mettre en service.

use std::collections::HashSet;

use serde::{Deserialize, Serialize};

use crate::error::{Error, Result};

/// Version du format de paquet. À incrémenter si la structure change.
pub const MODES_FORMAT: u32 = 1;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ModesInfo {
    pub format: u32,
    pub source: String,
    pub revision: String,
    pub built_at: u64,
    pub fingerprint: String,
}

#[derive(Deserialize)]
struct Tier {
    at: u32,
}

#[derive(Deserialize)]
struct Bond {
    id: u32,
    tiers: Vec<Tier>,
}

#[derive(Deserialize)]
struct Unit {
    id: u32,
    cost: u32,
    bonds: Vec<u32>,
    equips: Vec<u32>,
}

#[derive(Deserialize)]
struct Item {
    id: u32,
}

#[derive(Deserialize)]
struct Level {
    size: u32,
    odds: Vec<u32>,
}

#[derive(Deserialize)]
struct Currency {
    units: Vec<Unit>,
    bonds: Vec<Bond>,
    items: Vec<Item>,
    levels: Vec<Level>,
}

#[derive(Deserialize)]
struct PathOfBlessings {
    id: u32,
}

#[derive(Deserialize)]
struct Equation {
    id: u32,
    rank: u32,
    needs: Vec<(u32, u32)>,
}

#[derive(Deserialize)]
struct Week {
    begin: String,
    equations: Vec<u32>,
}

#[derive(Deserialize)]
struct Universe {
    paths: Vec<PathOfBlessings>,
    equations: Vec<Equation>,
    weeks: Vec<Week>,
}

#[derive(Deserialize)]
struct Pack {
    info: ModesInfo,
    currency: Currency,
    universe: Universe,
}

/// Vérifie un paquet et renvoie sa fiche d'identité.
pub fn check(json: &[u8]) -> Result<ModesInfo> {
    let pack: Pack = serde_json::from_slice(json)?;
    let bad = |what: &str| Err(Error::Invalid(format!("paquet des modes incohérent : {what}")));
    if pack.info.format != MODES_FORMAT {
        return Err(Error::Invalid(format!(
            "paquet des modes au format {}, l'app attend le format {MODES_FORMAT}",
            pack.info.format
        )));
    }
    let Currency { units, bonds, items, levels } = &pack.currency;
    let known: HashSet<u32> = bonds.iter().map(|b| b.id).collect();
    let equipment: HashSet<u32> = items.iter().map(|i| i.id).collect();
    if units.is_empty() || units.iter().map(|u| u.id).collect::<HashSet<_>>().len() != units.len() {
        return bad("personnages");
    }
    for u in units {
        if !(1..=5).contains(&u.cost) || u.bonds.is_empty() || !u.bonds.iter().all(|b| known.contains(b)) {
            return bad("synergies d'un personnage");
        }
        if !u.equips.iter().all(|e| equipment.contains(e)) {
            return bad("équipement d'un personnage");
        }
    }
    if bonds.iter().any(|b| b.tiers.is_empty() || !b.tiers.is_sorted_by(|x, y| x.at < y.at)) {
        return bad("paliers de synergie");
    }
    if levels.is_empty() || levels.iter().any(|l| l.size == 0 || l.odds.len() != 5 || l.odds.iter().sum::<u32>() != 100) {
        return bad("chances de la boutique");
    }
    let Universe { paths, equations, weeks } = &pack.universe;
    let paths: HashSet<u32> = paths.iter().map(|p| p.id).collect();
    let ids: HashSet<u32> = equations.iter().map(|e| e.id).collect();
    if equations.is_empty()
        || equations.iter().any(|e| {
            !(1..=4).contains(&e.rank) || e.needs.is_empty() || e.needs.iter().any(|(p, n)| !paths.contains(p) || *n == 0)
        })
    {
        return bad("équations");
    }
    if weeks.iter().any(|w| w.begin.len() != 10 || !w.equations.iter().all(|e| ids.contains(e))) {
        return bad("défis de la semaine");
    }
    Ok(pack.info)
}
