//! Fait jouer les scripts des ennemis (voir [`super::super::book`]).
//!
//! Tout passe par des états posés sur les unités, qui réagissent à des moments
//! du combat. Chaque unité a une [`Soul`] : ses variables, ses états et, pour un
//! ennemi, où il en est de ses décisions. Les alliés en ont une aussi, car les
//! boss leur posent des états.
//!
//! Un ennemi sans script joue comme avant, avec les attaques de `rotations.json`.

use super::super::book::{
    flag, Ability, AddMod, Aim, Base, Beast, Block, Book, Choice, Flags, Hit, Insert, Kind, Life, Modifier, MonsterRef, On, Op,
    Place, Plan, Prop, Reach, Read, Scope, Selector, SkillReach, Slot, Spot, Stacking, Step, Sym, Test, Tok, Val, PUNCH,
};
use super::*;

mod aim;
mod conditions;
mod field;
mod flow;
mod guests;
mod inserts;
mod life;
mod moments;
mod states;
mod turns;
mod values;
mod vars;

/// Personne.
const NO: u8 = u8::MAX;

/// Quelques unités, dans l'ordre.
#[derive(Debug, Clone, Copy)]
pub(super) struct Group {
    n: u8,
    v: [u8; 24],
}

impl Group {
    pub(super) const EMPTY: Group = Group { n: 0, v: [NO; 24] };

    pub(super) fn one(u: usize) -> Self {
        let mut g = Self::EMPTY;
        g.push(u);
        g
    }

    pub(super) fn push(&mut self, u: usize) {
        if u < NO as usize && (self.n as usize) < self.v.len() && !self.has(u) {
            self.v[self.n as usize] = u as u8;
            self.n += 1;
        }
    }

    fn has(&self, u: usize) -> bool {
        self.v[..self.n as usize].iter().any(|&x| x as usize == u)
    }

    fn len(&self) -> usize {
        self.n as usize
    }

    fn get(&self, i: usize) -> usize {
        if i < self.len() {
            self.v[i] as usize
        } else {
            NONE
        }
    }

    pub(super) fn iter(&self) -> impl Iterator<Item = usize> + use<> {
        let s = *self;
        (0..s.len()).map(move |i| s.v[i] as usize)
    }

    fn keep(&self, mut f: impl FnMut(usize) -> bool) -> Self {
        let mut g = Self::EMPTY;
        for u in self.iter() {
            if f(u) {
                g.push(u);
            }
        }
        g
    }
}

impl FromIterator<usize> for Group {
    fn from_iter<T: IntoIterator<Item = usize>>(it: T) -> Self {
        let mut g = Self::EMPTY;
        for u in it {
            g.push(u);
        }
        g
    }
}

/// Ce qu'on sait du moment auquel un état réagit.
#[derive(Debug, Clone, Copy)]
pub(super) struct Ev {
    pub list: Group,
    pub param: usize,
    pub second: usize,
    /// État ajouté ou retiré.
    pub md: Sym,
    md_flags: Flags,
    md_uid: u32,
    md_on: usize,
    pub value: f64,
    /// Nature du signal envoyé par un script.
    signal: i64,
    pub text: Sym,
    pub el: u8,
    pub kind: Sym,
    pub dmg: f64,
    pub from: usize,
    pub to: usize,
}

impl Ev {
    pub(super) const NOTHING: Ev = Ev {
        list: Group::EMPTY,
        param: NONE,
        second: NONE,
        md: 0,
        md_flags: 0,
        md_uid: 0,
        md_on: NONE,
        value: 0.0,
        signal: 0,
        text: 0,
        el: 0,
        kind: 0,
        dmg: 0.0,
        from: NONE,
        to: NONE,
    };

    pub(super) fn of(u: usize) -> Ev {
        Ev { param: u, list: Group::one(u), ..Self::NOTHING }
    }
}

/// Contexte d'exécution d'une instruction.
#[derive(Clone, Copy)]
struct Cx<'a> {
    caster: usize,
    owner: usize,
    /// État en cours, 0 s'il n'y en a pas.
    uid: u32,
    /// Variables de la capacité d'origine.
    scope: usize,
    beast: Option<&'a Beast>,
    target: usize,
    targets: Group,
    ev: Ev,
}

/// État posé sur une unité.
#[derive(Clone)]
struct Mark<'a> {
    uid: u32,
    def: &'a Modifier,
    caster: usize,
    /// Cible de la capacité qui l'a posé.
    target: usize,
    beast: Option<&'a Beast>,
    scope: usize,
    /// État qui a posé celui-ci autour de lui.
    parent: u32,
    vars: Vec<(i32, f64)>,
    layer: f64,
    max: f64,
    /// Tours restants, négatif : permanent.
    life: f64,
    count: f64,
    /// Posé pendant le tour du porteur : ce tour ne compte pas.
    fresh: bool,
    shield: f64,
    dying: bool,
    /// Dernières valeurs des propriétés surveillées.
    sensed: Vec<f64>,
}

/// Ce qu'un état maintient tant qu'il est là.
#[derive(Clone)]
enum Hold<'a> {
    Prop(Prop, f64),
    Resist(Flags, f64),
    Weak(u8),
    Guard(u8),
    Hide,
    HideFrom(&'a Test, Cx<'a>),
    Lock(f64),
    BelowZero,
    /// Ultime, compétence, attaque normale interdits.
    No([bool; 3]),
    Command(&'a Test, &'a Test, Cx<'a>),
    LockStance,
}

#[derive(Clone)]
pub(super) struct Soul<'a> {
    /// Change quand un nouvel ennemi prend la place.
    born: u32,
    vars: Vec<(i32, f64)>,
    marks: Vec<Mark<'a>>,
    holds: Vec<(u32, usize, Hold<'a>)>,
    /// États posés par un effet de mode, que les scripts cherchent par leur nom.
    brands: Vec<Sym>,
    /// Moments écoutés par au moins un état.
    hears: u128,
    // Résumé des états, refait par `refresh`.
    pub flags: Flags,
    pub stats: [f64; N_STATS],
    pub res: [f64; 7],
    /// Dégâts subis restants après réductions.
    pub taken: f64,
    /// Dégâts infligés restants.
    pub dealt: f64,
    pub weak: u8,
    rally: f64,
    /// Dernier usage de chaque compétence, en temps écoulé.
    dates: Vec<(Sym, f64)>,
    pub guard: u8,
    pub hidden: bool,
    /// Allié que les ennemis ne visent jamais (Pollux, Démiurge).
    pub untouchable: bool,
    /// Tient debout avec des PV négatifs.
    pub below: bool,
    pub base_speed: Option<f64>,
    pub speed_is: Option<f64>,
    /// Part des PV max impossible à soigner.
    pub dirty: f64,
    /// Effets de contrôle encore ignorés, pour soi ou au nom de l'équipe.
    pub ward: f64,
    pub shared_ward: f64,
    lock: Option<f64>,
    /// Seuils posés de l'extérieur, jusqu'à ce qu'on les retire.
    locks: Vec<(Sym, f64)>,
    pub no: [bool; 3],
    /// Compétence imposée quand elle a la main (0 : à elle de choisir).
    next: Sym,
    // Ennemis.
    pub beast: Option<&'a Beast>,
    pub phase: u32,
    acts: u32,
    used: Vec<(Sym, u32)>,
    steps: Vec<usize>,
    seq: usize,
    picks: Vec<(Sym, &'a Selector)>,
    pub summoner: usize,
    /// Réserve de PV partagée.
    main: usize,
    tied: bool,
    /// Joue juste après cet ennemi.
    pub leader: usize,
    /// Hors de la formation : ni cible, ni compté.
    pub out: bool,
    /// Allié en retrait : il n'agit pas et ne peut pas être visé.
    pub away: bool,
    pub limbo: bool,
    pub dying: bool,
    pub bars: u32,
    /// Ses PV comptent dans le total du combat.
    pub counted: bool,
    pub held: bool,
    pub base_hp: f64,
    died: f64,
}

impl Soul<'_> {
    pub(super) fn new() -> Self {
        Soul {
            born: 0,
            vars: Vec::new(),
            marks: Vec::new(),
            holds: Vec::new(),
            brands: Vec::new(),
            hears: 0,
            flags: 0,
            stats: [0.0; N_STATS],
            res: [0.0; 7],
            taken: 1.0,
            dealt: 1.0,
            weak: 0,
            rally: 0.0,
            dates: Vec::new(),
            guard: 0,
            hidden: false,
            untouchable: false,
            below: false,
            base_speed: None,
            speed_is: None,
            dirty: 0.0,
            ward: 0.0,
            shared_ward: 0.0,
            lock: None,
            locks: Vec::new(),
            no: [false; 3],
            next: 0,
            beast: None,
            phase: 1,
            acts: 0,
            used: Vec::new(),
            steps: Vec::new(),
            seq: 0,
            picks: Vec::new(),
            summoner: NONE,
            main: NONE,
            tied: false,
            leader: NONE,
            out: false,
            limbo: false,
            dying: false,
            away: false,
            bars: 1,
            counted: true,
            held: false,
            base_hp: 0.0,
            died: -1.0,
        }
    }
}

/// Variables d'une capacité, gardées d'un lancement à l'autre.
struct Vars {
    unit: usize,
    born: u32,
    ability: Sym,
    vars: Vec<(i32, f64)>,
}

/// Action insérée en attente.
struct Queued<'a> {
    unit: usize,
    born: u32,
    what: &'a Insert,
    target: Group,
    cx: Cx<'a>,
    vars: Vec<(i32, f64)>,
    rank: (u8, u32),
}

/// Réglage du coup en cours par les états de l'attaquant et du défenseur.
#[derive(Debug, Clone, Copy)]
pub(super) struct Tune {
    pub add: [f64; N_STATS],
    pub scale: f64,
    pub fixed: Option<f64>,
    pub crit: Option<f64>,
    heal: f64,
}

impl Tune {
    pub(super) const NONE: Tune = Tune { add: [0.0; N_STATS], scale: 1.0, fixed: None, crit: None, heal: 0.0 };
}

/// Noms que le moteur reconnaît.
#[derive(Clone, Copy, Default)]
struct Known {
    callback: Sym,
    one_more: Sym,
    broken: Sym,
    /// États de faille que le moteur gère lui-même.
    native: [Sym; 4],
    break_ability: Sym,
    normal: Sym,
    skill: Sym,
    ultra: Sym,
    elation: Sym,
    servant: Sym,
    dot: Sym,
    truth: Sym,
    pursued: Sym,
    elation_hit: Sym,
}

pub(super) struct Den<'a> {
    pub book: &'a Book,
    known: Known,
    scopes: Vec<Vars>,
    inserts: Vec<Queued<'a>>,
    uid: u32,
    order: u32,
    last_summons: Group,
    unique: Vec<(Sym, usize)>,
    pub tune: Tune,
    /// Unité qui agit.
    pub actor: usize,
    pub inserted: bool,
    /// Une comicompétence est en cours.
    comic: bool,
    pub turn_start: bool,
    pub kind: Sym,
    skill: Sym,
    targets: Group,
    attack: Group,
    sp_change: f64,
    reaping: bool,
    fuel: u32,
    fate: u64,
    /// Dégâts d'une même attaque, regroupés par allié.
    volley: Vec<(usize, f64)>,
    energy: f64,
    /// L'intervenant qui agit a encore un choix à faire.
    again: bool,
    /// De combien le Panache vient de changer.
    change: f64,
    /// Ce que le lecteur a dû abandonner en route : vide si tout s'est bien passé.
    pub snags: Vec<String>,
    who_broke: usize,
    /// Au moins un état surveille une propriété.
    senses: bool,
    /// Un effet de contrôle vient d'être ignoré au nom de l'équipe.
    warded: bool,
    /// Auteur et nature du coup qui retire des PV en ce moment.
    pub striker: (usize, Sym),
}

const FUEL: u32 = 60_000;

impl<'a> Den<'a> {
    pub(super) fn new(book: &'a Book) -> Self {
        let f = |s: &str| book.find(s);
        let known = Known {
            callback: f("ParamModifier"),
            one_more: f("OneMore"),
            broken: f("StanceBreakState"),
            native: ["Local_ListenStanceBreak", "Local_ListenRedStance", "MonsterAllDamageReduce", "TriggerStanceCountDown_Monster"]
                .map(f),
            break_ability: f("Monster_Common_PassiveSkill_StanceBreak_Action"),
            normal: f("Normal"),
            skill: f("Skill"),
            ultra: f("Ultra"),
            elation: f("Elation"),
            servant: f("Servant"),
            dot: f("DOT"),
            truth: f("TrueDamage"),
            pursued: f("Pursued"),
            elation_hit: f("ElationDamage"),
        };
        Den {
            book,
            known,
            scopes: Vec::new(),
            inserts: Vec::new(),
            uid: 0,
            order: 0,
            last_summons: Group::EMPTY,
            unique: Vec::new(),
            tune: Tune::NONE,
            actor: NONE,
            inserted: false,
            comic: false,
            turn_start: false,
            kind: 0,
            skill: 0,
            targets: Group::EMPTY,
            attack: Group::EMPTY,
            sp_change: 0.0,
            reaping: false,
            fuel: FUEL,
            fate: 0x9E37_79B9_7F4A_7C15,
            volley: Vec::new(),
            energy: 0.0,
            again: false,
            change: 0.0,
            snags: Vec::new(),
            who_broke: NONE,
            senses: false,
            warded: false,
            striker: (NONE, 0),
        }
    }

    fn snag(&mut self, what: impl FnOnce() -> String) {
        if self.snags.len() < 20 {
            self.snags.push(what());
        }
    }

    pub(super) fn seed(&mut self, seed: u64) {
        self.fate = seed.wrapping_mul(0x2545_F491_4F6C_DD1D) | 1;
    }

    /// Nature d'une compétence de personnage, avec les mots du jeu.
    pub(super) fn kind_of(&self, tags: Mask) -> Sym {
        let k = &self.known;
        if tags & tag::ELA != 0 {
            k.elation
        } else if tags & tag::ULT != 0 {
            k.ultra
        } else if tags & tag::SKILL != 0 {
            k.skill
        } else if tags & tag::MEMO != 0 {
            k.servant
        } else {
            k.normal
        }
    }

    /// Nature d'un coup.
    pub(super) fn hit_of(&self, tags: Mask, scale: Scale) -> Sym {
        let k = &self.known;
        if scale == Scale::True {
            k.truth
        } else if scale == Scale::Ela {
            k.elation_hit
        } else if tags & tag::DOT != 0 {
            k.dot
        } else if tags & tag::FUA != 0 {
            k.pursued
        } else {
            k.normal
        }
    }
}

fn read(vars: &[(i32, f64)], key: i32) -> Option<f64> {
    vars.iter().find(|v| v.0 == key).map(|v| v.1)
}

fn write(vars: &mut Vec<(i32, f64)>, key: i32, x: f64) {
    match vars.iter_mut().find(|v| v.0 == key) {
        Some(v) => v.1 = x,
        None => vars.push((key, x)),
    }
}

impl<'a> Sim<'a> {
    pub(super) fn scripted(&self) -> bool {
        self.den.is_some()
    }

    fn den(&mut self) -> &mut Den<'a> {
        self.den.as_mut().unwrap()
    }

    fn book(&self) -> &'a Book {
        self.den.as_ref().unwrap().book
    }

    /// Hasard des ennemis, à part pour que deux builds d'une même équipe
    /// affrontent le même déroulé.
    fn fate(&mut self) -> f64 {
        let f = &mut self.den.as_mut().unwrap().fate;
        *f ^= *f << 13;
        *f ^= *f >> 7;
        *f ^= *f << 17;
        (*f >> 11) as f64 / (1u64 << 53) as f64
    }

    fn level(&self) -> usize {
        self.foe0 + FIELD
    }

    fn light(&self) -> usize {
        self.foe0 + FIELD + 1
    }

    fn dark(&self) -> usize {
        self.foe0 + FIELD + 2
    }

    /// Niveau, équipes : ils portent des états sans être sur le terrain.
    fn is_abstract(&self, u: usize) -> bool {
        u >= self.foe0 + FIELD
    }

    /// Intervenants : comptes à rebours, choix du joueur, jauges du combat.
    fn guests(&self) -> std::ops::Range<usize> {
        self.dark() + 1..self.units.len()
    }

    fn is_guest(&self, u: usize) -> bool {
        u != NONE && u > self.dark()
    }

    fn there(&self, u: usize) -> bool {
        u != NONE && (self.units[u].active || (self.is_abstract(u) && !self.is_guest(u)))
    }

    /// Placé sur l'ordre d'action : une unité du terrain ou un compte à rebours.
    fn on_track(&self, u: usize) -> bool {
        self.there(u) && (!self.is_abstract(u) || self.is_guest(u))
    }

    fn is_dark(&self, u: usize) -> bool {
        u != NONE && (self.units[u].foe || u == self.dark() || (self.is_guest(u) && self.souls[u].beast.is_some_and(|b| b.dark)))
    }

    fn members(&self, dark: bool) -> Group {
        if dark {
            self.line.iter().copied().filter(|&f| self.units[f].active && !self.souls[f].out && !self.souls[f].hidden).collect()
        } else {
            let mut g = Group::EMPTY;
            for i in 0..self.n_chars {
                if self.units[i].active && !self.souls[i].hidden && !self.souls[i].out && !self.souls[i].away {
                    g.push(i);
                }
                for m in self.n_chars..self.foe0 {
                    let u = &self.units[m];
                    if u.active && !u.timer && u.owner == i && u.entity > 0 && !self.souls[m].hidden && !self.souls[m].away {
                        g.push(m);
                    }
                }
            }
            g
        }
    }

    fn servant(&self, i: usize) -> Option<usize> {
        (self.n_chars..self.foe0).find(|&m| {
            let u = &self.units[m];
            u.active && !u.timer && u.owner == i && u.entity > 0
        })
    }
}

/// Même contexte, avec cette unité en paramètre.
fn with<'a>(c: &Cx<'a>, u: usize) -> Cx<'a> {
    let mut c = *c;
    (c.ev.param, c.ev.list) = (u, Group::one(u));
    c
}
