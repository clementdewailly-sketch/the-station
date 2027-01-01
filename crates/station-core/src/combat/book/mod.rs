//! Scripts des ennemis, prêts à être joués par `engine::foes`.
//!
//! Le jeu décrit chaque ennemi par des données : décisions, capacités, états et
//! réactions. `tools/combat/scripts.mjs` les réduit à ce qui compte ; ce module
//! les traduit en instructions typées. Rien n'est propre à un boss : un nouvel
//! ennemi fonctionne dès que ses règles sont connues ici. Une règle inconnue
//! devient [`Op::Unknown`] ou [`Test::Unknown`], comptée dans [`Beast::gaps`].

use std::collections::{BTreeSet, HashMap};
use std::sync::Arc;

use serde::Deserialize;
use serde_json::Value as J;

use super::lang::{tag, Stat};
use crate::error::{Error, Result};

mod reader;
mod types;

use reader::{Reader, Seen};
pub use types::*;
use types::KNOWN_FLAGS;

/// Rang des intervenants parmi les morceaux cités.
const EVENT: u8 = 4;
/// Clé réservée : la jauge de Panache, surveillée comme une variable.
pub const PUNCH: i32 = i32::MIN;

pub const BOOK_FORMAT: u32 = 1;

pub type Sym = u32;
/// Un bit par marque de comportement (« brisé », « contrôlé »…).
pub type Flags = u128;

#[derive(Debug, Clone, PartialEq)]
pub struct Skill {
    pub name: Sym,
    pub label: String,
    pub ability: Sym,
    pub reach: SkillReach,
    pub kind: Sym,
    pub energy: f64,
    /// Tours avant le premier usage, puis entre deux usages.
    pub cd: [f64; 2],
    /// Cibles permises, si le jeu les restreint.
    pub filter: Option<Aim>,
    /// Le jeu automatique n'y pense que si ces variables valent (ou non) ces nombres.
    pub when: Box<[(i32, f64, bool)]>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum SkillReach {
    Enemy,
    Enemies,
    Caster,
    Friend,
    Friends,
}

/// Un ennemi et tout ce qu'il sait faire.
#[derive(Debug, Clone)]
pub struct Beast {
    pub id: u32,
    pub name: String,
    pub template: u32,
    pub group: u32,
    pub rank: u8,
    /// Part de la jauge à parcourir à son arrivée.
    pub delay: f64,
    /// Barres de robustesse.
    pub bars: u32,
    pub phases: u32,
    /// PV et robustesse de chaque phase, en part de la première.
    pub bulk: Vec<[f64; 2]>,
    pub resist: Vec<(Flags, f64)>,
    pub skills: Vec<Skill>,
    pub passives: Vec<Sym>,
    /// Capacités déclarées, qu'une règle lancera plus tard.
    pub stock: Vec<Sym>,
    pub vars: Vec<(i32, f64)>,
    pub params: HashMap<String, Vec<f64>>,
    pub ai: Vec<Choice>,
    pub groups: usize,
    pub sequence: Vec<Sym>,
    /// Règles que le moteur ne reproduit pas, sans doublon.
    pub gaps: Vec<String>,
    /// Instructions comprises et total, pour mesurer la fidélité.
    pub known: (u32, u32),
    /// Ses scripts entament la robustesse d'un autre ennemi (bras, serviteurs) :
    /// le briser ouvre la garde du boss.
    pub lever: bool,
    rename: HashMap<Sym, Sym>,
    /// Intervenant : ATQ, VIT et jauge d'énergie, puis son camp.
    pub base: [f64; 3],
    pub dark: bool,
    /// Allié de passage : il attaque à chacun de ses tours.
    pub joins: bool,
}

impl Beast {
    /// PV et robustesse d'une phase, en part de la première.
    pub fn size(&self, phase: u32) -> [f64; 2] {
        self.bulk.get(phase.max(1) as usize - 1).copied().unwrap_or([1.0; 2])
    }

    /// Part des règles de cet ennemi que le moteur sait jouer.
    pub fn fidelity(&self) -> f64 {
        if self.known.1 == 0 {
            1.0
        } else {
            self.known.0 as f64 / self.known.1 as f64
        }
    }
}

/// Tous les scripts.
#[derive(Debug, Clone, Default)]
pub struct Book {
    /// Même empreinte que les rotations construites avec lui.
    pub fingerprint: String,
    /// Nom affiché en jeu des états courants, et s'il s'agit d'un malus.
    pub titles: HashMap<String, (String, u8)>,
    syms: Vec<String>,
    index: HashMap<String, Sym>,
    flags: HashMap<String, u8>,
    pub beasts: HashMap<u32, Arc<Beast>>,
    /// Intervenants qui ne sont pas des ennemis.
    pub events: HashMap<u32, Arc<Beast>>,
    abilities: HashMap<Sym, Arc<Ability>>,
    modifiers: HashMap<Sym, Arc<Modifier>>,
    templates: HashMap<Sym, Block>,
    alias: HashMap<Sym, Aim>,
}

#[derive(Deserialize)]
struct RawBook {
    #[serde(default)]
    titles: HashMap<String, (String, u8)>,
    monsters: HashMap<u32, RawBeast>,
    #[serde(default)]
    events: HashMap<u32, RawBeast>,
    abilities: HashMap<String, J>,
    modifiers: HashMap<String, J>,
    alias: HashMap<String, J>,
    templates: HashMap<String, J>,
}

#[derive(Deserialize)]
struct RawBeast {
    name: String,
    #[serde(default)]
    template: u32,
    #[serde(default)]
    group: u32,
    #[serde(default)]
    rank: u8,
    #[serde(default)]
    delay: f64,
    #[serde(default)]
    stances: u32,
    #[serde(default)]
    phases: u32,
    #[serde(default)]
    bulk: Vec<[f64; 2]>,
    #[serde(default)]
    resist: HashMap<String, f64>,
    #[serde(default)]
    skills: HashMap<String, RawSkill>,
    #[serde(default)]
    passives: Vec<String>,
    #[serde(default)]
    stock: Vec<String>,
    #[serde(default)]
    vars: HashMap<String, f64>,
    #[serde(default)]
    params: HashMap<String, Vec<f64>>,
    #[serde(default)]
    ai: Vec<J>,
    #[serde(default)]
    sequence: Vec<String>,
    #[serde(default)]
    rename: HashMap<String, HashMap<String, String>>,
    #[serde(default)]
    base: Vec<f64>,
    #[serde(default)]
    team: String,
    #[serde(default)]
    kind: String,
}

#[derive(Deserialize)]
struct RawSkill {
    #[serde(default)]
    ability: String,
    #[serde(default)]
    target: String,
    #[serde(default, rename = "type")]
    kind: String,
    #[serde(default)]
    name: String,
    #[serde(default)]
    energy: f64,
    #[serde(default)]
    cd: Vec<f64>,
    #[serde(default)]
    filter: J,
    #[serde(default)]
    when: Vec<(String, f64, u8)>,
}

impl Book {
    pub fn from_json(bytes: &[u8]) -> Result<Self> {
        let raw: J = serde_json::from_slice(bytes)?;
        let format = raw["info"]["format"].as_u64().unwrap_or(0) as u32;
        if format != BOOK_FORMAT {
            return Err(Error::Catalogue(format!("format de comportements {format} non pris en charge")));
        }
        let fingerprint = raw["info"]["fingerprint"].as_str().unwrap_or("").to_string();
        let raw: RawBook = serde_json::from_value(raw)?;
        let mut b = Reader::default();
        b.book.fingerprint = fingerprint;
        b.book.titles = raw.titles;
        for f in KNOWN_FLAGS {
            b.flag(f);
        }
        b.book.sym("");
        // Ce que cite et ce que rate chaque morceau, pour l'attribuer aux ennemis.
        let mut parts: HashMap<(u8, Sym), Seen> = HashMap::new();
        for (n, j) in &raw.alias {
            let s = b.sym(n);
            let a = b.aim(j);
            b.book.alias.insert(s, a);
            parts.insert((0, s), b.take());
        }
        for (n, j) in &raw.templates {
            let s = b.sym(n);
            let t = b.block(j);
            b.book.templates.insert(s, t);
            parts.insert((1, s), b.take());
        }
        for (n, j) in &raw.modifiers {
            let s = b.sym(n);
            let base = b.sym(n.split('~').next().unwrap_or(n));
            let mut m = b.modifier(base, j);
            let kind = b.book.titles.get(n).or_else(|| b.book.titles.get(n.split('~').next()?)).map_or(0, |t| t.1);
            (m.bad, m.good) = (kind == 1, kind == 3);
            b.book.modifiers.insert(s, Arc::new(m));
            parts.insert((2, s), b.take());
        }
        for (n, j) in &raw.abilities {
            let s = b.sym(n);
            let base = b.sym(n.split('~').next().unwrap_or(n));
            let a = Ability {
                name: base,
                target: match j["target"].as_str().unwrap_or("") {
                    "Caster" => Reach::Caster,
                    "AllEnemy" => Reach::Enemies,
                    "AllTeamMember" => Reach::Allies,
                    "AllLightTeamMember" => Reach::Light,
                    "AllDarkTeamMember" => Reach::Dark,
                    "InherentTargetEntity" => Reach::Inherent,
                    _ => Reach::Skill,
                },
                add: b.block(&j["OnAdd"]),
                start: b.block(&j["OnStart"]),
                vars: b.reads(&j["vars"]),
            };
            b.book.abilities.insert(s, Arc::new(a));
            parts.insert((3, s), b.take());
        }
        // Un intervenant peut en appeler un autre : ce que chacun utilise, d'abord.
        for (id, r) in raw.events {
            let e = b.beast(id, r);
            let mut seen = b.take();
            seen.cites.extend(e.passives.iter().map(|s| (3, *s)));
            seen.cites.extend(e.skills.iter().map(|s| (3, s.ability)));
            parts.insert((EVENT, id as Sym), seen);
            b.book.events.insert(id, Arc::new(e));
        }
        for (id, r) in raw.monsters {
            let mut beast = b.beast(id, r);
            let own = b.take();
            // Tout ce qui peut servir à cet ennemi.
            let mut todo: Vec<(u8, Sym)> = beast.passives.iter().chain(&beast.stock).map(|s| (3, *s)).collect();
            todo.extend(beast.skills.iter().map(|s| (3, s.ability)));
            todo.extend(own.cites.iter().copied());
            let mut done: BTreeSet<(u8, Sym)> = BTreeSet::new();
            let mut gaps: BTreeSet<Sym> = own.gaps;
            let mut known = own.known;
            let mut lever = own.lever;
            while let Some((k, s)) = todo.pop() {
                let s = beast.rename.get(&s).copied().unwrap_or(s);
                if !done.insert((k, s)) {
                    continue;
                }
                if let Some(p) = parts.get(&(k, s)) {
                    gaps.extend(&p.gaps);
                    known = (known.0 + p.known.0, known.1 + p.known.1);
                    lever |= p.lever;
                    todo.extend(p.cites.iter().copied());
                }
            }
            beast.gaps = gaps.into_iter().map(|s| b.book.name(s).to_string()).collect();
            beast.gaps.sort();
            beast.known = known;
            beast.lever = lever;
            b.book.beasts.insert(id, Arc::new(beast));
        }
        Ok(b.book)
    }

    fn sym(&mut self, s: &str) -> Sym {
        if let Some(&i) = self.index.get(s) {
            return i;
        }
        let i = self.syms.len() as Sym;
        self.syms.push(s.to_string());
        self.index.insert(s.to_string(), i);
        i
    }

    pub fn find(&self, s: &str) -> Sym {
        self.index.get(s).copied().unwrap_or(0)
    }

    /// Drapeau de comportement, par son nom dans le jeu ; 0 si aucun script ne le cite.
    pub fn flag(&self, s: &str) -> Flags {
        self.flags.get(s).filter(|i| **i < 128).map_or(0, |i| 1 << i)
    }

    pub fn name(&self, s: Sym) -> &str {
        self.syms.get(s as usize).map_or("", |s| s)
    }

    fn renamed(b: &Beast, s: Sym) -> Sym {
        b.rename.get(&s).copied().unwrap_or(s)
    }

    pub fn ability(&self, b: &Beast, s: Sym) -> Option<&Arc<Ability>> {
        self.abilities.get(&Self::renamed(b, s))
    }

    pub fn modifier(&self, b: Option<&Beast>, s: Sym) -> Option<&Arc<Modifier>> {
        self.modifiers.get(&b.map_or(s, |b| Self::renamed(b, s)))
    }

    pub fn template(&self, b: Option<&Beast>, s: Sym) -> Option<&Block> {
        self.templates.get(&b.map_or(s, |b| Self::renamed(b, s)))
    }

    pub fn alias(&self, s: Sym) -> Option<&Aim> {
        self.alias.get(&s)
    }
}
