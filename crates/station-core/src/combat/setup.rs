//! Prépare un combat : builds du joueur, scripts des kits et ennemis.
//!
//! Les scripts sont « pliés » une fois pour toutes : chaque `$1` devient le
//! nombre lu dans la fiche au niveau de trace du joueur, les eidolons et les
//! traces non débloqués disparaissent. Le moteur ne manipule plus que des
//! nombres.

use std::collections::HashMap;
use std::sync::Arc;

use serde::{Deserialize, Serialize};

use super::engine::{Prepared, Ready, Statics};
use super::lang::*;
use super::rotations::SkillInfo;
use crate::catalogue::Catalogue;
use crate::sheets::{promotion_for, Sheet, Sheets, Variant};

// ---------------------------------------------------------------------------
// Builds
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ConeRef {
    pub id: u32,
    pub level: u32,
    pub promotion: u32,
    /// Superposition, 1 à 5.
    pub rank: u32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RelicRef {
    pub set_id: u32,
    /// head, hands, body, feet, sphere, rope.
    pub slot: String,
    pub rarity: u8,
    pub level: u32,
    pub main: (String, f64),
    pub subs: Vec<(String, f64)>,
}

/// Ce que porte un personnage, tel que connu.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Build {
    pub character: u32,
    pub level: u32,
    pub promotion: u32,
    pub eidolon: u32,
    pub cone: Option<ConeRef>,
    /// Niveaux des points de trace ; `None` : inconnus, estimés selon le niveau.
    pub traces: Option<HashMap<u32, u32>>,
    pub relics: Vec<RelicRef>,
    /// Stats finales lues en jeu, utilisées si les reliques sont inconnues.
    pub shown: Option<HashMap<String, f64>>,
    /// Le build est une supposition (personnage dont on ne connaît pas l'équipement).
    pub assumed: bool,
}

impl Build {
    /// Pièces portées par ensemble.
    pub fn sets(&self) -> HashMap<u32, u8> {
        let mut out = HashMap::new();
        for r in &self.relics {
            *out.entry(r.set_id).or_insert(0) += 1;
        }
        out
    }

    /// Niveau d'une trace, estimé selon le niveau du personnage si inconnu.
    pub fn point_level(&self, id: u32, max: u32, needs: (u32, u32)) -> u32 {
        let open = (needs.0 <= self.promotion && needs.1 <= self.level) as u32;
        match &self.traces {
            // La lecture à l'écran ne donne que les compétences : les bonus de
            // stats et les capacités sont supposés pris dès qu'ils sont ouverts.
            Some(t) if max <= 1 && !t.is_empty() && !t.keys().any(|k| (101..300).contains(&(k % 1000))) => open,
            Some(t) => t
                .get(&id)
                .or_else(|| t.get(&(id % 10_000_000)))
                .or_else(|| t.get(&(id + 10_000_000)))
                .copied()
                .unwrap_or((max > 1) as u32)
                .min(max),
            None if max <= 1 => open,
            None => {
                let cap = [1, 2, 3, 4, 6, 8, 10][self.promotion.min(6) as usize];
                // Attaque normale plafonnée à 6 ; compétences supposées à 8 au niveau 80.
                if max <= 6 {
                    cap.min(5).min(max)
                } else {
                    cap.min(8)
                }
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Ennemis et combat
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Shape {
    Single,
    Blast,
    All,
    /// Balayage : trois cibles de suite depuis la gauche, ou depuis la droite.
    Left,
    Right,
}

#[derive(Debug, Clone, Copy)]
pub struct Attack {
    /// Part de l'ATQ de l'ennemi.
    pub mult: f64,
    /// Part d'ATQ sur les voisins, si elle diffère.
    pub side: f64,
    pub shape: Shape,
    /// Énergie rendue au personnage touché.
    pub energy: f64,
}

#[derive(Debug, Clone)]
pub struct Foe {
    pub id: u32,
    pub hp: f64,
    pub atk: f64,
    pub speed: f64,
    pub level: f64,
    /// Un bit par élément, dans l'ordre de [`tag::ELEMENT_NAMES`].
    pub weak: u8,
    pub res: [f64; 7],
    pub toughness: f64,
    pub phases: u32,
    pub elite: bool,
    pub boss: bool,
    pub effect_res: f64,
    /// Part de la jauge à parcourir à l'arrivée, si le jeu la donne.
    pub delay: Option<f64>,
    pub attacks: Arc<[Attack]>,
    pub quirk: Quirk,
}

/// Comportement propre à un ennemi, écrit d'après les tables du jeu.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub enum Quirk {
    #[default]
    None,
    /// Sam : faiblesses protégées, Combustion secondaire, points calcinés.
    Sam,
    /// Gardien aurumaton : taux de sanction.
    Warden,
    /// Carapace de colère réprimée : carapace et deux actions par tour.
    Shell,
}

#[derive(Debug, Clone)]
pub struct Wave {
    pub foes: Vec<Foe>,
    /// Fiction pure : part des PV de l'élite retirée par petit ennemi vaincu.
    pub chip: f64,
    /// Fiction pure : les renforts arrivent sans fin, et la vague finit avec son élite.
    pub horde: bool,
}

pub struct Fight {
    pub waves: Vec<Wave>,
    pub modes: Vec<Arc<Script>>,
    /// Valeur d'action disponible.
    pub limit: f64,
    /// Durée du premier cycle ; les suivants durent 100.
    pub first: f64,
    /// Une nouvelle vague rend un premier cycle entier.
    pub renew: bool,
    /// Ennemis que ceux du combat peuvent invoquer.
    pub minions: Vec<Foe>,
    /// Multiplicateur d'ATQ de l'étage, pour ce qui frappe sans être un ennemi.
    pub guest_atk: f64,
    /// La même chose pour leur VIT.
    pub guest_spd: f64,
    /// Scripts des ennemis. Sans eux, chacun enchaîne ses attaques dans l'ordre.
    pub book: Option<Arc<super::book::Book>>,
}

impl Fight {
    pub fn total_hp(&self) -> f64 {
        let counted = |w: &'_ Wave, f: &Foe| !w.horde || f.elite;
        self.waves.iter().flat_map(|w| w.foes.iter().filter(move |f| counted(w, f))).map(|f| {
            let beast = self.book.as_ref().and_then(|b| b.beasts.get(&f.id));
            f.hp * (1..=f.phases.max(1)).map(|p| beast.map_or(1.0, |b| b.size(p)[0])).sum::<f64>()
        }).sum()
    }
}

/// Façon de jouer : essayée sous plusieurs formes, comme le ferait un joueur
/// qui cherche la meilleure rotation.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Style {
    /// Personnage mis en avant (indice dans l'équipe).
    pub carry: usize,
    /// Points de compétence laissés à l'attaquant par les autres.
    pub reserve: f64,
    /// Garder les ultimes de soutien pour le tour de l'attaquant.
    pub hold: bool,
    /// Pour chaque équipier, celui dont il attend le tour pour lancer son
    /// ultime (lui-même compris).
    pub cue: [Option<u8>; 4],
    /// Part de la jauge à parcourir par les ennemis à leur arrivée.
    pub foe_delay: f64,
    /// PV des ennemis par rapport à la normale : 1 pour un vrai combat. De
    /// petits écarts lissent l'effet d'un coup de trop ou de moins.
    pub foe_hp: f64,
    /// Achever d'abord l'ennemi le plus entamé, au lieu de viser le plus solide.
    pub finish: bool,
}

impl Default for Style {
    fn default() -> Self {
        Self { carry: 0, reserve: 1.0, hold: false, cue: [None; 4], foe_delay: 1.0, foe_hp: 1.0, finish: false }
    }
}

// ---------------------------------------------------------------------------
// Combattant
// ---------------------------------------------------------------------------

#[derive(Clone)]
pub struct Fighter {
    pub id: u32,
    pub role: Role,
    pub path: u32,
    pub element: u8,
    pub level: f64,
    pub energy: f64,
    pub taunt: f64,
    pub statics: Statics,
    pub kit: Arc<Script>,
    pub gear: Vec<Arc<Script>>,
    pub plays: Vec<Prepared>,
    pub els_priority: i32,
    /// Ce que la simulation ne reproduit pas pour ce personnage.
    pub gaps: Vec<String>,
    /// Le kit est décrit : sinon, seules ses attaques de base comptent.
    pub covered: bool,
}

impl Fighter {
    pub fn scripts(&self) -> impl Iterator<Item = &Arc<Script>> {
        std::iter::once(&self.kit).chain(&self.gear)
    }
}

/// Tout ce qu'il faut pour monter une équipe.
pub struct Data<'a> {
    pub catalogue: &'a Catalogue,
    pub sheets: &'a Sheets,
    pub library: &'a Library,
    pub skills: &'a HashMap<u32, SkillInfo>,
    pub elation: &'a HashMap<u32, i32>,
}

thread_local! {
    /// Paramètres cités par un script mais absents du jeu, relevés en test seulement.
    pub static MISSING: std::cell::RefCell<Vec<(u32, u8)>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// Valeurs qui remplacent les paramètres d'un script.
struct Env<'a> {
    param: &'a dyn Fn(u32, u8) -> Option<f64>,
    /// Compétence en cours (suffixe), pour `$1`.
    skill: u32,
    eidolon: u32,
    traces: [bool; 3],
    pieces: u8,
}

impl Env<'_> {
    fn open(&self, g: Gate) -> bool {
        match g {
            Gate::Always => true,
            Gate::Eidolon(n) => self.eidolon >= n as u32,
            Gate::Trace(n) => self.traces[(n as usize - 1).min(2)],
            Gate::Pieces(n) => self.pieces >= n,
        }
    }

    fn expr(&self, e: &Expr) -> Expr {
        let fold2 = |op: Op, a: Expr, b: Expr| {
            if let (Expr::Num(x), Expr::Num(y)) = (&a, &b) {
                let (x, y) = (*x, *y);
                let t = |b: bool| b as u8 as f64;
                return Expr::Num(match op {
                    Op::Add => x + y,
                    Op::Sub => x - y,
                    Op::Mul => x * y,
                    Op::Div => {
                        if y == 0.0 {
                            0.0
                        } else {
                            x / y
                        }
                    }
                    Op::Lt => t(x < y),
                    Op::Le => t(x <= y + 1e-9),
                    Op::Gt => t(x > y),
                    Op::Ge => t(x + 1e-9 >= y),
                    Op::Eq => t((x - y).abs() < 1e-9),
                    Op::Ne => t((x - y).abs() >= 1e-9),
                    Op::And => t(x != 0.0 && y != 0.0),
                    Op::Or => t(x != 0.0 || y != 0.0),
                });
            }
            Expr::Bin(op, a.into(), b.into())
        };
        match e {
            Expr::Param(s, i) => {
                let s = if *s == 0 { self.skill } else { *s };
                let v = (self.param)(s, *i);
                if cfg!(debug_assertions) && v.is_none() {
                    MISSING.with(|m| m.borrow_mut().push((s, *i)));
                }
                Expr::Num(v.unwrap_or(0.0))
            }
            Expr::Call(Func::Eidolon, _, n) => Expr::Num((self.eidolon >= *n) as u8 as f64),
            Expr::Call(Func::Trace, _, n) => {
                Expr::Num(self.traces[(*n as usize).clamp(1, 3) - 1] as u8 as f64)
            }
            Expr::Bin(op, a, b) => {
                let (a, b) = (self.expr(a), self.expr(b));
                match (op, &a, &b) {
                    (Op::And, Expr::Num(0.0), _) | (Op::And, _, Expr::Num(0.0)) => Expr::Num(0.0),
                    (Op::Mul, Expr::Num(0.0), _) | (Op::Mul, _, Expr::Num(0.0)) => Expr::Num(0.0),
                    (Op::Add, Expr::Num(0.0), _) => b,
                    (Op::Add | Op::Sub, _, Expr::Num(0.0)) => a,
                    _ => fold2(*op, a, b),
                }
            }
            Expr::Fn2(f, a, b) => {
                let (a, b) = (self.expr(a), self.expr(b));
                if let (Expr::Num(x), Expr::Num(y)) = (&a, &b) {
                    return Expr::Num(match f {
                        Func::Min => x.min(*y),
                        Func::Max => x.max(*y),
                        _ => (x + 1e-9).floor(),
                    });
                }
                Expr::Fn2(*f, a.into(), b.into())
            }
            Expr::Not(a) => match self.expr(a) {
                Expr::Num(x) => Expr::Num((x == 0.0) as u8 as f64),
                a => Expr::Not(a.into()),
            },
            Expr::If(c, a, b) => match self.expr(c) {
                Expr::Num(x) => self.expr(if x != 0.0 { a } else { b }),
                c => Expr::If(c.into(), self.expr(a).into(), self.expr(b).into()),
            },
            e => e.clone(),
        }
    }

    fn opt(&self, e: &Option<Expr>) -> Option<Expr> {
        e.as_ref().map(|e| self.expr(e))
    }

    fn mods(&self, m: &[Mod]) -> Vec<Mod> {
        m.iter().map(|m| Mod { stat: m.stat, mask: m.mask, value: self.expr(&m.value) }).collect()
    }

    fn block(&self, b: &Block) -> Block {
        let mut out = Vec::with_capacity(b.len());
        for s in b.iter() {
            self.stmt(s, &mut out);
        }
        out.into()
    }

    fn stmt(&self, s: &Stmt, out: &mut Vec<Stmt>) {
        let x = |e: &Expr| self.expr(e);
        let o = |e: &Option<Expr>| self.opt(e);
        out.push(match s {
            Stmt::Hit { sel, mult, scale, tags, element, tough, crit, by, punch, times } => Stmt::Hit {
                sel: *sel,
                mult: x(mult),
                scale: *scale,
                tags: *tags,
                element: *element,
                tough: o(tough),
                crit: crit.as_ref().map(|(a, b)| (x(a), x(b))),
                by: *by,
                punch: o(punch),
                times: o(times),
            },
            Stmt::Buff { sel, filter, mods, dur, tick, id, max, add, chance, own, debuff } => Stmt::Buff {
                sel: *sel,
                filter: o(filter),
                mods: self.mods(mods),
                dur: o(dur),
                tick: *tick,
                id: *id,
                max: o(max),
                add: o(add),
                chance: o(chance),
                own: *own,
                debuff: *debuff,
            },
            Stmt::Dot { sel, id, element, mult, scale, dur, chance, max, add } => Stmt::Dot {
                sel: *sel,
                id: *id,
                element: *element,
                mult: x(mult),
                scale: *scale,
                dur: x(dur),
                chance: o(chance),
                max: x(max),
                add: x(add),
            },
            Stmt::Proc { sel, frac, id } => Stmt::Proc { sel: *sel, frac: x(frac), id: *id },
            Stmt::Extend { sel, id, n } => Stmt::Extend { sel: *sel, id: *id, n: x(n) },
            Stmt::Set { var, op, value } => Stmt::Set { var: *var, op: *op, value: x(value) },
            Stmt::If { cond, yes, no } => match x(cond) {
                Expr::Num(v) => {
                    for s in if v != 0.0 { yes } else { no }.iter() {
                        self.stmt(s, out);
                    }
                    return;
                }
                cond => Stmt::If { cond, yes: self.block(yes), no: self.block(no) },
            },
            Stmt::Repeat { n, body } => Stmt::Repeat { n: x(n), body: self.block(body) },
            Stmt::Adv { sel, filter, by } => Stmt::Adv { sel: *sel, filter: o(filter), by: x(by) },
            Stmt::Energy { sel, filter, n, raw } => {
                Stmt::Energy { sel: *sel, filter: o(filter), n: x(n), raw: *raw }
            }
            Stmt::Sp(n) => Stmt::Sp(x(n)),
            Stmt::SpMax(n) => Stmt::SpMax(x(n)),
            Stmt::Heal { sel, n } => Stmt::Heal { sel: *sel, n: x(n) },
            Stmt::Shield { sel, n, dur, id, cap } => {
                Stmt::Shield { sel: *sel, n: x(n), dur: x(dur), id: *id, cap: o(cap) }
            }
            Stmt::Absorb(n) => Stmt::Absorb(x(n)),
            Stmt::Suffer { sel, n } => Stmt::Suffer { sel: *sel, n: x(n) },
            Stmt::Cleanse { sel, n } => Stmt::Cleanse { sel: *sel, n: x(n) },
            Stmt::Ward { sel, n, team } => Stmt::Ward { sel: *sel, n: x(n), team: *team },
            Stmt::Lose { sel, n } => Stmt::Lose { sel: *sel, n: x(n) },
            Stmt::Quake { n, times } => Stmt::Quake { n: x(n), times: x(times) },
            Stmt::Punch(n) => Stmt::Punch(x(n)),
            Stmt::Banger { sel, filter, n, dur } => Stmt::Banger { sel: *sel, filter: o(filter), n: x(n), dur: x(dur) },
            Stmt::Implant { sel, element, dur } => Stmt::Implant { sel: *sel, element: *element, dur: x(dur) },
            Stmt::Aha { n, mult } => Stmt::Aha { n: x(n), mult: x(mult) },
            Stmt::AhaAdv(n) => Stmt::AhaAdv(x(n)),
            Stmt::Els { sel, filter, n } => Stmt::Els { sel: *sel, filter: o(filter), n: x(n) },
            Stmt::Tough { sel, filter, n, fixed } => {
                Stmt::Tough { sel: *sel, filter: o(filter), n: x(n), fixed: *fixed }
            }
            Stmt::Shatter { sel, mult } => Stmt::Shatter { sel: *sel, mult: x(mult) },
            s => s.clone(),
        });
    }

    fn entity(&self, e: &Entity) -> Entity {
        Entity {
            name: e.name,
            timer: e.timer,
            hp: self.opt(&e.hp),
            spd: self.opt(&e.spd),
            abilities: e
                .abilities
                .iter()
                .map(|a| {
                    let env = Env { skill: a.skill, ..*self };
                    Ability { sp: env.opt(&a.sp), energy: env.opt(&a.energy), body: env.block(&a.body), ..a.clone() }
                })
                .collect(),
            uses: e
                .uses
                .iter()
                .filter(|u| self.open(u.gate))
                .map(|u| Use { gate: Gate::Always, ab: u.ab, cond: self.opt(&u.cond) })
                .collect(),
            passives: e
                .passives
                .iter()
                .filter(|p| self.open(p.gate))
                .map(|p| Passive { gate: Gate::Always, mods: self.mods(&p.mods), sel: p.sel, cond: self.opt(&p.cond) })
                .filter(|p| !matches!(p.cond, Some(Expr::Num(0.0))))
                .collect(),
            handlers: e
                .handlers
                .iter()
                .filter(|h| self.open(h.gate))
                .map(|h| Handler {
                    gate: Gate::Always,
                    event: h.event,
                    cond: self.opt(&h.cond),
                    body: self.block(&h.body),
                })
                .filter(|h| !h.body.is_empty() && !matches!(h.cond, Some(Expr::Num(0.0))))
                .collect(),
        }
    }

    fn script(&self, s: &Script) -> Arc<Script> {
        Arc::new(Script {
            id: s.id,
            role: s.role,
            main: self.entity(&s.main),
            memos: s.memos.iter().map(|m| self.entity(m)).collect(),
            vars: s.vars.iter().map(|(n, a, b)| (n.clone(), self.expr(a), self.opt(b))).collect(),
            special: s.special,
            cap: self.opt(&s.cap),
            overflow: self.opt(&s.overflow),
            ult_if: self.opt(&s.ult_if),
            ult_paused: s.ult_paused,
            techs: s.techs.iter().map(|t| Tech { body: self.block(&t.body), ..t.clone() }).collect(),
            notes: s.notes.clone(),
        })
    }
}

/// Script d'un mode de jeu ou d'un buff, avec ses paramètres.
pub fn mode_script(lib: &Library, id: u32, params: &[f64]) -> Option<Arc<Script>> {
    let s = lib.scripts.get(&(Kind::Mode, id))?;
    let param = |_: u32, i: u8| params.get((i as usize).wrapping_sub(1)).copied();
    Some(Env { param: &param, skill: 0, eidolon: 0, traces: [false; 3], pieces: 0 }.script(s))
}

/// Ajoute une propriété du jeu aux stats d'une unité.
pub fn add_property(st: &mut Statics, p: &str, v: f64) {
    let s = match p {
        "HPDelta" => Stat::Hp,
        "AttackDelta" => Stat::Atk,
        "DefenceDelta" => Stat::Def,
        "SpeedDelta" => Stat::Spd,
        "HPAddedRatio" => Stat::HpP,
        "AttackAddedRatio" => Stat::AtkP,
        "DefenceAddedRatio" => Stat::DefP,
        "SpeedAddedRatio" => Stat::SpdP,
        "CriticalChanceBase" | "CriticalChance" => Stat::Cr,
        "CriticalDamageBase" | "CriticalDamage" => Stat::Cd,
        "BreakDamageAddedRatioBase" | "BreakDamageAddedRatio" => Stat::Be,
        "StatusProbabilityBase" | "StatusProbability" => Stat::Ehr,
        "StatusResistanceBase" | "StatusResistance" => Stat::Eres,
        "SPRatioBase" | "SPRatio" => Stat::Err,
        "HealRatioBase" | "HealRatio" => Stat::Ohb,
        "HealTakenRatio" => Stat::InHeal,
        "ElationDamageAddedRatioBase" | "ElationDamageAddedRatio" => Stat::Ela,
        "AllDamageTypeAddedRatio" => Stat::Dmg,
        "BaseSpeed" => {
            st.base_spd += v;
            return;
        }
        _ => {
            if let Some(e) = p.strip_suffix("AddedRatio").and_then(tag::element_index) {
                st.elem[e as usize] += v;
            }
            return;
        }
    };
    st.add[s as usize] += v;
}

/// Niveau d'une compétence selon les traces et les eidolons.
pub fn skill_level(v: &Variant, b: &Build, skill: u32) -> usize {
    let Some(s) = v.skills.iter().find(|s| s.id == skill) else { return 1 };
    let base = v
        .points
        .iter()
        .find(|p| p.id == s.point)
        .map_or(1, |p| b.point_level(p.id, p.max_level, (0, 0)).max(1));
    let extra: u32 = v
        .eidolons
        .iter()
        .filter(|e| e.rank <= b.eidolon)
        .flat_map(|e| &e.boosts)
        .filter(|(id, _)| *id == skill)
        .map(|(_, n)| n)
        .sum();
    ((base + extra) as usize).min(s.params.len().max(1))
}

/// Identifiant complet d'une compétence à partir de son suffixe.
pub fn skill_id(sheet: &Sheet, suffix: u32) -> u32 {
    if suffix >= 100 {
        return 1_000_000 + sheet.id * 100 + suffix - 100;
    }
    let base = if sheet.enhanced.is_some() { 10_000 + sheet.id } else { sheet.id };
    base * 100 + suffix
}

/// Stats hors combat : base, cône, traces et reliques.
pub fn statics(d: &Data, b: &Build) -> Option<Statics> {
    let sheet = d.sheets.character(b.character)?;
    let v = sheet.latest();
    let level = b.level.clamp(1, 80);
    let [hp, atk, def] = sheet.base_stats(level, b.promotion.max(promotion_for(level)))?;
    let mut st = Statics { base_atk: atk, base_hp: hp, base_def: def, base_spd: sheet.speed, ..Default::default() };
    st.add[Stat::Cr as usize] = sheet.crit_rate;
    st.add[Stat::Cd as usize] = sheet.crit_dmg;
    if let Some(c) = &b.cone {
        if let Some(s) = d.sheets.cone(c.id) {
            let l = c.level.clamp(1, 80);
            if let Some([h, a, f]) = s.base_stats(l, c.promotion.max(promotion_for(l))) {
                st.base_hp += h;
                st.base_atk += a;
                st.base_def += f;
            }
            if same_path(d, b.character, c.id) {
                for (p, v) in s.stats.get(c.rank.clamp(1, 5) as usize - 1).into_iter().flatten() {
                    add_property(&mut st, p, *v);
                }
            }
        }
    }
    for p in &v.points {
        let first = p.levels.first().map_or((0, 0), |l| (l.promotion, l.level));
        let n = b.point_level(p.id, p.max_level, first) as usize;
        for l in p.levels.iter().take(n) {
            for (p, v) in &l.stats {
                add_property(&mut st, p, *v);
            }
        }
    }
    if b.relics.is_empty() {
        if let Some(shown) = &b.shown {
            match_shown(&mut st, shown);
        }
    }
    for r in &b.relics {
        add_property(&mut st, &r.main.0, r.main.1);
        for (p, v) in &r.subs {
            add_property(&mut st, p, *v);
        }
    }
    Some(st)
}

/// Complète les stats pour retrouver celles lues sur la fiche en jeu.
fn match_shown(st: &mut Statics, shown: &HashMap<String, f64>) {
    let get = |names: &[&str]| names.iter().find_map(|n| shown.get(*n)).copied();
    let flat = [
        (Stat::Hp, Stat::HpP, st.base_hp, get(&["MaxHP", "HPDelta"])),
        (Stat::Atk, Stat::AtkP, st.base_atk, get(&["Attack", "AttackDelta"])),
        (Stat::Def, Stat::DefP, st.base_def, get(&["Defence", "DefenceDelta"])),
        (Stat::Spd, Stat::SpdP, st.base_spd, get(&["Speed", "SpeedDelta"])),
    ];
    for (f, p, base, v) in flat {
        if let Some(v) = v {
            st.add[f as usize] = (v - base * (1.0 + st.add[p as usize])).max(0.0);
        }
    }
    let ratio: [(Stat, &[&str]); 7] = [
        (Stat::Cr, &["CriticalChance", "CriticalChanceBase"]),
        (Stat::Cd, &["CriticalDamage", "CriticalDamageBase"]),
        (Stat::Be, &["BreakDamageAddedRatio", "BreakDamageAddedRatioBase"]),
        (Stat::Ohb, &["HealRatio", "HealRatioBase"]),
        (Stat::Ehr, &["StatusProbability", "StatusProbabilityBase"]),
        (Stat::Eres, &["StatusResistance", "StatusResistanceBase"]),
        (Stat::Ela, &["ElationDamageAddedRatio", "ElationDamageAddedRatioBase"]),
    ];
    for (s, names) in ratio {
        if let Some(v) = get(names) {
            st.add[s as usize] = v;
        }
    }
    // Le jeu affiche la régénération d'énergie à partir de 100 %.
    if let Some(v) = get(&["SPRatio", "SPRatioBase"]) {
        st.add[Stat::Err as usize] = if v >= 1.0 { v - 1.0 } else { v };
    }
    for (i, e) in tag::ELEMENT_NAMES.iter().enumerate() {
        if let Some(v) = shown.get(&format!("{e}AddedRatio")) {
            st.elem[i] = *v;
        }
    }
}

fn same_path(d: &Data, character: u32, cone: u32) -> bool {
    match (d.catalogue.character(character), d.catalogue.light_cone(cone)) {
        (Some(c), Some(l)) => c.path == l.path,
        _ => false,
    }
}

/// Monte un combattant à partir de son build.
pub fn fighter(d: &Data, b: &Build) -> Option<Fighter> {
    let sheet = d.sheets.character(b.character)?;
    let info = d.catalogue.character(b.character)?;
    let v = sheet.latest();
    let param = |suffix: u32, i: u8| {
        // 929 : la compétence 29 (Ascension de l'Allégresse) renforcée par l'eidolon 2 d'Aha.
        let (suffix, boosted) = if suffix == 929 { (29, true) } else { (suffix, false) };
        let id = skill_id(sheet, suffix);
        let Some(s) = v.skills.iter().find(|s| s.id == id) else {
            // La source ne décrit le mnémesprit du Pionnier que pour une de ses deux formes.
            let twin = d.sheets.character(b.character.checked_sub(1).filter(|t| *t >= 8000)?)?;
            let s = twin.latest().skills.iter().find(|s| s.id == skill_id(twin, suffix))?;
            let level = b.point_level(s.point + 1000, 6, (0, 0)).max(1) as usize;
            return s.params.get(level - 1)?.get((i as usize).checked_sub(1)?).copied();
        };
        let level = if boosted { 2 } else { skill_level(v, b, id) };
        s.params.get(level - 1)?.get((i as usize).checked_sub(1)?).copied()
    };
    let base = if sheet.enhanced.is_some() { 10_000 + sheet.id } else { sheet.id };
    let trace = |k: u32| {
        v.points.iter().find(|p| p.id == base * 1000 + 100 + k).is_some_and(|p| {
            let need = p.levels.first().map_or((0, 0), |l| (l.promotion, l.level));
            b.point_level(p.id, 1, need) > 0
        })
    };
    let env = Env {
        param: &param,
        skill: 4,
        eidolon: b.eidolon,
        traces: [trace(1), trace(2), trace(3)],
        pieces: 0,
    };
    let mut gaps = Vec::new();
    let found = d.library.scripts.get(&(Kind::Character, b.character));
    let kit = match found {
        Some(s) => {
            gaps.extend(s.notes.iter().cloned());
            env.script(s)
        }
        None => {
            gaps.push("Kit pas encore décrit : seules ses stats comptent.".into());
            Arc::new(Script { id: b.character, role: Role::Support, ..Default::default() })
        }
    };
    let mut gear = Vec::new();
    if let Some(c) = &b.cone {
        if same_path(d, b.character, c.id) {
            match (d.library.scripts.get(&(Kind::Cone, c.id)), d.sheets.cone(c.id)) {
                (Some(s), Some(cs)) => {
                    let row = cs.params.get(c.rank.clamp(1, 5) as usize - 1);
                    let param = |_: u32, i: u8| row?.get((i as usize).checked_sub(1)?).copied();
                    gear.push(Env { param: &param, ..env }.script(s));
                }
                (None, Some(cs)) if !cs.desc.is_empty() => {
                    let name = d.catalogue.light_cone(c.id).map_or(String::new(), |l| l.name.clone());
                    gaps.push(format!("Effet du cône « {name} » non simulé : seules ses stats comptent."));
                }
                _ => {}
            }
        }
    }
    let mut sets: Vec<_> = b.sets().into_iter().filter(|(_, n)| *n >= 2).collect();
    sets.sort_unstable();
    for (id, n) in sets {
        if let Some(s) = d.library.scripts.get(&(Kind::Set, id)) {
            gear.push(Env { pieces: n, ..env }.script(s));
        }
    }
    let prepare = |e: &Entity| {
        let abilities = e
            .abilities
            .iter()
            .map(|a| {
                let i = (a.skill > 0).then(|| d.skills.get(&skill_id(sheet, a.skill))).flatten();
                let i = i.copied().unwrap_or_default();
                Ready::new(
                    a.name,
                    a.tags,
                    a.sp.clone().unwrap_or(Expr::Num(i.sp)),
                    a.energy.clone().unwrap_or(Expr::Num(i.energy)),
                    i.tough,
                    a.body.clone(),
                )
            })
            .collect::<Vec<_>>();
        let mut uses: Vec<_> = e.uses.iter().map(|u| (u.ab, u.cond.clone())).collect();
        if uses.is_empty() {
            // Sans consigne : compétence s'il y a des points, sinon attaque normale.
            if e.abilities.iter().any(|a| a.name == SKILL) {
                uses.push((SKILL, Some(Expr::Bin(Op::Ge, Expr::Spare.into(), Expr::Num(1.0).into()))));
            }
            if let Some(a) = e.abilities.iter().find(|a| a.name != SKILL && a.name != ULT && a.name != ELS) {
                uses.push((a.name, None));
            }
        }
        Prepared::new(abilities, uses)
    };
    let plays = std::iter::once(&kit.main).chain(&kit.memos).map(prepare).collect();
    Some(Fighter {
        id: b.character,
        role: kit.role,
        path: path_index(&info.path).unwrap_or(0),
        element: tag::element_index(&info.element).unwrap_or(0),
        level: b.level.clamp(1, 80) as f64,
        energy: sheet.energy.unwrap_or(0.0),
        taunt: sheet.taunt,
        statics: statics(d, b)?,
        kit,
        gear,
        plays,
        els_priority: d.elation.get(&b.character).copied().unwrap_or(0),
        gaps,
        covered: found.is_some(),
    })
}
