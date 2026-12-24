//! Kits recommandés : pour chaque personnage, les builds conseillés par niveau
//! d'investissement (casu, recommandé, expert), et la comparaison avec le
//! build actuel du joueur.
//!
//! Le paquet est construit par `tools/kits/construire.mjs` puis embarqué dans
//! l'app, qui en télécharge ensuite les nouvelles versions d'elle-même.
//!
//! La comparaison est un barème de progression, pas une simulation de dégâts :
//! elle mesure ce qui sépare le build du kit et classe les écarts selon ce
//! qu'ils pèsent et l'effort qu'ils demandent.

use std::collections::{BTreeMap, HashMap};

use serde::{Deserialize, Serialize};

use crate::catalogue::{Catalogue, Slot};
use crate::error::{Error, Result};

/// Version du format de paquet. À incrémenter si la structure change.
pub const KITS_FORMAT: u32 = 1;

// ---------------------------------------------------------------------------
// Paquet
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Tier {
    Casual,
    Recommended,
    Expert,
}

/// Objectifs chiffrés d'un niveau d'investissement (repères de l'app).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Goals {
    pub level: u32,
    pub cone_level: u32,
    pub relic_level: u32,
    pub relic_rarity: u8,
    /// Niveau visé de l'attaque normale (6 au maximum hors eidolons).
    pub basic: u32,
    /// Niveau visé de la compétence, de l'ultime et du talent (10 au maximum).
    pub skills: u32,
    /// Jets utiles visés par relique (jets pondérés par l'intérêt de la stat).
    pub rolls: f64,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Mains {
    pub body: Vec<String>,
    pub feet: Vec<String>,
    pub sphere: Vec<String>,
    pub rope: Vec<String>,
}

impl Mains {
    /// Stats principales conseillées ; vide pour la tête et les mains, dont la
    /// stat principale est fixe.
    pub fn of(&self, slot: Slot) -> &[String] {
        match slot {
            Slot::Body => &self.body,
            Slot::Feet => &self.feet,
            Slot::Sphere => &self.sphere,
            Slot::Rope => &self.rope,
            Slot::Head | Slot::Hands => &[],
        }
    }
}

/// Valeur totale à atteindre sur la fiche du personnage.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Threshold {
    pub property: String,
    pub value: f64,
    /// Indispensable (sinon : simplement utile à atteindre).
    pub hard: bool,
}

/// Stat visée en fin de jeu d'après un guide d'experts, sur la fiche du
/// personnage (ou en combat si `combat`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Target {
    pub property: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub min: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max: Option<f64>,
    /// Autres paliers utiles (vitesse surtout).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub also: Vec<f64>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub combat: bool,
    /// Un choix parmi deux : sinon, rester à la vitesse de base et mettre des pieds
    /// d'une autre stat. Ne pas l'atteindre n'est donc pas un manque.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub either: bool,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub note: String,
}

/// Guide d'où viennent les repères du kit.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Guide {
    pub url: String,
    /// Date du relevé, AAAA-MM-JJ.
    pub checked: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Kit {
    pub tier: Tier,
    /// « game » (conseils du jeu), « guide » (guide d'experts), « fribbels »
    /// ou « mixed » (jeu et Fribbels).
    pub source: String,
    /// Du meilleur au plus accessible.
    pub cones: Vec<u32>,
    /// Un seul ensemble : 4 pièces. Plusieurs : 2 + 2 pièces au choix parmi eux.
    pub sets: Vec<Vec<u32>>,
    pub ornaments: Vec<u32>,
    pub mains: Mains,
    /// Intérêt de chaque sous-stat, de 0 à 1.
    pub weights: BTreeMap<String, f64>,
    pub thresholds: Vec<Threshold>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub targets: Vec<Target>,
    /// Traces à monter, de la plus à la moins prioritaire ; à égalité dans un groupe.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub traces: Vec<Vec<String>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub guide: Option<Guide>,
    pub goals: Goals,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TeamMember {
    pub id: u32,
    /// Cône conseillé dans cette équipe (0 : aucun).
    pub cone: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CharacterKits {
    pub id: u32,
    /// Le kit vise la version renforcée du personnage.
    pub enhanced: bool,
    pub kits: Vec<Kit>,
    pub teams: Vec<Vec<TeamMember>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub review: Option<Review>,
}

/// Analyse d'un personnage, écrite pour l'app (`tools/kits/analyses.json`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Review {
    /// « DPS principal », « DPS secondaire », « Amplificateur », « Affaiblisseur » ou « Survie ».
    pub role: String,
    pub tags: Vec<String>,
    pub summary: String,
    pub pros: Vec<String>,
    pub cons: Vec<String>,
    /// Comment le jouer, étape par étape.
    pub play: Vec<String>,
    /// Avec qui le jouer.
    pub team: String,
    /// Rotation conseillée, dans l'ordre des tours.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub rotation: Vec<String>,
    /// Repères qui ne dépendent pas de l'ordre des tours.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tips: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub synergies: Vec<Synergy>,
    /// Eidolons qui changent vraiment quelque chose, du plus au moins intéressant.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub eidolons: Vec<EidolonAdvice>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub teams: Vec<ReviewTeam>,
}

/// Partenaires recommandés, et la raison mécanique.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Synergy {
    pub ids: Vec<u32>,
    pub why: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EidolonAdvice {
    pub rank: u8,
    pub why: String,
}

/// Équipe proposée par l'app.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReviewTeam {
    /// « accessible » (aucun 5★ limité en dehors du personnage) ou « proposed ».
    pub kind: String,
    pub ids: Vec<u32>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ConeEffect {
    pub id: u32,
    pub name: String,
    /// Texte de l'effet, avec les valeurs de S1 à S5.
    pub desc: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct KitsInfo {
    pub format: u32,
    pub lang: String,
    pub fingerprint: String,
    pub built_at: u64,
    pub sources: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct KitPack {
    pub info: KitsInfo,
    pub characters: Vec<CharacterKits>,
    pub cone_effects: Vec<ConeEffect>,
    /// Lieux où s'obtiennent les reliques (absents des anciens paquets).
    #[serde(default)]
    pub farms: Vec<Farm>,
    /// Noms anglais des ensembles, pour les joueurs dont le jeu est en anglais.
    #[serde(default)]
    pub sets_en: BTreeMap<u32, String>,
}

/// Caverne de corrosion ou extraction d'ornements : donne deux ensembles.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Farm {
    pub id: u32,
    pub planar: bool,
    pub sets: [u32; 2],
    /// Vide pour les extractions d'ornements, sans nom propre dans la source.
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub name_en: String,
}

pub struct Kits {
    pub pack: KitPack,
    characters: HashMap<u32, usize>,
}

impl Kits {
    /// Lit un paquet et refuse celui qui est incomplet ou d'un autre format.
    pub fn from_json(bytes: &[u8]) -> Result<Self> {
        let pack: KitPack = serde_json::from_slice(bytes)?;
        if pack.info.format != KITS_FORMAT {
            return Err(Error::Catalogue(format!(
                "format de kits {} non pris en charge (attendu {KITS_FORMAT})",
                pack.info.format
            )));
        }
        let usable = pack.characters.iter().filter(|c| !c.kits.is_empty()).count();
        if usable < 50 {
            return Err(Error::Catalogue(format!("paquet de kits incomplet : {usable} personnages")));
        }
        let characters = pack.characters.iter().enumerate().map(|(i, c)| (c.id, i)).collect();
        Ok(Self { pack, characters })
    }

    pub fn character(&self, id: u32) -> Option<&CharacterKits> {
        self.characters.get(&id).map(|&i| &self.pack.characters[i])
    }
}

// ---------------------------------------------------------------------------
// Build comparé
// ---------------------------------------------------------------------------

/// Relique telle que la comparaison en a besoin.
#[derive(Debug, Clone)]
pub struct BuildRelic {
    pub set_id: u32,
    pub slot: Slot,
    pub rarity: u8,
    pub level: u32,
    pub main: String,
    /// Sous-stats : (propriété, valeur).
    pub subs: Vec<(String, f64)>,
}

#[derive(Debug, Clone, Default)]
pub struct Build {
    pub character_id: u32,
    pub level: u32,
    /// (cône, niveau)
    pub cone: Option<(u32, u32)>,
    pub relics: Vec<BuildRelic>,
    /// Points de traces (identifiant → niveau). Vide si inconnus.
    pub traces: Vec<(u32, u32)>,
}

/// Ce que demande une amélioration.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Effort {
    /// Matériaux seulement : résultat garanti.
    Materials,
    /// Reliques à obtenir : dépend de la chance.
    Farm,
    /// Cône à obtenir.
    Cone,
}

impl Effort {
    /// Diviseur appliqué aux points gagnés pour classer les améliorations.
    fn cost(self) -> f64 {
        match self {
            Effort::Materials => 1.0,
            Effort::Farm => 1.6,
            Effort::Cone => 2.5,
        }
    }
}

/// Amélioration à faire. L'interface compose la phrase à partir de ces champs.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Step {
    Level { from: u32, to: u32 },
    /// Trace 1 à 4 : attaque normale, compétence, ultime, talent.
    Trace { index: u32, from: u32, to: u32 },
    /// Cône absent (`from` vide) ou hors du kit.
    Cone { from: Option<u32>, to: Vec<u32> },
    ConeLevel { from: u32, to: u32 },
    /// Aucune relique à cet emplacement.
    MissingRelic { slot: Slot },
    MainStat { slot: Slot, from: String, to: Vec<String> },
    /// `have` pièces déjà en place sur les 4 (reliques) ou 2 (ornements) visées.
    Set { planar: bool, to: Vec<u32>, have: u32, need: u32 },
    RelicLevel { slot: Slot, from: u32, to: u32 },
    /// Relique d'une rareté inférieure à celle du kit.
    RelicRarity { slot: Slot, from: u8, to: u8 },
    /// Trop peu de jets utiles.
    SubStats { slot: Slot, rolls: f64, goal: f64 },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Improvement {
    #[serde(flatten)]
    pub step: Step,
    pub effort: Effort,
    /// Points de progression gagnés, sur 100.
    pub points: f64,
}

/// État d'une relique face au kit.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RelicCheck {
    pub slot: Slot,
    pub main_ok: bool,
    pub set_ok: bool,
    pub level_ok: bool,
    pub rolls: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Comparison {
    pub tier: Tier,
    /// Progression vers le kit, de 0 à 100.
    pub progress: f64,
    /// Du plus rentable au moins rentable.
    pub improvements: Vec<Improvement>,
    pub relics: Vec<RelicCheck>,
    /// Reliques ou traces inconnues (saisie manuelle) : exclues du calcul.
    pub relics_known: bool,
    pub traces_known: bool,
}

// Barème : ce que pèse chaque partie d'un build complet.
const P_LEVEL: f64 = 14.0;
const P_TRACE: [f64; 4] = [2.0, 4.0, 4.0, 4.0];
const P_CONE: f64 = 12.0;
const P_CONE_LEVEL: f64 = 6.0;
/// Tête et mains ont une stat principale fixe : elles ne comptent pas ici.
const P_MAIN: f64 = 5.0;
const P_SET: f64 = 10.0;
const P_ORNAMENT: f64 = 6.0;
const P_RELIC_LEVEL: f64 = 1.5;
const P_SUBS: f64 = 1.5;

/// Valeur d'un jet au plus bas palier, reliques 5★. Les paliers supérieurs
/// comptent donc un peu plus qu'un jet.
fn low_roll(property: &str) -> Option<f64> {
    Some(match property {
        "HPAddedRatio" | "AttackAddedRatio" | "StatusProbabilityBase" | "StatusResistanceBase" => 0.03456,
        "DefenceAddedRatio" => 0.0432,
        "CriticalChanceBase" => 0.02592,
        "CriticalDamageBase" | "BreakDamageAddedRatioBase" => 0.05184,
        "SpeedDelta" => 2.0,
        "HPDelta" => 33.87,
        "AttackDelta" | "DefenceDelta" => 16.935,
        _ => return None,
    })
}

/// Jets utiles d'une relique : chaque sous-stat, en équivalent de jets,
/// multipliée par son intérêt pour le personnage.
pub fn useful_rolls(weights: &BTreeMap<String, f64>, subs: &[(String, f64)]) -> f64 {
    subs.iter()
        .filter_map(|(p, v)| Some(v / low_roll(p)? * weights.get(p)?))
        .sum()
}

/// Points de l'attaque normale, de la compétence, de l'ultime et du talent :
/// répartis selon les priorités du kit quand il en donne, total inchangé.
fn trace_points(priorities: &[Vec<String>]) -> [f64; 4] {
    const NAMES: [&str; 4] = ["basic", "skill", "ult", "talent"];
    let rank = NAMES.map(|n| priorities.iter().position(|g| g.iter().any(|t| t == n)));
    if rank.contains(&None) {
        return P_TRACE;
    }
    // Une trace pèse 2, plus 1 par trace moins prioritaire (0,5 à égalité).
    let raw = rank.map(|r| {
        let below = rank.iter().filter(|o| **o > r).count() as f64;
        let ties = rank.iter().filter(|o| **o == r).count() as f64 - 1.0;
        2.0 + below + ties / 2.0
    });
    let scale = P_TRACE.iter().sum::<f64>() / raw.iter().sum::<f64>();
    raw.map(|p| p * scale)
}

/// Meilleure combinaison de l'équipement actuel face aux ensembles conseillés :
/// (pièces en place, ensembles visés).
fn best_set<'a>(count: &HashMap<u32, u32>, sets: &'a [Vec<u32>]) -> (u32, &'a [u32]) {
    let mut best: (u32, &[u32]) = (0, sets.first().map(Vec::as_slice).unwrap_or(&[]));
    for s in sets {
        let have = if let [one] = s.as_slice() {
            count.get(one).copied().unwrap_or(0).min(4)
        } else {
            // 2 + 2 : les deux ensembles les plus avancés, deux pièces comptées chacun.
            let mut n: Vec<u32> = s.iter().map(|id| count.get(id).copied().unwrap_or(0).min(2)).collect();
            n.sort_unstable_by(|a, b| b.cmp(a));
            n.iter().take(2).sum()
        };
        // À égalité, le premier de la liste (le mieux classé) l'emporte.
        if have > best.0 {
            best = (have, s);
        }
    }
    best
}

#[cfg(feature = "db")]
impl From<&crate::db::OwnedCharacter> for Build {
    fn from(c: &crate::db::OwnedCharacter) -> Self {
        Build {
            character_id: c.character_id,
            level: c.level,
            cone: c.light_cone.as_ref().map(|l| (l.id, l.level)),
            relics: c
                .relics
                .iter()
                .filter_map(|r| {
                    Some(BuildRelic {
                        set_id: r.set_id,
                        slot: SLOTS.into_iter().find(|s| s.as_str() == r.slot)?,
                        rarity: r.rarity,
                        level: r.level,
                        main: r.main.property.clone(),
                        subs: r.subs.iter().map(|s| (s.property.clone(), s.value)).collect(),
                    })
                })
                .collect(),
            traces: c.traces.clone(),
        }
    }
}

const SLOTS: [Slot; 6] = [Slot::Head, Slot::Hands, Slot::Body, Slot::Feet, Slot::Sphere, Slot::Rope];

/// Compare un build à un kit.
pub fn compare(cat: &Catalogue, kit: &Kit, build: &Build) -> Comparison {
    let g = &kit.goals;
    let mut total = 0.0;
    let mut lost = 0.0;
    let mut out: Vec<Improvement> = Vec::new();
    // Compte `max` points, dont `missing` (0 à 1) sont perdus à cause de `step`.
    let mut check = |max: f64, missing: f64, effort: Effort, step: Step| {
        total += max;
        let points = max * missing.clamp(0.0, 1.0);
        if points > 0.0 {
            lost += points;
            out.push(Improvement { step, effort, points });
        }
    };
    let gap = |have: u32, goal: u32| goal.saturating_sub(have) as f64 / goal.max(1) as f64;

    // Les derniers niveaux comptent autant que les premiers : 20 niveaux de
    // retard suffisent à perdre tous les points.
    check(
        P_LEVEL,
        g.level.saturating_sub(build.level) as f64 / 20.0,
        Effort::Materials,
        Step::Level { from: build.level, to: g.level },
    );

    let traces_known = !build.traces.is_empty();
    if traces_known {
        for (i, max) in trace_points(&kit.traces).into_iter().enumerate() {
            let index = i as u32 + 1;
            let id = build.character_id * 1000 + index;
            let from = build.traces.iter().find(|t| t.0 == id).map_or(1, |t| t.1);
            let to = if index == 1 { g.basic } else { g.skills };
            check(max, gap(from, to), Effort::Materials, Step::Trace { index, from, to });
        }
    }

    match build.cone {
        None => check(P_CONE + P_CONE_LEVEL, 1.0, Effort::Cone, Step::Cone { from: None, to: kit.cones.clone() }),
        Some((id, level)) => {
            let path = cat.character(build.character_id).map(|c| c.path.as_str());
            let missing = match cat.light_cone(id) {
                _ if kit.cones.contains(&id) => 0.0,
                // Bonne voie : l'effet s'applique, le cône reste utilisable.
                Some(c) if Some(c.path.as_str()) == path && c.rarity == 5 => 0.35,
                Some(c) if Some(c.path.as_str()) == path => 0.6,
                _ => 1.0,
            };
            if missing >= 1.0 {
                // Mauvaise voie : l'effet ne s'applique pas, le monter ne servirait à rien.
                check(P_CONE + P_CONE_LEVEL, 1.0, Effort::Cone, Step::Cone { from: Some(id), to: kit.cones.clone() });
            } else {
                check(P_CONE, missing, Effort::Cone, Step::Cone { from: Some(id), to: kit.cones.clone() });
                check(
                    P_CONE_LEVEL,
                    g.cone_level.saturating_sub(level) as f64 / 20.0,
                    Effort::Materials,
                    Step::ConeLevel { from: level, to: g.cone_level },
                );
            }
        }
    }

    let relics_known = !build.relics.is_empty();
    let mut relics = Vec::with_capacity(6);
    if relics_known {
        let mut caverne: HashMap<u32, u32> = HashMap::new();
        let mut planar: HashMap<u32, u32> = HashMap::new();
        for r in &build.relics {
            let m = if matches!(r.slot, Slot::Sphere | Slot::Rope) { &mut planar } else { &mut caverne };
            *m.entry(r.set_id).or_default() += 1;
        }
        let (have, target) = best_set(&caverne, &kit.sets);
        check(
            P_SET,
            (4 - have) as f64 / 4.0,
            Effort::Farm,
            Step::Set { planar: false, to: target.to_vec(), have, need: 4 },
        );
        let ornaments: Vec<Vec<u32>> = kit.ornaments.iter().map(|&o| vec![o]).collect();
        let (have_p, target_p) = best_set(&planar, &ornaments);
        let have_p = have_p.min(2);
        check(
            P_ORNAMENT,
            (2 - have_p) as f64 / 2.0,
            Effort::Farm,
            Step::Set { planar: true, to: target_p.to_vec(), have: have_p, need: 2 },
        );

        for slot in SLOTS {
            let wanted = kit.mains.of(slot);
            let main_max = if wanted.is_empty() { 0.0 } else { P_MAIN };
            let Some(r) = build.relics.iter().find(|r| r.slot == slot) else {
                check(main_max + P_RELIC_LEVEL + P_SUBS, 1.0, Effort::Farm, Step::MissingRelic { slot });
                continue;
            };
            let main_ok = wanted.is_empty() || wanted.contains(&r.main);
            let rolls = useful_rolls(&kit.weights, &r.subs);
            let level_ok = r.level >= g.relic_level && r.rarity >= g.relic_rarity;
            let pieces = if matches!(slot, Slot::Sphere | Slot::Rope) { target_p } else { target };
            relics.push(RelicCheck { slot, main_ok, set_ok: pieces.contains(&r.set_id), level_ok, rolls });
            if !main_ok {
                // Une pièce à remplacer : inutile de conseiller de la monter ou
                // de détailler ses sous-stats, tout est compté ensemble.
                check(
                    main_max + P_RELIC_LEVEL + P_SUBS,
                    1.0,
                    Effort::Farm,
                    Step::MainStat { slot, from: r.main.clone(), to: wanted.to_vec() },
                );
                continue;
            }
            // Stat principale correcte : points acquis.
            check(main_max, 0.0, Effort::Farm, Step::MissingRelic { slot });
            let max_level = r.rarity as u32 * 3;
            if r.rarity < g.relic_rarity {
                check(P_RELIC_LEVEL + P_SUBS, 1.0, Effort::Farm, Step::RelicRarity { slot, from: r.rarity, to: g.relic_rarity });
                continue;
            }
            let goal_level = g.relic_level.min(max_level);
            if r.level < goal_level {
                // Une relique pas encore montée peut encore gagner des jets : on
                // ne juge ses sous-stats qu'une fois l'objectif de niveau atteint.
                check(
                    P_RELIC_LEVEL + P_SUBS,
                    gap(r.level, goal_level),
                    Effort::Materials,
                    Step::RelicLevel { slot, from: r.level, to: goal_level },
                );
            } else {
                check(P_RELIC_LEVEL, 0.0, Effort::Materials, Step::RelicLevel { slot, from: r.level, to: goal_level });
                check(P_SUBS, 1.0 - rolls / g.rolls, Effort::Farm, Step::SubStats { slot, rolls, goal: g.rolls });
            }
        }
    }

    out.sort_by(|a, b| {
        let v = |i: &Improvement| i.points / i.effort.cost();
        v(b).total_cmp(&v(a))
    });
    // En points sur 100, quel que soit ce qui est connu du build.
    for i in &mut out {
        i.points = i.points / total * 100.0;
    }
    Comparison {
        tier: kit.tier,
        progress: 100.0 * (1.0 - lost / total),
        improvements: out,
        relics,
        relics_known,
        traces_known,
    }
}
