//! Builds : ceux du joueur, et des builds types pour comparer ou compléter.

use std::collections::HashMap;

use super::lang::{tag, Stat};
use super::setup::{statics, Build, ConeRef, Data, RelicRef};
use crate::catalogue::{Catalogue, Slot};
use crate::kits::{CharacterKits, Kit, Tier};

/// Les six emplacements, dans l'ordre du jeu.
pub const SLOTS: [Slot; 6] = [Slot::Head, Slot::Hands, Slot::Body, Slot::Feet, Slot::Sphere, Slot::Rope];

/// Sous-stats qui peuvent monter les dégâts ou le soutien, dans l'ordre du jeu.
pub const SUBS: [&str; 12] = [
    "HPDelta",
    "AttackDelta",
    "DefenceDelta",
    "HPAddedRatio",
    "AttackAddedRatio",
    "DefenceAddedRatio",
    "SpeedDelta",
    "CriticalChanceBase",
    "CriticalDamageBase",
    "StatusProbabilityBase",
    "StatusResistanceBase",
    "BreakDamageAddedRatioBase",
];

/// Valeur d'une stat principale, au niveau donné.
pub fn main_value(cat: &Catalogue, slot: Slot, rarity: u8, level: u32, property: &str) -> Option<f64> {
    let group = rarity as u32 * 10 + SLOTS.iter().position(|s| *s == slot)? as u32 + 1;
    let g = cat.pack.main_affixes.iter().find(|g| g.id == group)?;
    let a = g.affixes.iter().find(|a| a.property == property)?;
    Some(a.base + a.step * level as f64)
}

/// Stats principales possibles à un emplacement.
pub fn main_choices(cat: &Catalogue, slot: Slot) -> Vec<String> {
    let group = 50 + SLOTS.iter().position(|s| *s == slot).unwrap_or(0) as u32 + 1;
    cat.pack
        .main_affixes
        .iter()
        .find(|g| g.id == group)
        .map(|g| g.affixes.iter().map(|a| a.property.clone()).collect())
        .unwrap_or_default()
}

/// Valeur moyenne d'un jet de sous-stat cinq étoiles.
pub fn roll(cat: &Catalogue, property: &str) -> f64 {
    cat.pack
        .sub_affixes
        .iter()
        .find(|g| g.id == 5)
        .and_then(|g| g.affixes.iter().find(|a| a.property == property))
        .map_or(0.0, |a| a.base + a.step * a.step_num as f64 / 2.0)
}

/// Stat du moteur visée par une sous-stat.
pub fn stat_of(property: &str) -> Option<Stat> {
    Some(match property {
        "HPDelta" => Stat::Hp,
        "AttackDelta" => Stat::Atk,
        "DefenceDelta" => Stat::Def,
        "HPAddedRatio" => Stat::HpP,
        "AttackAddedRatio" => Stat::AtkP,
        "DefenceAddedRatio" => Stat::DefP,
        "SpeedDelta" => Stat::Spd,
        "CriticalChanceBase" => Stat::Cr,
        "CriticalDamageBase" => Stat::Cd,
        "StatusProbabilityBase" => Stat::Ehr,
        "StatusResistanceBase" => Stat::Eres,
        "BreakDamageAddedRatioBase" => Stat::Be,
        _ => return None,
    })
}

/// Répartit des jets sur les reliques, au même rythme sur chacune.
pub fn spread(cat: &Catalogue, relics: &mut [RelicRef], property: &str, rolls: f64) {
    let ok: Vec<usize> = (0..relics.len()).filter(|&i| relics[i].main.0 != property).collect();
    let v = roll(cat, property) * rolls / ok.len().max(1) as f64;
    for i in ok {
        match relics[i].subs.iter_mut().find(|s| s.0 == property) {
            Some(s) => s.1 += v,
            None => relics[i].subs.push((property.to_string(), v)),
        }
    }
}

/// Build type d'un personnage : ce que donne le kit recommandé, bien monté.
///
/// `quality` : jets utiles par relique (environ 4 pour un bon ensemble, 5,5
/// pour un excellent). Les jets vont d'abord aux seuils visés par les guides,
/// puis au taux critique, puis au reste selon l'intérêt de chaque stat.
pub fn model(d: &Data, kits: &CharacterKits, tier: Tier, cone: Option<u32>, quality: f64) -> Option<Build> {
    let kit = kits.kits.iter().find(|k| k.tier == tier).or(kits.kits.last())?;
    let expert = kits.kits.iter().find(|k| k.tier == Tier::Expert).unwrap_or(kit);
    let info = d.catalogue.character(kits.id)?;
    let cone = cone.or_else(|| {
        // Sans précision : le meilleur cône quatre étoiles du kit, plus réaliste
        // qu'un cône de signature.
        let four = |c: &&u32| d.catalogue.light_cone(**c).is_some_and(|l| l.rarity <= 4);
        kit.cones.iter().find(four).or(kit.cones.first()).copied()
    });
    let mut b = Build {
        character: kits.id,
        level: 80,
        promotion: 6,
        eidolon: 0,
        ex: false,
        original: false,
        aha: false,
        cone: cone.map(|id| ConeRef {
            id,
            level: 80,
            promotion: 6,
            rank: if d.catalogue.light_cone(id).is_some_and(|l| l.rarity <= 4) { 5 } else { 1 },
        }),
        traces: None,
        relics: Vec::new(),
        shown: None,
        assumed: true,
    };
    b.relics = relics_of(d, kit, &info.element);
    // Vitesse, puis autres seuils.
    let mut left = quality * 6.0;
    let value = |b: &Build, p: &str| {
        let st = statics(d, b)?;
        let i = stat_of(p)? as usize;
        Some(match p {
            "SpeedDelta" => st.base_spd * (1.0 + st.add[Stat::SpdP as usize]) + st.add[i],
            _ => st.add[i],
        })
    };
    // Un seuil de vitesse à atteindre en combat se prépare hors combat, à peu de chose près.
    let speed = |t: &&crate::kits::Target| t.property == "SpeedDelta";
    for t in expert.targets.iter().filter(|t| !t.combat || speed(t)) {
        let (Some(min), true) = (t.min, SUBS.contains(&t.property.as_str())) else { continue };
        if matches!(t.property.as_str(), "HPDelta" | "AttackDelta" | "DefenceDelta") {
            continue;
        }
        // Vitesse au choix : on ne la vise que si le kit met la vitesse aux pieds.
        if t.either && kit.mains.feet.first().is_none_or(|m| m != "SpeedDelta") {
            continue;
        }
        let min = if t.property == "CriticalDamageBase" { continue } else { min };
        let min = if t.combat { min * 0.96 } else { min };
        let Some(have) = value(&b, &t.property) else { continue };
        let need = ((min - have) / roll(d.catalogue, &t.property)).clamp(0.0, left.min(12.0));
        spread(d.catalogue, &mut b.relics, &t.property, need);
        left -= need;
    }
    // Équilibre critique, sinon la meilleure stat de base.
    let w = |p: &str| expert.weights.get(p).copied().unwrap_or(0.0);
    let base = ["AttackAddedRatio", "HPAddedRatio", "DefenceAddedRatio"];
    let main = base.iter().max_by(|a, b| w(a).total_cmp(&w(b))).copied().unwrap_or(base[0]);
    // Au-delà, le taux critique déborderait une fois les effets de combat comptés.
    let crit = expert.targets.iter().find(|t| t.property == "CriticalChanceBase" && !t.combat).and_then(|t| t.max);
    let full = crit.unwrap_or(0.8).min(0.8);
    for _ in 0..200 {
        if left < 0.25 {
            break;
        }
        let step = left.min(0.5);
        let (cr, cd) = (value(&b, "CriticalChanceBase")?, value(&b, "CriticalDamageBase")?);
        let p = if w("CriticalChanceBase") >= 0.75 && cr < full && cr * 2.0 <= cd {
            "CriticalChanceBase"
        } else if w("CriticalDamageBase") >= 0.75 {
            "CriticalDamageBase"
        } else if w("BreakDamageAddedRatioBase") >= 0.75 {
            "BreakDamageAddedRatioBase"
        } else if w("StatusProbabilityBase") >= 0.75 && value(&b, "StatusProbabilityBase")? < 1.2 {
            "StatusProbabilityBase"
        } else {
            main
        };
        spread(d.catalogue, &mut b.relics, p, step);
        left -= step;
    }
    Some(b)
}

/// Reliques du kit, sans sous-stats.
fn relics_of(d: &Data, kit: &Kit, element: &str) -> Vec<RelicRef> {
    let sets = kit.sets.first().cloned().unwrap_or_default();
    let orn = kit.ornaments.first().copied().unwrap_or(0);
    SLOTS
        .iter()
        .enumerate()
        .filter_map(|(i, &slot)| {
            let main = match slot {
                Slot::Head => "HPDelta".to_string(),
                Slot::Hands => "AttackDelta".to_string(),
                _ => kit
                    .mains
                    .of(slot)
                    .first()
                    .cloned()
                    .unwrap_or_else(|| if slot == Slot::Sphere { format!("{element}AddedRatio") } else { "HPAddedRatio".into() }),
            };
            let set_id = if i >= 4 {
                orn
            } else if sets.len() > 1 && i >= 2 {
                sets[1]
            } else {
                sets.first().copied().unwrap_or(0)
            };
            let v = main_value(d.catalogue, slot, 5, 15, &main)?;
            Some(RelicRef {
                set_id,
                slot: slot.as_str().to_string(),
                rarity: 5,
                level: 15,
                main: (main, v),
                subs: Vec::new(),
            })
        })
        .collect()
}

/// Build d'un personnage du joueur.
#[cfg(feature = "db")]
pub fn owned(d: &Data, kits: Option<&CharacterKits>, o: &crate::db::OwnedCharacter) -> Build {
    let relics: Vec<RelicRef> = o
        .relics
        .iter()
        .map(|r| RelicRef {
            set_id: r.set_id,
            slot: r.slot.clone(),
            rarity: r.rarity,
            level: r.level,
            main: (r.main.property.clone(), r.main.value),
            subs: r.subs.iter().map(|s| (s.property.clone(), s.value)).collect(),
        })
        .collect();
    let mut b = Build {
        character: o.character_id,
        level: o.level,
        promotion: o.promotion,
        eidolon: o.eidolon,
        ex: o.upgrades.ex_eidolon == Some(true),
        original: o.upgrades.novaflare == Some(false),
        aha: false,
        cone: o.light_cone.as_ref().map(|c| ConeRef {
            id: c.id,
            level: c.level,
            promotion: c.promotion,
            rank: c.superimposition,
        }),
        traces: (!o.traces.is_empty()).then(|| o.traces.iter().copied().collect::<HashMap<_, _>>()),
        shown: o.stats.as_ref().map(|s| s.clone().into_iter().collect()),
        relics,
        assumed: false,
    };
    // Rien de connu sur l'équipement : on suppose un build recommandé, et on le dit.
    if b.relics.is_empty() && b.shown.as_ref().is_none_or(|s| s.is_empty()) {
        if let Some(m) = kits.and_then(|k| model(d, k, Tier::Recommended, b.cone.as_ref().map(|c| c.id), 3.0)) {
            b.relics = m.relics;
            b.assumed = true;
            if b.cone.is_none() {
                b.cone = m.cone;
            }
        }
    }
    b
}

/// Jets utiles d'une relique, selon les poids du kit.
pub fn useful_rolls(cat: &Catalogue, r: &RelicRef, weights: &std::collections::BTreeMap<String, f64>) -> f64 {
    r.subs
        .iter()
        .map(|(p, v)| {
            let one = roll(cat, p);
            if one > 0.0 {
                v / one * weights.get(p).copied().unwrap_or(0.0)
            } else {
                0.0
            }
        })
        .sum()
}

/// Élément d'une sphère de dégâts, s'il y a lieu.
pub fn sphere_element(property: &str) -> Option<u8> {
    property.strip_suffix("AddedRatio").and_then(tag::element_index)
}
