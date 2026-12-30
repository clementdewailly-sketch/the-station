//! Combats de fin de jeu : boss en cours, effets du moment, stats des ennemis.
//!
//! Le paquet est construit par `tools/combat/construire.mjs`, embarqué dans
//! l'app et remplacé par une version plus récente quand le réseau le permet.

use std::collections::{BTreeMap, HashMap};
use std::sync::Arc;

use serde::{Deserialize, Serialize};

use super::lang::Library;
use super::setup::{mode_script, Attack, Fight, Foe, Shape, Wave};
use crate::error::{Error, Result};

pub const ROTATIONS_FORMAT: u32 = 1;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RotationsInfo {
    pub format: u32,
    pub source: String,
    pub revision: String,
    pub built_at: u64,
    pub fingerprint: String,
}

/// Énergie, points de compétence et robustesse d'une compétence.
#[derive(Debug, Clone, Default, PartialEq, Deserialize, Serialize)]
#[serde(from = "[f64; 5]", into = "[f64; 5]")]
pub struct SkillInfo {
    pub energy: f64,
    /// Points gagnés (positif) ou dépensés (négatif).
    pub sp: f64,
    /// Cible unique, tous les ennemis, voisins.
    pub tough: [f64; 3],
    /// Part de chaque coup, rangée à part dans le paquet.
    pub hits: Option<Arc<Hits>>,
}

/// Répartition des coups d'une compétence : une liste de parts par attaque différente,
/// dans l'ordre du script du jeu.
#[derive(Debug, Clone, Default, PartialEq, Deserialize, Serialize)]
pub struct Hits {
    /// Cible principale, voisins, tous les ennemis.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub one: Vec<Vec<f64>>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub adj: Vec<Vec<f64>>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub all: Vec<Vec<f64>>,
    /// Chaque ennemi d'une boucle du script : cible, voisins ou tous.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub any: Vec<Vec<f64>>,
}

impl From<[f64; 5]> for SkillInfo {
    fn from(v: [f64; 5]) -> Self {
        Self { energy: v[0], sp: v[1], tough: [v[2], v[3], v[4]], hits: None }
    }
}

impl From<SkillInfo> for [f64; 5] {
    fn from(s: SkillInfo) -> Self {
        [s.energy, s.sp, s.tough[0], s.tough[1], s.tough[2]]
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Text {
    pub name: String,
    pub desc: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Monster {
    pub name: String,
    /// Nom de fichier de ses images, sans extension.
    #[serde(default)]
    pub icon: String,
    /// 0 : ordinaire, 1 : élite, 2 : boss.
    pub rank: u8,
    pub weak: Vec<u8>,
    pub res: [f64; 7],
    /// Nombre de barres de PV.
    pub phases: u32,
    /// (part d'ATQ, portée, énergie rendue)
    pub attacks: Vec<(f64, u8, f64)>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub abilities: Vec<Text>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Effect {
    pub name: String,
    pub desc: String,
    pub params: Vec<f64>,
}

/// (ennemi, PV par barre, ATQ, VIT, robustesse, résistance aux effets)
pub type FoeRow = (u32, f64, f64, f64, f64, f64);

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WaveRow {
    /// Fiction pure : part des PV max de l'élite retirée par petit ennemi vaincu.
    pub chip: f64,
    /// Multiplicateurs d'ATQ et de PV de la vague, déjà comptés dans ses ennemis ; il
    /// reste à les appliquer à ceux qu'ils invoquent.
    #[serde(default = "plain")]
    pub boost: [f64; 2],
    pub foes: Vec<FoeRow>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Node {
    pub name: String,
    pub level: u32,
    /// Éléments conseillés par le jeu.
    pub advised: Vec<u8>,
    /// Valeur d'action au-delà de laquelle on arrête de simuler.
    pub limit: f64,
    /// Valeur d'action à ne pas dépasser pour la note maximale.
    pub goal: f64,
    /// Durée du premier cycle.
    #[serde(default = "first_cycle")]
    pub first: f64,
    /// Mémoire du chaos : une nouvelle vague rend un premier cycle entier.
    #[serde(skip)]
    pub renew: bool,
    /// Fiction pure.
    #[serde(skip)]
    pub fiction: bool,
    /// DÉF des ennemis ; absente des anciens paquets.
    #[serde(default)]
    pub def: Option<f64>,
    /// Chances d'appliquer des effets de ses ennemis, propres au niveau de l'étage.
    #[serde(default)]
    pub proba: f64,
    /// Effets toujours actifs, puis effets au choix.
    pub effects: Vec<u32>,
    pub choices: Vec<u32>,
    pub waves: Vec<WaveRow>,
    /// Ennemis que ceux-ci peuvent invoquer.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub minions: Vec<FoeRow>,
    /// Multiplicateur d'ATQ de l'étage.
    #[serde(default = "one")]
    pub power: f64,
    /// Multiplicateur de VIT de l'étage : il vaut aussi pour les comptes à rebours.
    #[serde(default = "one")]
    pub pace: f64,
}

fn one() -> f64 {
    1.0
}

fn plain() -> [f64; 2] {
    [1.0; 2]
}

/// DÉF d'un ennemi : 1000 au niveau 80, et plus rien de gagné après le niveau 100.
pub fn foe_def(level: f64) -> f64 {
    200.0 + 10.0 * level.min(100.0)
}

fn first_cycle() -> f64 {
    150.0
}

/// « Mêlée du milieu de partie » de l'Arbitrage d'anomalie : écrite dans
/// `combat.txt`, car la source des rotations ne la rattache à aucun combat.
const MAYHEM: u32 = 900_001;

/// Fiction pure : au-delà de ce nombre, les ennemis d'une vague arrivent par renforts.
const HORDE: usize = 10;
/// « Agrégat fictif » : jauge invisible d'une vague sans élite. Chaque ennemi
/// vaincu lui retire un vingtième de ses PV, et sa chute finit la vague.
const GATHERING: u32 = 8_003_060;
const GATHERED: usize = 20;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Rotation {
    /// moc, pf, as ou aa.
    pub mode: String,
    pub id: u32,
    pub name: String,
    /// Heure du serveur, « 2026-12-14 04:00:00 ». Absente si la source l'ignore.
    pub begin: Option<String>,
    pub end: Option<String>,
    pub nodes: Vec<Node>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Rotations {
    pub info: RotationsInfo,
    pub rotations: Vec<Rotation>,
    pub monsters: BTreeMap<u32, Monster>,
    pub effects: BTreeMap<u32, Effect>,
    pub skills: HashMap<u32, SkillInfo>,
    /// Attaques en plusieurs coups, par compétence (`tools/combat/coups.mjs`).
    #[serde(default)]
    pub hits: HashMap<u32, Hits>,
    pub elation: HashMap<u32, i32>,
    /// Scripts des ennemis, chargés à part.
    #[serde(skip)]
    pub book: Option<Arc<super::book::Book>>,
}

/// Décalage horaire du serveur d'un compte, en secondes.
pub fn server_offset(uid: &str) -> i64 {
    match uid.chars().next() {
        Some('6') => -5 * 3600,
        Some('7') => 3600,
        Some('1' | '2' | '5' | '8' | '9') => 8 * 3600,
        // Par défaut : Europe.
        _ => 3600,
    }
}

/// « 2026-12-14 04:00:00 » à l'heure du serveur, en secondes UTC.
pub fn server_time(s: &str, offset: i64) -> Option<i64> {
    let mut it = s.split(['-', ' ', ':']).map(|x| x.parse::<i64>().ok());
    let mut next = || it.next().flatten();
    let (y, m, d, h, mi, sec) = (next()?, next()?, next()?, next()?, next()?, next()?);
    if !(1..=12).contains(&m) || !(1..=31).contains(&d) {
        return None;
    }
    // Jours depuis 1970, calendrier grégorien.
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let doy = (153 * (m + if m > 2 { -3 } else { 9 }) + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    let days = era * 146_097 + doe - 719_468;
    Some(days * 86_400 + h * 3600 + mi * 60 + sec - offset)
}

impl Rotations {
    pub fn from_json(bytes: &[u8]) -> Result<Self> {
        let mut r: Self = serde_json::from_slice(bytes)?;
        for rot in r.rotations.iter_mut().filter(|r| r.mode == "moc") {
            rot.nodes.iter_mut().for_each(|n| n.renew = true);
        }
        for rot in r.rotations.iter_mut().filter(|r| r.mode == "pf") {
            rot.nodes.iter_mut().for_each(|n| n.fiction = true);
        }
        for (id, h) in &r.hits {
            let whole = |p: &Vec<f64>| !p.is_empty() && (p.iter().sum::<f64>() - 1.0).abs() < 0.03;
            if ![&h.one, &h.adj, &h.all, &h.any].into_iter().flatten().all(whole) {
                return Err(Error::Catalogue(format!("compétence {id} : coups mal répartis")));
            }
            r.skills.entry(*id).or_default().hits = Some(Arc::new(h.clone()));
        }
        if r.info.format != ROTATIONS_FORMAT {
            return Err(Error::Catalogue(format!("format de rotations {} non pris en charge", r.info.format)));
        }
        for rot in &r.rotations {
            for n in &rot.nodes {
                if n.waves.is_empty() || n.waves.iter().any(|w| w.foes.is_empty()) {
                    return Err(Error::Catalogue(format!("{} : combat sans ennemi", rot.name)));
                }
                if n.waves.iter().flat_map(|w| &w.foes).chain(&n.minions).any(|f| !r.monsters.contains_key(&f.0)) {
                    return Err(Error::Catalogue(format!("{} : ennemi inconnu", rot.name)));
                }
            }
        }
        Ok(r)
    }

    /// Avec le comportement des ennemis, écrit au même moment que les rotations.
    pub fn with_scripts(bytes: &[u8], scripts: &[u8]) -> Result<Self> {
        let mut r = Self::from_json(bytes)?;
        let book = super::book::Book::from_json(scripts)?;
        if book.fingerprint != r.info.fingerprint {
            return Err(Error::Catalogue("les comportements des ennemis ne vont pas avec ces rotations".into()));
        }
        r.book = Some(Arc::new(book));
        Ok(r)
    }

    /// Rotation en cours d'un mode à cette date.
    pub fn current(&self, mode: &str, now: i64, offset: i64) -> Option<&Rotation> {
        self.rotations.iter().filter(|r| r.mode == mode).find(|r| {
            let after = r.begin.as_deref().is_none_or(|b| server_time(b, offset).is_some_and(|t| t <= now));
            let before = r.end.as_deref().is_none_or(|e| server_time(e, offset).is_some_and(|t| now < t));
            after && before
        })
    }

    /// Prépare le combat contre un nœud, avec l'effet choisi.
    pub fn fight(&self, n: &Node, choice: Option<u32>, lib: &Library) -> Fight {
        let waves = n
            .waves
            .iter()
            .map(|w| {
                let mut foes: Vec<Foe> = w.foes.iter().map(|f| self.foe(f, n)).collect();
                let horde = w.foes.len() > HORDE;
                let mut chip = w.chip;
                if horde && foes[0].id == GATHERING {
                    // Vague sans élite : elle finit au bout de vingt ennemis vaincus.
                    foes.truncate(1 + GATHERED);
                    if self.book.is_some() {
                        foes[0].hp = foes[1..].iter().map(|f| f.hp).sum();
                        foes.extend(w.foes[1 + GATHERED..].iter().map(|f| self.foe(f, n)));
                        chip = 1.0 / GATHERED as f64;
                    } else {
                        foes.remove(0);
                    }
                }
                Wave { chip, foes, horde: horde && chip > 0.0, boost: w.boost }
            })
            .collect();
        let modes = n
            .effects
            .iter()
            .copied()
            .chain(choice)
            .chain((n.first > 150.0 && n.limit > n.first + 200.0).then_some(MAYHEM))
            .filter_map(|id| mode_script(lib, id, self.effects.get(&id).map_or(&[][..], |e| &e.params)))
            .collect();
        let minions = n.minions.iter().map(|f| self.foe(f, n)).collect();
        Fight { waves, modes, limit: n.limit, first: n.first, renew: n.renew, fiction: n.fiction, minions, guest_atk: n.power, guest_spd: n.pace, book: self.book.clone() }
    }

    /// PV d'un ennemi, toutes ses phases comprises.
    pub fn life(&self, f: &FoeRow) -> f64 {
        let beast = self.book.as_ref().and_then(|b| b.beasts.get(&f.0));
        let phases = self.monsters.get(&f.0).map_or(1, |m| m.phases.max(1));
        f.1 * (1..=phases).map(|p| beast.map_or(1.0, |b| b.size(p)[0])).sum::<f64>()
    }

    fn foe(&self, f: &FoeRow, n: &Node) -> Foe {
        let m = &self.monsters[&f.0];
        let attacks: Arc<[Attack]> = m
            .attacks
            .iter()
            .map(|a| Attack {
                mult: a.0,
                side: 0.0,
                shape: match a.1 {
                    0 => Shape::Single,
                    1 => Shape::Blast,
                    _ => Shape::All,
                },
                energy: a.2,
            })
            .collect();
        // Sans attaque connue (ses invocations frappent pour lui) : une frappe moyenne.
        let attacks = if attacks.is_empty() {
            vec![Attack { mult: 2.5, side: 0.0, shape: Shape::Single, energy: 10.0 }].into()
        } else {
            attacks
        };
        Foe {
            id: f.0,
            hp: f.1,
            atk: f.2,
            speed: f.3,
            level: n.level as f64,
            def: n.def.unwrap_or_else(|| foe_def(n.level as f64)),
            weak: m.weak.iter().fold(0, |a, e| a | 1 << e),
            res: m.res,
            toughness: f.4,
            phases: m.phases,
            elite: m.rank >= 1,
            boss: m.rank >= 2,
            effect_res: f.5,
            effect_hit: n.proba,
            delay: None,
            attacks,
            quirk: Default::default(),
        }
    }
}
