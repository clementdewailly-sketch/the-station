//! Moteur de combat au tour par tour, à l'échelle de la valeur d'action.
//!
//! Déterministe : les critiques, les cibles au hasard et les chances d'effet
//! comptent pour leur moyenne. Une petite amélioration de build se voit donc
//! telle qu'elle est, sans être noyée dans la chance.

use std::sync::Arc;

use serde::{Deserialize, Serialize};

use super::book::Book;
use super::lang::*;
use super::plan::{Order, Plan, Play, Progress, When};
use super::setup::{Attack, Fight, Fighter, Foe, Quirk, Shape, Style, Wave};

mod actions;
mod damage;
mod defence;
mod effects;
mod flow;
mod foes;
mod start;
mod stmts;
mod turns;
mod values;
mod waves;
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
/// Réactions emboîtées au plus. Atteindre cette limite trahit un kit qui se relance sans fin.
const MAX_DEPTH: u32 = 16;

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

impl Dot {
    /// Vrais dégâts sur la durée : ni gel ni enchevêtrement de rupture.
    fn lasting(&self) -> bool {
        self.scale != Scale::Break || !matches!(self.el, 2 | 5)
    }
}

impl Unit {
    /// Un malus posé sur l'unité touche-t-il une stat de cette façon ?
    fn cut(&self, hit: impl Fn(Stat, f64) -> bool) -> bool {
        self.effects.iter().any(|e| e.debuff && e.mods.iter().any(|m| hit(m.0, m.2)))
    }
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
    /// Rang de sa dernière avance, si elle l'a amené à 0 : le dernier avancé joue le premier.
    rush: u32,
    hp: f64,
    shield: Vec<(u16, f64, i32)>,
    energy: f64,
    paused: bool,
    effects: Vec<Effect>,
    dots: Vec<Dot>,
    bangers: Vec<(f64, i32)>,
    // Ennemis.
    level: f64,
    /// DÉF de base d'un ennemi.
    def: f64,
    weak: u8,
    implants: Vec<(u8, i32, usize)>,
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
    /// Sortie de Rupture repoussée : part d'action avant le prochain tour.
    stay: Option<f64>,
    /// Qui lui a porté le coup fatal, et avec quel type d'attaque.
    slain: Option<(usize, Mask)>,
    /// Auras (`pass shown`) portées, un bit chacune ; rien tant que l'ennemi vient d'arriver.
    auras: Option<u32>,
    /// Son action de ce tour est déjà prise.
    used: bool,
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

/// Aura qui compte comme un affaiblissement chez l'ennemi tant que sa condition tient.
struct Aura {
    inst: usize,
    me: usize,
    sel: Sel,
    cond: Option<Expr>,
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
    /// Allégresse la plus basse prise en compte pour ce coup.
    least: f64,
    /// Multiplicateur imposé par le tour d'Aha.
    mult: f64,
}

/// Action en cours : robustesse encore à appliquer, ce qui a été touché.
#[derive(Debug, Clone, Default)]
struct Action {
    single: f64,
    aoe: f64,
    spread: f64,
    hit_mask: u32,
    is_attack: bool,
    debuffed: bool,
    /// Robustesse retirée à un ennemi déjà brisé : (auteur, ennemi, élément, montant, étiquettes).
    spent: Vec<(usize, usize, u8, f64, Mask)>,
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
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Fall {
    pub ally: usize,
    pub at: f64,
    /// Ennemi et nom de son attaque ; 0 pour un effet sur la durée ou un coût en PV.
    pub by: u32,
    pub label: String,
}

/// Score d'une Fiction pure menée à son terme.
pub const FULL: f64 = 40_000.0;

impl Outcome {
    /// Part du combat accomplie : PV retirés, ou score d'une Fiction pure.
    pub fn done(&self) -> f64 {
        if self.score > 0.0 {
            return self.score / FULL;
        }
        (self.useful / self.total_hp.max(1.0)).min(1.0)
    }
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
    /// Score d'une Fiction pure ; 0 ailleurs.
    pub score: f64,
    /// Part des phases du boss vidées, chaque phase comptant autant.
    pub stages: f64,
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
    auras: Vec<Aura>,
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
    /// Tours supplémentaires en attente ; le booléen dit si le kit y permet l'ultime de l'unité.
    extras: Vec<(usize, bool)>,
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
    /// Dégâts infligés jusqu'ici, DGT réels exclus : la base des effets « x % des DGT totaux ».
    pure: f64,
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
    /// La chute d'une élite est en train d'emporter sa vague.
    swept: bool,
    /// Au-delà de ce temps, le combat est abandonné.
    stop: f64,
    /// Dernière compétence lancée par chaque personnage.
    last_skill: Vec<Option<Ready>>,
    /// Dégâts déjà infligés au début du dernier instant d'Aha.
    aha_from: f64,
    /// Nom du dégât sur la durée en train d'agir.
    ticking: u16,
    /// Tirages au sort ; 0 : tout compte pour sa moyenne.
    dice: u64,
    /// Graine et rang des tirages propres aux kits (`rand`).
    fortune: (u64, std::cell::Cell<u64>),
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
    /// Décisions du joueur, et leur avancement par personnage.
    plan: Option<&'a Plan>,
    steps: [Progress; 4],
}

/// Dégâts de rupture de base à chaque niveau, de 1 à 80 (`AvatarBreakDamage`).
#[rustfmt::skip]
const BREAK_LEVELS: [f64; 80] = [
    54.0, 58.0, 62.0, 67.53, 70.51, 73.52, 76.57, 79.64, 82.74, 85.87,
    91.49, 97.07, 102.59, 108.06, 113.47, 118.84, 124.15, 129.41, 134.62, 139.77,
    149.33, 158.8, 168.18, 177.46, 186.65, 195.75, 204.75, 213.66, 222.48, 231.2,
    246.43, 261.18, 275.47, 289.32, 302.73, 315.71, 328.29, 340.47, 352.26, 363.67,
    408.12, 451.79, 494.68, 536.82, 578.22, 618.92, 658.91, 698.23, 736.89, 774.9,
    871.06, 964.87, 1056.42, 1145.79, 1233.06, 1318.3, 1401.58, 1482.96, 1562.52, 1640.31,
    1752.32, 1861.9, 1969.12, 2074.07, 2176.8, 2277.39, 2375.91, 2472.42, 2566.97, 2659.64,
    2780.3, 2898.6, 3014.6, 3128.37, 3239.98, 3349.47, 3456.92, 3562.38, 3665.91, 3767.55,
];

/// Dégâts de rupture selon le niveau, rapportés au niveau 80.
fn level_ratio(level: f64) -> f64 {
    BREAK_LEVELS[(level as usize).clamp(1, 80) - 1] / BREAK_LEVELS[79]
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
                | Func::TeamHp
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
                | Func::Givers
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
    /// Abandonne le combat dès qu'il finira sûrement après `stop`.
    pub fn until(self, stop: f64) -> Self {
        Self { stop, ..self }
    }

    pub fn new(fight: &'a Fight, fighters: &'a [Fighter], names: &'a Names, style: Style, trace: bool) -> Self {
        let n_chars = fighters.len();
        let mut s = Sim {
            fight,
            names,
            units: Vec::new(),
            insts: Vec::new(),
            busy: std::cell::Cell::new([0; 3]),
            passives: (0..N_STATS).map(|_| Vec::new()).collect(),
            auras: Vec::new(),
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
            ticking: 0,
            dice: 0,
            fortune: (0, Default::default()),
            crits: None,
            parts: [1.0; 9],
            stack: Vec::new(),
            last_aim: None,
            plan: None,
            steps: [Progress::default(); 4],
            lap: Lap { from: 0.0, counted: 0.0, len: fight.first, rate: 1.0 },
            guard: 0.0,
            line: Vec::new(),
            den: fight.book.as_deref().map(|b: &Book| Den::new(b)),
            souls: Vec::new(),
            dealt: 0.0,
            pure: 0.0,
            slot: Slot::default(),
            swept: false,
            stop: f64::INFINITY,
            last_skill: vec![None; n_chars],
        };
        s.sub = (0..n_chars)
            .filter(|&i| i != s.carry && matches!(fighters[i].role, Role::Dps | Role::Sub))
            .max_by_key(|&i| (fighters[i].role == Role::Dps) as u8)
            .unwrap_or(s.carry);
        s.populate();
        s
    }

    /// Suit les décisions d'un joueur au lieu des seules règles de l'équipe.
    pub fn with_plan(mut self, plan: &'a Plan) -> Self {
        self.plan = Some(plan);
        self
    }

    /// Une réaction est abandonnée : à signaler, le combat n'est plus fidèle.
    fn too_deep(&mut self) {
        const WHAT: &str = "réactions en chaîne trop longues";
        if self.out.snags.iter().all(|s| s != WHAT) {
            self.out.snags.push(WHAT.into());
        }
    }

    /// Joue avec de vrais tirages : critiques, cibles et chances d'effet.
    pub fn with_dice(mut self, seed: u64) -> Self {
        self.dice = seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1;
        self.fortune.0 = self.dice;
        if let Some(d) = &mut self.den {
            d.seed(self.dice);
        }
        self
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
