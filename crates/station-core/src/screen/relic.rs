//! Lecture d'une relique et contrôle par le calcul : une valeur que le jeu ne
//! peut pas produire est forcément mal lue.

use super::names::Names;
use super::sheet::{rows, title, Shown, MIN_CONFIDENCE, PANEL_SPLIT};
use super::text::{best, contains, normalize};
use super::Line;
use crate::catalogue::{Affix, Catalogue, RelicPiece, Slot};
use crate::enka::{main_value, sub_value, Relic, Stat, SubStat};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RelicError {
    /// L'écran ne montre pas une relique.
    NotARelic,
    /// Relique visible, mais lecture incomplète ou impossible à valider.
    Unsure,
}

const SLOT_WORDS: &[(&str, Slot)] = &[
    ("tete", Slot::Head),
    ("head", Slot::Head),
    ("mains", Slot::Hands),
    ("hands", Slot::Hands),
    ("corps", Slot::Body),
    ("body", Slot::Body),
    ("pieds", Slot::Feet),
    ("feet", Slot::Feet),
    ("sphereplanaire", Slot::Sphere),
    ("planarsphere", Slot::Sphere),
    ("cordedeliaison", Slot::Rope),
    ("linkrope", Slot::Rope),
];

/// Libellés de stats sur les reliques : (libellé normalisé, propriété en
/// valeur fixe, propriété en pourcentage).
const STAT_LABELS: &[(&str, &str, &str)] = &[
    ("pv", "HPDelta", "HPAddedRatio"),
    ("hp", "HPDelta", "HPAddedRatio"),
    ("atq", "AttackDelta", "AttackAddedRatio"),
    ("atk", "AttackDelta", "AttackAddedRatio"),
    ("def", "DefenceDelta", "DefenceAddedRatio"),
    ("vit", "SpeedDelta", ""),
    ("vitesse", "SpeedDelta", ""),
    ("spd", "SpeedDelta", ""),
    ("chancesdecoupcritique", "", "CriticalChanceBase"),
    ("tauxcrit", "", "CriticalChanceBase"),
    ("critrate", "", "CriticalChanceBase"),
    ("dgtcrit", "", "CriticalDamageBase"),
    ("critdmg", "", "CriticalDamageBase"),
    ("effetderupture", "", "BreakDamageAddedRatioBase"),
    ("breakeffect", "", "BreakDamageAddedRatioBase"),
    ("augmdessoinsprodigues", "", "HealRatioBase"),
    ("augmentationdessoinsprodigues", "", "HealRatioBase"),
    ("soinsprodigues", "", "HealRatioBase"),
    ("outgoinghealingboost", "", "HealRatioBase"),
    ("tauxderegenerationdenergie", "", "SPRatioBase"),
    ("energyregenerationrate", "", "SPRatioBase"),
    ("chancesdappliquerdeseffets", "", "StatusProbabilityBase"),
    ("chancesdappdeseffets", "", "StatusProbabilityBase"),
    ("effecthitrate", "", "StatusProbabilityBase"),
    ("resauxeffets", "", "StatusResistanceBase"),
    ("effectres", "", "StatusResistanceBase"),
    ("dgtphysiques", "", "PhysicalAddedRatio"),
    ("physicaldmgboost", "", "PhysicalAddedRatio"),
    ("dgtdefeu", "", "FireAddedRatio"),
    ("firedmgboost", "", "FireAddedRatio"),
    ("dgtdeglace", "", "IceAddedRatio"),
    ("icedmgboost", "", "IceAddedRatio"),
    ("dgtdefoudre", "", "ThunderAddedRatio"),
    ("lightningdmgboost", "", "ThunderAddedRatio"),
    ("dgtdevent", "", "WindAddedRatio"),
    ("winddmgboost", "", "WindAddedRatio"),
    ("dgtquantiques", "", "QuantumAddedRatio"),
    ("quantumdmgboost", "", "QuantumAddedRatio"),
    ("dgtimaginaires", "", "ImaginaryAddedRatio"),
    ("imaginarydmgboost", "", "ImaginaryAddedRatio"),
];

fn property(label: &str, percent: bool) -> Option<&'static str> {
    let label = normalize(label);
    let label = label.strip_prefix("augmdes").filter(|l| l.starts_with("dgt")).unwrap_or(&label);
    let pick = |l: &(&'static str, &'static str, &'static str)| if percent { l.2 } else { l.1 };
    // Une icône lue comme une lettre peut précéder le libellé.
    let exact = STAT_LABELS.iter().find(|l| l.0 == label);
    let p = match exact {
        Some(l) => pick(l),
        None if label.len() >= 6 => {
            best(label, STAT_LABELS.iter().filter(|l| l.0.len() >= 6).map(|l| (l.0, pick(l))), 0.82)?
        }
        None => return None,
    };
    (!p.is_empty()).then_some(p)
}

/// Le jeu tronque les valeurs affichées : 0,1 point pour les pourcentages,
/// l'unité pour le reste (0,1 pour une vitesse affichée avec décimale).
fn displays_as(exact: f64, shown: Shown) -> bool {
    let unit = if shown.percent {
        0.001
    } else if shown.value.fract() != 0.0 {
        0.1
    } else {
        1.0
    };
    // Petite marge pour les constantes arrondies du catalogue.
    let margin = unit * 0.02;
    exact >= shown.value - margin && exact < shown.value + unit - margin * 0.5 || (exact - shown.value).abs() <= margin
}

/// Jets possibles d'une sous-stat : (nombre de jets, paliers).
fn rolls(a: &Affix, shown: Shown) -> Vec<(u32, u32)> {
    let per_roll = a.step_num.max(1);
    (1..=6)
        .flat_map(|r| (0..=per_roll * r).map(move |s| (r, s)))
        .filter(|&(r, s)| displays_as(sub_value(a.base, a.step, r, s), shown))
        .collect()
}

/// Lit la relique affichée dans le panneau de droite.
pub fn parse_relic(cat: &Catalogue, names: &Names, lines: &[Line]) -> Result<Relic, RelicError> {
    let sure = || lines.iter().filter(|l| l.confidence >= MIN_CONFIDENCE);
    let (slot, slot_y) = sure()
        .find_map(|l| Some((best(&l.text, SLOT_WORDS.iter().copied(), 0.85)?, l.y)))
        .ok_or(RelicError::NotARelic)?;
    let (level, level_y) = sure()
        .filter(|l| l.y > slot_y && l.y < slot_y + 70.0)
        .find_map(|l| {
            let n = l.text.trim().strip_prefix('+')?.trim();
            (n.len() <= 2).then(|| n.parse::<u32>().ok())?.map(|n| (n, l.y))
        })
        .ok_or(RelicError::NotARelic)?;
    let unsure = RelicError::Unsure;

    // L'ensemble vient du nom de la pièce, à défaut du nom de l'ensemble
    // affiché sous les stats.
    let end = sure()
        .find(|l| l.y > level_y && ["effets d'ensembles", "set effect"].iter().any(|e| contains(&l.text, e)))
        .map(|l| l.y);
    let by_name = title(lines, slot_y, |t| names.relic(t)).filter(|(_, s)| *s == slot).map(|(set, _)| set);
    let by_set = || {
        sure().filter(|l| l.y > level_y).find_map(|l| {
            let t = l.text.split('(').next().unwrap_or("");
            names.relic_set(t)
        })
    };
    let set = by_name.or_else(by_set).ok_or(unsure)?;

    let stats: Vec<(String, Shown, f32)> =
        rows(lines, PANEL_SPLIT).into_iter().filter(|r| r.2 > level_y && end.is_none_or(|e| r.2 < e)).collect();
    // Une valeur sans libellé, ou l'inverse, signale une ligne mal lue.
    if stats.is_empty() || stats.len() > 5 || !evenly_spaced(&stats) {
        return Err(unsure);
    }
    let (main_label, main_shown, _) = &stats[0];
    let main_property = property(main_label, main_shown.percent).ok_or(unsure)?;

    // La rareté n'est pas écrite : la stat principale la désigne.
    let mut pieces: Vec<&RelicPiece> = cat
        .pack
        .relics
        .iter()
        .filter(|p| p.set_id == set && p.slot == slot && level <= p.max_level as u32)
        .collect();
    pieces.sort_by_key(|p| std::cmp::Reverse(p.rarity));
    let (piece, main) = pieces
        .into_iter()
        .find_map(|p| {
            let group = cat.pack.main_affixes.iter().find(|g| g.id == p.main_group)?;
            let a = group.affixes.iter().find(|a| a.property == main_property)?;
            let value = main_value(a.base, a.step, level);
            displays_as(value, *main_shown).then(|| (p, Stat { property: main_property.to_string(), value }))
        })
        .ok_or(unsure)?;

    let shown: Option<Vec<(&str, Shown)>> =
        stats[1..].iter().map(|(label, value, _)| Some((property(label, value.percent)?, *value))).collect();
    let subs = solve_subs(cat, piece, level, &shown.ok_or(unsure)?).ok_or(unsure)?;
    if subs.iter().any(|s| s.property == main.property) {
        return Err(unsure);
    }
    Ok(Relic { piece_id: piece.id, set_id: set, slot, rarity: piece.rarity, level, main, subs })
}

/// L'en-tête est celui du Sac, onglet Reliques.
pub fn is_bag(header: &[Line]) -> bool {
    let any = |words: &[&str]| {
        header.iter().any(|l| l.confidence >= 0.8 && words.iter().any(|w| normalize(&l.text) == *w))
    };
    any(&["inventaire", "inventory"]) && any(&["reliques", "relics"])
}

/// La ligne sous la relique du Sac dit qu'un personnage la porte.
pub fn is_equipped(lines: &[Line]) -> bool {
    lines.iter().filter(|l| l.confidence >= MIN_CONFIDENCE).any(|l| {
        // Le portrait peut être lu comme une lettre avant le mot.
        l.text.split_whitespace().any(|w| best(w, [("equipe", ()), ("equipee", ()), ("equipped", ())].into_iter(), 0.75).is_some())
    })
}

/// Les sous-stats se suivent à intervalle régulier : un trou veut dire qu'une
/// ligne a échappé à la lecture.
fn evenly_spaced(stats: &[(String, Shown, f32)]) -> bool {
    stats[1..].windows(2).all(|w| (w[1].2 - w[0].2) < 60.0) && stats.get(1).is_none_or(|s| s.2 - stats[0].2 < 75.0)
}

/// Retrouve les jets de chaque sous-stat. Le total est connu : 3 ou 4 stats de
/// départ en 5★ (une de moins par étoile), plus une tous les 3 niveaux.
pub(crate) fn solve_subs(
    cat: &Catalogue,
    piece: &RelicPiece,
    level: u32,
    shown: &[(&str, Shown)],
) -> Option<Vec<SubStat>> {
    let group = cat.pack.sub_affixes.iter().find(|g| g.id == piece.sub_group)?;
    let mut options: Vec<(&Affix, Vec<(u32, u32)>)> = Vec::with_capacity(shown.len());
    for (p, value) in shown {
        let a = group.affixes.iter().find(|a| a.property == *p)?;
        if options.iter().any(|(b, _)| b.id == a.id) {
            return None;
        }
        let mut c = rolls(a, *value);
        // La pastille donne le nombre d'améliorations, quand elle est lisible.
        if let Some(badge) = value.badge.filter(|b| *b > 0) {
            if c.iter().any(|(r, _)| *r == badge + 1) {
                c.retain(|(r, _)| *r == badge + 1);
            }
        }
        if c.is_empty() {
            return None;
        }
        options.push((a, c));
    }
    let start = (piece.rarity as u32).saturating_sub(1);
    let upgrades = level / 3;
    let totals = (start.saturating_sub(1) + upgrades)..=(start + upgrades);
    let expected = (*totals.end()).min(4) as usize;
    if options.len() < expected.min(start.saturating_sub(1) as usize + upgrades as usize) || options.len() > 4 {
        return None;
    }
    let mut best: Option<(f64, Vec<(u32, u32)>)> = None;
    let mut chosen = Vec::with_capacity(options.len());
    search(&options, &totals, &mut chosen, &mut best);
    let (_, chosen) = best?;
    Some(
        options
            .iter()
            .zip(chosen)
            .map(|((a, _), (rolls, steps))| SubStat {
                property: a.property.clone(),
                value: sub_value(a.base, a.step, rolls, steps),
                rolls,
                steps,
            })
            .collect(),
    )
}

/// Parcourt les combinaisons compatibles avec le total de jets et garde la
/// plus ordinaire (paliers proches de la moyenne).
fn search(
    options: &[(&Affix, Vec<(u32, u32)>)],
    totals: &std::ops::RangeInclusive<u32>,
    chosen: &mut Vec<(u32, u32)>,
    best: &mut Option<(f64, Vec<(u32, u32)>)>,
) {
    if chosen.len() == options.len() {
        if !totals.contains(&chosen.iter().map(|c| c.0).sum()) {
            return;
        }
        let cost: f64 = chosen
            .iter()
            .zip(options)
            .map(|((r, s), (a, _))| {
                let mean = a.step_num.max(1) as f64 * *r as f64 / 2.0;
                (*s as f64 - mean).powi(2) / *r as f64
            })
            .sum();
        if best.as_ref().is_none_or(|(c, _)| cost < *c) {
            *best = Some((cost, chosen.clone()));
        }
        return;
    }
    for &c in &options[chosen.len()].1 {
        chosen.push(c);
        search(options, totals, chosen, best);
        chosen.pop();
    }
}
