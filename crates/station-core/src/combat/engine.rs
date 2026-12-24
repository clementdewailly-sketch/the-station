//! Moteur de combat au tour par tour, à l'échelle de la valeur d'action.
//!
//! Déterministe : les critiques, les cibles au hasard et les chances d'effet
//! comptent pour leur moyenne. Une petite amélioration de build se voit donc
//! telle qu'elle est, sans être noyée dans la chance.

use std::sync::Arc;

use serde::Serialize;

use super::book::Book;
use super::lang::*;
use super::setup::{Attack, Fight, Fighter, Foe, Quirk, Shape, Style, Wave};

#[path = "foes.rs"]
mod foes;
use foes::{Den, Ev, Group, Soul, Tune};

pub const NONE: usize = usize::MAX;
/// Distance à parcourir pour jouer.
const GAUGE: f64 = 10_000.0;
/// Places pour les ennemis, invocations et pièces de boss comprises.
pub const FIELD: usize = 12;
/// Places pour les intervenants qui ne sont ni alliés ni ennemis.
const GUESTS: usize = 6;
/// Ennemis d'une vague présents en même temps au maximum.
const FRONT: usize = 5;
/// Dégâts de faille de base au niveau 80.
const BREAK_BASE: f64 = 3767.5533;
/// Dégâts d'allégresse de base au niveau 80.
const ELATION_BASE: f64 = 7535.107;
const MAX_DEPTH: u32 = 10;

/// Stats hors combat d'une unité.
#[derive(Debug, Clone)]
pub struct Statics {
    pub base_atk: f64,
    pub base_hp: f64,
    pub base_def: f64,
    pub base_spd: f64,
    pub add: [f64; N_STATS],
    pub elem: [f64; 7],
}

impl Default for Statics {
    fn default() -> Self {
        Self { base_atk: 0.0, base_hp: 0.0, base_def: 0.0, base_spd: 0.0, add: [0.0; N_STATS], elem: [0.0; 7] }
    }
}

#[derive(Debug, Clone)]
struct Effect {
    id: u16,
    src: usize,
    /// Tours restants ; négatif : permanent.
    dur: i32,
    tick: Tick,
    stacks: f64,
    debuff: bool,
    /// Posé pendant le tour du porteur : ce tour ne compte pas.
    fresh: bool,
    mods: Vec<(Stat, Mask, f64)>,
    /// Stats touchées, un bit chacune.
    stats: u64,
}

#[derive(Debug, Clone)]
struct Dot {
    id: u16,
    src: usize,
    el: u8,
    mult: f64,
    scale: Scale,
    dur: i32,
    stacks: f64,
}

/// Unité en jeu : personnage, mémosprite, compte à rebours, Aha ou ennemi.
#[derive(Debug, Clone)]
struct Unit {
    active: bool,
    foe: bool,
    timer: bool,
    /// Personnage propriétaire (lui-même pour un personnage).
    owner: usize,
    /// Indice de l'entité dans le script : 0 pour le personnage.
    entity: usize,
    el: u8,
    st: Statics,
    rem: f64,
    hp: f64,
    shield: Vec<(u16, f64, i32)>,
    energy: f64,
    paused: bool,
    effects: Vec<Effect>,
    dots: Vec<Dot>,
    bangers: Vec<(f64, i32)>,
    // Ennemis.
    level: f64,
    weak: u8,
    implants: Vec<(u8, i32)>,
    res: [f64; 7],
    tough: f64,
    max_tough: f64,
    broken: bool,
    /// Barre de robustesse supplémentaire (Fugue) restante.
    exo: f64,
    phases: u32,
    elite: bool,
    boss: bool,
    attacks: Arc<[Attack]>,
    next_attack: usize,
    foe_id: u32,
    /// Boss dont le comportement propre est reproduit.
    quirk: Quirk,
    /// Étape suivante de son enchaînement.
    step: u32,
    /// Combustion secondaire (Sam) ou mode de sanction (Gardien) en cours.
    lit: bool,
    /// Énergie de fusion, taux de sanction ou Brasier obscur.
    gauge: f64,
    /// Actions restantes avant la fin de l'état.
    left: u32,
    /// Faiblesses protégées : la robustesse ne baisse pas.
    guard: bool,
    /// DGT subis augmentés jusqu'à la fin de la faille.
    open: bool,
}

/// Un script actif, avec ses variables, porté par une unité.
struct Inst {
    unit: usize,
    vars: Vec<f64>,
    max: Vec<Option<Expr>>,
}

#[derive(Clone)]
struct PRef {
    inst: usize,
    me: usize,
    sel: Sel,
    cond: Option<Expr>,
    mask: Mask,
    value: Expr,
    /// Dépend d'une autre stat : ignoré quand il sert lui-même à en calculer une.
    dynamic: bool,
    /// Complète un taux critique en le lisant.
    fills_cr: bool,
}

struct HRef {
    inst: usize,
    me: usize,
    cond: Option<Expr>,
    body: Block,
}

#[derive(Debug, Clone, Copy)]
struct Ctx {
    inst: usize,
    me: usize,
    src: usize,
    tgt: usize,
    u: usize,
    n: f64,
    w: f64,
    nhit: f64,
    tags: Mask,
    /// Calcul d'une stat servant à une autre.
    /// Calculs de stats emboîtés : une stat qui en lit une autre.
    depth: u8,
    /// Taux critique sans les passifs qui le complètent.
    bare: bool,
    /// Punchlines prises en compte par une compétence d'allégresse.
    punch: f64,
    /// Multiplicateur imposé par le tour d'Aha.
    mult: f64,
}

/// Action en cours : robustesse encore à appliquer, ce qui a été touché.
#[derive(Debug, Clone, Copy, Default)]
struct Action {
    single: f64,
    aoe: f64,
    spread: f64,
    hit_mask: u32,
    is_attack: bool,
    debuffed: bool,
}

/// Compétence prête à l'emploi.
#[derive(Clone)]
pub struct Ready {
    name: u16,
    tags: Mask,
    sp: Expr,
    energy: Expr,
    tough: [f64; 3],
    body: Block,
}

pub(super) struct Plays {
    abilities: Vec<Ready>,
    uses: Vec<(u16, Option<Expr>)>,
}

/// Répartition des dégâts d'un allié.
#[derive(Debug, Clone, Default)]
pub struct Tally {
    pub total: f64,
    /// Attaque normale, compétence, ultime, suivi, continus, faille, additionnels, mémosprite, allégresse, brut.
    pub by_kind: [f64; 10],
    pub turns: u32,
    pub ults: u32,
    pub skills: u32,
    pub basics: u32,
    pub healing: f64,
    pub shielding: f64,
    pub taken: f64,
    pub lowest_hp: f64,
    /// Dégâts reçus au-delà des PV disponibles.
    pub overkill: f64,
    pub energy_wasted: f64,
}

/// Numéro d'une unité pour l'interface : -1 si personne.
fn unit_or_none<S: serde::Serializer>(u: &usize, s: S) -> Result<S::Ok, S::Error> {
    s.serialize_i64(if *u == NONE { -1 } else { *u as i64 })
}

/// Un coup porté pendant une action, pour revoir le combat.
#[derive(Debug, Clone, Serialize)]
pub struct Blow {
    #[serde(serialize_with = "unit_or_none")]
    pub from: usize,
    #[serde(serialize_with = "unit_or_none")]
    pub to: usize,
    pub dmg: f64,
    pub el: u8,
    /// Critique ; `None` pour un dégât qui n'en fait jamais.
    pub crit: Option<bool>,
    pub scale: &'static str,
    /// Facteurs du calcul, dans l'ordre : base, multiplicateur, bonus,
    /// critique, défense, résistance, vulnérabilité, robustesse, autres.
    pub parts: [f64; 9],
}

/// État d'une unité à un instant du combat.
#[derive(Debug, Clone, Serialize)]
pub struct Shot {
    pub unit: usize,
    #[serde(serialize_with = "unit_or_none")]
    pub owner: usize,
    pub foe: u32,
    pub hp: f64,
    pub max_hp: f64,
    pub shield: f64,
    pub energy: f64,
    pub cap: f64,
    pub tough: f64,
    pub max_tough: f64,
    pub broken: bool,
    pub lit: bool,
    pub gauge: f64,
    pub guard: bool,
    pub open: bool,
    pub speed: f64,
    /// Valeur d'action avant le prochain tour.
    pub wait: f64,
    pub paused: bool,
    pub effects: Vec<(String, f64, i32, bool)>,
    /// ATQ, taux critique, dégâts critiques, effet de rupture, allégresse.
    pub stats: [f64; 5],
}

/// Une étape du combat : tour, action, changement de cycle ou de vague.
#[derive(Debug, Clone, Serialize)]
pub struct Frame {
    pub at: f64,
    pub kind: &'static str,
    #[serde(serialize_with = "unit_or_none")]
    pub who: usize,
    pub label: String,
    /// Numéro de l'attaque, pour un ennemi.
    pub attack: usize,
    pub blows: Vec<Blow>,
    pub marks: Vec<(&'static str, usize, f64)>,
    /// Points de compétence, et leur maximum.
    pub sp: f64,
    pub sp_max: f64,
    pub punch: f64,
    pub state: Vec<Shot>,
}

/// Un personnage tombé, et ce qui l'a achevé.
#[derive(Debug, Clone)]
pub struct Fall {
    pub ally: usize,
    pub at: f64,
    /// Ennemi et nom de son attaque ; 0 pour un effet sur la durée ou un coût en PV.
    pub by: u32,
    pub label: String,
}

#[derive(Debug, Clone, Default)]
pub struct Outcome {
    pub falls: Vec<Fall>,
    /// Déroulé complet, si demandé.
    pub film: Vec<Frame>,
    pub cleared: bool,
    /// Valeur d'action utilisée.
    pub time: f64,
    /// Valeur d'action nécessaire pour tout vaincre (extrapolée si le temps manque).
    pub clear_time: f64,
    pub damage: f64,
    /// Dégâts comptés seulement sur les PV réellement retirés.
    pub useful: f64,
    pub total_hp: f64,
    pub allies: Vec<Tally>,
    pub breaks: u32,
    pub first_break: Option<f64>,
    /// Part du temps où l'ennemi principal est en faille.
    pub broken_share: f64,
    pub sp_used: f64,
    pub sp_wasted: f64,
    /// Tours où il manquait un point de compétence.
    pub sp_starved: u32,
    pub wave_times: Vec<f64>,
    pub kills: u32,
    pub log: Vec<(f64, usize, String)>,
    /// Ennuis rencontrés par le lecteur des scripts d'ennemis.
    pub snags: Vec<String>,
}

pub struct Sim<'a> {
    fight: &'a Fight,
    names: &'a Names,
    units: Vec<Unit>,
    insts: Vec<Inst>,
    passives: Vec<Vec<PRef>>,
    /// Conversions de stats en cours de calcul, pour ne pas tourner en rond.
    busy: std::cell::Cell<[u32; 3]>,
    handlers: Vec<Vec<HRef>>,
    plays: Vec<Arc<Plays>>,
    ult_if: Vec<Option<Expr>>,
    caps: Vec<(f64, f64, bool)>,
    n_chars: usize,
    foe0: usize,
    aha: usize,
    carry: usize,
    sub: usize,
    fighters: &'a [Fighter],
    sp: f64,
    sp_max: f64,
    time: f64,
    wave: usize,
    queue: Vec<usize>,
    wave_left: usize,
    punch: f64,
    extras: Vec<usize>,
    current: usize,
    action: Action,
    depth: u32,
    style: Style,
    out: Outcome,
    broken_time: f64,
    trace: bool,
    over: bool,
    hp_scale: f64,
    dealt: f64,
    /// Un soigneur choisit son action : temps qui le sépare de son prochain tour.
    foresee: Option<f64>,
    /// Moments déjà écoutés par au moins une unité du combat.
    ears: u128,
    /// Vitesses relevées au dernier choix du prochain à jouer.
    paces: Vec<f64>,
    /// Listes de réactions déjà servies, pour ne pas en réserver à chaque événement.
    heard: Vec<Vec<(i32, u32, &'a super::book::Block)>>,
    /// Dégâts subis par chaque personnage depuis le début du combat.
    toll: Vec<f64>,
    /// Dégâts subis pendant le tour ennemi en cours, et le pire tour jusqu'ici.
    burst: Vec<(f64, f64)>,
    /// Ennemi qui attaque et capacité utilisée.
    blame: Option<(usize, u32)>,
    /// Tous les alliés sont tombés.
    lost: bool,
    /// Une technique est en cours : elle ne coûte pas de point de compétence.
    gratis: bool,
    slot: Slot,
    /// Dernière compétence lancée par chaque personnage.
    last_skill: Vec<Option<Ready>>,
    /// Dégâts déjà infligés au début du dernier instant d'Aha.
    aha_from: f64,
    /// Tirages au sort ; 0 : tout compte pour sa moyenne.
    dice: u64,
    crits: Option<bool>,
    parts: [f64; 9],
    stack: Vec<usize>,
    /// Dernière cible d'une rafale ennemie en cours.
    last_aim: Option<usize>,
    lap: Lap,
    /// Part absorbée du coup en cours.
    guard: f64,
    /// Ennemis dans leur ordre de gauche à droite.
    line: Vec<usize>,
    /// Scripts des ennemis, s'ils sont connus.
    den: Option<Den<'a>>,
    souls: Vec<Soul<'a>>,
}

fn level_ratio(level: f64) -> f64 {
    // Dégâts de faille selon le niveau, rapportés au niveau 80.
    (level / 80.0).powf(2.9)
}

fn reads(e: &Expr, what: Func) -> bool {
    match e {
        Expr::Call(f, ..) => *f == what,
        Expr::Fn2(_, a, b) | Expr::Bin(_, a, b) => reads(a, what) || reads(b, what),
        Expr::Not(a) => reads(a, what),
        Expr::If(a, b, c) => reads(a, what) || reads(b, what) || reads(c, what),
        _ => false,
    }
}

fn is_dynamic(e: &Expr) -> bool {
    match e {
        Expr::Call(f, ..) => matches!(
            f,
            Func::Atk
                | Func::MaxHp
                | Func::CurHp
                | Func::Hpp
                | Func::Def
                | Func::Spd
                | Func::Cr
                | Func::CrBare
                | Func::Cd
                | Func::Be
                | Func::Ehr
                | Func::Ela
                | Func::ElaBase
                | Func::Ohb
        ),
        Expr::Fn2(_, a, b) | Expr::Bin(_, a, b) => is_dynamic(a) || is_dynamic(b),
        Expr::Not(a) => is_dynamic(a),
        Expr::If(a, b, c) => is_dynamic(a) || is_dynamic(b) || is_dynamic(c),
        _ => false,
    }
}

/// Unités désignées par une sélection : au plus 16.
#[derive(Clone, Copy)]
struct Set16 {
    n: usize,
    v: [usize; 16],
}

impl Set16 {
    fn new() -> Self {
        Self { n: 0, v: [NONE; 16] }
    }
    fn push(&mut self, u: usize) {
        if self.n < 16 && u != NONE {
            self.v[self.n] = u;
            self.n += 1;
        }
    }
    fn iter(&self) -> impl Iterator<Item = usize> + use<> {
        let s = *self;
        (0..s.n).map(move |i| s.v[i])
    }
}

impl<'a> Sim<'a> {
    pub fn new(fight: &'a Fight, fighters: &'a [Fighter], names: &'a Names, style: Style, trace: bool) -> Self {
        let n_chars = fighters.len();
        let mut s = Sim {
            fight,
            names,
            units: Vec::new(),
            insts: Vec::new(),
            busy: std::cell::Cell::new([0; 3]),
            passives: (0..N_STATS).map(|_| Vec::new()).collect(),
            handlers: (0..N_EVENTS).map(|_| Vec::new()).collect(),
            plays: Vec::new(),
            ult_if: Vec::new(),
            caps: Vec::new(),
            n_chars,
            foe0: 0,
            aha: NONE,
            carry: style.carry,
            sub: NONE,
            fighters,
            sp: 3.0,
            sp_max: 5.0,
            time: 0.0,
            wave: 0,
            queue: Vec::new(),
            wave_left: 0,
            punch: 0.0,
            extras: Vec::new(),
            current: NONE,
            action: Action::default(),
            depth: 0,
            style,
            out: Outcome { allies: vec![Tally { lowest_hp: 1.0, ..Default::default() }; n_chars], ..Default::default() },
            broken_time: 0.0,
            trace,
            over: false,
            hp_scale: style.foe_hp,
            foresee: None,
            ears: 0,
            paces: Vec::new(),
            heard: Vec::new(),
            toll: vec![0.0; fighters.len()],
            burst: vec![(0.0, 0.0); fighters.len()],
            blame: None,
            lost: false,
            gratis: false,
            aha_from: 0.0,
            dice: 0,
            crits: None,
            parts: [1.0; 9],
            stack: Vec::new(),
            last_aim: None,
            lap: Lap { from: 0.0, counted: 0.0, len: fight.first, rate: 1.0 },
            guard: 0.0,
            line: Vec::new(),
            den: fight.book.as_deref().map(|b: &Book| Den::new(b)),
            souls: Vec::new(),
            dealt: 0.0,
            slot: Slot::default(),
            last_skill: vec![None; n_chars],
        };
        s.sub = (0..n_chars)
            .filter(|&i| i != s.carry && matches!(fighters[i].role, Role::Dps | Role::Sub))
            .max_by_key(|&i| (fighters[i].role == Role::Dps) as u8)
            .unwrap_or(s.carry);
        s.populate();
        s
    }

    /// Joue avec de vrais tirages : critiques, cibles et chances d'effet.
    pub fn with_dice(mut self, seed: u64) -> Self {
        self.dice = seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1;
        if let Some(d) = &mut self.den {
            d.seed(self.dice);
        }
        self
    }

    fn roll(&mut self) -> f64 {
        self.dice ^= self.dice << 13;
        self.dice ^= self.dice >> 7;
        self.dice ^= self.dice << 17;
        (self.dice >> 11) as f64 / (1u64 << 53) as f64
    }

    /// Fige l'état de la dernière étape filmée.
    fn seal(&mut self) {
        if !self.trace || self.out.film.last().is_none_or(|f| !f.state.is_empty()) {
            return;
        }
        let state = (0..self.units.len())
            .filter(|&i| self.units[i].active)
            .map(|i| {
                let u = &self.units[i];
                let c = self.ctx(0, i);
                let v = self.speed(i);
                Shot {
                    unit: i,
                    owner: u.owner,
                    foe: u.foe_id,
                    hp: if u.active { u.hp } else { u.hp.max(0.0) },
                    max_hp: if u.foe { u.st.base_hp } else { self.max_hp(i) },
                    shield: u.shield.iter().map(|s| s.1).fold(0.0, f64::max),
                    energy: u.energy,
                    cap: self.caps.get(i).map_or(0.0, |c| c.0),
                    tough: u.tough.max(0.0),
                    max_tough: u.max_tough,
                    broken: u.broken,
                    lit: u.lit,
                    gauge: u.gauge,
                    guard: u.guard,
                    open: u.open,
                    speed: v,
                    wait: u.rem / v,
                    paused: u.paused,
                    effects: u
                        .effects
                        .iter()
                        .map(|e| (self.names.get(e.id).to_string(), e.stacks, e.dur, e.debuff))
                        .chain(self.shown(i))
                        .chain(u.dots.iter().map(|d| (self.names.get(d.id).to_string(), d.stacks, d.dur, true)))
                        .collect(),
                    stats: if u.foe {
                        [0.0; 5]
                    } else {
                        [
                            self.total(i, Scale::Atk, &c),
                            self.stat(i, Stat::Cr, &c),
                            self.stat(i, Stat::Cd, &c),
                            self.stat(i, Stat::Be, &c),
                            self.elation(i, &c),
                        ]
                    },
                }
            })
            .collect();
        let (sp, sp_max, punch) = (self.sp, self.sp_max, self.punch);
        let f = self.out.film.last_mut().unwrap();
        (f.sp, f.sp_max, f.punch, f.state) = (sp, sp_max, punch, state);
    }

    fn film(&mut self, kind: &'static str, who: usize, label: String, attack: usize) {
        if !self.trace {
            return;
        }
        self.seal();
        self.stack.push(self.out.film.len());
        self.out.film.push(Frame {
            at: self.time,
            kind,
            who,
            label,
            attack,
            blows: Vec::new(),
            marks: Vec::new(),
            sp: 0.0,
            sp_max: 0.0,
            punch: 0.0,
            state: Vec::new(),
        });
    }

    fn mark(&mut self, what: &'static str, u: usize, n: f64) {
        if self.trace {
            if let Some(&i) = self.stack.last() {
                self.out.film[i].marks.push((what, u, n));
            }
        }
    }

    fn cut(&mut self) {
        if self.trace {
            self.stack.pop();
        }
    }

    fn blank(el: u8) -> Unit {
        Unit {
            active: true,
            foe: false,
            timer: false,
            owner: NONE,
            entity: 0,
            el,
            st: Statics::default(),
            rem: GAUGE,
            hp: 0.0,
            shield: Vec::new(),
            energy: 0.0,
            paused: false,
            effects: Vec::new(),
            dots: Vec::new(),
            bangers: Vec::new(),
            level: 80.0,
            weak: 0,
            implants: Vec::new(),
            res: [0.0; 7],
            tough: 0.0,
            max_tough: 0.0,
            broken: false,
            exo: 0.0,
            phases: 1,
            elite: false,
            boss: false,
            attacks: Vec::new().into(),
            next_attack: 0,
            foe_id: 0,
            quirk: Quirk::None,
            step: 1,
            lit: false,
            gauge: 0.0,
            left: 0,
            guard: false,
            open: false,
        }
    }

    fn populate(&mut self) {
        let fighters = self.fighters;
        // Personnages d'abord : leurs indices sont ceux de l'équipe.
        for (i, f) in fighters.iter().enumerate() {
            let mut u = Self::blank(f.element);
            u.owner = i;
            u.st = f.statics.clone();
            u.level = f.level;
            self.units.push(u);
            self.plays.push(f.plays_of(0));
            self.ult_if.push(f.kit.ult_if.clone());
        }
        for (i, f) in fighters.iter().enumerate() {
            for (k, m) in f.kit.memos.iter().enumerate() {
                let mut u = Self::blank(f.element);
                u.active = false;
                u.owner = i;
                u.entity = k + 1;
                u.timer = m.timer;
                u.level = f.level;
                self.units.push(u);
                self.plays.push(f.plays_of(k + 1));
            }
        }
        if fighters.iter().any(|f| f.path == ELATION) {
            let mut u = Self::blank(0);
            u.timer = true;
            u.active = false;
            self.aha = self.units.len();
            self.units.push(u);
            self.plays.push(Arc::new(Plays { abilities: Vec::new(), uses: Vec::new() }));
        }
        self.foe0 = self.units.len();
        for _ in 0..FIELD {
            let mut u = Self::blank(0);
            u.foe = true;
            u.active = false;
            self.units.push(u);
        }
        // Le niveau et les deux équipes peuvent porter des états.
        for _ in 0..3 + GUESTS {
            let mut u = Self::blank(0);
            u.active = false;
            self.units.push(u);
        }
        self.souls = vec![Soul::new(); self.units.len()];
        // Scripts : kit, cône, reliques, puis effets du mode.
        for (i, f) in fighters.iter().enumerate() {
            for s in f.scripts() {
                self.install(s, i);
            }
        }
        for s in &self.fight.modes {
            self.install(s, 0);
        }
        for i in 0..self.n_chars {
            let f = &fighters[i];
            let ctx = self.ctx(self.first_inst(i), i);
            let cap = f.kit.cap.as_ref().map_or(f.energy, |e| self.eval(e, &ctx));
            let over = f.kit.overflow.as_ref().map_or(0.0, |e| self.eval(e, &ctx));
            self.caps.push((cap, over, f.kit.special));
            self.units[i].energy = if f.kit.special { 0.0 } else { cap * 0.5 };
            self.units[i].hp = self.max_hp(i);
        }
    }

    fn first_inst(&self, unit: usize) -> usize {
        self.insts.iter().position(|i| i.unit == unit).unwrap_or(0)
    }

    fn install(&mut self, s: &Arc<Script>, unit: usize) {
        let inst = self.insts.len();
        self.insts.push(Inst {
            unit,
            vars: Vec::with_capacity(s.vars.len()),
            max: s.vars.iter().map(|v| v.2.clone()).collect(),
        });
        for v in &s.vars {
            let ctx = self.ctx(inst, unit);
            let x = self.eval(&v.1, &ctx);
            self.insts[inst].vars.push(x);
        }
        let memo_of = |k: usize| {
            self.units.iter().position(|u| !u.foe && u.owner == unit && u.entity == k).unwrap_or(unit)
        };
        let mut ents: Vec<(&Entity, usize)> = vec![(&s.main, unit)];
        for (k, m) in s.memos.iter().enumerate() {
            ents.push((m, memo_of(k + 1)));
        }
        for (e, me) in ents {
            for p in &e.passives {
                for m in &p.mods {
                    self.passives[m.stat as usize].push(PRef {
                        inst,
                        me,
                        sel: p.sel,
                        cond: p.cond.clone(),
                        mask: m.mask,
                        value: m.value.clone(),
                        dynamic: is_dynamic(&m.value) || p.cond.as_ref().is_some_and(is_dynamic),
                        fills_cr: m.stat == Stat::Cr && reads(&m.value, Func::Cr),
                    });
                }
            }
            for h in &e.handlers {
                self.handlers[h.event as usize].push(HRef { inst, me, cond: h.cond.clone(), body: h.body.clone() });
            }
        }
    }

    fn ctx(&self, inst: usize, me: usize) -> Ctx {
        Ctx {
            inst,
            me,
            src: me,
            tgt: NONE,
            u: me,
            n: 0.0,
            w: 1.0,
            nhit: 0.0,
            tags: 0,
            depth: 0,
            bare: false,
            punch: 0.0,
            mult: 1.0,
        }
    }

    // -----------------------------------------------------------------------
    // Valeurs
    // -----------------------------------------------------------------------

    fn who(&self, w: Who, c: &Ctx) -> usize {
        match w {
            Who::Me => c.me,
            Who::Owner => self.units.get(c.me).map_or(NONE, |u| u.owner),
            Who::Memo => self.memo_of(self.units.get(c.me).map_or(NONE, |u| u.owner)),
            Who::Carry => self.carry,
            Who::CarryMemo => self.memo_of(self.carry),
            Who::Sub => self.sub,
            Who::Src => c.src,
            Who::Tgt => c.tgt,
            Who::U => c.u,
        }
    }

    /// Mémosprite présent d'un personnage.
    fn memo_of(&self, owner: usize) -> usize {
        let find = |timer: bool| {
            self.units[..self.foe0].iter().position(|u| u.active && u.timer == timer && u.entity > 0 && u.owner == owner)
        };
        find(false).or_else(|| find(true)).unwrap_or(NONE)
    }

    fn eval(&self, e: &Expr, c: &Ctx) -> f64 {
        match e {
            Expr::Num(v) => *v,
            Expr::Param(..) => 0.0,
            Expr::Var(i) => self.insts[c.inst].vars.get(*i as usize).copied().unwrap_or(0.0),
            Expr::N => c.n,
            Expr::W => c.w,
            Expr::NHit => c.nhit,
            Expr::Sp => self.sp,
            Expr::SpMax => self.sp_max,
            Expr::Spare => {
                if c.me == self.carry || self.urgent() {
                    self.sp
                } else {
                    self.sp - self.style.reserve
                }
            }
            Expr::Time => self.time,
            Expr::Bin(op, a, b) => {
                let x = self.eval(a, c);
                match op {
                    Op::And => return ((x != 0.0) && self.eval(b, c) != 0.0) as u8 as f64,
                    Op::Or => return ((x != 0.0) || self.eval(b, c) != 0.0) as u8 as f64,
                    _ => {}
                }
                let y = self.eval(b, c);
                match op {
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
                    Op::Lt => (x < y) as u8 as f64,
                    Op::Le => (x <= y + 1e-9) as u8 as f64,
                    Op::Gt => (x > y) as u8 as f64,
                    Op::Ge => (x + 1e-9 >= y) as u8 as f64,
                    Op::Eq => ((x - y).abs() < 1e-9) as u8 as f64,
                    Op::Ne => ((x - y).abs() >= 1e-9) as u8 as f64,
                    Op::And | Op::Or => unreachable!(),
                }
            }
            Expr::Not(a) => (self.eval(a, c) == 0.0) as u8 as f64,
            Expr::If(a, b, d) => {
                if self.eval(a, c) != 0.0 {
                    self.eval(b, c)
                } else {
                    self.eval(d, c)
                }
            }
            Expr::Fn2(f, a, b) => {
                let x = self.eval(a, c);
                match f {
                    Func::Min => x.min(self.eval(b, c)),
                    Func::Max => x.max(self.eval(b, c)),
                    _ => (x + 1e-9).floor(),
                }
            }
            Expr::Call(f, w, arg) => self.call(*f, *w, *arg, c),
        }
    }

    fn call(&self, f: Func, w: Who, arg: u32, c: &Ctx) -> f64 {
        match f {
            Func::NReady => {
                return self.foes().filter(|&f| self.units[f].rem <= 0.0 && !self.units[f].paused && self.souls[f].leader == NONE).count() as f64
            }
            Func::NFoes => return self.foes().count() as f64,
            Func::Is => return (c.tags & arg != 0) as u8 as f64,
            Func::Punch => return self.punch,
            Func::Taken => return c.punch,
            Func::Dealt => return self.dealt,
            Func::AhaDmg => return self.out.damage - self.aha_from,
            Func::LowHp => {
                return (0..self.n_chars)
                    .filter(|&i| (self.units[i].active || self.units[i].paused) && !self.souls[i].away)
                    .map(|i| self.units[i].hp / self.max_hp(i).max(1.0) - self.foresee.map_or(0.0, |h| self.menace(i, h)))
                    .fold(1.0, f64::min)
            }
            Func::NPath => return self.fighters.iter().filter(|f| f.path == arg).count() as f64,
            Func::Present => return self.fighters.iter().any(|f| f.id == arg) as u8 as f64,
            Func::NElement => return self.fighters.iter().filter(|f| f.element as u32 == arg).count() as f64,
            Func::Same => {
                let b = self.who(Who::ALL[arg as usize], c);
                return (self.who(w, c) == b && b != NONE) as u8 as f64;
            }
            _ => {}
        }
        let u = self.who(w, c);
        if u == NONE {
            return 0.0;
        }
        let unit = &self.units[u];
        let nested = Ctx { depth: c.depth + 1, tags: 0, ..*c };
        match f {
            Func::Hpp => {
                if unit.foe {
                    unit.hp / unit.st.base_hp.max(1.0)
                } else {
                    unit.hp / self.max_hp(u).max(1.0)
                }
            }
            Func::MaxHp => self.total(u, Scale::Hp, &nested),
            Func::CurHp => unit.hp,
            Func::Atk => self.total(u, Scale::Atk, &nested),
            Func::Def => self.total(u, Scale::Def, &nested),
            Func::Spd => self.speed_ctx(u, &nested),
            Func::BaseSpd => unit.st.base_spd,
            Func::Cr => self.stat(u, Stat::Cr, &nested),
            Func::CrBare => self.stat(u, Stat::Cr, &Ctx { bare: true, ..nested }),
            Func::Cd => self.stat(u, Stat::Cd, &nested),
            Func::Be => self.stat(u, Stat::Be, &nested),
            Func::Ehr => self.stat(u, Stat::Ehr, &nested),
            Func::Eres => self.stat(u, Stat::Eres, &nested),
            Func::Ela => self.elation(u, &nested),
            Func::ElaBase => self.stat(u, Stat::Ela, &nested),
            Func::Ohb => self.stat(u, Stat::Ohb, &nested),
            Func::Energy => unit.energy,
            Func::MaxEnergy => self.caps.get(u).map_or(0.0, |c| c.0),
            Func::Broken => unit.broken as u8 as f64,
            Func::NDebuff => (unit.effects.iter().filter(|e| e.debuff).count() + unit.dots.len()) as f64,
            Func::NDot => unit.dots.len() as f64,
            Func::Stk | Func::Has => {
                let mut n: f64 = unit.effects.iter().filter(|e| e.id as u32 == arg).map(|e| e.stacks).sum();
                n += unit.dots.iter().filter(|e| e.id as u32 == arg).map(|e| e.stacks).sum::<f64>();
                if f == Func::Has {
                    (n > 0.0) as u8 as f64
                } else {
                    n
                }
            }
            Func::Path => (u < self.n_chars && self.fighters[u].path == arg) as u8 as f64,
            Func::El => (!unit.foe && !unit.timer && unit.el as u32 == arg) as u8 as f64,
            Func::Weak => (unit.foe && self.is_weak(u, arg as u8)) as u8 as f64,
            Func::Id => (u < self.n_chars && self.fighters[u].id == arg) as u8 as f64,
            Func::Active => unit.active as u8 as f64,
            Func::IsMemo => (unit.entity > 0 && !unit.timer) as u8 as f64,
            Func::IsAlly => (!unit.foe) as u8 as f64,
            Func::Banger => unit.bangers.iter().map(|b| b.0).sum(),
            Func::MaxTough => unit.max_tough,
            Func::Rank => unit.boss as u8 as f64 + (unit.elite || unit.boss) as u8 as f64,
            Func::CarryRole => (u < self.n_chars && self.fighters[u].role == Role::Dps) as u8 as f64,
            Func::Shielded => (!unit.shield.is_empty()) as u8 as f64,
            _ => 0.0,
        }
    }

    /// Un effet passif de `me` visant `sel` concerne-t-il `u` ?
    fn covers(&self, sel: Sel, me: usize, u: usize, c: &Ctx) -> bool {
        let unit = &self.units[u];
        match sel {
            Sel::One(Who::Me) => u == me,
            Sel::One(w) => self.who(w, &Ctx { me, ..*c }) == u,
            Sel::Allies => !unit.foe && !unit.timer,
            Sel::Others => !unit.foe && !unit.timer && u != me,
            Sel::Chars => u < self.n_chars,
            Sel::Mates => u < self.n_chars && u != me,
            Sel::Memos => !unit.foe && !unit.timer && unit.entity > 0,
            Sel::Pair => !unit.foe && !unit.timer && unit.owner == self.units[me].owner,
            Sel::Foes => unit.foe,
            _ => false,
        }
    }

    fn matches(mask: Mask, tags: Mask) -> bool {
        let t = mask & tag::TAGS;
        let e = mask & tag::ELEMENTS;
        (t == 0 || t & tags != 0) && (e == 0 || e & tags != 0)
    }

    /// Somme d'une stat : équipement, effets temporaires et effets passifs.
    fn stat(&self, u: usize, s: Stat, c: &Ctx) -> f64 {
        let unit = &self.units[u];
        let mut v = unit.st.add[s as usize] + self.souls[u].stats[s as usize];
        for e in unit.effects.iter().filter(|e| e.stats & 1 << s as u32 != 0) {
            for m in &e.mods {
                if m.0 == s && Self::matches(m.1, c.tags) {
                    v += m.2 * e.stacks;
                }
            }
        }
        for (k, p) in self.passives[s as usize].iter().enumerate() {
            // Une conversion lit la stat complète, sauf ce qu'elle apporte elle-même.
            let id = ((s as u32) << 16) | (k as u32 + 1);
            let busy = self.busy.get();
            if c.bare && p.fills_cr {
                continue;
            }
            if (c.depth > 0 && p.dynamic && (c.depth as usize > busy.len() || busy.contains(&id))) || !Self::matches(p.mask, c.tags) || !self.covers(p.sel, p.me, u, c) {
                continue;
            }
            if !self.units[p.me].active {
                continue;
            }
            let pc = Ctx { inst: p.inst, me: p.me, u, ..*c };
            if p.dynamic {
                let mut now = busy;
                now[(c.depth as usize).min(busy.len() - 1)] = id;
                self.busy.set(now);
            }
            if p.cond.as_ref().is_none_or(|cond| self.eval(cond, &pc) != 0.0) {
                v += self.eval(&p.value, &pc);
            }
            if p.dynamic {
                self.busy.set(busy);
            }
        }
        v
    }

    /// Toute l'Allégresse : la part convertie compte pour les dégâts, mais ne se convertit pas à son tour.
    fn elation(&self, u: usize, c: &Ctx) -> f64 {
        self.stat(u, Stat::Ela, c) + self.stat(u, Stat::ElaConv, c)
    }

    fn total(&self, u: usize, s: Scale, c: &Ctx) -> f64 {
        let st = &self.units[u].st;
        let (base, p, f) = match s {
            Scale::Atk => (st.base_atk, Stat::AtkP, Stat::Atk),
            Scale::Hp => (st.base_hp, Stat::HpP, Stat::Hp),
            _ => (st.base_def, Stat::DefP, Stat::Def),
        };
        base * (1.0 + self.stat(u, p, c)) + self.stat(u, f, c)
    }

    fn max_hp(&self, u: usize) -> f64 {
        self.total(u, Scale::Hp, &self.ctx(0, u))
    }

    fn speed_ctx(&self, u: usize, c: &Ctx) -> f64 {
        if u == self.aha {
            return self.aha_speed();
        }
        let soul = &self.souls[u];
        if let Some(v) = soul.speed_is {
            return v.max(1.0);
        }
        let base = soul.base_speed.unwrap_or(self.units[u].st.base_spd);
        let (pct, flat) = match self.units[u].quirk {
            Quirk::Sam if self.units[u].lit => (0.5, 0.0),
            Quirk::Warden if self.units[u].lit => (0.0, 30.0),
            _ => (0.0, 0.0),
        };
        (base * (1.0 + pct + self.stat(u, Stat::SpdP, c)) + flat + self.stat(u, Stat::Spd, c)).max(1.0)
    }

    fn speed(&self, u: usize) -> f64 {
        self.speed_ctx(u, &self.ctx(0, u))
    }

    /// Vitesse d'Aha : une base, plus une part de celle des personnages
    /// d'Allégresse (20 % du plus rapide, 10 % du suivant, 5 %, 2,5 %).
    fn aha_speed(&self) -> f64 {
        let mut v: Vec<f64> =
            (0..self.n_chars).filter(|&i| self.fighters[i].path == ELATION).map(|i| self.speed(i)).collect();
        v.sort_by(|a, b| b.total_cmp(a));
        let base = self.fighters.iter().find(|f| f.id == AHA).map_or(80.0, |f| f.statics.base_spd);
        let c = self.ctx(0, 0);
        base + v.iter().zip([0.2, 0.1, 0.05, 0.025]).map(|(s, k)| s * k).sum::<f64>()
            + self.stat(0, Stat::AhaSpd, &c)
    }

    fn foes(&self) -> impl Iterator<Item = usize> + '_ {
        self.line.iter().copied().filter(|&i| self.units[i].active && !self.souls[i].out && !self.souls[i].hidden)
    }

    fn is_weak(&self, u: usize, el: u8) -> bool {
        let unit = &self.units[u];
        (unit.weak | self.souls[u].weak) & (1 << el) != 0 || unit.implants.iter().any(|i| i.0 == el || i.0 == 255)
    }

    fn select(&self, sel: Sel, c: &Ctx) -> Set16 {
        let mut out = Set16::new();
        let foe = c.tgt != NONE && self.units[c.tgt].foe;
        match sel {
            Sel::One(w) => {
                let u = self.who(w, c);
                if u != NONE && self.units[u].active {
                    out.push(u);
                }
            }
            Sel::Adj | Sel::Rest | Sel::Blast if foe => {
                for i in self.foes() {
                    let near = i.abs_diff(self.slot_near(c.tgt, i)) == 0;
                    let ok = match sel {
                        Sel::Adj => near && i != c.tgt,
                        Sel::Rest => i != c.tgt,
                        _ => near || i == c.tgt,
                    };
                    if ok {
                        out.push(i);
                    }
                }
            }
            Sel::Foes | Sel::Rnd | Sel::Split => self.foes().for_each(|i| out.push(i)),
            Sel::Low => {
                let low = (0..self.n_chars)
                    .filter(|&i| self.units[i].active)
                    .min_by(|&a, &b| {
                        (self.units[a].hp / self.max_hp(a)).total_cmp(&(self.units[b].hp / self.max_hp(b)))
                    })
                    .unwrap_or(0);
                out.push(low);
            }
            Sel::FastTwo => {
                let mut order: Vec<usize> = (0..self.n_chars).collect();
                order.sort_by(|a, b| self.speed(*b).total_cmp(&self.speed(*a)));
                order.into_iter().take(2).for_each(|u| out.push(u));
            }
            Sel::Fast | Sel::Slow => {
                let by = |a: &usize, b: &usize| self.speed(*a).total_cmp(&self.speed(*b));
                let who = if sel == Sel::Fast { (0..self.n_chars).max_by(by) } else { (0..self.n_chars).min_by(by) };
                out.push(who.unwrap_or(0));
            }
            _ => {
                for i in 0..self.foe0 {
                    if self.units[i].active && self.covers(sel, c.me, i, c) {
                        out.push(i);
                    }
                }
            }
        }
        out
    }

    /// Renvoie `i` s'il est voisin de `tgt` parmi les ennemis présents, sinon `tgt`.
    fn slot_near(&self, tgt: usize, i: usize) -> usize {
        let (mut p, mut q) = (None, None);
        for (k, f) in self.foes().enumerate() {
            if f == tgt {
                p = Some(k);
            }
            if f == i {
                q = Some(k);
            }
        }
        match (p, q) {
            (Some(p), Some(q)) if p.abs_diff(q) <= 1 => i,
            _ => tgt,
        }
    }

    /// Cible principale : l'ennemi le plus solide, au centre en cas d'égalité.
    fn main_foe(&self) -> usize {
        let mid = (self.foes().count() as f64 - 1.0) / 2.0;
        self.foes()
            .enumerate()
            .max_by(|a, b| {
                let sign = if self.style.finish { -1.0 } else { 1.0 };
                let k = |x: &(usize, usize)| {
                    sign * self.units[self.pool(x.1)].hp * (1.0 - sign * 1e-6 * (x.0 as f64 - mid).abs())
                };
                k(a).total_cmp(&k(b))
            })
            .map_or(NONE, |x| x.1)
    }

    // -----------------------------------------------------------------------
    // Dégâts
    // -----------------------------------------------------------------------

    /// Multiplicateurs communs : défense, résistance, vulnérabilité, robustesse.
    fn common(&self, a: usize, f: usize, el: u8, c: &Ctx) -> f64 {
        self.factors(a, f, el, c).iter().product()
    }

    fn factors(&self, a: usize, f: usize, el: u8, c: &Ctx) -> [f64; 5] {
        let foe = &self.units[f];
        let ign = self.stat(a, Stat::DefIgn, c) + self.stat(f, Stat::DefDown, c);
        let level = self.units[a].level;
        let soul = &self.souls[f];
        let def = (foe.level + 20.0) * (1.0 - ign + soul.stats[Stat::DefP as usize]).max(0.0);
        let def = (level + 20.0) / (def + level + 20.0);
        let res = foe.res[el as usize] + soul.res[el as usize] - self.stat(f, Stat::ResDown, c) - self.stat(a, Stat::Pen, c);
        let res = 1.0 - res.clamp(-1.0, 0.9);
        let own = match foe.quirk {
            Quirk::Shell if foe.broken => 0.5,
            _ if foe.open => 0.5,
            _ => 0.0,
        };
        let vuln = 1.0 + (own + self.stat(f, Stat::Vuln, c)).clamp(-0.99, 3.5);
        let shell = if foe.broken || foe.max_tough == 0.0 { 1.0 } else { 0.9 };
        let mult = 1.0 + self.stat(a, Stat::Mult, c);
        let truth = 1.0 + self.stat(a, Stat::True, c);
        let armor = if foe.quirk == Quirk::Shell && !foe.broken { 0.4 } else { 1.0 };
        [def, res, vuln, shell, mult * truth * armor * soul.taken * self.souls[a].dealt]
    }

    #[allow(clippy::too_many_arguments)]
    fn strike(&mut self, a: usize, f: usize, mult: f64, scale: Scale, el: u8, c: &Ctx, crit: Option<(f64, f64)>, punch: f64) {
        if mult <= 0.0 || !self.units[f].active {
            return;
        }
        let c = Ctx { tgt: f, u: a, src: a, tags: c.tags | tag::element(el), ..*c };
        let hit = self.den.as_ref().map_or(0, |d| d.hit_of(c.tags, scale));
        let tune = self.before_hit(a, f, el, hit);
        self.crits = None;
        self.parts = [1.0; 9];
        self.parts[1] = mult;
        let dmg = match scale {
            Scale::True => mult,
            Scale::Break | Scale::Super => {
                let be = self.stat(a, Stat::Be, &c);
                let base = BREAK_BASE * level_ratio(self.units[a].level);
                self.parts[0] = base;
                self.parts[2] = 1.0 + be;
                mult * base * (1.0 + be) * (1.0 + self.stat(a, Stat::BrkDmg, &c)) * self.common(a, f, el, &c)
            }
            _ => {
                let (cr, cd) =
                    crit.unwrap_or_else(|| (self.stat(a, Stat::Cr, &c).clamp(0.0, 1.0), self.stat(a, Stat::Cd, &c)));
                let cr = tune.crit.unwrap_or(cr);
                let crit = if c.tags & tag::DOT != 0 {
                    1.0
                } else if self.dice != 0 {
                    let hit = self.roll() < cr;
                    self.crits = Some(hit);
                    1.0 + if hit { cd } else { 0.0 }
                } else {
                    1.0 + cr * cd
                };
                self.parts[3] = crit;
                let raw = if scale == Scale::Ela {
                    if punch <= 0.0 {
                        return;
                    }
                    let ela = 1.0 + self.elation(a, &c);
                    let merry = 1.0 + self.stat(a, Stat::Merry, &c);
                    self.parts[0] = ELATION_BASE * level_ratio(self.units[a].level);
                    self.parts[2] = ela * merry * (1.0 + 5.0 * punch / (punch + 240.0));
                    ELATION_BASE * level_ratio(self.units[a].level) * mult * ela * merry
                        * (1.0 + 5.0 * punch / (punch + 240.0))
                } else {
                    let base = match scale {
                        Scale::Atk | Scale::Hp | Scale::Def => self.total(a, scale, &c),
                        _ => 1.0,
                    };
                    let dmg = 1.0 + self.stat(a, Stat::Dmg, &c) + self.units[a].st.elem[el as usize];
                    self.parts[0] = base;
                    self.parts[2] = dmg;
                    base * mult * dmg
                };
                raw * crit * self.common(a, f, el, &c) * c.mult
            }
        };
        let dmg = self.tuned(dmg, &tune, a, f, el, &c);
        if self.trace {
            if let Some(&i) = self.stack.last() {
                let mut parts = self.parts;
                if scale != Scale::True {
                    parts[4..].copy_from_slice(&self.factors(a, f, el, &c));
                    parts[8] *= c.mult;
                }
                let scale = match scale {
                    Scale::Atk => "atk",
                    Scale::Hp => "hp",
                    Scale::Def => "def",
                    Scale::Ela => "ela",
                    Scale::Break => "break",
                    Scale::Super => "super",
                    Scale::True => "true",
                    #[allow(unreachable_patterns)]
                    _ => "",
                };
                self.out.film[i].blows.push(Blow { from: a, to: f, dmg, el, crit: self.crits, scale, parts });
            }
        }
        self.wound(a, f, dmg, c.tags, scale);
        self.after_hit(a, f, el, hit, dmg);
    }

    /// Applique ce que les états de l'ennemi changent au coup en cours.
    fn tuned(&self, dmg: f64, t: &Tune, a: usize, f: usize, el: u8, c: &Ctx) -> f64 {
        if let Some(x) = t.fixed {
            return x;
        }
        let mut dmg = dmg * t.scale;
        let (v, d) = (t.add[Stat::Vuln as usize], t.add[Stat::Dmg as usize]);
        if v != 0.0 {
            let old = self.factors(a, f, el, c)[2];
            dmg *= (old + v).max(0.01) / old;
        }
        if d != 0.0 {
            let old = 1.0 + self.stat(a, Stat::Dmg, c) + self.units[a].st.elem[el as usize];
            dmg *= (old + d).max(0.0) / old;
        }
        dmg
    }

    /// Retire les PV d'un ennemi et tient les comptes.
    fn hurt_foe(&mut self, f: usize, dmg: f64) -> bool {
        if !(dmg.is_finite()) || dmg <= 0.0 {
            return false;
        }
        self.out.damage += dmg;
        let lost = self.drain_foe(f, dmg);
        let now = self.lap.counted(self.time);
        if now > self.slot.at {
            self.slot = Slot { before: self.slot.at, at: now, dealt: 0.0, useful: 0.0 };
        }
        self.slot.dealt += dmg;
        self.slot.useful += lost;
        true
    }

    /// Dégâts infligés par un allié : retirés à l'ennemi et portés à son compte.
    fn wound(&mut self, a: usize, f: usize, dmg: f64, tags: Mask, scale: Scale) {
        if let Some(d) = &mut self.den {
            d.striker = (a, d.hit_of(tags, scale));
        }
        let hit = self.hurt_foe(f, dmg);
        if let Some(d) = &mut self.den {
            d.striker = (NONE, 0);
        }
        if !hit {
            return;
        }
        let owner = self.units[a].owner;
        if owner < self.n_chars {
            let t = &mut self.out.allies[owner];
            t.total += dmg;
            let k = if scale == Scale::True {
                9
            } else if tags & (tag::BREAK | tag::SUPER) != 0 {
                5
            } else if tags & tag::DOT != 0 {
                4
            } else if tags & tag::ELA != 0 {
                8
            } else if tags & tag::ADD != 0 {
                6
            } else if tags & tag::FUA != 0 {
                3
            } else if tags & tag::MEMO != 0 {
                7
            } else if tags & tag::ULT != 0 {
                2
            } else if tags & tag::SKILL != 0 {
                1
            } else {
                0
            };
            t.by_kind[k] += dmg;
        }
    }

    /// Réduit la robustesse ; déclenche la faille ou la super faille.
    fn reduce(&mut self, a: usize, f: usize, raw: f64, el: u8, c: &Ctx) {
        self.erode(a, f, raw, el, c, false);
    }

    fn erode(&mut self, a: usize, f: usize, raw: f64, el: u8, c: &Ctx, fixed: bool) {
        if raw <= 0.0 || self.units[f].max_tough <= 0.0 || !self.units[f].active || self.units[f].guard {
            return;
        }
        if self.souls[f].guard & (1 << el) != 0 {
            return;
        }
        let hc = Ctx { tgt: f, u: a, src: a, tags: c.tags | tag::element(el), ..*c };
        let amount = if fixed { raw } else { raw * (1.0 + self.stat(a, Stat::Wbe, &hc)) };
        let any = self.stat(a, Stat::NoWeak, &hc);
        let factor = if self.is_weak(f, el) { 1.0 } else { any.min(1.0) };
        if self.units[f].broken {
            let sb = if fixed { 0.0 } else { self.stat(a, Stat::SBreak, &hc) };
            if sb > 0.0 {
                let sc = Ctx { tags: tag::BREAK | tag::SUPER, ..*c };
                self.strike(a, f, sb * amount / 30.0, Scale::Super, el, &sc, None, 0.0);
            }
            if self.units[f].exo > 0.0 && factor > 0.0 {
                self.units[f].exo -= amount * factor;
                if self.units[f].exo <= 0.0 {
                    self.units[f].exo = 0.0;
                    self.shatter(a, f, el, 1.0, true, c);
                }
            }
        } else if factor > 0.0 {
            if !fixed && self.stat(a, Stat::SbAny, &hc) > 0.0 {
                let sb = self.stat(a, Stat::SBreak, &hc);
                let sc = Ctx { tags: tag::BREAK | tag::SUPER, ..*c };
                self.strike(a, f, sb * amount * factor / 30.0, Scale::Super, el, &sc, None, 0.0);
            }
            self.units[f].tough -= amount * factor;
            if self.units[f].tough <= 0.0 && !self.withstand(f, a) {
                self.shatter(a, f, el, 1.0, true, c);
            }
        }
    }

    /// Faille : dégâts, retard et effet de l'élément.
    fn shatter(&mut self, a: usize, f: usize, el: u8, k: f64, real: bool, c: &Ctx) {
        const RATIO: [f64; 7] = [2.0, 2.0, 1.0, 1.0, 1.5, 0.5, 0.5];
        let size = 0.5 + self.units[f].max_tough / 120.0;
        let bc = Ctx { tags: tag::BREAK, ..*c };
        self.strike(a, f, k * RATIO[el as usize] * size, Scale::Break, el, &bc, None, 0.0);
        if !real {
            return;
        }
        let first = !self.units[f].broken;
        self.units[f].broken = true;
        self.units[f].tough = 0.0;
        self.out.breaks += 1;
        self.mark("faille", f, 0.0);
        self.out.first_break.get_or_insert(self.time);
        let be = self.stat(a, Stat::Be, &bc);
        let boss = self.units[f].boss || self.units[f].elite;
        let mut delay = 0.25;
        let elite = if boss { 3.0 } else { 1.0 };
        let mut dot = |id: &str, mult: f64, dur: i32| {
            if let Some(id) = self.names.find(id) {
                let u = &mut self.units[f];
                u.dots.retain(|d| d.id != id);
                u.dots.push(Dot { id, src: a, el, mult, scale: Scale::Break, dur, stacks: 1.0 });
            }
        };
        match el {
            0 => dot("faille_saignement", 2.0 * size, 2),
            1 => dot("faille_brulure", 1.0, 2),
            2 => dot("faille_gel", 1.0, 1),
            3 => dot("faille_choc", 2.0, 2),
            4 => dot("faille_erosion", elite, 2),
            5 => {
                dot("faille_enchevetrement", 0.6 * size * 3.0, 1);
                delay += 0.2 * (1.0 + be);
            }
            _ => delay += 0.3 * (1.0 + be),
        }
        if self.units[f].quirk == Quirk::Shell {
            delay += 0.75;
            self.units[f].gauge = 0.0;
            self.units[f].step = 1;
        }
        self.units[f].rem += delay * GAUGE;
        if first {
            let exo = self.stat(f, Stat::Exo, &self.ctx(0, f));
            self.units[f].exo = exo * self.units[f].max_tough;
        }
        self.fire(Event::Break, a, f, 1.0, 1.0, 0.0, c.tags);
        if first {
            self.broke(f, a);
        }
        if self.units[f].quirk == Quirk::Sam && self.units[f].lit {
            self.douse(f, a, el, c);
        }
    }

    fn tick_dot(&mut self, f: usize, d: &Dot, frac: f64) {
        let c = Ctx { tags: tag::DOT, ..self.ctx(0, d.src) };
        if d.scale == Scale::Break {
            let c = Ctx { tags: tag::DOT | tag::BREAK, ..c };
            self.strike(d.src, f, d.mult * d.stacks * frac, Scale::Break, d.el, &c, None, 0.0);
        } else {
            self.strike(d.src, f, d.mult * d.stacks * frac, d.scale, d.el, &c, None, 0.0);
        }
    }

    // -----------------------------------------------------------------------
    // Événements et instructions
    // -----------------------------------------------------------------------

    #[allow(clippy::too_many_arguments)]
    fn fire(&mut self, ev: Event, src: usize, tgt: usize, n: f64, w: f64, nhit: f64, tags: Mask) {
        if self.depth >= MAX_DEPTH {
            return;
        }
        let own = matches!(
            ev,
            Event::Turn | Event::TurnEnd | Event::Before | Event::Cast | Event::Attack | Event::Struck
        );
        self.depth += 1;
        for i in 0..self.handlers[ev as usize].len() {
            let h = &self.handlers[ev as usize][i];
            if (own && h.me != src) || !self.units[h.me].active {
                continue;
            }
            let c = Ctx {
                inst: h.inst,
                me: h.me,
                src,
                tgt,
                u: src,
                n,
                w,
                nhit,
                tags,
                depth: 0,
                bare: false,
                punch: 0.0,
                mult: 1.0,
            };
            if let Some(cond) = &h.cond {
                if self.eval(cond, &c) == 0.0 {
                    continue;
                }
            }
            let body = h.body.clone();
            self.run_block(&body, &c);
        }
        self.depth -= 1;
    }

    fn run_block(&mut self, b: &Block, c: &Ctx) {
        for s in b.iter() {
            self.stmt(s, c);
        }
    }

    fn set_var(&mut self, inst: usize, var: u16, v: f64, c: &Ctx) {
        let max = self.insts[inst].max[var as usize].clone().map(|m| self.eval(&m, c));
        self.insts[inst].vars[var as usize] = max.map_or(v, |m| v.min(m)).max(0.0);
    }

    fn passes(&self, filter: &Option<Expr>, u: usize, c: &Ctx) -> bool {
        filter.as_ref().is_none_or(|f| self.eval(f, &Ctx { u, ..*c }) != 0.0)
    }

    fn stmt(&mut self, s: &Stmt, c: &Ctx) {
        match s {
            Stmt::Hit { sel, mult, scale, tags, element, tough, crit, by, punch, times } => {
                let a = self.who(*by, c);
                if a == NONE {
                    return;
                }
                let mut c = Ctx { tags: c.tags | tags, ..*c };
                if c.tgt == NONE || !self.units[c.tgt].foe || !self.units[c.tgt].active {
                    c.tgt = self.main_foe();
                }
                if self.units[a].entity > 0 {
                    c.tags |= tag::MEMO;
                }
                if *scale == Scale::Ela {
                    c.tags = (c.tags | tag::ELA) & !(tag::BASIC | tag::SKILL | tag::ULT | tag::FUA);
                    c.tags |= tags;
                }
                if matches!(scale, Scale::Super | Scale::Break) {
                    c.tags = tag::BREAK | if *scale == Scale::Super { tag::SUPER } else { 0 };
                }
                let el = element.unwrap_or(self.units[a].el);
                let targets = self.select(*sel, &c);
                if targets.n == 0 {
                    return;
                }
                let times = times.as_ref().map_or(1.0, |t| self.eval(t, &c));
                if self.dice != 0 && *sel == Sel::Rnd {
                    let whole = times.floor() + (self.roll() < times.fract()) as u8 as f64;
                    let crit = crit.as_ref().map(|(r, d)| (self.eval(r, &c), self.eval(d, &c)));
                    let p = match punch {
                        Some(p) => self.eval(p, &c),
                        None if c.punch > 0.0 => c.punch,
                        None => self.units[self.units[a].owner.min(self.foe0)].bangers.iter().map(|b| b.0).sum(),
                    };
                    let quiet = c.tags & (tag::ADD | tag::DOT) != 0
                        || matches!(scale, Scale::True | Scale::Super | Scale::Break);
                    for _ in 0..whole as u32 {
                        // Un ennemi à terre n'est plus visé tant qu'il en reste un debout.
                        let mut up: Vec<usize> = targets.iter().filter(|&f| self.units[f].hp > 0.0).collect();
                        if up.is_empty() {
                            up = targets.iter().collect();
                        }
                        let f = up[((self.roll() * up.len() as f64) as usize).min(up.len() - 1)];
                        let m = self.eval(mult, &Ctx { u: f, ..c });
                        let t = match tough {
                            Some(t) => self.eval(t, &c) * 3.0,
                            None if quiet => 0.0,
                            None => self.action.single,
                        };
                        if !quiet {
                            self.engage(a, f);
                        }
                        self.strike(a, f, m, *scale, el, &c, crit, p);
                        if t > 0.0 {
                            self.reduce(a, f, t, el, &c);
                        }
                    }
                    return;
                }
                let share = match sel {
                    Sel::Rnd | Sel::Split => 1.0 / targets.n as f64,
                    _ => 1.0,
                };
                let m = self.eval(mult, &c) * times * share;
                let crit = crit.as_ref().map(|(r, d)| (self.eval(r, &c), self.eval(d, &c)));
                let p = match punch {
                    Some(p) => self.eval(p, &c),
                    None if c.punch > 0.0 => c.punch,
                    None => self.units[self.units[a].owner.min(self.foe0)].bangers.iter().map(|b| b.0).sum(),
                };
                // Robustesse : celle de la compétence, une seule fois par portée.
                let quiet = c.tags & (tag::ADD | tag::DOT) != 0 || matches!(scale, Scale::True | Scale::Super | Scale::Break);
                let t = match tough {
                    Some(t) => self.eval(t, &c) * 3.0 * times * share,
                    None if quiet => 0.0,
                    None => match sel {
                        Sel::Rnd => self.action.single * times * share,
                        Sel::Foes | Sel::Split => std::mem::take(&mut self.action.aoe),
                        Sel::Adj | Sel::Rest => std::mem::take(&mut self.action.spread),
                        _ => std::mem::take(&mut self.action.single),
                    },
                };
                for f in targets.iter() {
                    let mc = Ctx { u: f, ..c };
                    // Un multiplicateur peut dépendre de la cible touchée.
                    let m = if matches!(sel, Sel::Foes | Sel::Adj | Sel::Rest | Sel::Blast) {
                        self.eval(mult, &mc) * times
                    } else {
                        m
                    };
                    if !quiet {
                        self.engage(a, f);
                    }
                    self.strike(a, f, m, *scale, el, &c, crit, p);
                    if t > 0.0 {
                        self.reduce(a, f, t, el, &c);
                    }
                }
            }
            Stmt::Buff { sel, filter, mods, dur, tick, id, max, add, chance, own, debuff } => {
                let mut c = *c;
                if *debuff && (c.tgt == NONE || !self.units[c.tgt].foe || !self.units[c.tgt].active) {
                    c.tgt = self.main_foe();
                }
                let dur = dur.as_ref().map_or(-1, |d| self.eval(d, &c).round() as i32);
                if dur == 0 {
                    return;
                }
                let max = max.as_ref().map_or(1.0, |m| self.eval(m, &c));
                let targets = self.select(*sel, &c);
                let share = if *sel == Sel::Rnd { 1.0 / targets.n.max(1) as f64 } else { 1.0 };
                for u in targets.iter() {
                    if self.units[u].timer || !self.passes(filter, u, &c) {
                        continue;
                    }
                    let uc = Ctx { u, ..c };
                    let add = add.as_ref().map_or(1.0, |a| self.eval(a, &uc));
                    let mut p = share;
                    if let Some(ch) = chance {
                        p *= self.land(self.eval(ch, &uc), c.me, u);
                    }
                    if p <= 0.0 || add <= 0.0 {
                        continue;
                    }
                    let vals: Vec<_> = mods.iter().map(|m| (m.stat, m.mask, self.eval(&m.value, &uc) * p)).collect();
                    self.apply(u, *id, c.me, dur, *tick, add, max, *own, *debuff, vals);
                    if *debuff {
                        self.action.debuffed = true;
                    }
                }
            }
            Stmt::Dot { sel, id, element, mult, scale, dur, chance, max, add } => {
                let mut c = *c;
                if c.tgt == NONE || !self.units[c.tgt].foe || !self.units[c.tgt].active {
                    c.tgt = self.main_foe();
                }
                let targets = self.select(*sel, &c);
                let share = if *sel == Sel::Rnd { 1.0 / targets.n.max(1) as f64 } else { 1.0 };
                let el = element.unwrap_or(self.units[c.me].el);
                let dur = self.eval(dur, &c) as i32;
                for u in targets.iter() {
                    let uc = Ctx { u, ..c };
                    let p = share * chance.as_ref().map_or(1.0, |ch| self.land(self.eval(ch, &uc), c.me, u));
                    if p <= 0.0 {
                        continue;
                    }
                    let max = self.eval(max, &uc);
                    let add = self.eval(add, &uc);
                    // La probabilité porte sur les cumuls s'il y en a, sinon sur les dégâts.
                    let (m, add) = if max > 1.0 { (self.eval(mult, &uc), add * p) } else { (self.eval(mult, &uc) * p, add) };
                    self.action.debuffed = true;
                    let unit = &mut self.units[u];
                    if let Some(d) = unit.dots.iter_mut().find(|d| d.id == *id && d.src == c.me) {
                        d.dur = d.dur.max(dur);
                        d.mult = m;
                        d.stacks = (d.stacks + if max > 1.0 { add } else { 0.0 }).min(max);
                    } else {
                        unit.dots.push(Dot { id: *id, src: c.me, el, mult: m, scale: *scale, dur, stacks: add.min(max) });
                    }
                }
            }
            Stmt::Proc { sel, frac, id } => {
                let mut c = *c;
                if c.tgt == NONE || !self.units[c.tgt].foe || !self.units[c.tgt].active {
                    c.tgt = self.main_foe();
                }
                let targets = self.select(*sel, &c);
                let share = if *sel == Sel::Rnd { 1.0 / targets.n.max(1) as f64 } else { 1.0 };
                for u in targets.iter() {
                    let k = self.eval(frac, &Ctx { u, ..c }) * share;
                    if k <= 0.0 {
                        continue;
                    }
                    let dots = self.units[u].dots.clone();
                    for d in dots.iter().filter(|d| id.is_none_or(|i| i == d.id)) {
                        self.tick_dot(u, d, k);
                        self.fire(Event::DotTick, d.src, u, 0.0, share, 0.0, tag::DOT);
                    }
                }
            }
            Stmt::Drop { sel, id } => {
                for u in self.select(*sel, c).iter() {
                    self.units[u].effects.retain(|e| e.id != *id);
                    self.units[u].dots.retain(|e| e.id != *id);
                }
            }
            Stmt::Extend { sel, id, n } => {
                let n = self.eval(n, c) as i32;
                for u in self.select(*sel, c).iter() {
                    let foe = self.units[u].foe;
                    for e in &mut self.units[u].effects {
                        if e.dur > 0 && e.debuff == foe && id.is_none_or(|i| i == e.id) {
                            e.dur += n;
                        }
                    }
                }
            }
            Stmt::Set { var, op, value } => {
                let v = self.eval(value, c);
                let old = self.insts[c.inst].vars[*var as usize];
                let v = match op {
                    SetOp::Set => v,
                    SetOp::Add => old + v,
                    SetOp::Sub => old - v,
                };
                self.set_var(c.inst, *var, v, c);
            }
            Stmt::If { cond, yes, no } => {
                let b = if self.eval(cond, c) != 0.0 { yes } else { no };
                self.run_block(b, c);
            }
            Stmt::Repeat { n, body } => {
                let n = self.eval(n, c).round().clamp(0.0, 60.0) as u32;
                for _ in 0..n {
                    self.run_block(body, c);
                }
            }
            Stmt::Do { ab } => {
                let tgt = if c.tgt != NONE && self.units[c.tgt].foe && self.units[c.tgt].active {
                    c.tgt
                } else {
                    self.main_foe()
                };
                // Un compte à rebours fait agir son propriétaire.
                let who = if self.units[c.me].timer { self.units[c.me].owner } else { c.me };
                self.perform_named(who, *ab, tgt, 0.0, 1.0);
            }
            Stmt::Adv { sel, filter, by } => {
                for u in self.select(*sel, c).iter() {
                    if u == NONE || !self.passes(filter, u, c) {
                        continue;
                    }
                    let by = self.eval(by, &Ctx { u, ..*c });
                    let k = if by < 0.0 && self.units[u].boss { 1.0 } else { 1.0 };
                    self.units[u].rem = (self.units[u].rem - by * k * GAUGE).max(0.0);
                }
            }
            Stmt::Energy { sel, filter, n, raw } => {
                for u in self.select(*sel, c).iter() {
                    if self.passes(filter, u, c) {
                        let n = self.eval(n, &Ctx { u, ..*c });
                        self.give_energy(u, n, *raw);
                    }
                }
            }
            Stmt::Sp(n) => {
                let n = self.eval(n, c);
                self.change_sp(n, c.me);
            }
            Stmt::SpMax(n) => self.sp_max += self.eval(n, c),
            Stmt::Heal { sel, n } => {
                for u in self.select(*sel, c).iter() {
                    if !self.units[u].timer {
                        let n = self.eval(n, &Ctx { u, ..*c });
                        self.heal(c.me, u, n);
                    }
                }
            }
            Stmt::Shield { sel, n, dur, id, cap } => {
                let dur = self.eval(dur, c) as i32;
                for u in self.select(*sel, c).iter() {
                    if self.units[u].timer {
                        continue;
                    }
                    let more = 1.0 + self.stat(c.me, Stat::ShieldB, c);
                    let n = self.eval(n, &Ctx { u, ..*c }) * more;
                    let cap = cap.as_ref().map(|x| self.eval(x, &Ctx { u, ..*c }) * more);
                    let owner = self.units[c.me].owner;
                    if owner < self.n_chars {
                        self.out.allies[owner].shielding += n;
                    }
                    let fresh = (u == self.current) as i32;
                    let sh = &mut self.units[u].shield;
                    match sh.iter_mut().find(|s| s.0 == *id) {
                        Some(s) => {
                            s.1 = cap.map_or(s.1.max(n), |x| (s.1 + n).min(x.max(s.1)));
                            s.2 = dur + fresh;
                        }
                        None => sh.push((*id, n, dur + fresh)),
                    }
                    self.fire(Event::Shielded, c.me, u, n, 1.0, 0.0, 0);
                }
            }
            Stmt::Absorb(n) => self.guard += self.eval(n, c).max(0.0),
            Stmt::Suffer { sel, n } => {
                for u in self.select(*sel, c).iter() {
                    let n = self.eval(n, &Ctx { u, ..*c });
                    if n > 0.0 && !self.units[u].timer {
                        self.bear(u, n, c.w);
                    }
                }
            }
            Stmt::Cleanse { sel, n } => {
                for u in self.select(*sel, c).iter() {
                    let n = self.eval(n, &Ctx { u, ..*c });
                    self.cleanse(u, n as usize);
                }
            }
            Stmt::Ward { sel, n, team } => {
                for u in self.select(*sel, c).iter() {
                    let n = self.eval(n, &Ctx { u, ..*c });
                    let soul = &mut self.souls[u];
                    *if *team { &mut soul.shared_ward } else { &mut soul.ward } = n;
                }
            }
            Stmt::Quake { n, times } => {
                let times = self.eval(times, c).round() as u32;
                for _ in 0..times {
                    let up: Vec<usize> = self.foes().filter(|&f| self.units[f].hp > 0.0).collect();
                    if up.is_empty() {
                        return;
                    }
                    if self.dice != 0 {
                        let f = up[((self.roll() * up.len() as f64) as usize).min(up.len() - 1)];
                        let n = self.eval(n, &Ctx { u: f, ..*c });
                        self.hurt_foe(f, n);
                    } else {
                        for &f in &up {
                            let n = self.eval(n, &Ctx { u: f, ..*c }) / up.len() as f64;
                            self.hurt_foe(f, n);
                        }
                    }
                }
            }
            Stmt::Lose { sel, n } => {
                for u in self.select(*sel, c).iter() {
                    if self.units[u].timer {
                        continue;
                    }
                    let n = self.eval(n, &Ctx { u, ..*c }).min(self.units[u].hp - 1.0).max(0.0);
                    self.units[u].hp -= n;
                    if n > 0.0 {
                        self.fire(Event::HpLoss, u, NONE, n, 1.0, 0.0, 0);
                    }
                }
            }
            Stmt::Punch(n) => {
                let n = self.eval(n, c);
                self.add_punch(n, c.me);
            }
            Stmt::Banger { sel, filter, n, dur } => {
                let dur = self.eval(dur, c) as i32;
                for u in self.select(*sel, c).iter() {
                    if !self.passes(filter, u, c) {
                        continue;
                    }
                    let n = self.eval(n, &Ctx { u, ..*c });
                    self.add_banger(u, n, dur);
                }
            }
            Stmt::Extra { sel } => {
                for u in self.select(*sel, c).iter() {
                    if self.extras.len() < 6 {
                        self.extras.push(u);
                    }
                }
            }
            Stmt::Summon { memo } => self.summon(c, *memo),
            Stmt::Dismiss { memo } => {
                if let Some(u) = self.entity(self.units[c.me].owner, *memo) {
                    if self.units[u].active {
                        self.units[u].active = false;
                        self.units[u].effects.clear();
                        self.units[u].shield.clear();
                        let o = self.units[u].owner;
                        self.fire(Event::MemoGone, o, NONE, 1.0, 1.0, 0.0, 0);
                    }
                }
            }
            Stmt::Away { sel, on } => {
                for u in self.select(*sel, c).iter() {
                    self.units[u].paused = *on;
                    self.souls[u].away = *on;
                }
            }
            Stmt::Pause { sel, on } => {
                for u in self.select(*sel, c).iter() {
                    self.units[u].paused = *on;
                }
            }
            Stmt::Again { sel } => {
                for u in self.select(*sel, c).iter() {
                    if let Some(a) = self.last_skill.get(u).cloned().flatten() {
                        let a = Ready { sp: Expr::Num(0.0), energy: Expr::Num(0.0), ..a };
                        let tgt = self.main_foe();
                        self.perform(u, &a, tgt, 0.0, 1.0);
                    }
                }
            }
            Stmt::Implant { sel, element, dur } => {
                let el = element.unwrap_or(self.units[c.me].el);
                let dur = self.eval(dur, c) as i32;
                let mut c = *c;
                if c.tgt == NONE || !self.units[c.tgt].foe || !self.units[c.tgt].active {
                    c.tgt = self.main_foe();
                }
                for u in self.select(*sel, &c).iter() {
                    let imp = &mut self.units[u].implants;
                    match imp.iter_mut().find(|i| i.0 == el) {
                        Some(i) => i.1 = i.1.max(dur),
                        None => imp.push((el, dur)),
                    }
                    self.fire(Event::Implant, c.me, u, 1.0, 1.0, 0.0, tag::element(el));
                }
            }
            Stmt::Aha { n, mult } => {
                let (n, mult) = (self.eval(n, c), self.eval(mult, c));
                self.aha_instant(Some(n), mult);
            }
            Stmt::AhaAdv(n) => {
                let n = self.eval(n, c);
                if self.aha != NONE {
                    let u = &mut self.units[self.aha];
                    u.rem = (u.rem - n * GAUGE).max(0.0);
                }
            }
            Stmt::Els { sel, filter, n } => {
                let n = self.eval(n, c);
                for u in self.select(*sel, c).iter() {
                    if !self.passes(filter, u, c) {
                        continue;
                    }
                    let tgt = self.main_foe();
                    self.perform_named(u, ELS, tgt, n.max(0.01), 1.0);
                }
            }
            Stmt::FreeUlt { sel } => {
                for u in self.select(*sel, c).iter() {
                    if u < self.n_chars && u != c.me {
                        self.units[u].energy = self.units[u].energy.max(self.caps[u].0);
                    }
                }
            }
            Stmt::Tough { sel, filter, n, fixed } => {
                let mut c = *c;
                if c.tgt == NONE || !self.units[c.tgt].foe || !self.units[c.tgt].active {
                    c.tgt = self.main_foe();
                }
                let el = self.units[c.me].el;
                for u in self.select(*sel, &c).iter() {
                    if !self.passes(filter, u, &c) {
                        continue;
                    }
                    let n = self.eval(n, &Ctx { u, ..c }) * 3.0;
                    let a = if *fixed && c.src != NONE && !self.units[c.src].foe { c.src } else { c.me };
                    let el = if *fixed { self.units[a].el } else { el };
                    self.erode(a, u, n, el, &c, *fixed);
                }
            }
            Stmt::Shatter { sel, mult } => {
                let mut c = *c;
                if c.tgt == NONE || !self.units[c.tgt].foe || !self.units[c.tgt].active {
                    c.tgt = self.main_foe();
                }
                let el = self.units[c.me].el;
                for u in self.select(*sel, &c).iter() {
                    let k = self.eval(mult, &Ctx { u, ..c });
                    self.shatter(c.me, u, el, k, false, &c);
                }
            }
        }
    }

    /// Une attaque touche cet ennemi.
    fn engage(&mut self, a: usize, f: usize) {
        let bit = 1 << (f - self.foe0);
        let first = !std::mem::replace(&mut self.action.is_attack, true);
        if self.action.hit_mask & bit == 0 {
            self.action.hit_mask |= bit;
            if !self.units[a].foe {
                self.fire(Event::Touch, a, f, 1.0, 1.0, 1.0, 0);
            }
            self.before_attack(a, f, first);
        }
    }

    /// Probabilité qu'un affaiblissement prenne.
    fn land(&mut self, chance: f64, me: usize, u: usize) -> f64 {
        let p = self.odds(chance, me, u);
        if self.dice == 0 {
            return p;
        }
        (self.roll() < p) as u8 as f64
    }

    fn odds(&self, chance: f64, me: usize, u: usize) -> f64 {
        if !self.units[u].foe {
            return chance.min(1.0);
        }
        let c = self.ctx(0, me);
        let ehr = self.stat(me, Stat::Ehr, &c);
        let res = self.stat(u, Stat::Eres, &Ctx { u, ..c });
        (chance * (1.0 + ehr) * (1.0 - res).max(0.0)).clamp(0.0, 1.0)
    }

    #[allow(clippy::too_many_arguments)]
    fn apply(
        &mut self,
        u: usize,
        id: u16,
        src: usize,
        dur: i32,
        tick: Tick,
        add: f64,
        max: f64,
        own: bool,
        debuff: bool,
        mods: Vec<(Stat, Mask, f64)>,
    ) {
        let hp_before = if mods.iter().any(|m| matches!(m.0, Stat::Hp | Stat::HpP)) && !self.units[u].foe {
            Some(self.max_hp(u))
        } else {
            None
        };
        let fresh = u == self.current && tick == Tick::Holder;
        let effects = &mut self.units[u].effects;
        match effects.iter_mut().find(|e| e.id == id && (!own || e.src == src)) {
            Some(e) => {
                e.dur = if dur < 0 || e.dur < 0 { dur } else { dur.max(e.dur) };
                e.stacks = (e.stacks + if max > 1.0 { add } else { 0.0 }).min(max);
                e.fresh = fresh;
                e.src = src;
                // Un effet refait garde la valeur la plus forte.
                if mods.iter().map(|m| m.2.abs()).sum::<f64>() >= e.mods.iter().map(|m| m.2.abs()).sum::<f64>() * 0.999 || max <= 1.0 {
                    e.stats = mods.iter().fold(0, |a, m| a | 1 << m.0 as u32);
                    e.mods = mods;
                }
            }
            None => {
                let stats = mods.iter().fold(0, |a, m| a | 1 << m.0 as u32);
                effects.push(Effect { id, src, dur, tick, stacks: add.min(max), debuff, fresh, mods, stats })
            }
        }
        if let Some(before) = hp_before {
            // L'augmentation des PV max augmente d'autant les PV actuels.
            let gain = self.max_hp(u) - before;
            if gain > 0.0 {
                self.units[u].hp += gain;
            }
        }
    }

    fn entity(&self, owner: usize, name: u16) -> Option<usize> {
        let k = self.fighters.get(owner)?.kit.memos.iter().position(|m| m.name == name)? + 1;
        self.units[..self.foe0].iter().position(|u| u.owner == owner && u.entity == k)
    }

    fn summon(&mut self, c: &Ctx, name: u16) {
        let owner = self.units[c.me].owner;
        let Some(u) = self.entity(owner, name) else { return };
        if self.units[u].active {
            return;
        }
        let ent = &self.fighters[owner].kit.memos[self.units[u].entity - 1];
        let oc = Ctx { me: u, inst: self.first_inst(owner), depth: 0, ..*c };
        let hp = ent.hp.as_ref().map_or(0.0, |e| self.eval(e, &oc));
        let spd = ent.spd.as_ref().map_or(0.0, |e| self.eval(e, &oc));
        let mut st = self.units[owner].st.clone();
        for s in [Stat::Hp, Stat::HpP, Stat::Spd, Stat::SpdP] {
            st.add[s as usize] = 0.0;
        }
        if ent.timer {
            st = Statics::default();
        }
        st.base_hp = hp;
        st.base_spd = spd;
        let unit = &mut self.units[u];
        unit.st = st;
        unit.active = true;
        unit.rem = GAUGE;
        unit.effects.clear();
        unit.paused = spd <= 0.0;
        unit.hp = 1.0;
        self.units[u].hp = self.max_hp(u);
        if !self.units[u].timer {
            self.fire(Event::MemoCome, owner, NONE, 1.0, 1.0, 0.0, 0);
        }
    }

    fn give_energy(&mut self, u: usize, n: f64, raw: bool) {
        if u >= self.n_chars || n == 0.0 || !self.units[u].active {
            return;
        }
        let (cap, over, special) = self.caps[u];
        if special && !raw {
            return;
        }
        let k = if raw { 1.0 } else { 1.0 + self.stat(u, Stat::Err, &self.ctx(0, u)) };
        let e = self.units[u].energy + n * k;
        let lim = cap + over;
        if e > lim {
            self.out.allies[u].energy_wasted += e - lim;
        }
        self.units[u].energy = e.min(lim).max(0.0);
        if n > 0.0 {
            self.fire(Event::EnergyGain, u, NONE, n * k, 1.0, 0.0, 0);
        }
    }

    fn change_sp(&mut self, n: f64, who: usize) {
        if n == 0.0 {
            return;
        }
        self.sp_changed(n, who);
        let v = self.sp + n;
        if n < 0.0 {
            self.sp = v.max(0.0);
            self.out.sp_used -= n;
            self.fire(Event::SpUsed, who, NONE, -n, 1.0, 0.0, 0);
        } else {
            if v > self.sp_max {
                self.out.sp_wasted += v - self.sp_max;
            }
            self.sp = v.min(self.sp_max);
            self.fire(Event::SpGain, who, NONE, n, 1.0, 0.0, 0);
        }
    }

    fn add_punch(&mut self, n: f64, who: usize) {
        if n == 0.0 || (self.aha == NONE && self.den.is_none()) {
            return;
        }
        let old = self.punch;
        self.punch = (old + n).max(0.0);
        self.punched(old, self.punch);
        if n < 0.0 || self.aha == NONE {
            return;
        }
        self.units[self.aha].active = true;
        self.fire(Event::PunchGain, who, NONE, n, 1.0, 0.0, 0);
    }

    /// Au début du combat et après chaque Moment d'Aha, chaque personnage
    /// d'Allégresse apporte un point de Panache.
    fn crowd(&mut self) {
        let n = self.fighters.iter().filter(|f| f.path == ELATION).count();
        self.add_punch(n as f64, 0);
    }

    fn add_banger(&mut self, u: usize, n: f64, dur: i32) {
        if u >= self.n_chars || n == 0.0 {
            return;
        }
        if n < 0.0 {
            // Dépensé : les plus anciens partent d'abord.
            let mut left = -n;
            for b in &mut self.units[u].bangers {
                let x = left.min(b.0);
                b.0 -= x;
                left -= x;
            }
            self.units[u].bangers.retain(|b| b.0 > 1e-6);
            return;
        }
        let fresh = (u == self.current) as i32;
        self.units[u].bangers.push((n, dur + fresh));
        self.fire(Event::BangerGain, u, NONE, n, 1.0, 0.0, 0);
    }

    fn heal(&mut self, by: usize, u: usize, n: f64) {
        if self.units[u].foe || n <= 0.0 || !self.units[u].active {
            return;
        }
        let c = self.ctx(0, by);
        let n = n * (1.0 + self.stat(by, Stat::Ohb, &c)) * (1.0 + self.stat(u, Stat::InHeal, &Ctx { u, ..c }));
        let burnt = self.units[by].owner != self.units[u].owner
            && self.foes().any(|f| self.units[f].quirk == Quirk::Sam && self.units[f].lit);
        let n = if burnt { n * 0.1 } else { n } * self.before_heal(by, u);
        let max = self.max_hp(u) * (1.0 - self.souls[u].dirty);
        let owner = self.units[by].owner;
        if owner < self.n_chars {
            self.out.allies[owner].healing += n;
        }
        let got = n.min(max - self.units[u].hp).max(0.0);
        self.mark("soin", u, got);
        self.units[u].hp = (self.units[u].hp + n).min(max).max(self.units[u].hp);
        self.healed(u, got);
        self.fire(Event::Healed, by, u, n, 1.0, 0.0, 0);
    }

    // -----------------------------------------------------------------------
    // Actions
    // -----------------------------------------------------------------------

    fn perform_named(&mut self, u: usize, name: u16, tgt: usize, punch: f64, mult: f64) {
        if u == NONE || u >= self.foe0 {
            return;
        }
        let plays = self.plays[u].clone();
        if let Some(a) = plays.abilities.iter().rev().find(|a| a.name == name) {
            self.perform(u, a, tgt, punch, mult);
        }
    }

    fn perform(&mut self, u: usize, a: &Ready, tgt: usize, punch: f64, mult: f64) {
        if self.depth >= MAX_DEPTH || self.over || (u < self.n_chars && !self.units[u].active) {
            return;
        }
        self.depth += 1;
        let saved = std::mem::take(&mut self.action);
        self.action.single = a.tough[0];
        self.action.aoe = a.tough[1];
        self.action.spread = a.tough[2];
        let owner = self.units[u].owner;
        let c = Ctx { inst: self.first_inst(owner), tgt, tags: a.tags, punch, mult, ..self.ctx(0, u) };
        let before = self.out.damage;
        let kind = if a.tags & tag::ULT != 0 {
            "ult"
        } else if a.tags & tag::ELA != 0 {
            "ela"
        } else if a.tags & tag::FUA != 0 {
            "fua"
        } else if a.tags & tag::SKILL != 0 {
            "skill"
        } else if a.tags & tag::BASIC != 0 {
            "basic"
        } else {
            "ab"
        };
        self.film(kind, u, if self.trace { self.names.get(a.name).to_string() } else { String::new() }, 0);
        if self.units[u].entity == 0 {
            let t = &mut self.out.allies[owner];
            if a.tags & tag::ULT != 0 {
                t.ults += 1;
            } else if a.tags & tag::SKILL != 0 {
                t.skills += 1;
            } else if a.tags & tag::BASIC != 0 {
                t.basics += 1;
            }
        }
        if a.tags & tag::SKILL != 0 && u < self.n_chars {
            self.last_skill[u] = Some(a.clone());
        }
        let sort = self.den.as_ref().map_or(0, |d| d.kind_of(a.tags));
        let used = a.tags & tag::TAGS != 0;
        if used {
            self.skill_begins(u, sort, Group::one(tgt));
        }
        self.fire(Event::Before, u, tgt, 0.0, 1.0, 0.0, a.tags);
        self.fire(Event::AllyBefore, u, tgt, 0.0, 1.0, 0.0, a.tags);
        let sp = self.eval(&a.sp, &c);
        let sp = if self.gratis { sp.max(0.0) } else { sp };
        self.change_sp(sp, u);
        let sp_used = (-sp).max(0.0);
        let sam = (sp_used > 0.0)
            .then(|| self.foes().find(|&f| self.units[f].quirk == Quirk::Sam && self.units[f].lit))
            .flatten();
        if let Some(f) = sam {
            // Chaque compétence payée en points calcinés brûle son utilisateur.
            let who = if owner < self.n_chars { owner } else { u };
            let level = self.units[f].level;
            let def = self.total(who, Scale::Def, &self.ctx(0, who));
            let burn = self.units[f].st.base_atk * 1.6 * (1.0 - def / (def + 200.0 + 10.0 * level));
            let burn = burn.min(self.units[who].hp - 1.0).max(0.0);
            self.mark("calcine", who, burn);
            self.hurt(who, burn, 1.0);
        }
        self.run_block(&a.body, &c);
        let nhit = self.action.hit_mask.count_ones() as f64;
        let (attack, debuffed) = (self.action.is_attack && nhit > 0.0, self.action.debuffed);
        self.dealt = self.out.damage - before;
        if let Some(f) = sam.filter(|&f| attack && self.units[f].active) {
            if saved_mask(&self.action, f - self.foe0) {
                let extra = 0.3 * self.dealt;
                self.mark("calciné", f, extra);
                self.wound(u, f, extra, tag::ADD, Scale::True);
                if self.units[f].lit {
                    self.units[f].gauge = (self.units[f].gauge - sp_used).max(0.0);
                    if self.units[f].gauge <= 0.0 && self.units[f].hp > 0.0 {
                        let el = self.units[u].el;
                        self.douse(f, u, el, &c);
                    }
                }
            }
        }
        if attack && a.tags & (tag::SKILL | tag::ULT) != 0 {
            for f in self.foe0..self.foe0 + FIELD {
                if self.units[f].active && self.units[f].quirk == Quirk::Warden && !self.units[f].lit && !self.units[f].broken {
                    self.sanction(f);
                }
            }
        }
        let e = self.eval(&a.energy, &c);
        self.give_energy(owner, e, false);
        // Un simple effet du kit (sans type ni dégâts) n'est pas une capacité utilisée.
        if attack || a.tags & tag::TAGS != 0 {
            self.fire(Event::Cast, u, tgt, sp_used, 1.0, nhit, a.tags);
            self.fire(Event::AllyCast, u, tgt, sp_used, 1.0, nhit, a.tags);
        }
        if attack {
            self.fire(Event::Attack, u, tgt, sp_used, 1.0, nhit, a.tags);
            self.fire(Event::AllyAttack, u, tgt, sp_used, 1.0, nhit, a.tags);
        }
        if attack {
            let mask = self.action.hit_mask;
            let hits = (0..FIELD).filter(|k| mask & (1 << k) != 0).map(|k| k + self.foe0).collect();
            self.after_attack(u, hits);
        }
        if used {
            self.skill_ends(u, Group::one(tgt));
        }
        if debuffed {
            self.fire(Event::Debuffed, u, tgt, 1.0, 1.0, nhit, a.tags);
        }
        self.action = saved;
        self.depth -= 1;
        self.cut();
        if self.trace {
            let d = self.out.damage - before;
            let name = self.names.get(a.name).to_string();
            self.out.log.push((self.time, u, format!("{name} {d:.0}")));
        }
        if self.depth == 0 {
            self.bury(u);
        }
    }

    /// Fin de la Combustion secondaire : points rendus, faille immédiate et
    /// dégâts subis augmentés jusqu'à la fin de la faille.
    fn douse(&mut self, f: usize, a: usize, el: u8, c: &Ctx) {
        self.units[f].lit = false;
        self.units[f].gauge = 0.0;
        self.units[f].step = 1;
        self.units[f].open = true;
        self.mark("eteint", f, 0.0);
        self.change_sp(self.sp_max - self.sp, 0);
        if !self.units[f].broken {
            self.shatter(a, f, el, 1.0, true, c);
        }
    }

    /// Taux de sanction : au troisième niveau, le Gardien accélère et agit aussitôt.
    fn sanction(&mut self, f: usize) {
        let u = &mut self.units[f];
        u.gauge += 1.0;
        if u.gauge >= 3.0 {
            u.lit = true;
            u.left = 2;
            u.gauge = 0.0;
            u.rem = 0.0;
            self.mark("sanction", f, 0.0);
        }
    }

    /// Retire les ennemis vaincus, passe à la phase ou à la vague suivante.
    fn bury(&mut self, by: usize) {
        if self.scripted() {
            for f in self.foe0..self.foe0 + FIELD {
                self.claim(f);
            }
            self.reap(by);
            self.refill();
            return;
        }
        // Deux passes : la chute d'un ennemi peut en emporter un autre.
        for f in (self.foe0..self.foe0 + FIELD).chain(self.foe0..self.foe0 + FIELD) {
            if !self.units[f].active {
                continue;
            }
            self.claim(f);
            if self.units[f].hp > 0.0 {
                continue;
            }
            if self.units[f].phases > 1 {
                let u = &mut self.units[f];
                u.phases -= 1;
                u.hp = u.st.base_hp;
                u.tough = u.max_tough;
                u.broken = false;
                u.rem = GAUGE;
                self.souls[f].phase += 1;
                self.claim(f);
                continue;
            }
            self.units[f].active = false;
            if self.trace {
                if let Some(l) = self.out.film.last_mut() {
                    l.marks.push(("vaincu", f, 0.0));
                }
            }
            self.gone(f, by);
        }
        self.refill();
    }

    /// Dette d'allégresse : une part des PV max est réclamée, et les PV actuels qui s'y
    /// trouvent sont perdus. Elle grandit avec les PV perdus : elle ne prend donc rien
    /// dans la phase en cours, seulement au début de la suivante. À partir de 20 %
    /// (eidolon 6), elle vaut dès le départ.
    fn claim(&mut self, f: usize) {
        if !self.units[f].active || self.units[f].hp <= 0.0 {
            return;
        }
        let debt = self.stat(f, Stat::Debt, &self.ctx(0, f));
        if debt <= 0.0 {
            return;
        }
        if self.souls[f].phase <= 1 && debt < 0.2 {
            return;
        }
        let extra = self.units[f].hp - (1.0 - debt) * self.top(f);
        if extra > 1e-6 {
            self.drain_foe(f, extra);
        }
    }

    /// Un ennemi vient de tomber.
    fn gone(&mut self, f: usize, by: usize) {
        self.out.kills += 1;
        self.wave_left = self.wave_left.saturating_sub(1);
        let owner = self.units.get(by).map_or(NONE, |u| u.owner);
        self.give_energy(owner, 10.0, false);
        self.fire(Event::Kill, by, f, 1.0, 1.0, 0.0, 0);
        self.units[f].effects.clear();
        self.units[f].dots.clear();
        if self.souls[f].summoner != NONE {
            return;
        }
        // Fiction pure : vaincre un petit ennemi entame l'élite de la vague, et
        // vaincre l'élite emporte les autres.
        let Wave { chip, horde, .. } = self.fight.waves[self.wave];
        if self.units[f].elite && horde {
            self.queue.clear();
            for g in self.foe0..self.foe0 + FIELD {
                if self.units[g].active && g != f {
                    if self.scripted() {
                        self.perish(g, NONE, true);
                    } else {
                        self.units[g].active = false;
                    }
                }
            }
        } else if chip > 0.0 && !self.units[f].elite {
            for g in self.foe0..self.foe0 + FIELD {
                if self.units[g].active && self.units[g].elite {
                    self.drain_foe(g, chip * self.units[g].st.base_hp + 0.001);
                }
            }
        }
    }

    fn refill(&mut self) {
        loop {
            self.fill_up();
            if (self.foe0..self.foe0 + FIELD).any(|f| self.units[f].active) || self.over {
                return;
            }
            // Vague finie.
            self.out.wave_times.push(self.time);
            if self.wave + 1 >= self.fight.waves.len() {
                self.over = true;
                return;
            }
            self.tell(super::book::On::BeforeWaveMonster, Ev::NOTHING);
            self.wave += 1;
            self.film("wave", NONE, String::new(), self.wave);
            self.cut();
            if self.fight.renew {
                self.lap = self.lap.renewed(self.time, self.fight.first);
            }
            self.load_wave();
            self.tell(super::book::On::WaveMonster, Ev::NOTHING);
            self.fire(Event::Wave, NONE, NONE, self.wave as f64, 1.0, 0.0, 0);
            self.techniques(true);
        }
    }

    fn load_wave(&mut self) {
        let w = &self.fight.waves[self.wave];
        self.queue = (0..w.foes.len()).collect();
        self.wave_left = w.foes.len();
        self.fill_up();
    }

    /// Fait entrer les ennemis de la vague tant qu'il y a de la place.
    fn fill_up(&mut self) {
        let mut new = Group::EMPTY;
        while !self.queue.is_empty() {
            let slots = self.foe0..self.foe0 + FIELD;
            let front = slots.filter(|&i| self.units[i].active && !self.souls[i].out).count();
            if front >= FRONT {
                break;
            }
            let k = self.queue.remove(0);
            let fight = self.fight;
            let foe = &fight.waves[self.wave].foes[k];
            if self.scripted() {
                new.push(self.admit(foe, NONE, super::book::Spot::Last, None));
            } else if let Some(slot) = (self.foe0..self.foe0 + FRONT).find(|&i| !self.units[i].active) {
                self.place_foe(slot, foe);
                if !self.line.contains(&slot) {
                    self.line.push(slot);
                    self.line.sort_unstable();
                }
            }
        }
        if self.scripted() && new.iter().next().is_some() {
            self.arrive(new);
        }
    }

    fn place_foe(&mut self, slot: usize, f: &Foe) {
        let mut u = Self::blank(0);
        u.foe = true;
        u.st.base_hp = f.hp * self.hp_scale;
        u.st.base_atk = f.atk;
        u.st.base_spd = f.speed;
        u.st.add[Stat::Eres as usize] = f.effect_res;
        u.hp = u.st.base_hp;
        u.level = f.level;
        u.weak = f.weak;
        u.res = f.res;
        u.max_tough = f.toughness;
        u.tough = f.toughness;
        u.phases = f.phases.max(1);
        u.elite = f.elite;
        u.boss = f.boss;
        u.attacks = f.attacks.clone();
        u.foe_id = f.id;
        u.quirk = f.quirk;
        u.guard = f.quirk == Quirk::Sam;
        // Les ennemis n'arrivent pas tous prêts à jouer en même temps.
        u.rem = GAUGE * f.delay.unwrap_or(self.style.foe_delay);
        self.units[slot] = u;
        self.souls[slot].phase = 1;
    }

    /// Ultimes disponibles : les soutiens d'abord, l'attaquant principal ensuite.
    fn ults(&mut self) {
        for _ in 0..8 {
            if self.over {
                return;
            }
            let mut pick = NONE;
            for i in 0..self.n_chars {
                let (cap, _, _) = self.caps[i];
                if self.souls[i].no[0] || self.dazed(i) {
                    continue;
                }
                if cap <= 0.0 || !self.units[i].active || self.units[i].energy + 1e-6 < cap {
                    continue;
                }
                if self.units[i].paused && !self.fighters[i].kit.ult_paused {
                    continue;
                }
                if let Some(e) = &self.ult_if[i] {
                    let c = Ctx { tgt: self.main_foe(), ..self.ctx(self.first_inst(i), i) };
                    self.foresee = self.horizon(i);
                    let ok = self.eval(e, &c) != 0.0;
                    self.foresee = None;
                    if !ok {
                        continue;
                    }
                }
                // Le tour attendu ne viendra pas si l'autre est tombé.
                if let Some(c) = self.style.cue.get(i).copied().flatten().map(usize::from) {
                    if self.current != c && self.units[c].active {
                        continue;
                    }
                }
                let support = !matches!(self.fighters[i].role, Role::Dps | Role::Sub);
                if support && self.style.hold && i != self.carry {
                    // Garder l'ultime de soutien pour juste avant le tour de l'attaquant.
                    let c = self.carry;
                    let soon = self.units[c].rem / self.speed(c) < 25.0 || self.units[c].paused;
                    if !soon && self.current != c {
                        continue;
                    }
                }
                let rank = |k: usize| (k == self.carry) as u8;
                if pick == NONE || rank(i) < rank(pick) {
                    pick = i;
                }
            }
            if pick == NONE {
                return;
            }
            let cap = self.caps[pick].0;
            let used = self.units[pick].energy.min(cap);
            self.units[pick].energy = (self.units[pick].energy - cap).max(0.0);
            let _ = used;
            let saved = self.ult_begins(pick);
            let tgt = self.main_foe();
            self.perform_named(pick, ULT, tgt, 0.0, 1.0);
            self.ult_ends(pick, saved);
        }
    }

    /// Délai avant le prochain tour d'un soigneur ; rien pour les autres.
    fn horizon(&self, u: usize) -> Option<f64> {
        (self.den.is_some() && u < self.n_chars && self.fighters[u].role == Role::Sustain).then(|| GAUGE / self.speed(u).max(1.0))
    }

    /// Part de ses PV qu'un allié devrait perdre dans le délai donné, boucliers
    /// déduits : d'après les coups déjà reçus et la force des ennemis présents.
    fn menace(&self, u: usize, delay: f64) -> f64 {
        // Avant les premiers coups, on se fie à l'attaque des ennemis.
        const TRUST: f64 = 100.0;
        let guess: f64 = self.foes().map(|f| 0.5 * self.units[f].st.base_atk * self.speed(f) / GAUGE).sum();
        let rate = (self.toll[u] + guess * TRUST) / (self.time + TRUST);
        let shield = self.units[u].shield.iter().map(|s| s.1).fold(0.0, f64::max);
        let peak = self.burst[u].1;
        ((rate * delay).max(peak) - shield).max(0.0) / self.max_hp(u).max(1.0)
    }

    /// Un allié risque de tomber avant le prochain tour du soigneur qui joue.
    fn urgent(&self) -> bool {
        self.foresee.is_some_and(|h| {
            (0..self.n_chars).any(|i| self.units[i].active && self.units[i].hp / self.max_hp(i).max(1.0) < 1.5 * self.menace(i, h))
        })
    }

    fn choose(&mut self, u: usize) -> Option<Ready> {
        self.foresee = self.horizon(u);
        let a = self.pick_play(u);
        self.foresee = None;
        a
    }

    fn pick_play(&mut self, u: usize) -> Option<Ready> {
        let plays = self.plays[u].clone();
        let c = Ctx { tgt: self.main_foe(), ..self.ctx(self.first_inst(self.units[u].owner), u) };
        for (name, cond) in &plays.uses {
            let Some(a) = plays.abilities.iter().rev().find(|a| a.name == *name) else { continue };
            if let Some(e) = cond {
                if self.eval(e, &c) == 0.0 {
                    continue;
                }
            }
            let no = self.souls[u].no;
            if (a.tags & tag::SKILL != 0 && no[1]) || (a.tags & tag::BASIC != 0 && no[2]) {
                continue;
            }
            let cost = -self.eval(&a.sp, &c);
            if cost > self.sp + 1e-9 {
                if u == self.carry {
                    self.out.sp_starved += 1;
                }
                continue;
            }
            return Some(a.clone());
        }
        plays.abilities.iter().find(|a| a.name == BASIC).cloned()
    }

    fn act(&mut self, u: usize, extra: bool) {
        let saved = self.current;
        if !self.units[u].active {
            return;
        }
        self.current = u;
        self.film("turn", u, String::new(), extra as usize);
        if !extra {
            self.units[u].rem = GAUGE;
        }
        let owner = self.units[u].owner;
        if self.units[u].entity == 0 && u < self.n_chars {
            self.out.allies[owner].turns += 1;
        }
        let real = !self.units[u].timer && !extra;
        if real {
            self.turn_begins(u);
            self.turn_opens(u);
            if self.units[u].hp <= 0.0 && !self.units[u].active {
                self.current = saved;
                self.cut();
                self.bury(NONE);
                return;
            }
        }
        self.fire(Event::Turn, u, NONE, extra as u8 as f64, 1.0, 0.0, 0);
        if !self.units[u].timer {
            if !extra {
                self.tick_source(u);
            }
            self.fire(Event::AllyTurn, u, NONE, extra as u8 as f64, 1.0, 0.0, 0);
        }
        self.bury(u);
        self.ults();
        if self.over {
            self.current = saved;
            self.cut();
            return;
        }
        let dazed = self.dazed(u);
        if dazed {
            self.mark("entrave", u, 0.0);
        }
        if self.units[u].active && !dazed && !(self.units[u].paused && u < self.n_chars) {
            self.action_begins(u);
            if let Some(a) = self.choose(u) {
                let tgt = self.main_foe();
                self.perform(u, &a, tgt, 0.0, 1.0);
            }
        }
        if !self.units[u].timer {
            self.fire(Event::TurnEnd, u, NONE, 0.0, 1.0, 0.0, 0);
            self.fire(Event::AllyTurnEnd, u, NONE, 0.0, 1.0, 0.0, 0);
            if !extra {
                self.tick_holder(u);
            }
        }
        if real {
            self.turn_ends(u);
        }
        self.current = saved;
        self.bury(u);
        self.ults();
        self.cut();
    }

    fn tick_holder(&mut self, u: usize) {
        let unit = &mut self.units[u];
        unit.effects.retain_mut(|e| {
            if e.tick != Tick::Holder || e.dur < 0 {
                return true;
            }
            if e.fresh {
                e.fresh = false;
                return true;
            }
            e.dur -= 1;
            e.dur > 0
        });
        unit.shield.retain_mut(|s| {
            s.2 -= 1;
            s.2 > 0 && s.1 > 0.0
        });
        let mut lost = 0.0;
        unit.bangers.retain_mut(|b| {
            b.1 -= 1;
            if b.1 <= 0 {
                lost += b.0;
            }
            b.1 > 0
        });
        if !unit.foe {
            let max = self.max_hp(u);
            self.units[u].hp = self.units[u].hp.min(max);
        }
    }

    fn tick_source(&mut self, src: usize) {
        for u in &mut self.units {
            u.effects.retain_mut(|e| {
                if e.tick != Tick::Source || e.src != src || e.dur < 0 {
                    return true;
                }
                e.dur -= 1;
                e.dur > 0
            });
        }
    }

    fn aha_instant(&mut self, fixed: Option<f64>, mult: f64) {
        if self.aha == NONE {
            return;
        }
        self.fire(Event::AhaStart, 0, NONE, 0.0, 0.0, 0.0, 0);
        let p = match fixed {
            Some(n) => n,
            None => {
                let n = std::mem::take(&mut self.punch);
                self.punched(n, 0.0);
                n
            }
        };
        self.aha_from = self.out.damage;
        self.tell(super::book::On::ListenElationTimeStart, Ev::NOTHING);
        self.film("aha", self.aha, String::new(), p as usize);
        let mut order: Vec<usize> = (0..self.n_chars).filter(|&i| self.fighters[i].path == ELATION).collect();
        order.sort_by_key(|&i| (self.fighters[i].id == AHA, self.fighters[i].els_priority));
        for i in order.iter().copied() {
            let saved = self.comic_begins(i);
            let tgt = self.main_foe();
            if tgt != NONE {
                self.perform_named(i, ELS, tgt, p.max(0.01), mult);
            }
            self.ult_ends(i, saved);
            self.bury(i);
            if self.over {
                self.cut();
                return;
            }
        }
        for i in order {
            self.add_banger(i, p, 2);
        }
        self.crowd();
        self.tell(super::book::On::ListenElationTimeEnd, Ev::NOTHING);
        self.fire(Event::AhaEnd, 0, NONE, p, fixed.is_none() as u8 as f64, 0.0, 0);
        self.cut();
    }

    fn foe_turn(&mut self, f: usize) {
        self.current = f;
        self.burst.iter_mut().for_each(|b| b.0 = 0.0);
        self.film("turn", f, String::new(), 0);
        self.units[f].rem = GAUGE;
        self.turn_begins(f);
        self.fire(Event::FoeTurn, f, f, 1.0, 1.0, 0.0, 0);
        let dots = self.units[f].dots.clone();
        for d in &dots {
            self.tick_dot(f, d, 1.0);
            self.fire(Event::DotTick, d.src, f, 1.0, 1.0, 0.0, tag::DOT);
        }
        self.units[f].dots.retain_mut(|d| {
            d.dur -= 1;
            d.dur > 0
        });
        self.bury(dots.first().map_or(0, |d| d.src));
        if self.over || !self.units[f].active {
            self.current = NONE;
            self.cut();
            return;
        }
        let frozen = dots.iter().any(|d| self.names.get(d.id) == "faille_gel") && !self.units[f].boss;
        if self.units[f].broken {
            self.mend(f);
            self.units[f].guard = self.units[f].quirk == Quirk::Sam;
        }
        self.turn_opens(f);
        if frozen {
            self.units[f].rem = GAUGE * 0.5;
        } else if self.souls[f].beast.is_some() {
            self.beast_acts(f);
        } else {
            self.foe_play(f);
        }
        self.tick_holder(f);
        self.units[f].implants.retain_mut(|i| {
            i.1 -= 1;
            i.1 > 0
        });
        self.fire(Event::FoeTurnEnd, f, f, 1.0, 1.0, 0.0, 0);
        self.turn_ends(f);
        self.current = NONE;
        self.cut();
        self.bury(NONE);
        for g in self.followers(f).iter() {
            if !self.over && self.units[g].active && self.units[f].active {
                self.foe_turn(g);
            }
        }
        self.ults();
    }

    /// Actions d'un ennemi pendant son tour, dans l'ordre du jeu.
    fn foe_play(&mut self, f: usize) {
        use Shape::{All, Blast, Single};
        let hit = |mult: f64, side: f64, shape: Shape, energy: f64| Attack { mult, side, shape, energy };
        match self.units[f].quirk {
            Quirk::None => {
                let list = self.units[f].attacks.clone();
                if list.is_empty() {
                    return;
                }
                let k = self.units[f].next_attack % list.len();
                self.units[f].next_attack += 1;
                self.foe_attack(f, list[k], "");
            }
            Quirk::Sam => {
                let n = if self.units[f].lit { 2 } else { 1 };
                for _ in 0..n {
                    if self.over || self.units[f].broken {
                        break;
                    }
                    let lit = self.units[f].lit;
                    if lit {
                        let u = &mut self.units[f];
                        let d = (0.01 * u.st.base_hp).min(u.hp - 1.0).max(0.0);
                        u.hp -= d;
                        self.out.useful += d;
                    }
                    let (step, a, name) = match (lit, self.units[f].step) {
                        (false, 1) => (2, hit(2.2, 1.6, Blast, 10.0), "Déluge de feu"),
                        (false, _) => {
                            self.film("state", f, "Combustion secondaire".into(), 0);
                            let u = &mut self.units[f];
                            let d = (0.03 * u.st.base_hp).min(u.hp - 1.0).max(0.0);
                            u.hp -= d;
                            u.lit = true;
                            u.guard = false;
                            u.gauge = 5.0;
                            u.step = 0;
                            self.out.useful += d;
                            self.cut();
                            break;
                        }
                        (true, 0 | 2) => (3, hit(2.4, 1.6, Blast, 10.0), "Déluge de feu"),
                        (true, 3) => (4, hit(2.0, 0.0, Single, 10.0), "Propulsion flamboyante"),
                        (true, 4) => (1, hit(2.7, 0.0, All, 20.0), "Surcharge supernova"),
                        (true, _) => (2, hit(1.8, 0.0, All, 15.0), "Terre brûlée"),
                    };
                    self.units[f].step = step;
                    self.foe_attack(f, a, name);
                    self.bury(0);
                }
            }
            Quirk::Warden => {
                if self.units[f].lit {
                    self.foe_attack(f, hit(3.0, 0.0, Single, 10.0), "Restriction");
                    self.foe_attack(f, hit(5.0, 0.0, Single, 15.0), "Enchaînement");
                    self.units[f].left -= 1;
                    if self.units[f].left == 0 {
                        self.units[f].lit = false;
                    }
                } else {
                    self.foe_attack(f, hit(1.5, 0.0, All, 5.0), "Dissuasion");
                    self.sanction(f);
                }
            }
            Quirk::Shell => {
                match self.units[f].step {
                    1 => {
                        self.units[f].step = 2;
                        self.foe_attack(f, hit(3.0, 0.0, Single, 10.0), "Vengeance mûrie");
                        self.units[f].gauge += 1.0;
                    }
                    2 => {
                        self.units[f].step = 3;
                        self.foe_attack(f, hit(1.8, 0.0, All, 10.0), "Vague de rancunes");
                        self.units[f].gauge += 1.0;
                    }
                    _ => {
                        self.units[f].step = 1;
                        self.film("state", f, "Pluie de réprimandes".into(), 0);
                        self.units[f].gauge += 3.0;
                        self.cut();
                    }
                }
                let u = &mut self.units[f];
                u.gauge = u.gauge.min(5.0);
                let n = 3 + u.gauge as u32;
                // Chaque coup vise au hasard, jamais deux fois de suite la même cible.
                self.last_aim = Some(NONE);
                for _ in 0..n {
                    self.foe_attack(f, hit(2.0, 0.0, Single, 5.0), "Douleur lancinante");
                }
                self.last_aim = None;
            }
        }
    }

    fn foe_attack(&mut self, f: usize, a: Attack, name: &str) {
        let c = self.ctx(0, f);
        let power = self.units[f].st.base_atk * a.mult * (1.0 - self.stat(f, Stat::DmgDown, &c)).max(0.05);
        let level = self.units[f].level;
        let targets: Vec<usize> = (0..self.foe0).filter(|&i| self.units[i].active && !self.units[i].timer).collect();
        let aggro: Vec<f64> = targets
            .iter()
            .map(|&i| {
                let base = if i < self.n_chars { self.fighters[i].taunt } else { 100.0 };
                base * (1.0 + self.stat(i, Stat::Aggro, &self.ctx(0, i))).max(0.05)
            })
            .collect();
        let sum: f64 = aggro.iter().sum();
        let n = targets.len();
        if self.trace {
            self.film("foe", f, name.to_string(), 0);
        }
        if a.mult <= 0.0 {
            self.cut();
            return;
        }
        let aim = if let (Some(last), true) = (self.last_aim, self.dice != 0) {
            let free: Vec<usize> = (0..n).filter(|&k| n == 1 || targets[k] != last).collect();
            let k = free.get((self.roll() * free.len() as f64) as usize).copied();
            self.last_aim = Some(k.map_or(NONE, |k| targets[k]));
            k
        } else if self.dice != 0 {
            let mut x = self.roll() * sum;
            (0..n).find(|&k| {
                x -= aggro[k];
                x < 0.0
            })
        } else {
            None
        };
        for k in 0..n {
            let u = targets[k];
            let single = aggro[k] / sum.max(1.0);
            let w = match a.shape {
                Shape::Single if aim.is_some() => (aim == Some(k)) as u8 as f64,
                Shape::Blast if aim.is_some() => (aim.unwrap().abs_diff(k) <= 1) as u8 as f64,
                Shape::Single => single,
                Shape::Blast => {
                    let near = [k.checked_sub(1), (k + 1 < n).then_some(k + 1)];
                    (single + near.iter().flatten().map(|&j| aggro[j] / sum).sum::<f64>()).min(1.0)
                }
                Shape::All => 1.0,
                Shape::Left => (k < 3) as u8 as f64,
                Shape::Right => (k + 3 >= n) as u8 as f64,
            };
            if w <= 0.0 {
                continue;
            }
            let c = self.ctx(0, u);
            let def = self.total(u, Scale::Def, &c);
            // Voisins d'une attaque de zone : dégâts réduits si le jeu le dit.
            let power = if a.side > 0.0 && aim.is_some_and(|k0| k0 != k) { power * a.side / a.mult } else { power };
            let dmg = power * (1.0 - def / (def + 200.0 + 10.0 * level)) * (1.0 - self.stat(u, Stat::Dr, &c)).max(0.05);
            self.mark("touche", u, dmg * w);
            self.hurt(u, dmg * w, w);
            self.fire(Event::Struck, u, f, dmg * w, w, 0.0, 0);
            self.fire(Event::AllyStruck, u, f, dmg * w, w, 0.0, 0);
            self.give_energy(u, a.energy * w, false);
        }
        self.fire(Event::FoeAttack, f, f, 1.0, 1.0, n as f64, 0);
        self.cut();
    }

    /// Un allié subit des dégâts : les kits peuvent en absorber ou en reporter.
    fn hurt(&mut self, u: usize, dmg: f64, w: f64) {
        let saved = std::mem::replace(&mut self.guard, 0.0);
        self.fire(Event::Hurting, u, NONE, dmg, w, 0.0, 0);
        let dmg = (dmg - self.guard).max(0.0);
        self.guard = saved;
        if dmg > 0.0 {
            self.bear(u, dmg, w);
        }
    }

    /// Ce qui reste d'une perte de PV une fois passés les blocages et les boucliers.
    pub(super) fn parry(&mut self, u: usize, n: f64) -> f64 {
        let saved = std::mem::replace(&mut self.guard, 0.0);
        self.fire(Event::Hurting, u, NONE, n, 1.0, 0.0, 0);
        let n = (n - self.guard).max(0.0);
        self.guard = saved;
        let best = self.units[u].shield.iter().map(|s| s.1).fold(0.0, f64::max);
        for s in &mut self.units[u].shield {
            s.1 -= n;
        }
        self.units[u].shield.retain(|s| s.1 > 0.0);
        (n - best).max(0.0)
    }

    /// Un coup fatal : un allié soigné à temps ne tombe pas.
    fn rescued(&mut self, u: usize, w: f64) -> bool {
        self.units[u].hp = 0.0;
        self.fire(Event::Fatal, u, NONE, 0.0, w, 0.0, 0);
        self.units[u].hp > 0.0
    }

    fn bear(&mut self, u: usize, dmg: f64, w: f64) {
        let owner = self.units[u].owner;
        let mut left = dmg;
        // Un seul bouclier actif compte : le plus épais absorbe, tous s'usent.
        let best = self.units[u].shield.iter().map(|s| s.1).fold(0.0, f64::max);
        for s in &mut self.units[u].shield {
            s.1 -= dmg;
        }
        self.units[u].shield.retain(|s| s.1 > 0.0);
        left = (left - best).max(0.0);
        if owner < self.n_chars && self.units[u].entity == 0 {
            self.out.allies[owner].taken += dmg;
            self.toll[owner] += dmg;
            let b = &mut self.burst[owner];
            b.0 += dmg;
            b.1 = b.1.max(b.0);
        }
        if left <= 0.0 {
            return;
        }
        let hp = self.units[u].hp;
        if left >= hp && self.souls[u].below {
            self.units[u].hp -= left;
        } else if left >= hp {
            if u < self.n_chars {
                self.out.allies[owner].overkill += left - hp;
            }
            if self.rescued(u, w) || self.spare(u) {
                return;
            }
            if self.dice != 0 && !self.units[u].timer {
                // Avec de vrais tirages, un allié sans PV tombe pour de bon.
                self.fall(u);
                return;
            }
            self.units[u].hp = 1.0;
        } else {
            self.units[u].hp -= left;
        }
        if u < self.n_chars {
            let r = self.units[u].hp / self.max_hp(u).max(1.0);
            let t = &mut self.out.allies[owner];
            t.lowest_hp = t.lowest_hp.min(r);
        }
        self.bled(u, left.min(hp - self.units[u].hp));
        self.fire(Event::HpLoss, u, NONE, left.min(hp.max(0.0)), w, 0.0, 0);
    }

    // -----------------------------------------------------------------------
    // Déroulé
    // -----------------------------------------------------------------------

    /// Techniques utilisées avant le combat, puis celles qui reviennent à chaque vague.
    fn techniques(&mut self, again: bool) {
        let fighters = self.fighters;
        // Une seule dimension et une seule attaque d'ouverture : la plus utile,
        // et à égalité celle de l'attaquant principal.
        let chosen = |kind: TechKind| {
            (0..self.n_chars)
                .filter(|&i| fighters[i].kit.techs.iter().any(|t| t.kind == kind))
                .max_by_key(|&i| {
                    let rank = fighters[i].kit.techs.iter().filter(|t| t.kind == kind).map(|t| t.rank).max();
                    (rank, i == self.carry, std::cmp::Reverse(i))
                })
        };
        let (zone, hit) = (chosen(TechKind::Zone), chosen(TechKind::Hit));
        self.gratis = true;
        for i in 0..self.n_chars {
            for t in &fighters[i].kit.techs {
                let used = match t.kind {
                    TechKind::Free => true,
                    TechKind::Zone => zone == Some(i),
                    TechKind::Hit => hit == Some(i),
                };
                if !used || (again && !t.each) || !self.units[i].active || self.over {
                    continue;
                }
                if !again {
                    self.mark("technique", i, 0.0);
                }
                let c = Ctx { tgt: self.main_foe(), src: i, u: i, ..self.ctx(self.first_inst(i), i) };
                self.run_block(&t.body, &c);
                self.bury(i);
            }
        }
        self.gratis = false;
    }

    pub fn run(mut self) -> Outcome {
        let total: f64 = self.fight.total_hp() * self.hp_scale;
        self.out.total_hp = total;
        self.film("start", NONE, String::new(), 0);
        self.load_wave();
        // Mesuré sur un combat filmé : 20 points de Banger absolu dès l'entrée.
        if self.aha != NONE {
            for i in (0..self.n_chars).filter(|&i| self.fighters[i].path == ELATION) {
                self.add_banger(i, 20.0, 2);
            }
            self.crowd();
        }
        let full: Vec<f64> = (0..self.n_chars).map(|i| self.max_hp(i)).collect();
        self.fire(Event::Start, NONE, NONE, 0.0, 1.0, 0.0, 0);
        // Un bonus de PV max reçu à l'entrée garde la part de PV : « Restes corrompus » en retire la moitié.
        for i in 0..self.n_chars {
            self.units[i].hp *= self.max_hp(i) / full[i].max(1.0);
        }
        self.bury(0);
        self.techniques(false);
        self.ults();
        self.stack.clear();
        let limit = self.fight.limit;
        let mut guard = 0u32;
        while !self.over && !self.lost && self.lap.counted(self.time) < limit {
            guard += 1;
            if guard > 20_000 {
                self.out.snags.push("combat sans fin".into());
                break;
            }
            if let Some(u) = (!self.extras.is_empty()).then(|| self.extras.remove(0)) {
                if self.units[u].active {
                    self.act(u, true);
                }
                continue;
            }
            self.sense();
            self.seal();
            let mut next = NONE;
            let mut dt = f64::MAX;
            let mut paces = std::mem::take(&mut self.paces);
            paces.clear();
            for u in 0..self.units.len() {
                let unit = &self.units[u];
                if !unit.active || unit.paused {
                    paces.push(0.0);
                    continue;
                }
                let pace = self.speed(u);
                paces.push(pace);
                if self.souls[u].leader != NONE && unit.foe {
                    continue;
                }
                let t = unit.rem / pace;
                if t < dt - 1e-9 {
                    dt = t;
                    next = u;
                }
            }
            self.paces = paces;
            if next == NONE {
                self.out.snags.push("plus personne ne joue".into());
                break;
            }
            let cycle_at = self.lap.from + self.lap.len;
            if self.time + dt >= cycle_at && self.lap.counted(cycle_at) < limit {
                let step = cycle_at - self.time;
                self.advance(step);
                self.time = cycle_at;
                self.lap = Lap { from: cycle_at, counted: self.lap.counted(cycle_at), len: 100.0, rate: 1.0 };
                self.film("cycle", NONE, String::new(), 0);
                self.fire(Event::Cycle, NONE, NONE, 1.0, 1.0, 0.0, 0);
                self.cut();
                self.bury(0);
                continue;
            }
            self.advance(dt);
            self.time += dt;
            self.clock();
            if self.lap.counted(self.time) >= limit {
                break;
            }
            if self.units[next].foe {
                self.foe_turn(next);
            } else if next > self.foe0 {
                self.guest_turn(next);
            } else if next == self.aha {
                self.units[next].rem = GAUGE;
                if self.punch > 0.0 {
                    self.aha_instant(None, 1.0);
                    self.bury(0);
                    self.ults();
                }
            } else {
                self.act(next, false);
            }
        }
        self.seal();
        let mut o = self.out;
        o.snags.extend(self.den.take().into_iter().flat_map(|d| d.snags));
        o.cleared = self.over;
        o.time = self.lap.counted(self.time).min(limit);
        o.broken_share = if self.time > 0.0 { self.broken_time / self.time } else { 0.0 };
        let done = (o.useful / total.max(1.0)).min(1.0);
        o.clear_time = if o.cleared { self.slot.smooth() } else { (if self.lost { limit } else { o.time }) / done.max(1e-4) };
        o
    }

    /// Fait passer `dt` pour tout le monde, aux vitesses de `paces` : rien ne
    /// bouge entre le choix du prochain à jouer et cet instant.
    fn advance(&mut self, dt: f64) {
        if self.foes().any(|f| self.units[f].broken && (self.units[f].boss || self.units[f].elite)) {
            self.broken_time += dt;
        }
        for u in 0..self.units.len() {
            if self.units[u].active && !self.units[u].paused {
                self.units[u].rem = (self.units[u].rem - self.paces[u] * dt).max(0.0);
            }
        }
    }
}

/// Voie de l'Allégresse, dans l'ordre de [`PATHS`].
pub const ELATION: u32 = 8;
/// Aeon ★ Aha : mène l'instant d'Aha quand elle est dans l'équipe.
pub const AHA: u32 = 1511;

/// Cycle en cours. Le combat se compte en cycles : quand le jeu en rend un
/// entier à une nouvelle vague, le temps compté n'avance pas comme le vrai.
#[derive(Debug, Clone, Copy)]
struct Lap {
    from: f64,
    /// Temps compté au début du cycle.
    counted: f64,
    len: f64,
    /// Temps compté pour chaque point de valeur d'action.
    rate: f64,
}

impl Lap {
    fn counted(&self, time: f64) -> f64 {
        self.counted + (time - self.from) * self.rate
    }

    /// Le même cycle repart de zéro, avec la durée du premier.
    fn renewed(&self, time: f64, first: f64) -> Lap {
        let whole = if self.counted > 0.0 { 100.0 } else { first };
        Lap { from: time, counted: self.counted, len: first, rate: whole / first }
    }
}

/// Dégâts du dernier instant de jeu, pour savoir de combien le combat est gagné.
#[derive(Debug, Clone, Copy, Default)]
struct Slot {
    before: f64,
    at: f64,
    dealt: f64,
    useful: f64,
}

impl Slot {
    /// Un combat fini avec une grosse marge sur le dernier coup compte un peu
    /// moins de temps : sans cela, un petit progrès ne se verrait qu'une fois
    /// sur deux, quand il économise une action entière.
    fn smooth(&self) -> f64 {
        self.before + (self.at - self.before) * (self.useful / self.dealt.max(1.0))
    }
}

fn saved_mask(a: &Action, k: usize) -> bool {
    a.hit_mask & (1 << k) != 0
}

impl Ready {
    #[allow(clippy::too_many_arguments)]
    pub fn new(name: u16, tags: Mask, sp: Expr, energy: Expr, tough: [f64; 3], body: Block) -> Self {
        Self { name, tags, sp, energy, tough, body }
    }
}

/// Compétences d'une unité, prêtes pour le moteur.
#[derive(Clone)]
pub struct Prepared(Arc<Plays>);

impl Prepared {
    #[allow(private_interfaces)]
    pub fn new(abilities: Vec<Ready>, uses: Vec<(u16, Option<Expr>)>) -> Self {
        Self(Arc::new(Plays { abilities, uses }))
    }
}

impl Fighter {
    fn plays_of(&self, entity: usize) -> Arc<Plays> {
        self.plays[entity].0.clone()
    }
}
