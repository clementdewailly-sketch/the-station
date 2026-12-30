//! Base de référence tirée des scripts du jeu : les effets de chaque kit et la fiche de
//! chaque ennemi. Paquets construits par `tools/reference`, embarqués puis tenus à jour
//! comme les kits. L'interface les lit tels quels ; le cœur vérifie qu'ils sont cohérents.
//! Le format est décrit dans tools/reference/LISEZMOI.md.

use std::collections::{BTreeMap, HashSet};

use serde::Deserialize;

use crate::error::{Error, Result};

/// Version du format des deux paquets. À incrémenter si la structure change.
pub const REFERENCE_FORMAT: u32 = 1;

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct ReferenceInfo {
    pub format: u32,
    pub built_at: u64,
    pub fingerprint: String,
}

/// Un effet (`f`) ou une action (`a`), et ce qui le donne (`de`).
#[derive(Deserialize)]
struct Line {
    de: Vec<String>,
    f: Option<String>,
    a: Option<String>,
}

#[derive(Deserialize)]
struct KitPack {
    info: ReferenceInfo,
    persos: BTreeMap<u32, Vec<Line>>,
    cones: BTreeMap<u32, Vec<Line>>,
    ensembles: BTreeMap<u32, BTreeMap<u32, Vec<Line>>>,
}

#[derive(Deserialize)]
struct Attack {
    id: u32,
}

#[derive(Deserialize)]
struct Enemy {
    id: u32,
    fr: String,
    en: String,
    camp: Option<u32>,
    rang: u8,
    /// PV, ATQ, DÉF, VIT, à multiplier par la ligne du niveau.
    base: [f64; 4],
    robustesse: f64,
    faible: Vec<u8>,
    res: [f64; 7],
    attaques: Vec<Attack>,
}

#[derive(Deserialize)]
struct EnemyPack {
    info: ReferenceInfo,
    camps: BTreeMap<u32, serde_json::Value>,
    /// Par niveau : multiplicateurs de PV, ATQ, DÉF, VIT, puis chances d'effet et RÉS aux effets.
    niveaux: Vec<[f64; 6]>,
    ennemis: Vec<Enemy>,
}

fn bad<T>(what: String) -> Result<T> {
    Err(Error::Invalid(format!("base de référence incohérente : {what}")))
}

fn format(info: ReferenceInfo) -> Result<ReferenceInfo> {
    if info.format != REFERENCE_FORMAT {
        return Err(Error::Invalid(format!("base de référence au format {}, l'app attend le format {REFERENCE_FORMAT}", info.format)));
    }
    Ok(info)
}

/// Effets des personnages, des cônes et des ensembles.
pub fn check_kits(bytes: &[u8]) -> Result<ReferenceInfo> {
    let pack: KitPack = serde_json::from_slice(bytes)?;
    if pack.persos.len() < 80 || pack.cones.len() < 100 || pack.ensembles.len() < 40 {
        return bad("paquet incomplet".into());
    }
    let lines = pack.persos.iter().chain(&pack.cones).flat_map(|(id, l)| l.iter().map(move |x| (id, x)));
    for (id, x) in lines.chain(pack.ensembles.iter().flat_map(|(id, l)| l.values().flatten().map(move |x| (id, x)))) {
        if x.de.is_empty() || x.f.is_some() == x.a.is_some() {
            return bad(format!("effet de {id}"));
        }
    }
    format(pack.info)
}

/// Fiches des ennemis.
pub fn check_enemies(bytes: &[u8]) -> Result<ReferenceInfo> {
    let pack: EnemyPack = serde_json::from_slice(bytes)?;
    if pack.niveaux.len() != 100 || pack.ennemis.len() < 100 {
        return bad("paquet incomplet".into());
    }
    let mut seen = HashSet::new();
    for e in &pack.ennemis {
        let sound = seen.insert(e.id)
            && !e.fr.is_empty()
            && !e.en.is_empty()
            && e.rang < 4
            && e.camp.is_none_or(|c| pack.camps.contains_key(&c))
            && e.base.iter().all(|x| x.is_finite() && *x >= 0.0) // une VIT nulle : n'agit jamais
            && e.robustesse >= 0.0
            && e.faible.iter().all(|x| *x < 7)
            && e.res.iter().all(|x| (-1.0..=1.0).contains(x))
            && e.attaques.iter().all(|a| a.id > 0);
        if !sound {
            return bad(format!("ennemi {}", e.id));
        }
    }
    format(pack.info)
}
