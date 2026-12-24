//! Fait jouer les scripts des ennemis (voir [`super::super::book`]).
//!
//! Tout passe par des états posés sur les unités, qui réagissent à des moments
//! du combat. Chaque unité a une [`Soul`] : ses variables, ses états et, pour un
//! ennemi, où il en est de ses décisions. Les alliés en ont une aussi, car les
//! boss leur posent des états.
//!
//! Un ennemi sans script joue comme avant, avec les attaques de `rotations.json`.

use super::super::book::{PUNCH, 
    flag, Ability, AddMod, Aim, Base, Beast, Block, Book, Choice, Flags, Hit, Insert, Kind, Life, Modifier, MonsterRef, On, Op,
    Place, Plan, Prop, Reach, Read, Scope, Selector, SkillReach, Slot, Spot, Stacking, Step, Sym, Test, Tok, Val,
};
use super::*;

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

    // -----------------------------------------------------------------------
    // Variables et formules
    // -----------------------------------------------------------------------

    fn mark_at(&self, u: usize, uid: u32) -> Option<&Mark<'a>> {
        if uid == 0 || u == NONE {
            return None;
        }
        self.souls[u].marks.iter().find(|m| m.uid == uid)
    }

    fn var(&self, key: i32, c: &Cx<'a>) -> f64 {
        if let Some(x) = self.mark_at(c.owner, c.uid).and_then(|m| read(&m.vars, key)) {
            return x;
        }
        if c.scope != NONE {
            if let Some(x) = read(&self.den.as_ref().unwrap().scopes[c.scope].vars, key) {
                return x;
            }
        }
        let (a, b) = if c.uid != 0 { (c.owner, c.caster) } else { (c.caster, c.owner) };
        for u in [a, b, self.level()] {
            if u != NONE {
                if let Some(x) = read(&self.souls[u].vars, key) {
                    return x;
                }
            }
        }
        0.0
    }

    fn get(&self, who: usize, key: i32, scope: Scope, c: &Cx<'a>) -> f64 {
        let unit = |u: usize| if u == NONE { 0.0 } else { read(&self.souls[u].vars, key).unwrap_or(0.0) };
        match scope {
            Scope::Unit => unit(who),
            Scope::Caster => unit(c.caster),
            Scope::Owner => unit(c.owner),
            Scope::Mod => self.var(key, c),
            Scope::Auto if who == c.owner || who == c.caster => self.var(key, c),
            Scope::Auto => unit(who),
        }
    }

    fn put(&mut self, who: usize, key: i32, scope: Scope, x: f64, c: &Cx<'a>) {
        let who = match scope {
            Scope::Caster => c.caster,
            Scope::Owner => c.owner,
            _ => who,
        };
        if who == NONE {
            return;
        }
        let local = scope == Scope::Mod || (scope == Scope::Auto && (who == c.owner || who == c.caster));
        if local {
            if c.uid != 0 {
                if let Some(m) = self.souls[c.owner].marks.iter_mut().find(|m| m.uid == c.uid) {
                    if scope == Scope::Mod || read(&m.vars, key).is_some() {
                        let old = read(&m.vars, key).unwrap_or(0.0);
                        write(&mut m.vars, key, x);
                        let (def, uid) = (m.def, m.uid);
                        self.watch(def, c.owner, uid, key, false, old, x);
                        return;
                    }
                }
            }
            if c.scope != NONE {
                let v = &mut self.den().scopes[c.scope].vars;
                if read(v, key).is_some() {
                    write(v, key, x);
                    return;
                }
            }
            // Une variable que personne n'a déclarée appartient à l'altération qui l'écrit :
            // elle disparaît avec elle, et se lit chez elle depuis une compétence.
            if c.uid != 0 && who == c.owner && read(&self.souls[who].vars, key).is_none() {
                if let Some(m) = self.souls[who].marks.iter_mut().find(|m| m.uid == c.uid) {
                    write(&mut m.vars, key, x);
                    let def = m.def;
                    self.watch(def, who, c.uid, key, false, 0.0, x);
                    return;
                }
            }
        }
        let old = read(&self.souls[who].vars, key).unwrap_or(0.0);
        write(&mut self.souls[who].vars, key, x);
        if (x - old).abs() > 1e-9 {
            let l: Vec<_> = self.souls[who].marks.iter().filter(|m| !m.def.watch.is_empty()).map(|m| (m.def, m.uid)).collect();
            for (def, uid) in l {
                self.watch(def, who, uid, key, true, old, x);
            }
        }
    }

    /// Réactions au changement d'une variable.
    #[allow(clippy::too_many_arguments)]
    fn watch(&mut self, def: &'a Modifier, u: usize, uid: u32, key: i32, unit: bool, old: f64, new: f64) {
        for w in def.watch.iter().filter(|w| w.key == key && (w.unit || !unit || w.unit == unit)) {
            let Some(c) = self.cx_of(u, uid, Ev::of(u)) else { return };
            self.range(w, old, new, &c);
        }
    }

    /// Réactions au changement d'une propriété, relevées entre deux actions.
    pub(super) fn sense(&mut self) {
        if self.den.is_none() || !self.den().senses {
            return;
        }
        for u in 0..self.units.len() {
            let l: Vec<_> = self.souls[u].marks.iter().filter(|m| !m.def.sense.is_empty()).map(|m| (m.def, m.uid)).collect();
            for (def, uid) in l {
                let now: Vec<f64> = def.sense.iter().map(|(p, _)| self.prop(u, *p)).collect();
                let Some(m) = self.souls[u].marks.iter_mut().find(|m| m.uid == uid) else { continue };
                let old = std::mem::replace(&mut m.sensed, now.clone());
                for (i, (_, w)) in def.sense.iter().enumerate() {
                    let Some(&was) = old.get(i) else { break };
                    if (was - now[i]).abs() < 1e-9 {
                        continue;
                    }
                    let Some(c) = self.cx_of(u, uid, Ev::of(u)) else { break };
                    self.range(w, was, now[i], &c);
                }
            }
        }
    }

    fn range(&mut self, w: &'a super::super::book::Watch, old: f64, new: f64, c: &Cx<'a>) {
        let (lo, hi) = (self.val(&w.min, c), self.val(&w.max, c));
        let within = |x: f64| x >= lo - 1e-6 && x <= hi + 1e-6;
        match (within(old), within(new)) {
            (false, true) => {
                self.go(&w.enter, c);
                self.go(&w.change, c);
            }
            (true, true) => self.go(&w.change, c),
            (true, false) => self.go(&w.exit, c),
            _ => {}
        }
    }

    /// L'ordre d'action vient d'avancer.
    pub(super) fn clock(&mut self) {
        if self.den.is_some() {
            self.tell(On::ListenGlobalActionDelayChanged, Ev::NOTHING);
        }
    }

    /// Le Panache vient de passer de `old` à `new`.
    pub(super) fn punched(&mut self, old: f64, new: f64) {
        if self.den.is_none() || old == new {
            return;
        }
        for u in 0..self.units.len() {
            let l: Vec<_> = self.souls[u].marks.iter().filter(|m| m.def.watch.iter().any(|w| w.key == PUNCH)).map(|m| (m.def, m.uid)).collect();
            for (def, uid) in l {
                self.den().change = new - old;
                self.watch(def, u, uid, PUNCH, true, old, new);
            }
        }
    }

    fn val(&self, v: &Val, c: &Cx<'a>) -> f64 {
        match v {
            Val::K(k) => *k,
            Val::X(l) => {
                let mut s = [0.0f64; 16];
                let mut n = 0;
                for t in l.iter() {
                    match *t {
                        Tok::K(k) => {
                            s[n] = k;
                            n += 1;
                        }
                        Tok::V(k) => {
                            s[n] = self.var(k, c);
                            n += 1;
                        }
                        Tok::Neg if n >= 1 => s[n - 1] = -s[n - 1],
                        Tok::Floor if n >= 1 => s[n - 1] = s[n - 1].floor(),
                        Tok::Ceil if n >= 1 => s[n - 1] = s[n - 1].ceil(),
                        Tok::Round if n >= 1 => s[n - 1] = s[n - 1].round(),
                        Tok::Trunc if n >= 1 => s[n - 1] = s[n - 1].trunc(),
                        Tok::Abs if n >= 1 => s[n - 1] = s[n - 1].abs(),
                        Tok::Clamp if n >= 3 => {
                            n -= 2;
                            s[n - 1] = s[n - 1].max(s[n]).min(s[n + 1]);
                        }
                        _ if n >= 2 => {
                            let (a, b) = (s[n - 2], s[n - 1]);
                            n -= 1;
                            s[n - 1] = match *t {
                                Tok::Add => a + b,
                                Tok::Sub => a - b,
                                Tok::Mul => a * b,
                                Tok::Div if b != 0.0 => a / b,
                                Tok::Mod if b != 0.0 => a % b,
                                Tok::Max => a.max(b),
                                Tok::Min => a.min(b),
                                Tok::Pow => a.powf(b),
                                _ => 0.0,
                            };
                        }
                        _ => {}
                    }
                    if n >= 16 {
                        break;
                    }
                }
                s[0]
            }
        }
    }

    // -----------------------------------------------------------------------
    // Cibles
    // -----------------------------------------------------------------------

    fn aim(&mut self, a: &'a Aim, c: &Cx<'a>) -> Group {
        match a {
            Aim::Caster => Group::one(c.caster),
            Aim::Here => Group::one(if c.uid != 0 { c.owner } else { c.caster }),
            Aim::Owner => Group::one(c.owner),
            Aim::Param => Group::one(c.ev.param),
            Aim::ParamList => c.ev.list,
            Aim::ParamAt(0) => Group::one(c.ev.param),
            Aim::ParamAt(_) => Group::one(c.ev.second),
            Aim::AbilityTarget => Group::one(c.target),
            Aim::SkillTargets => {
                if c.targets.len() > 0 {
                    c.targets
                } else {
                    self.den().targets
                }
            }
            Aim::SubTargets => {
                let t = c.target;
                c.targets.keep(|u| u != t)
            }
            Aim::AttackTargets => self.den().attack,
            Aim::Attacker => Group::one(c.ev.from),
            Aim::Defender => Group::one(c.ev.to),
            Aim::Light => Group::one(self.light()),
            Aim::Dark => Group::one(self.dark()),
            Aim::Level => Group::one(self.level()),
            Aim::TurnOwner => Group::one(self.current),
            Aim::TurnActor => {
                let a = self.den().actor;
                Group::one(if a == NONE { self.current } else { a })
            }
            Aim::LastSummons => self.den().last_summons,
            Aim::Unselectable => (0..self.foe0 + FIELD)
                .filter(|&u| self.units[u].active && !self.units[u].timer && (self.souls[u].out || self.souls[u].hidden || self.souls[u].away))
                .collect(),
            Aim::Events => self.guests().filter(|&u| self.units[u].active).collect(),
            Aim::Taunt => {
                let g = self.members(!self.is_dark(c.caster));
                Group::one(self.lure(g, c.caster))
            }
            Aim::Unique(n) => {
                let u = self.den().unique.iter().rev().find(|x| x.0 == *n).map_or(NONE, |x| x.1);
                if u != NONE && self.there(u) {
                    Group::one(u)
                } else {
                    Group::EMPTY
                }
            }
            Aim::MainMonster => {
                let g = self.members(true);
                Group::one(g.iter().max_by_key(|&f| (self.rank(f), std::cmp::Reverse(f))).unwrap_or(NONE))
            }
            Aim::None | Aim::Unknown(_) => Group::EMPTY,
            Aim::Concat(l) => {
                let mut g = Group::EMPTY;
                for a in l.iter() {
                    for u in self.aim(a, c).iter() {
                        g.push(u);
                    }
                }
                g
            }
            Aim::Minus(a, b) => {
                let (a, b) = (self.aim(a, c), self.aim(b, c));
                a.keep(|u| !b.has(u))
            }
            Aim::Named(n) => match self.book().alias(*n) {
                Some(a) => self.aim(a, c),
                None => Group::EMPTY,
            },
            Aim::Seq(l) => {
                let mut g = Group::EMPTY;
                for s in l.iter() {
                    g = self.step(s, g, c);
                }
                g
            }
        }
    }

    fn rank(&self, u: usize) -> u8 {
        self.souls[u].beast.map_or(0, |b| b.rank)
    }

    fn place(&self, u: usize) -> usize {
        let g = self.members(self.is_dark(u));
        let p = g.iter().position(|x| x == u);
        p.unwrap_or(NO as usize)
    }

    fn step(&mut self, s: &'a Step, g: Group, c: &Cx<'a>) -> Group {
        match s {
            Step::From(a) => self.aim(a, c),
            Step::Members => {
                let mut out = Group::EMPTY;
                let mut done = [false; 2];
                for u in g.iter() {
                    let d = self.is_dark(u);
                    if !std::mem::replace(&mut done[d as usize], true) {
                        for x in self.members(d).iter() {
                            out.push(x);
                        }
                    }
                }
                out
            }
            Step::EnemyTeam => g.iter().map(|u| if self.is_dark(u) { self.light() } else { self.dark() }).collect(),
            Step::Team => g.iter().map(|u| if self.is_dark(u) { self.dark() } else { self.light() }).collect(),
            Step::Minions => self
                .line
                .iter()
                .copied()
                .filter(|&f| self.units[f].active && self.souls[f].summoner != NONE && g.has(self.souls[f].summoner))
                .collect(),
            Step::Summoner => g
                .iter()
                .map(|u| {
                    let x = &self.units[u];
                    if x.foe {
                        self.souls[u].summoner
                    } else if x.entity > 0 {
                        x.owner
                    } else {
                        NONE
                    }
                })
                .collect(),
            Step::Servants => g.iter().filter_map(|u| self.servant(u)).collect(),
            Step::WithServants => {
                let mut out = Group::EMPTY;
                for u in g.iter() {
                    out.push(u);
                    if u < self.n_chars {
                        out.push(self.servant(u).unwrap_or(NONE));
                    }
                }
                out
            }
            Step::NoServant => g.keep(|u| self.units[u].foe || self.units[u].entity == 0),
            Step::NoUnselectable => g.keep(|u| !self.souls[u].hidden && !self.souls[u].out && !self.souls[u].away),
            Step::WithUnselectable => g,
            Step::AliveOrLimbo => g.keep(|u| self.there(u)),
            Step::AliveOnly => g.keep(|u| self.there(u) && !self.souls[u].limbo),
            Step::Neighbours(side) => {
                let mut out = Group::EMPTY;
                for u in g.iter() {
                    let m = self.members(self.is_dark(u));
                    if let Some(p) = m.iter().position(|x| x == u) {
                        if *side <= 0 && p > 0 {
                            out.push(m.get(p - 1));
                        }
                        if *side >= 0 {
                            out.push(m.get(p + 1));
                        }
                    }
                }
                out
            }
            Step::Filter(t) => {
                let mut out = Group::EMPTY;
                for u in g.iter() {
                    if self.test(t, &with(c, u)) {
                        out.push(u);
                    }
                }
                out
            }
            Step::Index(v) => {
                let i = self.val(v, c);
                if i < 0.0 {
                    Group::EMPTY
                } else {
                    Group::one(g.get(i.round() as usize))
                }
            }
            Step::First => Group::one(g.get(0)),
            Step::Last => Group::one(g.get(g.len().wrapping_sub(1))),
            Step::Take(v) => {
                let n = self.val(v, c).max(0.0) as usize;
                g.iter().take(n).collect()
            }
            Step::SortLine(desc) => self.sorted(g, *desc, |s, u| s.place(u) as f64),
            Step::SortRank(desc) => self.sorted(g, *desc, |s, u| s.rank(u) as f64),
            Step::SortStat(p, desc) => self.sorted(g, *desc, |s, u| s.prop(u, *p)),
            Step::Shuffle => self.shuffled(g),
            Step::Aggro => Group::one(self.lure(g, c.caster)),
            Step::Actual => g.iter().map(|u| if self.units[u].foe { u } else { self.units[u].owner }).collect(),
            Step::SkillTargets => self.den().targets,
            Step::AttackTargets => self.den().attack,
            Step::Attacker => Group::one(c.ev.from),
        }
    }

    fn sorted(&self, g: Group, desc: bool, by: impl Fn(&Self, usize) -> f64) -> Group {
        let mut l: Vec<(f64, usize)> = g.iter().map(|u| (by(self, u), u)).collect();
        l.sort_by(|a, b| if desc { b.0.total_cmp(&a.0) } else { a.0.total_cmp(&b.0) });
        l.into_iter().map(|x| x.1).collect()
    }

    fn shuffled(&mut self, g: Group) -> Group {
        let mut l: Vec<usize> = g.iter().collect();
        for i in (1..l.len()).rev() {
            let j = (self.fate() * (i + 1) as f64) as usize;
            l.swap(i, j.min(i));
        }
        l.into_iter().collect()
    }

    /// Cible au hasard, selon l'attention qu'attire chacun ; une provocation l'emporte, puis un ordre d'attaque.
    fn lure(&mut self, g: Group, by: usize) -> usize {
        if g.len() == 0 {
            return NONE;
        }
        let mut g = g;
        if by != NONE {
            let t = self.souls[by].marks.iter().find(|m| m.def.flags & flag::TAUNT != 0).map(|m| m.caster);
            if let Some(t) = t.filter(|&t| g.has(t)) {
                return t;
            }
            let orders: Vec<_> = self
                .souls
                .iter()
                .flat_map(|s| s.holds.iter())
                .filter_map(|h| if let Hold::Command(a, t, c) = &h.2 { Some((*a, *t, *c)) } else { None })
                .collect();
            for (who, on, c) in orders {
                if self.test(who, &with(&c, by)) {
                    let marked: Group = g.iter().filter(|&u| self.test(on, &with(&c, u))).collect();
                    if marked.len() > 0 {
                        g = marked;
                    }
                }
            }
        }
        let w: Vec<f64> = g
            .iter()
            .map(|i| {
                let base = if i < self.n_chars { self.fighters[i].taunt } else { 100.0 };
                base * (1.0 + self.stat(i, Stat::Aggro, &self.ctx(0, i))).max(0.05)
            })
            .collect();
        let mut x = self.fate() * w.iter().sum::<f64>();
        for (k, w) in w.iter().enumerate() {
            x -= w;
            if x < 0.0 {
                return g.get(k);
            }
        }
        g.get(g.len() - 1)
    }

    // -----------------------------------------------------------------------
    // Conditions
    // -----------------------------------------------------------------------

    fn prop(&self, u: usize, p: Prop) -> f64 {
        if u == NONE || self.is_abstract(u) {
            return 0.0;
        }
        let c = self.ctx(0, u);
        let x = &self.units[u];
        match p {
            Prop::Stat(s) => self.stat(u, s, &c),
            Prop::MaxHp => self.top(u),
            Prop::Hp => x.hp.max(0.0),
            Prop::Attack => self.total(u, Scale::Atk, &c),
            Prop::BaseAttack => x.st.base_atk,
            Prop::Defence => {
                if x.foe {
                    (x.level + 20.0) * 10.0
                } else {
                    self.total(u, Scale::Def, &c)
                }
            }
            Prop::Speed | Prop::SpeedIs => self.speed(u),
            Prop::BaseSpeed => x.st.base_spd,
            Prop::Stance => x.tough / 3.0,
            Prop::MaxStance => x.max_tough / 3.0,
            Prop::Delay => x.rem / self.speed(u),
            Prop::Energy => x.energy,
            Prop::MaxEnergy => self.caps.get(u).map_or(0.0, |c| c.0),
            Prop::Dirty => self.souls[u].dirty,
            Prop::Reduce => 1.0 - self.souls[u].taken,
            Prop::Fatigue => 1.0 - self.souls[u].dealt,
            Prop::Debt => (-self.units[u].hp).max(0.0),
            Prop::Res(e) => x.res[e as usize] + self.souls[u].res[e as usize],
            Prop::Gauge | Prop::MaxGauge => match self.caps.get(u) {
                Some((cap, _, true)) => if p == Prop::Gauge { x.energy } else { *cap },
                _ => 0.0,
            },
            Prop::Rally => self.souls[u].rally,
            Prop::CritIs | Prop::Other(_) => 0.0,
        }
    }

    /// PV max.
    pub(super) fn top(&self, u: usize) -> f64 {
        if self.units[u].foe {
            self.units[u].st.base_hp
        } else {
            self.max_hp(u)
        }
    }

    fn has_mark(&self, u: usize, name: Sym, by: Option<Group>) -> bool {
        if name == self.den.as_ref().unwrap().known.broken {
            return self.units[u].broken;
        }
        self.souls[u].marks.iter().any(|m| m.def.name == name && !m.dying && by.is_none_or(|g| g.has(m.caster)))
    }

    pub(super) fn flags(&self, u: usize) -> Flags {
        self.souls[u].flags | if self.units[u].broken { flag::BREAK } else { 0 }
    }

    fn slot_of(&self, m: &Mark<'a>, s: Slot) -> f64 {
        match s {
            Slot::Layer => m.layer,
            Slot::Life => m.life,
            Slot::MaxLayer => m.max,
            Slot::Count => m.count,
            Slot::Shield => m.shield,
        }
    }

    fn find_mark(&self, u: usize, name: Option<Sym>, c: &Cx<'a>) -> Option<&Mark<'a>> {
        match name {
            None => self.mark_at(c.owner, c.uid),
            Some(n) if n == self.den.as_ref().unwrap().known.callback => self.mark_at(c.ev.md_on, c.ev.md_uid),
            Some(n) => self.souls[u].marks.iter().find(|m| m.def.name == n && !m.dying),
        }
    }

    fn test(&mut self, t: &'a Test, c: &Cx<'a>) -> bool {
        let first = |me: &mut Self, a: &'a Aim| me.aim(a, c).get(0);
        match t {
            Test::Const(b) => *b,
            Test::All(l) => l.iter().all(|t| self.test(t, c)),
            Test::Any(l) => l.iter().any(|t| self.test(t, c)),
            Test::Not(t) => !self.test(t, c),
            // Une règle inconnue ne bloque pas l'ennemi.
            Test::Unknown(_) => true,
            Test::Has { who, name, by } => {
                let by = by.as_ref().map(|b| self.aim(b, c));
                let g = self.aim(who, c);
                let known = self.den().known;
                if *name == known.callback {
                    return g.iter().any(|u| self.mark_at(u, c.ev.md_uid).is_some());
                }
                g.iter().any(|u| self.has_mark(u, *name, by))
            }
            Test::Flag { who, flags, all } => {
                let g = self.aim(who, c);
                g.iter().any(|u| {
                    let f = self.flags(u);
                    if *all {
                        f & flags == *flags
                    } else {
                        f & flags != 0
                    }
                })
            }
            Test::Var { who, key, scope, cmp, value } => {
                let u = first(self, who);
                cmp.test(self.get(u, *key, *scope, c), self.val(value, c))
            }
            Test::Custom { who, key } => {
                let u = first(self, who);
                u != NONE && read(&self.souls[u].vars, *key).unwrap_or(0.0) != 0.0
            }
            Test::Phase { who, cmp, value } => {
                let u = first(self, who);
                u != NONE && cmp.test(self.souls[u].phase as f64, self.val(value, c))
            }
            Test::Rank { who, cmp, value } => {
                let u = first(self, who);
                u != NONE && self.units[u].foe && cmp.test(self.rank(u) as f64, self.val(value, c))
            }
            Test::Template(who, id) => {
                let u = first(self, who);
                u != NONE && self.souls[u].beast.is_some_and(|b| b.template == *id)
            }
            Test::Monster(who, id) => {
                let u = first(self, who);
                u != NONE && self.units[u].foe && self.units[u].foe_id == *id
            }
            Test::IsEvent(w) => self.aim(w, c).iter().any(|u| self.is_guest(u)),
            Test::Group(who, id) => {
                let u = first(self, who);
                u != NONE && self.souls[u].beast.is_some_and(|b| b.group == *id || b.template / 10 == *id)
            }
            Test::Character(who, id) => {
                let u = first(self, who);
                u < self.n_chars && self.fighters[u].id == *id
            }
            Test::HpRatio { who, cmp, value } => {
                let u = first(self, who);
                u != NONE && !self.is_abstract(u) && {
                    let r = self.units[u].hp.max(0.0) / self.top(u).max(1.0);
                    cmp.test(r, self.val(value, c))
                }
            }
            Test::Hp { who, cmp, value } => {
                let u = first(self, who);
                u != NONE && cmp.test(self.units[u].hp.max(0.0), self.val(value, c))
            }
            Test::Prop { who, prop, cmp, value } => {
                let u = first(self, who);
                u != NONE && cmp.test(self.prop(u, *prop), self.val(value, c))
            }
            Test::Wounded => c.ev.kind != 0,
            Test::Extreme { who, among, prop, max } => {
                let u = first(self, who);
                if u == NONE {
                    return false;
                }
                let mine = self.prop(u, *prop);
                let g = self.aim(among, c);
                let best = g.iter().all(|o| {
                    let v = self.prop(o, *prop);
                    !self.there(o) || if *max { v <= mine } else { v >= mine }
                });
                best
            }
            Test::Count { who, alive, filter, cmp, value } => {
                let g = self.aim(who, c);
                let mut n = 0;
                for u in g.iter() {
                    if (*alive && (!self.there(u) || self.souls[u].limbo))
                        || !self.there(u)
                        || filter.as_deref().is_some_and(|t| !self.test(t, &with(c, u)))
                    {
                        continue;
                    }
                    n += 1;
                }
                cmp.test(n as f64, self.val(value, c))
            }
            Test::Valid(who) => {
                let g = self.aim(who, c);
                g.iter().any(|u| self.there(u))
            }
            Test::Team(who, light) => {
                let u = first(self, who);
                u != NONE && u != self.level() && self.is_dark(u) != *light
            }
            Test::Life(who, l) => {
                let u = first(self, who);
                u != NONE && {
                    let (up, limbo) = (self.there(u), self.souls[u].limbo);
                    match l {
                        Life::Alive => up && !limbo,
                        Life::Limbo => up && limbo,
                        Life::AliveOrLimbo => up,
                        Life::Deathrattle => !up,
                        Life::Any => true,
                    }
                }
            }
            Test::Same(a, b) => {
                let (a, b) = (first(self, a), first(self, b));
                a == b && a != NONE
            }
            Test::Meets(a, b) => {
                let (a, b) = (self.aim(a, c), self.aim(b, c));
                a.iter().any(|u| b.has(u))
            }
            Test::AnyOf(who, t) => {
                let g = self.aim(who, c);
                g.iter().any(|u| self.test(t, &with(c, u)))
            }
            Test::ModIs(n) => c.ev.md == *n,
            Test::ModFlag(f) => c.ev.md_flags & f != 0,
            Test::ModVar { key, cmp, value } => {
                let x = self.mark_at(c.ev.md_on, c.ev.md_uid).and_then(|m| read(&m.vars, *key)).unwrap_or(0.0);
                cmp.test(x, self.val(value, c))
            }
            Test::ModLayer { cmp, value } => {
                let x = self.mark_at(c.ev.md_on, c.ev.md_uid).map_or(0.0, |m| m.layer);
                cmp.test(x, self.val(value, c))
            }
            Test::ModValue { who, name, slot, cmp, value } => {
                let u = first(self, who);
                let x = if u == NONE { 0.0 } else { self.find_mark(u, *name, c).map_or(0.0, |m| self.slot_of(m, *slot)) };
                cmp.test(x, self.val(value, c))
            }
            Test::Wave { cmp, value } => cmp.test(self.wave as f64 + 1.0, self.val(value, c)),
            Test::Stage(_) => false,
            Test::Chance(v) => {
                let p = self.val(v, c);
                self.fate() < p
            }
            Test::Place { who, light, at } => {
                let u = first(self, who);
                let g = self.members(!*light);
                match (g.iter().position(|x| x == u), at) {
                    (None, _) => false,
                    (Some(p), Place::Left) => p == 0,
                    (Some(p), Place::Right | Place::Max) => p + 1 == g.len(),
                    (Some(p), Place::Pos(k)) => p + 1 == *k,
                }
            }
            Test::SkillKind(k) => self.den().kind == *k,
            Test::SkillName(k) => self.den().skill == *k,
            Test::Param { cmp, value } => cmp.test(c.ev.value, self.val(value, c)),
            Test::ParamText(s) => c.ev.text == *s,
            Test::Summoned { by, who } => {
                let by = self.aim(by, c);
                let g = self.aim(who, c);
                g.iter().any(|u| {
                    let s = if self.units[u].foe { self.souls[u].summoner } else { self.units[u].owner };
                    s != NONE && s != u && by.has(s)
                })
            }
            Test::TurnOwner(who) => {
                let u = first(self, who);
                u != NONE && u == self.current
            }
            Test::TurnActor(who) => {
                let u = first(self, who);
                let a = self.den().actor;
                u != NONE && u == if a == NONE { self.current } else { a }
            }
            Test::Inserted => self.den().inserted,
            Test::Comic => self.den().comic,
            Test::TurnStart => self.den().turn_start,
            Test::Kind(who, k) => {
                let u = first(self, who);
                u != NONE && !self.is_abstract(u) && {
                    let x = &self.units[u];
                    match k {
                        Kind::Avatar => !x.foe && x.entity == 0,
                        Kind::Servant => !x.foe && x.entity > 0,
                        Kind::Monster => x.foe,
                        Kind::BattleEvent => false,
                    }
                }
            }
            Test::Element(who, e) => {
                let u = first(self, who);
                u != NONE && !self.units[u].foe && self.units[u].el == *e
            }
            Test::HitElement(m) => m & (1 << c.ev.el) != 0,
            Test::HitKind(l) => l.contains(&c.ev.kind),
            Test::Bars { who, cmp, value } => {
                let u = first(self, who);
                u != NONE && cmp.test(self.souls[u].bars as f64 - 1.0, self.val(value, c))
            }
            Test::Hidden(who) => {
                let u = first(self, who);
                u != NONE && self.souls[u].hidden
            }
            Test::Rested { skill, every } => {
                let s = &self.souls[c.caster];
                s.dates.iter().find(|x| x.0 == *skill).is_none_or(|x| self.time - x.1 >= *every - 1e-6)
            }
            Test::Able(who) => {
                let u = first(self, who);
                u != NONE && self.there(u) && !self.souls[u].limbo && !self.units[u].broken && !self.dazed(u)
            }
            Test::Mate(who) => {
                let u = first(self, who);
                u != NONE && u != c.caster && self.is_dark(u) == self.is_dark(c.caster)
            }
            Test::Signal(k) => c.ev.signal == *k,
            Test::Usable { skill, first, every } => {
                let s = &self.souls[c.caster];
                match s.used.iter().find(|x| x.0 == *skill) {
                    Some(x) => (s.acts - x.1) as f64 >= *every,
                    None => s.acts as f64 >= *first,
                }
            }
        }
    }

    // -----------------------------------------------------------------------
    // Moments
    // -----------------------------------------------------------------------

    fn cx_of(&self, u: usize, uid: u32, ev: Ev) -> Option<Cx<'a>> {
        let m = self.mark_at(u, uid)?;
        Some(Cx { caster: m.caster, owner: u, uid, scope: m.scope, beast: m.beast, target: m.target, targets: Group::one(m.target), ev })
    }

    /// Fait réagir les états d'une unité.
    pub(super) fn emit(&mut self, on: On, u: usize, ev: Ev) {
        if self.den.is_none() || u == NONE || self.souls[u].hears & on.bit() == 0 {
            return;
        }
        let mut l = self.heard.pop().unwrap_or_default();
        for m in &self.souls[u].marks {
            if m.def.hears & on.bit() != 0 && !m.dying {
                l.extend(m.def.on.iter().filter(|r| r.on == on).map(|r| (r.priority, m.uid, &r.body)));
            }
        }
        l.sort_by_key(|x| std::cmp::Reverse(x.0));
        for (_, uid, b) in l.drain(..) {
            if let Some(c) = self.cx_of(u, uid, ev) {
                self.go(b, &c);
            }
        }
        self.heard.push(l);
    }

    /// Fait réagir tout ce qui écoute ce moment, où que ce soit.
    pub(super) fn tell(&mut self, on: On, ev: Ev) {
        if self.den.is_none() || self.ears & on.bit() == 0 {
            return;
        }
        for u in 0..self.units.len() {
            if self.souls[u].hears & on.bit() != 0 && self.there(u) {
                self.emit(on, u, ev);
            }
        }
    }

    /// L'unité ignore-t-elle cet effet de contrôle ?
    fn shrugs(&mut self, u: usize, name: Sym, c: &Cx<'a>) -> bool {
        if u >= self.foe0 || !self.is_dark(c.caster) {
            return false;
        }
        if self.book().modifier(c.beast, name).is_none_or(|m| m.flags & flag::CTRL == 0) {
            return false;
        }
        let steady = self.stat(u, Stat::Steady, &self.ctx(0, u));
        if steady > 0.0 && self.fate() < steady {
            return true;
        }
        let s = &mut self.souls[u];
        if s.ward > 0.0 {
            s.ward -= 1.0;
            return true;
        }
        if s.shared_ward > 0.0 {
            self.den().warded = true;
            return true;
        }
        false
    }

    /// Un soigneur retire des affaiblissements, les plus récents d'abord.
    pub(super) fn cleanse(&mut self, u: usize, n: usize) {
        if self.den.is_none() || u >= self.foe0 {
            return;
        }
        for _ in 0..n {
            let last = self.souls[u].marks.iter().filter(|m| m.def.bad && !m.dying && self.is_dark(m.caster)).map(|m| m.uid).max();
            let Some(uid) = last else { return };
            self.fire_mark(u, uid, On::Dispel, Ev::of(u));
            self.detach(u, uid);
        }
    }

    /// Des états vont être dissipés.
    fn dispelled(&mut self, u: usize, flags: Flags) {
        if self.souls[u].hears & On::Dispel.bit() == 0 {
            return;
        }
        let l: Vec<u32> = self.souls[u].marks.iter().filter(|m| m.def.flags & flags != 0).map(|m| m.uid).collect();
        for uid in l {
            self.fire_mark(u, uid, On::Dispel, Ev::of(u));
        }
    }

    fn fire_mark(&mut self, u: usize, uid: u32, on: On, ev: Ev) {
        let Some(m) = self.mark_at(u, uid) else { return };
        let def = m.def;
        if def.hears & on.bit() == 0 {
            return;
        }
        for r in def.on.iter().filter(|r| r.on == on) {
            if let Some(c) = self.cx_of(u, uid, ev) {
                self.go(&r.body, &c);
            }
        }
    }

    // -----------------------------------------------------------------------
    // États
    // -----------------------------------------------------------------------

    /// Refait le résumé des états d'une unité.
    fn refresh(&mut self, u: usize) {
        let s = &mut self.souls[u];
        s.flags = 0;
        s.hears = 0;
        for m in s.marks.iter().filter(|m| !m.dying) {
            s.flags |= m.def.flags;
            s.hears |= m.def.hears;
            self.ears |= m.def.hears;
        }
        s.stats = [0.0; N_STATS];
        s.res = [0.0; 7];
        (s.taken, s.dealt, s.weak, s.guard, s.hidden, s.dirty) = (1.0, 1.0, 0, 0, false, 0.0);
        (s.base_speed, s.speed_is, s.lock, s.no, s.below) = (None, None, None, [false; 3], false);
        s.rally = 0.0;
        let mut from = false;
        for (_, _, h) in &s.holds {
            match h {
                Hold::Prop(Prop::Stat(p), x) => s.stats[*p as usize] += x,
                Hold::Prop(Prop::Reduce, x) => s.taken *= (1.0 - x).max(0.0),
                Hold::Prop(Prop::Fatigue, x) => s.dealt *= (1.0 - x).max(0.0),
                Hold::Prop(Prop::Dirty, x) => s.dirty += x,
                Hold::Prop(Prop::Rally, x) => s.rally += x,
                Hold::Prop(Prop::BaseSpeed, x) => s.base_speed = Some(*x),
                Hold::Prop(Prop::SpeedIs, x) => s.speed_is = Some(*x),
                Hold::Prop(Prop::Res(e), x) => s.res[*e as usize] += x,
                Hold::Prop(..) | Hold::Resist(..) | Hold::Command(..) => {}
                Hold::LockStance => s.guard |= 0x7f,
                Hold::Weak(w) => s.weak |= w,
                Hold::Guard(w) => s.guard |= w,
                Hold::Hide => s.hidden = true,
                Hold::HideFrom(..) => from = true,
                Hold::BelowZero => s.below = true,
                Hold::Lock(x) => s.lock = Some(s.lock.map_or(*x, |y| y.max(*x))),
                Hold::No(n) => (0..3).for_each(|i| s.no[i] |= n[i]),
            }
        }
        for (_, x) in &s.locks {
            s.lock = Some(s.lock.map_or(*x, |y| y.max(*x)));
        }
        s.dirty = s.dirty.clamp(0.0, 0.95);
        if from {
            self.hide(u);
        }
        if self.is_abstract(u) {
            return;
        }
        if self.units[u].foe {
            // PV max d'un ennemi : les PV actuels suivent en proportion.
            let s = &self.souls[u];
            let max = (s.base_hp * (1.0 + s.stats[Stat::HpP as usize]) + s.stats[Stat::Hp as usize]).max(1.0);
            let x = &mut self.units[u];
            if s.beast.is_some() && (max - x.st.base_hp).abs() > 1e-6 * max {
                x.hp *= max / x.st.base_hp.max(1.0);
                x.st.base_hp = max;
            }
        } else if u < self.n_chars || self.units[u].active {
            let max = self.max_hp(u) * (1.0 - self.souls[u].dirty);
            if self.units[u].hp > max {
                self.units[u].hp = max;
            }
        }
    }

    /// Une unité peut n'être visible que d'une partie du camp d'en face.
    fn hide(&mut self, u: usize) {
        let actor = self.den.as_ref().filter(|d| d.inserted).map_or(self.current, |d| d.actor);
        let foe = self.is_dark(u);
        let viewer = if actor != NONE && self.is_dark(actor) != foe {
            actor
        } else if foe {
            self.carry
        } else {
            NONE
        };
        let l: Vec<_> = self.souls[u]
            .holds
            .iter()
            .filter_map(|h| if let Hold::HideFrom(t, c) = &h.2 { Some((*t, *c)) } else { None })
            .collect();
        let plain = self.souls[u].holds.iter().any(|h| matches!(h.2, Hold::Hide));
        self.souls[u].hidden = plain || (viewer != NONE && l.iter().any(|(t, c)| self.test(t, &with(c, viewer))));
    }

    /// Revoit qui est visible quand une autre unité s'apprête à agir.
    pub(super) fn look(&mut self) {
        if self.den.is_none() {
            return;
        }
        for u in 0..self.foe0 + FIELD {
            if self.units[u].active && self.souls[u].holds.iter().any(|h| matches!(h.2, Hold::HideFrom(..))) {
                self.hide(u);
            }
        }
    }

    fn hold(&mut self, u: usize, uid: u32, key: usize, h: Hold<'a>) {
        let l = &mut self.souls[u].holds;
        match l.iter_mut().find(|x| x.0 == uid && x.1 == key) {
            Some(x) => x.2 = h,
            None => l.push((uid, key, h)),
        }
        self.refresh(u);
    }

    #[allow(clippy::too_many_arguments)]
    fn attach(&mut self, u: usize, name: Sym, a: Option<&'a AddMod>, parent: u32, c: &Cx<'a>) {
        let known = self.den().known;
        if known.native.contains(&name) {
            return;
        }
        if name == known.broken {
            if self.units[u].foe && !self.units[u].broken {
                self.snap(u, c.caster);
            }
            return;
        }
        let Some(def) = self.book().modifier(c.beast, name) else { return };
        let def: &'a Modifier = def;
        // Celui qui pose un état est l'auteur de la règle, sauf si l'état doit appartenir à sa cible.
        let caster = if a.is_some_and(|a| a.inherit == Some(true)) { u } else { c.caster };
        let one = |me: &Self, x: Option<&Val>, y: &Option<Val>| x.or(y.as_ref()).map(|v| me.val(v, c));
        let life = one(self, a.and_then(|a| a.life.as_ref()), &def.life).unwrap_or(-1.0);
        let layers = one(self, a.and_then(|a| a.layers.as_ref()), &def.layers);
        let max = one(self, a.and_then(|a| a.max.as_ref()), &def.max).filter(|m| *m > 0.0).unwrap_or(f64::MAX);
        let count = one(self, a.and_then(|a| a.count.as_ref()), &def.count);
        let given: Vec<(i32, f64)> = a.map_or(Vec::new(), |a| a.vars.iter().map(|(k, v)| (*k, self.val(v, c))).collect());
        let fresh = self.current == u && !a.is_some_and(|a| a.now) && def.flags & flag::LIFE_NOW == 0;
        let old = match def.stacking {
            Stacking::Many => None,
            Stacking::PerCaster => self.souls[u].marks.iter().position(|m| m.def.name == def.name && m.caster == caster && !m.dying),
            _ => self.souls[u].marks.iter().position(|m| m.def.name == def.name && !m.dying),
        };
        if def.stacking == Stacking::OnlyOne {
            for v in 0..self.units.len() {
                if v != u {
                    let l: Vec<u32> = self.souls[v].marks.iter().filter(|m| m.def.name == def.name).map(|m| m.uid).collect();
                    for uid in l {
                        self.detach(v, uid);
                    }
                }
            }
        }
        let ev = |uid: u32| Ev {
            param: u,
            list: Group::one(u),
            second: caster,
            md: def.name,
            md_flags: def.flags,
            md_uid: uid,
            md_on: u,
            ..Ev::NOTHING
        };
        if let Some(i) = old {
            let m = &mut self.souls[u].marks[i];
            let uid = m.uid;
            if def.stacking != Stacking::Keep {
                if max < f64::MAX {
                    m.max = max;
                }
                m.layer = (m.layer + layers.unwrap_or(0.0)).clamp(0.0, m.max);
                m.caster = caster;
                m.target = c.target;
                m.scope = c.scope;
                m.beast = c.beast;
            }
            match def.stacking {
                Stacking::Keep | Stacking::KeepLife => {}
                Stacking::Prolong if m.life >= 0.0 => m.life += life.max(0.0),
                _ => {
                    m.life = life;
                    m.fresh = fresh;
                }
            }
            if let Some(n) = count {
                m.count = n;
            }
            for (k, x) in given {
                write(&mut m.vars, k, x);
            }
            self.fire_mark(u, uid, On::Stack, ev(uid));
            self.emit(On::ModifierOnStack, u, ev(uid));
            self.tell(On::ListenModifierOnStack, ev(uid));
            return;
        }
        let den = self.den();
        den.uid += 1;
        let uid = den.uid;
        let mut vars = Vec::with_capacity(def.vars.len() + given.len());
        for (k, r) in def.vars.iter() {
            let x = match r {
                Read::Param(s, i) => c.beast.and_then(|b| b.params.get(s)).and_then(|p| p.get(*i)).copied().unwrap_or(0.0),
                Read::Val(v) => self.val(v, c),
            };
            write(&mut vars, *k, x);
        }
        for (k, x) in given {
            write(&mut vars, k, x);
        }
        self.souls[u].marks.push(Mark {
            uid,
            def,
            caster,
            target: c.target,
            beast: c.beast,
            scope: c.scope,
            parent,
            vars,
            layer: layers.unwrap_or(1.0).min(max),
            max: if max < f64::MAX { max } else if layers.is_some() { 99.0 } else { 1.0 },
            life,
            count: count.unwrap_or(0.0),
            fresh,
            shield: 0.0,
            dying: false,
            sensed: Vec::new(),
        });
        if !def.sense.is_empty() {
            self.den().senses = true;
        }
        self.refresh(u);
        self.fire_mark(u, uid, On::Create, ev(uid));
        self.fire_mark(u, uid, On::Stack, ev(uid));
        if !def.aura.is_empty() {
            self.radiate(u, uid);
        }
        self.emit(On::ModifierAdd, u, ev(uid));
        self.tell(On::ListenModifierAdd, ev(uid));
    }

    /// Pose autour d'un état ceux qu'il maintient chez les autres.
    fn radiate(&mut self, u: usize, uid: u32) {
        let Some(c) = self.cx_of(u, uid, Ev::of(u)) else { return };
        let Some(def) = self.mark_at(u, uid).map(|m| m.def) else { return };
        for a in def.aura.iter() {
            let g = self.aim(&a.who, &c);
            for v in g.iter() {
                let there = self.souls[v].marks.iter().any(|m| m.def.name == a.name && m.parent == uid);
                if !there && self.there(v) {
                    self.attach(v, a.name, Some(a), uid, &c);
                }
            }
        }
    }

    /// Les nouveaux venus entrent dans les auras en place.
    fn auras(&mut self) {
        let l: Vec<(usize, u32)> = (0..self.units.len())
            .filter(|&u| self.there(u))
            .flat_map(|u| self.souls[u].marks.iter().filter(|m| !m.def.aura.is_empty()).map(move |m| (u, m.uid)))
            .collect();
        for (u, uid) in l {
            self.radiate(u, uid);
        }
    }

    fn detach(&mut self, u: usize, uid: u32) {
        let Some(i) = self.souls[u].marks.iter().position(|m| m.uid == uid && !m.dying) else { return };
        let m = &self.souls[u].marks[i];
        let (def, caster) = (m.def, m.caster);
        let ev = Ev {
            param: u,
            list: Group::one(u),
            second: caster,
            md: def.name,
            md_flags: def.flags,
            md_uid: uid,
            md_on: u,
            ..Ev::NOTHING
        };
        self.souls[u].marks[i].dying = true;
        if def.hears & On::Destroy.bit() != 0 {
            for r in def.on.iter().filter(|r| r.on == On::Destroy) {
                if let Some(c) = self.cx_of(u, uid, ev) {
                    self.go(&r.body, &c);
                }
            }
        }
        self.souls[u].marks.retain(|m| m.uid != uid);
        for v in 0..self.units.len() {
            let n = self.souls[v].holds.len();
            self.souls[v].holds.retain(|h| h.0 != uid);
            if v == u || self.souls[v].holds.len() != n {
                self.refresh(v);
            }
            if !def.aura.is_empty() {
                let l: Vec<u32> = self.souls[v].marks.iter().filter(|m| m.parent == uid).map(|m| m.uid).collect();
                for uid in l {
                    self.detach(v, uid);
                }
            }
        }
        self.emit(On::ModifierRemove, u, ev);
        self.tell(On::ListenModifierRemove, ev);
    }

    fn drop_marks(&mut self, u: usize, f: impl Fn(&Mark<'a>) -> bool) {
        let l: Vec<u32> = self.souls[u].marks.iter().filter(|m| !m.dying && f(m)).map(|m| m.uid).collect();
        for uid in l {
            self.detach(u, uid);
        }
    }

    /// Les états d'une unité vieillissent d'un tour. `at_start` : ceux qui
    /// comptent au début du tour ; sinon, ceux qui comptent à la fin.
    fn age(&mut self, u: usize, at_start: bool) {
        let mut out = Vec::new();
        for m in &mut self.souls[u].marks {
            if m.life < 0.0 || m.def.at_start != at_start || m.dying {
                continue;
            }
            if m.fresh && !at_start {
                m.fresh = false;
                continue;
            }
            m.life -= 1.0;
            if m.life <= 0.0 {
                out.push(m.uid);
            }
        }
        for uid in out {
            self.detach(u, uid);
        }
    }

    // -----------------------------------------------------------------------
    // Instructions
    // -----------------------------------------------------------------------

    fn go(&mut self, b: &'a Block, c: &Cx<'a>) {
        for op in b.iter() {
            let d = self.den();
            if d.fuel == 0 {
                d.snag(|| "boucle trop longue".into());
                return;
            }
            d.fuel -= 1;
            self.op(op, c);
        }
    }

    fn scope_of(&mut self, u: usize, a: &'a Ability, beast: Option<&'a Beast>) -> usize {
        let born = self.souls[u].born;
        let l = &self.den().scopes;
        if let Some(i) = l.iter().position(|s| s.unit == u && s.born == born && s.ability == a.name) {
            return i;
        }
        let c = Cx {
            caster: u,
            owner: u,
            uid: 0,
            scope: NONE,
            beast,
            target: NONE,
            targets: Group::EMPTY,
            ev: Ev::NOTHING,
        };
        let vars = a
            .vars
            .iter()
            .map(|(k, r)| {
                let x = match r {
                    Read::Param(s, i) => beast.and_then(|b| b.params.get(s)).and_then(|p| p.get(*i)).copied().unwrap_or(0.0),
                    Read::Val(v) => self.val(v, &c),
                };
                (*k, x)
            })
            .collect();
        let l = &mut self.den().scopes;
        l.push(Vars { unit: u, born, ability: a.name, vars });
        l.len() - 1
    }

    /// Lance une capacité d'une unité.
    fn cast(&mut self, u: usize, name: Sym, beast: Option<&'a Beast>, target: usize, targets: Group, vars: &[(i32, f64)]) {
        // Une capacité appartient à l'ennemi qui la lance, sinon à celui qui l'a donnée.
        let beast = self.souls[u].beast.filter(|b| self.book().ability(b, name).is_some()).or(beast);
        let Some(b) = beast else { return };
        let Some(a) = self.book().ability(b, name) else { return };
        let a: &'a Ability = a;
        if a.start.is_empty() {
            return;
        }
        let scope = self.scope_of(u, a, beast);
        for (k, x) in vars {
            write(&mut self.den().scopes[scope].vars, *k, *x);
        }
        let targets = match a.target {
            Reach::Enemies => self.members(!self.is_dark(u)),
            Reach::Allies => self.members(self.is_dark(u)),
            Reach::Light => self.members(false),
            Reach::Dark => self.members(true),
            _ => targets,
        };
        let target = if target != NONE { target } else { targets.get(0) };
        let ev = Ev { param: target, list: targets, ..Ev::NOTHING };
        self.go(&a.start, &Cx { caster: u, owner: u, uid: 0, scope, beast, target, targets, ev });
    }

    /// Donne une capacité passive à une unité.
    fn learn(&mut self, u: usize, name: Sym, beast: Option<&'a Beast>, start: bool) {
        let Some(b) = beast else { return };
        let Some(a) = self.book().ability(b, name) else { return };
        let a: &'a Ability = a;
        let scope = self.scope_of(u, a, beast);
        let c = Cx {
            caster: u,
            owner: u,
            uid: 0,
            scope,
            beast,
            target: u,
            targets: Group::one(u),
            ev: Ev::of(u),
        };
        self.go(if start { &a.start } else { &a.add }, &c);
    }

    fn picked(&mut self, who: &'a Aim, filter: &'a Option<Test>, max: &'a Option<Val>, random: bool, limbo: bool, c: &Cx<'a>) -> Group {
        let g = self.aim(who, c);
        let g = if random { self.shuffled(g) } else { g };
        let max = max.as_ref().map_or(f64::MAX, |m| self.val(m, c));
        let mut out = Group::EMPTY;
        for u in g.iter() {
            if out.len() as f64 >= max {
                break;
            }
            if !self.there(u) || (self.souls[u].limbo && !limbo) {
                continue;
            }
            if filter.as_ref().is_none_or(|t| self.test(t, &with(c, u))) {
                out.push(u);
            }
        }
        out
    }

    fn op(&mut self, op: &'a Op, c: &Cx<'a>) {
        let key = op as *const Op as usize;
        match op {
            Op::Unknown(_) => {}
            Op::Block(b) => self.go(b, c),
            Op::If { test, yes, no } => {
                let b = if self.test(test, c) { yes } else { no };
                self.go(b, c);
            }
            Op::Add(a) => {
                let g = self.aim(&a.who, c);
                let mut hit = false;
                for u in g.iter() {
                    if !(self.there(u) || a.any_state && u < self.units.len()) {
                        continue;
                    }
                    if self.souls[u].flags & flag::RATTLE == 0 && self.souls[u].limbo && !a.any_state && self.units[u].hp <= 0.0 {
                        continue;
                    }
                    if let Some(p) = &a.chance {
                        let mut p = self.val(p, c);
                        if self.is_dark(c.caster) != self.is_dark(u) && !self.is_abstract(u) {
                            p *= (1.0 - self.stat(u, Stat::Eres, &self.ctx(0, u))).clamp(0.0, 1.0);
                        }
                        let f = self.book().modifier(c.beast, a.name).map_or(0, |m| m.flags);
                        if let Some(b) = self.souls[u].beast {
                            for (r, x) in &b.resist {
                                if f & r != 0 {
                                    p *= 1.0 - x;
                                }
                            }
                        }
                        for h in &self.souls[u].holds {
                            if let Hold::Resist(r, x) = h.2 {
                                if f & r != 0 {
                                    p *= (1.0 - x).max(0.0);
                                }
                            }
                        }
                        if self.fate() >= p {
                            continue;
                        }
                    }
                    if self.shrugs(u, a.name, c) {
                        continue;
                    }
                    hit = true;
                    self.attach(u, a.name, Some(a), 0, c);
                }
                self.go(if hit { &a.done } else { &a.failed }, c);
            }
            Op::Remove { who, name, mine } => {
                let g = self.aim(who, c);
                let known = self.den().known;
                for u in g.iter() {
                    if *name == known.callback {
                        self.detach(u, c.ev.md_uid);
                    } else if *name == known.broken {
                        self.mend(u);
                    } else {
                        let by = c.caster;
                        self.drop_marks(u, |m| m.def.name == *name && (!mine || m.caster == by));
                    }
                }
            }
            Op::RemoveSelf => {
                if c.uid != 0 {
                    self.detach(c.owner, c.uid);
                }
            }
            Op::RemoveFlag { who, flags } => {
                let g = self.aim(who, c);
                for u in g.iter() {
                    self.drop_marks(u, |m| m.def.flags & flags != 0);
                }
            }
            Op::Dispel { who, flags } => {
                let g = self.aim(who, c);
                for u in g.iter() {
                    if *flags != 0 {
                        self.dispelled(u, *flags);
                        self.drop_marks(u, |m| m.def.flags & flags != 0);
                    } else {
                        // Changement de phase : les effets des alliés s'en vont.
                        self.drop_marks(u, |m| m.caster != u && m.caster < NO as usize && m.life >= 0.0);
                        if self.units[u].foe {
                            self.units[u].effects.retain(|e| !e.debuff);
                            self.units[u].dots.clear();
                        }
                    }
                }
            }
            Op::Set { who, key, scope, value } => {
                let x = self.val(value, c);
                for u in self.aim(who, c).iter() {
                    self.put(u, *key, *scope, x, c);
                }
            }
            Op::AddVar { who, key, scope, value, min, max } => {
                let x = self.val(value, c);
                let (lo, hi) = (min.as_ref().map(|v| self.val(v, c)), max.as_ref().map(|v| self.val(v, c)));
                for u in self.aim(who, c).iter() {
                    let mut y = self.get(u, *key, *scope, c) + x;
                    y = hi.map_or(y, |h| y.min(h));
                    y = lo.map_or(y, |l| y.max(l));
                    self.put(u, *key, *scope, y, c);
                }
            }
            Op::ReadProp { who, key, scope, prop } => {
                let u = self.aim(who, c).get(0);
                let x = self.prop(u, *prop);
                self.store(*key, *scope, x, c);
            }
            Op::ReadHp { who, key } => {
                let u = self.aim(who, c).get(0);
                let x = if u == NONE { 0.0 } else { self.units[u].hp.max(0.0) / self.top(u).max(1.0) };
                self.store(*key, Scope::Auto, x, c);
            }
            Op::ReadCount { who, key, scope, alive, filter } => {
                let g = self.aim(who, c);
                let mut n = 0.0;
                for u in g.iter() {
                    if self.there(u) && !(*alive && self.souls[u].limbo) && filter.as_deref().is_none_or(|t| self.test(t, &with(c, u))) {
                        n += 1.0;
                    }
                }
                self.store(*key, *scope, n, c);
            }
            Op::ReadMod { who, name, key, slot, k } => {
                let u = self.aim(who, c).get(0);
                let x = if u == NONE { 0.0 } else { self.find_mark(u, *name, c).map_or(0.0, |m| self.slot_of(m, *slot)) };
                let x = x * self.val(k, c);
                self.store(*key, Scope::Auto, x, c);
            }
            Op::ReadVar { from, key, name, to, into } => {
                let u = self.aim(from, c).get(0);
                let x = match name {
                    Some(n) if u != NONE => self.find_mark(u, Some(*n), c).and_then(|m| read(&m.vars, *key)).unwrap_or(0.0),
                    _ => self.get(u, *key, Scope::Auto, c),
                };
                for v in self.aim(to, c).iter() {
                    self.put(v, *into, Scope::Auto, x, c);
                }
            }
            Op::ReadWave(k) => self.store(*k, Scope::Auto, self.wave as f64 + 1.0, c),
            Op::ReadClock(k) => self.store(*k, Scope::Auto, self.time, c),
            Op::ReadParam(k) => self.store(*k, Scope::Auto, c.ev.value, c),
            Op::ReadPhases { who, key } => {
                let u = self.aim(who, c).get(0);
                let x = if u == NONE { 1 } else { self.souls[u].beast.map_or(1, |b| b.phases) };
                self.store(*key, Scope::Auto, x as f64, c);
            }
            Op::ReadId { who, key } => {
                let u = self.aim(who, c).get(0);
                let x = self.fighters.get(u).map_or(0, |f| f.id);
                self.store(*key, Scope::Auto, x as f64, c);
            }
            Op::ReadPlace { who, key } => {
                let u = self.aim(who, c).get(0);
                let x = if u == NONE { 0 } else { self.place(u) + 1 };
                self.store(*key, Scope::Auto, x as f64, c);
            }
            Op::ReadDamage { key, scope } => self.store(*key, *scope, c.ev.dmg, c),
            Op::ReadSp { key, scope } => {
                let x = self.den().sp_change;
                self.store(*key, *scope, x, c);
            }
            Op::ReadSpMax(k) => self.store(*k, Scope::Auto, self.sp_max, c),
            Op::ReadChange(k) => {
                let x = self.den().change;
                self.store(*k, Scope::Auto, x, c);
            }
            Op::Prefer { who, name } => {
                for u in self.aim(who, c).iter() {
                    self.souls[u].next = *name;
                }
            }
            Op::ReadPunch { key, scope } => self.store(*key, *scope, self.punch, c),
            Op::SetModVar { who, name, key, value, add } => {
                let x = self.val(value, c);
                for u in self.aim(who, c).iter() {
                    if let Some(m) = self.souls[u].marks.iter_mut().find(|m| m.def.name == *name && !m.dying) {
                        let old = read(&m.vars, *key).unwrap_or(0.0);
                        let new = if *add { old + x } else { x };
                        write(&mut m.vars, *key, new);
                        let (def, uid) = (m.def, m.uid);
                        self.watch(def, u, uid, *key, false, old, new);
                    }
                }
            }
            Op::SetModSlot { who, name, slot, value, add } => {
                let x = self.val(value, c);
                let g = if name.is_none() && c.uid != 0 { Group::one(c.owner) } else { self.aim(who, c) };
                for u in g.iter() {
                    let Some(uid) = self.find_mark(u, *name, c).map(|m| m.uid) else { continue };
                    let Some(m) = self.souls[u].marks.iter_mut().find(|m| m.uid == uid) else { continue };
                    let f = |old: f64| if *add { old + x } else { x };
                    let gone = match slot {
                        Slot::Layer => {
                            m.layer = f(m.layer).clamp(0.0, m.max);
                            false
                        }
                        Slot::MaxLayer => {
                            m.max = f(m.max);
                            m.layer = m.layer.min(m.max);
                            false
                        }
                        Slot::Life => {
                            m.life = f(m.life);
                            m.life <= 0.0
                        }
                        Slot::Count => {
                            m.count = f(m.count);
                            m.count <= 0.0
                        }
                        Slot::Shield => {
                            m.shield = f(m.shield).max(0.0);
                            false
                        }
                    };
                    if gone {
                        self.detach(u, uid);
                    } else if *slot == Slot::Layer {
                        self.fire_mark(u, uid, On::Stack, c.ev);
                    }
                }
            }
            Op::Each { who, filter, max, random, limbo, body, none } => {
                let g = self.picked(who, filter, max, *random, *limbo, c);
                for u in g.iter() {
                    self.go(body, &with(c, u));
                }
                if g.len() == 0 {
                    self.go(none, c);
                }
            }
            Op::List { who, filter, max, random, body, none } => {
                let g = self.picked(who, filter, max, *random, false, c);
                if g.len() == 0 {
                    self.go(none, c);
                } else {
                    let mut c = *c;
                    (c.ev.list, c.ev.param) = (g, g.get(0));
                    self.go(body, &c);
                }
            }
            Op::OnMod { who, name, by, filter, max, body, none } => {
                let by = by.as_ref().map(|b| self.aim(b, c));
                let max = max.as_ref().map_or(f64::MAX, |m| self.val(m, c));
                let g = self.aim(who, c);
                let mut n = 0.0;
                for u in g.iter() {
                    let l: Vec<(u32, Flags)> = self.souls[u]
                        .marks
                        .iter()
                        .filter(|m| m.def.name == *name && !m.dying && by.is_none_or(|g| g.has(m.caster)))
                        .map(|m| (m.uid, m.def.flags))
                        .collect();
                    for (uid, flags) in l {
                        let mut c = with(c, u);
                        (c.ev.md, c.ev.md_uid, c.ev.md_on, c.ev.md_flags) = (*name, uid, u, flags);
                        if n >= max || filter.as_ref().is_some_and(|t| !self.test(t, &c)) {
                            continue;
                        }
                        n += 1.0;
                        self.go(body, &c);
                    }
                }
                if n == 0.0 {
                    self.go(none, c);
                }
            }
            Op::Loop { n, body } => {
                for _ in 0..self.val(n, c).round().clamp(0.0, 50.0) as u32 {
                    self.go(body, c);
                }
            }
            Op::While { test, body } => {
                for _ in 0..50 {
                    if !self.test(test, c) {
                        break;
                    }
                    self.go(body, c);
                }
            }
            Op::Switch { on, cases, other } => {
                let x = self.val(on, c);
                let b = cases.iter().find(|k| (self.val(&k.0, c) - x).abs() < 1e-6).map_or(other, |k| &k.1);
                self.go(b, c);
            }
            Op::SwitchElement { cases } => {
                if let Some(k) = cases.iter().find(|k| k.0 == c.ev.el) {
                    self.go(&k.1, c);
                }
            }
            Op::Random { odds, bodies, n } => {
                let n = n.as_ref().map_or(1.0, |v| self.val(v, c)).max(0.0) as usize;
                let mut w: Vec<f64> = (0..bodies.len()).map(|i| odds.get(i).map_or(1.0, |v| self.val(v, c)).max(0.0)).collect();
                for _ in 0..n.min(w.len()) {
                    let mut x = self.fate() * w.iter().sum::<f64>();
                    let Some(k) = w.iter().position(|w| {
                        x -= w;
                        *w > 0.0 && x < 0.0
                    }) else {
                        break;
                    };
                    w[k] = 0.0;
                    self.go(&bodies[k], c);
                }
            }
            Op::Template { name, param, vars } => {
                let Some(b) = self.book().template(c.beast, *name) else { return };
                let mut c = *c;
                if let Some(p) = param {
                    let g = self.aim(p, &c);
                    (c.ev.list, c.ev.param) = (g, g.get(0));
                }
                for (k, v) in vars.iter() {
                    let x = self.val(v, &c);
                    self.store(*k, Scope::Auto, x, &c);
                }
                self.go(b, &c);
            }
            Op::Cast { who, target, ability, vars } => {
                let v: Vec<_> = vars.iter().map(|(k, v)| (*k, self.val(v, c))).collect();
                let t = match target {
                    Some(t) => self.aim(t, c),
                    None => c.targets,
                };
                let first = if target.is_some() { t.get(0) } else { c.target };
                for u in self.aim(who, c).iter() {
                    self.cast(u, *ability, c.beast, first, t, &v);
                }
            }
            Op::Learn(a) => {
                self.learn(c.owner, *a, c.beast, false);
            }
            Op::Passive(a) => {
                let l = self.level();
                self.learn(l, *a, c.beast, false);
                self.learn(l, *a, c.beast, true);
            }
            Op::Insert(i) => self.enqueue(i, c),
            Op::Event { id, vars, then } => {
                let vars = vars.iter().map(|(k, v)| (*k, self.val(v, c))).collect();
                let u = self.invite(*id, vars, c);
                if u != NONE {
                    self.go(then, &Cx { ev: Ev::of(u), ..*c });
                }
            }
            Op::Again => self.den().again = true,
            Op::Aha(v) => {
                let x = self.val(v, c);
                self.aha_instant((x > 0.0).then_some(x), 1.0);
            }
            Op::AbortInsert { who, ability } => {
                let g = self.aim(who, c);
                self.den().inserts.retain(|q| !(g.has(q.unit) && (*ability == 0 || q.what.ability == *ability)));
            }
            Op::Damage { who, hit } => {
                let g = self.aim(who, c);
                for u in g.iter() {
                    self.bite(u, hit, c);
                }
            }
            Op::LoseHp { who, ratio, floor, blocked } => {
                let r = self.val(ratio, c);
                let floor = floor.as_ref().map(|f| self.val(f, c));
                for u in self.aim(who, c).iter() {
                    if !self.there(u) || self.is_abstract(u) {
                        continue;
                    }
                    let n = r * self.top(u);
                    self.emit(On::BeforeBeingLoseHP, u, Ev::of(c.caster));
                    if self.units[u].foe {
                        let low = floor.map_or(0.0, |f| if f < 1.0 { f * self.top(u) } else { f });
                        let n = n.min(self.units[u].hp - low).max(0.0);
                        self.drain_foe(u, n);
                    } else {
                        // Jamais plus que ses PV max, même quand le tir en annonce 200 %.
                        let n = n.min(self.top(u));
                        let n = if *blocked { self.parry(u, n) } else { n };
                        let n = n.min(self.units[u].hp - 1.0).max(0.0);
                        self.units[u].hp -= n;
                        self.mark("touche", u, n);
                        self.fire(Event::HpLoss, u, NONE, n, 1.0, 0.0, 0);
                    }
                }
            }
            Op::LoseFlat { who, by, value } => {
                let by = self.aim(by, c).get(0);
                let n = self.val(value, c);
                for u in self.aim(who, c).iter() {
                    if n <= 0.0 || !self.units[u].foe || !self.there(u) {
                        continue;
                    }
                    let old = std::mem::replace(&mut self.den().striker, (by, 0));
                    self.drain_foe(u, n);
                    self.den().striker = old;
                }
            }
            Op::LockUnit { who, key, floor } => {
                let x = floor.as_ref().map(|v| self.val(v, c));
                for u in self.aim(who, c).iter() {
                    let l = &mut self.souls[u].locks;
                    l.retain(|k| k.0 != *key);
                    // Un seuil nul garde tout de même l'unité debout.
                    l.extend(x.map(|x| (*key, x.max(1e-12))));
                    self.refresh(u);
                }
            }
            Op::Heal { who, ratio, flat, by_healer } => {
                let (r, x) = (self.val(ratio, c), self.val(flat, c));
                for u in self.aim(who, c).iter() {
                    if !self.there(u) || self.is_abstract(u) {
                        continue;
                    }
                    let base = if *by_healer { self.top(c.caster) } else { self.top(u) };
                    let n = r * base + x;
                    if self.units[u].foe {
                        let max = self.top(u) * (1.0 - self.souls[u].dirty);
                        let got = n.min(max - self.units[u].hp).max(0.0);
                        self.units[u].hp += got;
                        if self.souls[u].counted {
                            self.out.useful -= got;
                        }
                        self.mark("soin", u, got);
                    } else {
                        self.heal(u, u, n);
                    }
                }
            }
            Op::SetHp { who, ratio, value } => {
                let (r, x) = (ratio.as_ref().map(|v| self.val(v, c)), value.as_ref().map(|v| self.val(v, c)));
                for u in self.aim(who, c).iter() {
                    if self.is_abstract(u) {
                        continue;
                    }
                    let n = r.map(|r| r * self.top(u)).or(x).unwrap_or(1.0).max(0.0);
                    self.units[u].hp = n.min(self.top(u));
                    if n > 0.0 {
                        self.souls[u].limbo = false;
                    }
                }
            }
            Op::BelowZero => self.hold(c.owner, c.uid, key, Hold::BelowZero),
            Op::LockHp { floor } => {
                let x = self.val(floor, c);
                self.hold(c.owner, c.uid, key, Hold::Lock(x));
            }
            Op::ShareHp { main, subs, tied } => {
                let m = self.aim(main, c).get(0);
                for u in self.aim(subs, c).iter() {
                    if u != m && m != NONE {
                        self.souls[u].main = m;
                        self.souls[u].tied = *tied;
                        self.souls[u].counted = false;
                    }
                }
            }
            Op::UnshareHp(main) => {
                let m = self.aim(main, c).get(0);
                for s in &mut self.souls {
                    if s.main == m {
                        s.main = NONE;
                    }
                }
            }
            Op::Property { who, prop, value } => {
                let x = self.val(value, c);
                for u in self.aim(who, c).iter() {
                    self.hold(u, c.uid, key, Hold::Prop(*prop, x));
                }
            }
            Op::Resist { who, list } => {
                for u in self.aim(who, c).iter() {
                    for (i, (e, v)) in list.iter().enumerate() {
                        let x = self.val(v, c);
                        self.hold(u, c.uid, key + i, Hold::Prop(Prop::Res(*e), x));
                    }
                }
            }
            Op::FlagResist { who, flag, value } => {
                let x = self.val(value, c);
                for u in self.aim(who, c).iter() {
                    self.hold(u, c.uid, key, Hold::Resist(*flag, x));
                }
            }
            Op::Delay { who, by } => {
                let x = self.val(by, c);
                for u in self.aim(who, c).iter() {
                    if self.on_track(u) && !(self.souls[u].held && u != c.caster) {
                        self.units[u].rem = (self.units[u].rem + x * GAUGE).max(0.0);
                    }
                }
            }
            Op::RawDelay { who, by } => {
                let x = self.val(by, c);
                for u in self.aim(who, c).iter() {
                    if self.on_track(u) {
                        self.units[u].rem = (self.units[u].rem + x * self.speed(u)).max(0.0);
                    }
                }
            }
            Op::SetDelay { who, to, raw } => {
                let x = self.val(to, c);
                for u in self.aim(who, c).iter() {
                    if self.on_track(u) {
                        self.units[u].rem = if *raw { x * self.speed(u) } else { x * GAUGE }.max(0.0);
                    }
                }
            }
            Op::Follow { who, lead } => {
                let m = self.aim(lead, c).get(0);
                if m != NONE && self.there(m) {
                    let t = self.units[m].rem / self.speed(m);
                    for u in self.aim(who, c).iter() {
                        if u != m && self.on_track(u) {
                            self.units[u].rem = t * self.speed(u);
                        }
                    }
                }
            }
            Op::Command { by, on } => self.hold(c.owner, c.uid, key, Hold::Command(by, on, *c)),
            Op::LockStance => self.hold(c.owner, c.uid, key, Hold::LockStance),
            Op::TurnCost(v) => {
                let x = self.val(v, c);
                if self.current != NONE {
                    self.units[self.current].rem = x * GAUGE;
                }
            }
            Op::Link { main, follower } => {
                let m = self.aim(main, c).get(0);
                for u in self.aim(follower, c).iter() {
                    if u != m {
                        self.souls[u].leader = m;
                    }
                }
            }
            Op::LockDelay { who, on } => {
                for u in self.aim(who, c).iter() {
                    self.souls[u].held = *on;
                }
            }
            Op::Playable { who, on } => {
                for u in self.aim(who, c).iter() {
                    self.units[u].paused = !on || (self.is_guest(u) && self.units[u].st.base_spd <= 0.0);
                }
            }
            Op::Summon { list, delay } => {
                let d = delay.as_ref().map(|v| self.val(v, c));
                let mut new = Group::EMPTY;
                for (m, spot) in list.iter() {
                    let id = match m {
                        MonsterRef::Var(k) => self.var(*k, c),
                        MonsterRef::Id(v) => self.val(v, c),
                    } as u32;
                    let fight = self.fight;
                    if let Some(f) = fight.minions.iter().find(|f| f.id == id) {
                        let u = self.admit(f, c.caster, *spot, d);
                        new.push(u);
                    } else {
                        if id != 0 {
                            self.den().snag(|| format!("ennemi {id} introuvable"));
                        }
                    }
                }
                self.den().last_summons = new;
                for u in new.iter() {
                    self.mark("invoque", u, 0.0);
                    self.awaken(u);
                }
                for u in new.iter() {
                    self.tell(On::ListenCharacterCreate, Ev::of(u));
                    self.emit(On::EnterBattle, u, Ev::of(u));
                }
                self.auras();
            }
            Op::Kill { who, silent } => {
                for u in self.aim(who, c).iter() {
                    if self.is_guest(u) {
                        self.dismiss(u);
                    } else if self.there(u) && !self.is_abstract(u) {
                        if self.units[u].foe {
                            self.units[u].hp = 0.0;
                            self.souls[u].limbo = true;
                            self.perish(u, c.caster, *silent);
                        } else if self.dice != 0 && !self.units[u].timer {
                            self.fall(u);
                        }
                    }
                }
            }
            Op::Vanish(_) => {}
            Op::Phase { who, set } => {
                let x = set.as_ref().map(|v| self.val(v, c) as u32);
                for u in self.aim(who, c).iter() {
                    let old = self.souls[u].phase;
                    let new = x.unwrap_or(old + 1).max(1);
                    self.souls[u].phase = new;
                    if new != old && self.units[u].foe {
                        let n = self.souls[u].beast.map_or(1, |b| b.phases);
                        self.units[u].phases = (n + 1).saturating_sub(new).max(1);
                        // Chaque phase a sa part de PV et de robustesse.
                        let size = |p| self.souls[u].beast.map_or([1.0; 2], |b| b.size(p));
                        let (was, now) = (size(old), size(new));
                        if was != now {
                            self.souls[u].base_hp *= now[0] / was[0];
                            self.units[u].max_tough *= now[1] / was[1];
                            self.units[u].tough *= now[1] / was[1];
                            self.refresh(u);
                        }
                        self.mark("phase", u, new as f64);
                        self.emit(On::MonsterPhaseChanged, u, Ev { value: new as f64, ..Ev::of(u) });
                    }
                }
            }
            Op::Weak { who, els } => {
                for u in self.aim(who, c).iter() {
                    self.hold(u, c.uid, key, Hold::Weak(*els));
                }
            }
            Op::Guard { who, els } => {
                for u in self.aim(who, c).iter() {
                    self.hold(u, c.uid, key, Hold::Guard(*els));
                }
            }
            Op::Unweak { who, .. } => {
                for u in self.aim(who, c).iter() {
                    self.souls[u].holds.retain(|h| !matches!(h.2, Hold::Weak(_)));
                    self.refresh(u);
                }
            }
            Op::Unguard { who, .. } => {
                for u in self.aim(who, c).iter() {
                    self.souls[u].holds.retain(|h| !matches!(h.2, Hold::Guard(_)));
                    self.refresh(u);
                }
            }
            Op::EndBreak(who) => {
                for u in self.aim(who, c).iter() {
                    self.mend(u);
                }
            }
            Op::Break(who) => {
                for u in self.aim(who, c).iter() {
                    if self.units[u].foe && !self.units[u].broken {
                        self.snap(u, c.caster);
                    }
                }
            }
            Op::ResetStance(who) => {
                for u in self.aim(who, c).iter() {
                    self.units[u].tough = self.units[u].max_tough;
                }
            }
            Op::Stance { who, value } => {
                let x = self.val(value, c) * 3.0;
                for u in self.aim(who, c).iter() {
                    self.chip(u, x, c.caster);
                }
            }
            Op::CutStance { who, ratio } => {
                let x = self.val(ratio, c);
                for u in self.aim(who, c).iter() {
                    let n = x * self.units[u].max_tough;
                    self.chip(u, n, c.caster);
                }
            }
            Op::Energy { who, value, share, set } => {
                let x = self.val(value, c);
                for u in self.aim(who, c).iter() {
                    if self.is_guest(u) {
                        let cap = self.souls[u].beast.map_or(0.0, |b| b.base[2]);
                        let n = if *share { x * cap } else { x };
                        let e = &mut self.units[u].energy;
                        *e = if *set { n } else { *e + n }.clamp(0.0, cap);
                    } else if u < self.n_chars && self.units[u].active {
                        // Une jauge propre au personnage n'est pas de l'énergie.
                        if self.caps[u].2 {
                            continue;
                        }
                        let n = if *share { x * self.caps[u].0 } else { x };
                        if *set {
                            self.units[u].energy = n;
                        } else {
                            self.give_energy(u, n, true);
                        }
                    }
                }
            }
            Op::Sp(v) => {
                let x = self.val(v, c);
                self.change_sp(x, c.caster);
            }
            Op::SpMax(v) => self.sp_max = (self.sp_max + self.val(v, c)).max(1.0),
            Op::Punch(v) => {
                let x = self.val(v, c);
                self.add_punch(x, 0);
            }
            Op::Shield { who, value, add } => {
                let x = self.val(value, c);
                for u in self.aim(who, c).iter() {
                    let uid = if c.uid != 0 && c.owner == u { c.uid } else { 0 };
                    if let Some(m) = self.souls[u].marks.iter_mut().find(|m| m.uid == uid || (uid == 0 && m.shield > 0.0)) {
                        m.shield = if *add { m.shield + x } else { x }.max(0.0);
                    }
                }
            }
            Op::NoSkill { who, ult, skill, basic } => {
                for u in self.aim(who, c).iter() {
                    self.hold(u, c.uid, key, Hold::No([*ult, *skill, *basic]));
                }
            }
            Op::Unique { who, name } => {
                let u = self.aim(who, c).get(0);
                if u != NONE {
                    let l = &mut self.den().unique;
                    l.retain(|x| x.0 != *name);
                    l.push((*name, u));
                }
            }
            Op::Move { who, spot } => {
                for u in self.aim(who, c).iter() {
                    if self.units[u].foe {
                        self.line.retain(|&x| x != u);
                        self.queue_up(u, c.caster, *spot);
                    }
                }
            }
            Op::Leave(who) => {
                for u in self.aim(who, c).iter() {
                    self.souls[u].out = true;
                }
            }
            Op::Join(who) => {
                for u in self.aim(who, c).iter() {
                    self.souls[u].out = false;
                }
            }
            Op::Untargetable { who, when } => match (who, when) {
                (Some(who), _) => {
                    for u in self.aim(who, c).iter() {
                        self.hold(u, c.uid, key, Hold::Hide);
                    }
                }
                (None, Some(t)) => self.hold(c.owner, c.uid, key, Hold::HideFrom(t, *c)),
                _ => {}
            },
            Op::ScaleHit(l) => {
                for (p, v) in l.iter() {
                    let x = self.val(v, c);
                    let t = &mut self.den().tune;
                    match p {
                        Prop::Stat(s) => t.add[*s as usize] += x,
                        Prop::Fatigue | Prop::Reduce => t.scale *= (1.0 - x).max(0.0),
                        Prop::CritIs => t.crit = Some(x),
                        _ => {}
                    }
                }
            }
            Op::FinalHit(v) => {
                let x = self.val(v, c);
                self.den().tune.fixed = Some(x);
            }
            Op::ScaleHeal(v) => {
                let x = self.val(v, c);
                self.den().tune.heal += x;
            }
            Op::Custom { who, kind, key, value } => {
                let x = match (value, key) {
                    (Some(v), _) => self.val(v, c),
                    (None, Some(k)) => self.var(*k, c),
                    _ => 0.0,
                };
                for u in self.aim(who, c).iter() {
                    let ev = Ev { value: x, signal: *kind, ..Ev::of(u) };
                    // Le signal 1 fait agir les effets sur la durée ; les autres annoncent un changement de phase.
                    let l: Vec<u32> = self.souls[u]
                        .marks
                        .iter()
                        .filter(|m| !m.dying && m.def.hears & On::CustomEvent.bit() != 0 && (m.def.flags & flag::DOT != 0) == (*kind == 1))
                        .map(|m| m.uid)
                        .collect();
                    for uid in l {
                        self.fire_mark(u, uid, On::CustomEvent, ev);
                    }
                }
            }
            Op::Pick { skill, by } => {
                let l = &mut self.souls[c.caster].picks;
                l.retain(|p| p.0 != *skill);
                l.push((*skill, by));
            }
            Op::Use(s) => self.use_skill(c.caster, *s),
            Op::UseSequence => {
                let s = &mut self.souls[c.caster];
                let Some(b) = s.beast else { return };
                if !b.sequence.is_empty() {
                    let k = b.sequence[s.seq % b.sequence.len()];
                    s.seq += 1;
                    self.use_skill(c.caster, k);
                }
            }
        }
    }

    fn store(&mut self, key: i32, scope: Scope, x: f64, c: &Cx<'a>) {
        let u = if c.uid != 0 { c.owner } else { c.caster };
        self.put(u, key, scope, x, c);
    }

    // -----------------------------------------------------------------------
    // Actions insérées
    // -----------------------------------------------------------------------

    fn enqueue(&mut self, i: &'a Insert, c: &Cx<'a>) {
        let owners = match &i.who {
            Some(w) => self.aim(w, c),
            None => Group::one(if c.uid != 0 { c.owner } else { c.caster }),
        };
        let target = match &i.target {
            Some(t) => self.aim(t, c),
            None => c.targets,
        };
        let max = i.unused.as_ref().map(|v| self.val(v, c));
        for u in owners.iter() {
            let den = self.den();
            let n = den.inserts.iter().filter(|q| q.unit == u && q.what.ability == i.ability && q.what.act.is_none() == i.act.is_none()).count();
            if max.is_some_and(|m| n as f64 >= m.max(1.0)) || den.inserts.len() > 60 {
                continue;
            }
            den.order += 1;
            let order = den.order;
            let vars = i.vars.iter().map(|(k, v)| (*k, self.val(v, c))).collect();
            let born = self.souls[u].born;
            self.den().inserts.push(Queued { unit: u, born, what: i, target, cx: *c, vars, rank: (i.priority, order) });
        }
    }

    /// Joue les actions insérées, la plus prioritaire d'abord.
    pub(super) fn settle(&mut self) {
        if self.den.is_none() {
            return;
        }
        for _ in 0..80 {
            let l = &self.den().inserts;
            let Some(i) = (0..l.len()).min_by_key(|&i| l[i].rank) else {
                self.full_guests();
                if self.den().inserts.is_empty() {
                    return;
                }
                continue;
            };
            let q = self.den().inserts.remove(i);
            let u = q.unit;
            if self.souls[u].born != q.born || self.over {
                continue;
            }
            // Les râles d'agonie se jouent même vaincu.
            let last = q.what.priority <= 3;
            let ready = if self.there(u) { !self.souls[u].limbo || q.what.limbo || last } else { last };
            let ev = Ev { text: q.what.ability, ..Ev::of(u) };
            if !ready || self.flags(u) & q.what.abort != 0 || q.what.check.as_ref().is_some_and(|t| !self.test(t, &q.cx)) {
                self.emit(On::InsertAbilityAbort, u, ev);
                continue;
            }
            let den = self.den();
            let saved = (den.actor, den.inserted, den.kind, den.skill, den.targets, den.attack);
            (den.actor, den.inserted) = (u, true);
            den.targets = q.target;
            den.attack = Group::EMPTY;
            let label = if self.trace { self.label(u, q.what.ability) } else { String::new() };
            let blame = self.blame;
            if self.units[u].foe {
                self.blame = Some((u, q.what.ability));
            }
            self.look();
            self.tell(On::ListenInsertAbilityStart, ev);
            let shown = q.what.act.is_none() && (!label.is_empty() || self.units[u].foe);
            if shown {
                self.film("foe", u, label, 1);
            }
            if let Some(name) = q.what.act {
                for (k, x) in &q.vars {
                    write(&mut self.souls[u].vars, *k, *x);
                }
                self.extra_action(u, name);
            } else {
                self.cast(u, q.what.ability, q.cx.beast, q.target.get(0), q.target, &q.vars);
            }
            self.land_volley(u);
            if shown {
                self.cut();
            }
            self.emit(On::InsertAbilityFinish, u, ev);
            self.tell(On::ListenInsertAbilityFinish, ev);
            let den = self.den();
            (den.actor, den.inserted, den.kind, den.skill, den.targets, den.attack) = saved;
            self.blame = blame;
            self.look();
        }
        self.den().inserts.clear();
        self.den().snag(|| "trop d'actions insérées".into());
    }

    /// Nom de la compétence à laquelle appartient une capacité insérée.
    fn label(&self, u: usize, ability: Sym) -> String {
        let n = self.book().name(ability);
        let Some(i) = n.find("_Skill") else { return String::new() };
        let k = &n[i + 1..(i + 8).min(n.len())];
        self.souls[u]
            .beast
            .and_then(|b| b.skills.iter().find(|s| self.book().name(s.name) == k))
            .map_or(String::new(), |s| s.label.clone())
    }

    // -----------------------------------------------------------------------
    // Coups
    // -----------------------------------------------------------------------

    /// Un coup d'un ennemi.
    fn bite(&mut self, u: usize, h: &'a Hit, c: &Cx<'a>) {
        if u == NONE || !self.units[u].active || self.units[u].timer {
            return;
        }
        let a = c.caster;
        let base = match h.base {
            Base::Attack => self.prop(a, Prop::Attack),
            Base::SelfHp => self.prop(a, Prop::MaxHp),
            Base::TargetHp => self.top(u),
        };
        let power = base * self.val(&h.ratio, c) + self.val(&h.flat, c);
        let den = self.den();
        den.tune = Tune::NONE;
        let truth = h.kind == den.known.truth;
        let dot = h.kind == den.known.dot;
        let ev = Ev { el: h.el, kind: h.kind, from: a, to: u, ..Ev::of(a) };
        let out = Ev { param: u, list: Group::one(u), ..ev };
        self.emit(On::BeforeHitAll, a, out);
        self.emit(On::BeforeBeingHitAll, u, ev);
        self.emit(On::BeforeBeingHit, u, ev);
        let t = std::mem::replace(&mut self.den().tune, Tune::NONE);
        let split = self.val(&h.split, c);
        let mut dmg = power * split * t.scale;
        if !truth && !h.bare {
            let ca = self.ctx(0, a);
            let cu = self.ctx(0, u);
            if !self.is_abstract(a) {
                dmg *= (1.0 - self.stat(a, Stat::DmgDown, &ca)).max(0.05) * self.souls[a].dealt;
                dmg *= 1.0 + self.stat(a, Stat::Dmg, &ca) + t.add[Stat::Dmg as usize];
            }
            let level = if self.is_abstract(a) { 80.0 } else { self.units[a].level };
            let def = if self.units[u].foe {
                1000.0
            } else {
                (self.total(u, Scale::Def, &cu) + t.add[Stat::Def as usize]).max(0.0)
            };
            dmg *= 1.0 - def / (def + 200.0 + 10.0 * level);
            dmg *= 1.0 + self.stat(u, Stat::Vuln, &cu) + t.add[Stat::Vuln as usize];
            dmg *= (1.0 - self.stat(u, Stat::Dr, &cu)).max(0.05) * self.souls[u].taken;
            dmg *= 1.0 - self.souls[u].res[h.el as usize];
        }
        let dmg = t.fixed.unwrap_or(dmg).max(0.0);
        if self.units[u].foe {
            self.drain_foe(u, dmg);
        } else {
            let den = self.den();
            if !dot && !den.attack.has(u) {
                den.attack.push(u);
                self.emit(On::BeforeBeingAttacked, u, ev);
            }
            match self.den().volley.iter_mut().find(|v| v.0 == u) {
                Some(v) => v.1 += dmg,
                None => self.den().volley.push((u, dmg)),
            }
            self.mark("touche", u, dmg);
            self.hurt(u, dmg, 1.0);
            let e = self.den().energy * self.val(&h.energy, c);
            if e > 0.0 && !dot {
                self.give_energy(u, e, false);
            }
        }
        let ev = Ev { dmg, ..ev };
        let out = Ev { dmg, ..out };
        self.emit(On::AfterHit, a, out);
        self.emit(On::AfterBeingHit, u, ev);
        self.emit(On::AfterBeingHitAll, u, ev);
        self.tell(On::ListenAfterBeingHitAll, Ev { param: u, second: a, ..ev });
    }

    /// Fin d'une attaque : les kits des alliés réagissent une fois par allié touché.
    fn land_volley(&mut self, f: usize) {
        let l = std::mem::take(&mut self.den().volley);
        if l.is_empty() {
            return;
        }
        let n = l.len() as f64;
        for (u, dmg) in l {
            if !self.units[u].active {
                continue;
            }
            self.emit(On::AfterBeingAttacked, u, Ev::of(f));
            self.emit(On::AfterBeingAttackedEnd, u, Ev::of(f));
            self.fire(Event::Struck, u, f, dmg, 1.0, 0.0, 0);
            self.fire(Event::AllyStruck, u, f, dmg, 1.0, 0.0, 0);
        }
        self.fire(Event::FoeAttack, f, f, 1.0, 1.0, n, 0);
    }

    /// Un allié tombe pour de bon.
    pub(super) fn fall(&mut self, u: usize) {
        self.mark("terre", u, 0.0);
        self.units[u].hp = 0.0;
        self.units[u].active = false;
        self.units[u].effects.clear();
        self.units[u].shield.clear();
        if self.den.is_some() {
            self.tell(On::ListenCharacterDie, Ev { second: self.current, ..Ev::of(u) });
            self.drop_marks(u, |_| true);
        }
        if u < self.n_chars {
            self.out.allies[u].lowest_hp = 0.0;
            let (by, label) = self.blame.map_or((0, String::new()), |(f, a)| (self.units[f].foe_id, self.label(f, a)));
            self.out.falls.push(Fall { ally: u, at: self.time, by, label });
            self.lost = (0..self.n_chars).all(|i| !self.units[i].active);
        }
    }

    /// Un allié n'a plus de PV : un état peut encore le sauver.
    pub(super) fn spare(&mut self, u: usize) -> bool {
        if self.den.is_none() {
            return false;
        }
        self.units[u].hp = 0.0;
        self.souls[u].limbo = true;
        let ev = Ev::of(self.current);
        self.emit(On::BeingLimbo, u, ev);
        self.emit(On::LimboWaitHeal, u, ev);
        self.souls[u].limbo = false;
        self.units[u].hp > 0.0
    }

    /// Unité dont les PV baissent quand celle-ci est touchée.
    pub(super) fn pool(&self, f: usize) -> usize {
        match self.souls[f].main {
            m if m != NONE && self.units[m].active => m,
            _ => f,
        }
    }

    /// Retire des PV à un ennemi en respectant ses seuils. Renvoie la perte réelle.
    pub(super) fn drain_foe(&mut self, f: usize, dmg: f64) -> f64 {
        let f = self.pool(f);
        let old = self.units[f].hp;
        let mut left = dmg;
        for m in self.souls[f].marks.iter_mut().filter(|m| m.shield > 0.0) {
            let n = left.min(m.shield);
            m.shield -= n;
            left -= n;
        }
        let mut hp = old - left;
        let (by, kind) = self.den.as_ref().map_or((NONE, 0), |d| d.striker);
        let ev = Ev { param: if by == NONE { f } else { by }, from: by, kind, ..Ev::of(f) };
        if hp <= 0.0 && old > 0.0 {
            // Peut encore poser ou retirer un seuil.
            self.emit(On::BeforeMortallyWonded, f, Ev { value: left, ..ev });
        }
        let s = &self.souls[f];
        let mut locked = false;
        if let Some(x) = s.lock {
            let low = (x * self.top(f)).max(if x > 0.0 { 1.0 } else { 0.0 });
            if hp <= low {
                hp = low.min(old);
                locked = true;
            }
        }
        if self.souls[f].flags & flag::ENDURE != 0 {
            hp = hp.max(1.0f64.min(old));
        }
        self.units[f].hp = hp;
        let lost = (old.max(0.0) - hp.max(0.0)).max(0.0);
        if self.souls[f].counted && (self.units[f].elite || !self.fight.waves[self.wave].horde) {
            self.out.useful += lost;
        }
        if self.den.is_some() && lost > 0.0 {
            let value = -lost;
            self.emit(On::HPChange, f, Ev { value, ..ev });
            self.tell(On::ListenHPChange, Ev { value, ..Ev::of(f) });
        }
        if locked {
            self.emit(On::LockHPThresholdReached, f, Ev::of(f));
        }
        lost
    }

    /// Avant un coup d'un allié : réglages demandés par les états.
    pub(super) fn before_hit(&mut self, a: usize, f: usize, el: u8, kind: Sym) -> Tune {
        if self.den.is_none() {
            return Tune::NONE;
        }
        const ASK: u128 = 1 << On::BeforeBeingHitAll as u32 | 1 << On::BeforeBeingHit as u32;
        let flags = self.souls[f].flags;
        let dot = kind == self.den().known.dot;
        let mut t = Tune::NONE;
        if self.souls[f].hears & ASK != 0 || self.souls[a].hears & On::BeforeHitAll.bit() != 0 {
            self.den().tune = Tune::NONE;
            let ev = Ev { el, kind, from: a, to: f, ..Ev::of(a) };
            self.emit(On::BeforeHitAll, a, Ev { param: f, list: Group::one(f), ..ev });
            self.emit(On::BeforeBeingHitAll, f, ev);
            self.emit(On::BeforeBeingHit, f, ev);
            t = std::mem::replace(&mut self.den().tune, Tune::NONE);
        }
        if flags & flag::BLOCK != 0 || (flags & flag::BLOCK_HIT != 0 && !dot) {
            t.fixed = Some(0.0);
        }
        t
    }

    pub(super) fn after_hit(&mut self, a: usize, f: usize, el: u8, kind: Sym, dmg: f64) {
        if self.den.is_none() {
            return;
        }
        let ev = Ev { el, kind, from: a, to: f, dmg, ..Ev::of(a) };
        self.emit(On::AfterHit, a, Ev { param: f, list: Group::one(f), ..ev });
        self.emit(On::AfterHitAll, a, Ev { param: f, list: Group::one(f), ..ev });
        self.emit(On::AfterBeingHit, f, ev);
        self.emit(On::AfterBeingHitAll, f, ev);
        self.tell(On::ListenAfterBeingHitAll, Ev { param: f, second: a, ..ev });
    }

    /// Premier coup d'une attaque sur cet ennemi.
    pub(super) fn before_attack(&mut self, a: usize, f: usize, first: bool) {
        if self.den.is_none() {
            return;
        }
        if first {
            self.den().attack = Group::EMPTY;
            self.emit(On::BeforeAttack, a, Ev::of(f));
            self.tell(On::ListenBeforeAttack, Ev { list: Group::one(f), second: f, ..Ev::of(a) });
        }
        self.den().attack.push(f);
        self.emit(On::BeforeBeingAttacked, f, Ev::of(a));
    }

    pub(super) fn after_attack(&mut self, a: usize, hits: Group) {
        if self.den.is_none() {
            return;
        }
        for f in hits.iter() {
            if self.units[f].active {
                self.emit(On::AfterBeingAttacked, f, Ev::of(a));
            }
        }
        for f in hits.iter() {
            if self.units[f].active {
                self.emit(On::AfterBeingAttackedEnd, f, Ev::of(a));
            }
        }
        let ev = Ev { list: hits, second: hits.get(0), ..Ev::of(a) };
        self.emit(On::AfterAttack, a, Ev { list: hits, param: hits.get(0), ..ev });
        self.emit(On::AfterAttackEnd, a, Ev { list: hits, param: hits.get(0), ..ev });
        self.tell(On::ListenAfterAttack, ev);
        self.tell(On::ListenAfterAttackEnd, ev);
    }

    /// Un allié soigne : renvoie le soin permis par les états.
    pub(super) fn before_heal(&mut self, by: usize, u: usize) -> f64 {
        if self.den.is_none() || self.souls[u].hears & On::BeforeBeingHeal.bit() == 0 {
            return 1.0;
        }
        self.den().tune = Tune::NONE;
        self.emit(On::BeforeBeingHeal, u, Ev::of(by));
        (1.0 + std::mem::replace(&mut self.den().tune, Tune::NONE).heal).max(0.0)
    }

    /// Un allié vient de perdre des PV.
    pub(super) fn bled(&mut self, u: usize, lost: f64) {
        if self.den.is_some() && lost > 0.0 {
            let ev = Ev { value: -lost, ..Ev::of(u) };
            self.emit(On::HPChange, u, ev);
            self.tell(On::ListenHPChange, ev);
        }
    }

    pub(super) fn healed(&mut self, u: usize, got: f64) {
        if got > 0.0 && self.den.is_some() {
            let ev = Ev { value: got, ..Ev::of(u) };
            self.emit(On::HPChange, u, ev);
            self.tell(On::ListenHPChange, ev);
        }
    }

    // -----------------------------------------------------------------------
    // Robustesse
    // -----------------------------------------------------------------------

    /// Faille sans attaquant allié, ou provoquée par un script.
    fn snap(&mut self, f: usize, by: usize) {
        let a = if by < self.n_chars { by } else { self.carry };
        let el = self.units[a].el;
        let c = self.ctx(0, a);
        self.units[f].tough = 0.0;
        self.shatter(a, f, el, 1.0, true, &c);
    }

    fn chip(&mut self, f: usize, n: f64, by: usize) {
        if !self.units[f].foe || self.units[f].broken || self.units[f].max_tough <= 0.0 {
            return;
        }
        self.units[f].tough = (self.units[f].tough - n).min(self.units[f].max_tough);
        if self.units[f].tough <= 0.0 {
            self.snap(f, by);
        }
    }

    /// La barre est vide : renvoie vrai si l'ennemi n'est pas encore en faille.
    pub(super) fn withstand(&mut self, f: usize, a: usize) -> bool {
        if self.den.is_none() {
            return false;
        }
        if self.flags(f) & flag::NO_BREAK != 0 {
            self.units[f].tough = 0.0;
            return true;
        }
        if self.souls[f].bars > 1 {
            self.souls[f].bars -= 1;
            self.units[f].tough = self.units[f].max_tough;
            self.mark("barre", f, self.souls[f].bars as f64);
            self.emit(On::RedStanceBeingBreak, f, Ev::of(a));
            if self.souls[f].bars == 1 {
                self.emit(On::EnterRedStance, f, Ev::of(a));
            }
            return true;
        }
        false
    }

    pub(super) fn broke(&mut self, f: usize, a: usize) {
        if self.den.is_none() {
            return;
        }
        self.den().who_broke = a;
        let ev = Ev { from: a, ..Ev::of(a) };
        self.emit(On::BeforeBeingBreak, f, ev);
        self.emit(On::BeingBreak, f, ev);
        self.tell(On::ListenBreak, Ev { second: a, ..Ev::of(f) });
    }

    /// Fin de la faille.
    pub(super) fn mend(&mut self, f: usize) {
        if !self.units[f].broken {
            return;
        }
        let x = &mut self.units[f];
        x.broken = false;
        x.tough = x.max_tough;
        x.exo = 0.0;
        x.open = false;
        if self.den.is_some() {
            self.souls[f].bars = self.souls[f].beast.map_or(1, |b| b.bars);
            self.emit(On::EndBreak, f, Ev::of(f));
            self.tell(On::ListenEndBreak, Ev::of(f));
        }
    }

    // -----------------------------------------------------------------------
    // Arrivées et départs
    // -----------------------------------------------------------------------

    fn queue_up(&mut self, u: usize, by: usize, spot: Spot) {
        let at = self.line.iter().position(|&x| x == by);
        let i = match (spot, at) {
            (Spot::First, _) => 0,
            (Spot::Before, Some(p)) => p,
            (Spot::After, Some(p)) => p + 1,
            // Aux deux bouts, à tour de rôle.
            (Spot::Edge, Some(p)) if p * 2 >= self.line.len() => 0,
            _ => self.line.len(),
        };
        self.line.insert(i, u);
    }

    /// Place un ennemi sur le terrain. Ses capacités passives viennent ensuite.
    pub(super) fn admit(&mut self, f: &'a Foe, by: usize, spot: Spot, delay: Option<f64>) -> usize {
        // La place libérée depuis le plus longtemps : un ennemi tout juste vaincu a peut-être encore une action.
        let slot = (self.foe0..self.foe0 + FIELD)
            .filter(|&i| !self.units[i].active)
            .min_by(|&a, &b| self.souls[a].died.total_cmp(&self.souls[b].died));
        let Some(slot) = slot else { return NONE };
        self.place_foe(slot, f);
        self.line.retain(|&x| x != slot);
        self.queue_up(slot, by, spot);
        let born = self.souls[slot].born + 1;
        let beast = self.den.as_ref().and_then(|d| d.book.beasts.get(&f.id)).map(|b| &**b);
        let base_hp = self.units[slot].st.base_hp;
        let mut s = Soul { born, beast, base_hp, summoner: by, counted: by == NONE, ..Soul::new() };
        if let Some(b) = beast {
            s.vars = b.vars.clone();
            s.steps = vec![0; b.groups];
            s.bars = b.bars;
            self.units[slot].rem = GAUGE * delay.unwrap_or(b.delay);
            self.units[slot].guard = false;
            self.units[slot].quirk = Quirk::None;
            self.units[slot].phases = b.phases;
        } else if let Some(d) = delay {
            self.units[slot].rem = GAUGE * d;
        }
        self.souls[slot] = s;
        slot
    }

    /// Installe les capacités passives d'un ennemi.
    pub(super) fn awaken(&mut self, u: usize) {
        if u == NONE {
            return;
        }
        let Some(b) = self.souls[u].beast else { return };
        let skip = self.den().known.break_ability;
        for a in b.passives.iter().chain(&b.stock).filter(|a| **a != skip) {
            self.learn(u, *a, Some(b), false);
        }
        for a in b.passives.iter().filter(|a| **a != skip) {
            self.learn(u, *a, Some(b), true);
        }
    }

    pub(super) fn arrive(&mut self, new: Group) {
        for u in new.iter() {
            self.awaken(u);
        }
        for u in new.iter() {
            self.tell(On::ListenCharacterCreate, Ev::of(u));
            self.emit(On::EnterBattle, u, Ev::of(u));
        }
        self.auras();
        self.settle();
    }

    /// Fin d'un ennemi.
    pub(super) fn perish(&mut self, f: usize, by: usize, silent: bool) {
        let ev = Ev { second: by, from: by, ..Ev::of(by) };
        if !silent {
            self.emit(On::BeforeDying, f, ev);
            if self.units[f].hp > 0.0 {
                self.souls[f].limbo = false;
                return;
            }
            self.emit(On::Deathrattle, f, ev);
        }
        if !self.units[f].active {
            return;
        }
        self.units[f].active = false;
        self.souls[f].died = self.time + 1e-6 * self.den().order as f64;
        self.mark("vaincu", f, 0.0);
        self.tell(On::ListenCharacterDie, Ev { second: by, ..Ev::of(f) });
        // PV communs : le reste du groupe tombe avec le principal.
        for u in self.foe0..self.foe0 + FIELD {
            if self.units[u].active && self.souls[u].main == f && self.souls[u].tied {
                self.units[u].hp = 0.0;
            }
        }
        self.drop_marks(f, |m| m.def.flags & (flag::KEEP_DEAD | flag::RATTLE) == 0);
        for u in 0..self.units.len() {
            if u != f {
                self.drop_marks(u, |m| m.caster == f && m.def.flags & (flag::WITH_CASTER | flag::WITH_CASTER_STAGE) != 0);
            }
        }
        for s in &mut self.souls {
            if s.leader == f {
                s.leader = NONE;
            }
        }
        self.gone(f, by);
    }

    /// Ennemis sans PV : changement de phase, dernières actions, puis départ.
    pub(super) fn reap(&mut self, by: usize) {
        if self.den().reaping {
            return;
        }
        self.den().reaping = true;
        for _ in 0..60 {
            self.settle();
            let down: Vec<usize> = (self.foe0..self.foe0 + FIELD).filter(|&f| self.units[f].active && self.units[f].hp <= 0.0).collect();
            let mut fresh = false;
            for &f in &down {
                if !self.souls[f].limbo && self.units[f].active {
                    fresh = true;
                    self.souls[f].limbo = true;
                    self.emit(On::BeingLimbo, f, Ev::of(by));
                    self.emit(On::LimboWaitHeal, f, Ev::of(by));
                    self.tell(On::ListenCharacterLimbo, Ev { second: by, ..Ev::of(f) });
                }
            }
            if fresh {
                continue;
            }
            for &f in &down {
                if self.units[f].active && self.units[f].hp <= 0.0 {
                    self.perish(f, by, false);
                }
            }
            for f in self.foe0..self.foe0 + FIELD {
                if self.units[f].hp > 0.0 {
                    self.souls[f].limbo = false;
                }
            }
            if down.is_empty() && self.den().inserts.is_empty() {
                break;
            }
        }
        self.den().reaping = false;
    }

    // -----------------------------------------------------------------------
    // Tours
    // -----------------------------------------------------------------------

    pub(super) fn turn_begins(&mut self, u: usize) {
        if self.den.is_none() {
            return;
        }
        let d = self.den();
        d.fuel = FUEL;
        (d.actor, d.turn_start) = (u, true);
        self.look();
        self.tell(On::ListenTurnBegin, Ev::of(u));
        self.emit(On::Phase1, u, Ev::of(u));
        self.tell(On::ListenTurnPhase1Begin, Ev::of(u));
    }

    /// Fin de la première partie du tour : les dégâts continus sont passés.
    pub(super) fn turn_opens(&mut self, u: usize) {
        if self.den.is_none() {
            return;
        }
        self.age(u, true);
        self.tell(On::ListenBeforeTurnPhase1End, Ev::of(u));
        self.den().turn_start = false;
        self.emit(On::Phase2, u, Ev::of(u));
        self.tell(On::ListenTurnPhase2Begin, Ev::of(u));
    }

    /// Une unité contrôlée passe son tour.
    pub(super) fn dazed(&self, u: usize) -> bool {
        self.souls[u].flags & (flag::IDLE | flag::FORCE_IDLE) != 0
    }

    pub(super) fn action_begins(&mut self, u: usize) {
        if self.den.is_none() {
            return;
        }
        let ev = Ev::of(u);
        self.emit(On::ActionPhaseBegin, u, ev);
        self.tell(On::ListenActionPhaseBegin, ev);
        self.emit(On::AllowAction, u, ev);
        self.tell(On::ListenAllowAction, ev);
    }

    pub(super) fn turn_ends(&mut self, u: usize) {
        if self.den.is_none() {
            return;
        }
        if std::mem::take(&mut self.den().warded) {
            self.souls.iter_mut().for_each(|s| s.shared_ward = 0.0);
        }
        self.age(u, false);
        self.tell(On::ListenTurnEnd, Ev::of(u));
        self.den().actor = NONE;
        self.auras();
    }

    pub(super) fn skill_begins(&mut self, u: usize, kind: Sym, targets: Group) {
        if self.den.is_none() {
            return;
        }
        let d = self.den();
        (d.kind, d.targets) = (kind, targets);
        let ev = Ev { list: targets, ..Ev::of(u) };
        self.emit(On::BeforeAction, u, ev);
        self.tell(On::ListenBeforeAction, ev);
        self.emit(On::BeforeSkillUse, u, ev);
        self.tell(On::ListenBeforeSkillUse, ev);
    }

    pub(super) fn skill_ends(&mut self, u: usize, targets: Group) {
        if self.den.is_none() {
            return;
        }
        let ev = Ev { list: targets, ..Ev::of(u) };
        self.emit(On::AfterSkillUse, u, ev);
        self.tell(On::ListenAfterSkillUse, ev);
        self.emit(On::AfterAction, u, ev);
        self.tell(On::ListenAfterAction, ev);
    }

    /// Ultime d'un allié : une action insérée.
    pub(super) fn ult_begins(&mut self, u: usize) -> (bool, usize) {
        if self.den.is_none() {
            return (false, NONE);
        }
        let ev = Ev::of(u);
        let d = self.den();
        let saved = (d.inserted, d.actor);
        (d.inserted, d.actor) = (true, u);
        self.look();
        self.emit(On::BeforeUltraSkillPrepare, u, ev);
        self.emit(On::UltraSkillPrepare, u, ev);
        self.tell(On::ListenUltraSkillPrepare, ev);
        self.tell(On::ListenInsertActionStart, ev);
        saved
    }

    pub(super) fn ult_ends(&mut self, u: usize, saved: (bool, usize)) {
        if self.den.is_none() {
            return;
        }
        self.emit(On::InsertActionFinish, u, Ev::of(u));
        self.tell(On::ListenInsertActionFinish, Ev::of(u));
        let d = self.den();
        (d.inserted, d.actor) = saved;
        d.comic = false;
        self.look();
        self.settle();
    }

    /// Comicompétence jouée pendant l'Instant Aha : une action insérée elle aussi.
    pub(super) fn comic_begins(&mut self, u: usize) -> (bool, usize) {
        if self.den.is_none() {
            return (false, NONE);
        }
        let ev = Ev::of(u);
        let d = self.den();
        let saved = (d.inserted, d.actor);
        (d.inserted, d.actor, d.comic) = (true, u, true);
        self.emit(On::BeforeInsertActionPrepare, u, ev);
        self.look();
        self.tell(On::ListenInsertActionStart, ev);
        saved
    }

    pub(super) fn sp_changed(&mut self, n: f64, who: usize) {
        if self.den.is_none() {
            return;
        }
        self.den().sp_change = n;
        self.tell(On::ListenBpChange, Ev { value: n, ..Ev::of(who) });
    }

    /// Actions d'un ennemi pendant son tour.
    pub(super) fn beast_acts(&mut self, f: usize) {
        for _ in 0..4 {
            if self.over || !self.units[f].active || self.dazed(f) || self.units[f].hp <= 0.0 {
                return;
            }
            self.souls[f].acts += 1;
            self.den().fuel = FUEL;
            self.action_begins(f);
            self.decide(f);
            self.emit(On::ActionEnd, f, Ev::of(f));
            // « Une action de plus » vaut pour l'action qui vient de finir.
            let more = self.den().known.one_more;
            let again = self.has_mark(f, more, None);
            if again {
                self.drop_marks(f, |m| m.def.name == more);
            }
            self.settle();
            self.bury(NONE);
            if !again || self.units[f].broken {
                return;
            }
        }
    }

    fn decide(&mut self, f: usize) {
        let Some(b) = self.souls[f].beast else { return };
        let c = Cx {
            caster: f,
            owner: f,
            uid: 0,
            scope: NONE,
            beast: Some(b),
            target: NONE,
            targets: Group::EMPTY,
            ev: Ev::of(f),
        };
        let mut l: Vec<(f64, usize)> = (0..b.ai.len()).map(|i| (self.score(&b.ai[i], &c), i)).filter(|x| x.0 > 0.0).collect();
        l.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.cmp(&b.1)));
        for (_, i) in l {
            if self.follow(&b.ai[i], &c) {
                return;
            }
        }
        // Aucune décision possible : la première compétence offensive.
        if b.ai.is_empty() {
            let k = self.den().known.normal;
            if !b.sequence.is_empty() {
                let i = self.souls[f].seq;
                self.souls[f].seq += 1;
                self.use_skill(f, b.sequence[i % b.sequence.len()]);
            } else if let Some(s) = b.skills.iter().find(|s| s.kind == k && s.ability != 0) {
                self.use_skill(f, s.name);
            }
        }
    }

    fn score(&mut self, d: &'a Choice, c: &Cx<'a>) -> f64 {
        let mut s = d.weight;
        for (t, x) in d.score.iter() {
            if s <= 0.0 {
                return 0.0;
            }
            s *= if self.test(t, c) { *x } else { 0.0 };
        }
        s
    }

    fn follow(&mut self, d: &'a Choice, c: &Cx<'a>) -> bool {
        match &d.what {
            Plan::Do(b) => {
                self.go(b, c);
                true
            }
            Plan::Steps(k, l) => {
                let at = self.souls[c.caster].steps.get(*k).copied().unwrap_or(0);
                for i in 0..l.len() {
                    let j = (at + i) % l.len();
                    if self.score(&l[j], c) > 0.0 {
                        if let Some(s) = self.souls[c.caster].steps.get_mut(*k) {
                            *s = j + 1;
                        }
                        return self.follow(&l[j], c);
                    }
                }
                false
            }
        }
    }

    fn fits(&mut self, s: &'a Selector, u: usize, c: &Cx<'a>) -> bool {
        match s {
            Selector::Has { name, not } => self.has_mark(u, *name, None) != *not,
            Selector::In { who, not } => self.aim(who, c).has(u) != *not,
            Selector::Ids { ids, not } => ids.contains(&self.units[u].foe_id) != *not,
            Selector::All(l) => l.iter().all(|s| self.fits(s, u, c)),
            Selector::Any(l) => l.iter().any(|s| self.fits(s, u, c)),
            Selector::Rank | Selector::Free => true,
        }
    }

    fn use_skill(&mut self, f: usize, name: Sym) {
        let Some(b) = self.souls[f].beast else { return };
        let Some(s) = b.skills.iter().find(|s| s.name == name) else { return };
        let acts = self.souls[f].acts;
        let used = &mut self.souls[f].used;
        used.retain(|x| x.0 != name);
        used.push((name, acts));
        let now = self.time;
        self.souls[f].dates.retain(|x| x.0 != name);
        self.souls[f].dates.push((name, now));
        let pool = match s.reach {
            SkillReach::Enemy | SkillReach::Enemies => self.members(!self.is_dark(f)),
            SkillReach::Friend | SkillReach::Friends => self.members(self.is_dark(f)),
            SkillReach::Caster => Group::one(f),
        };
        let c = Cx {
            caster: f,
            owner: f,
            uid: 0,
            scope: NONE,
            beast: Some(b),
            target: NONE,
            targets: Group::EMPTY,
            ev: Ev::of(f),
        };
        let pick = self.souls[f].picks.iter().find(|p| p.0 == name).map(|p| p.1);
        let mut near = pool;
        if let Some(a) = &s.filter {
            near = self.aim(a, &c);
        }
        if let Some(sel) = pick {
            let mut g = Group::EMPTY;
            for u in pool.iter() {
                if self.fits(sel, u, &c) {
                    g.push(u);
                }
            }
            if g.len() > 0 {
                near = g;
            }
        }
        let target = match s.reach {
            // Un choix du joueur : son attaquant principal s'il doit désigner un allié.
            SkillReach::Enemy | SkillReach::Friend if self.is_guest(f) => {
                if near.has(self.carry) {
                    self.carry
                } else {
                    near.get(0)
                }
            }
            SkillReach::Enemy => self.lure(near, f),
            SkillReach::Friend => self.shuffled(near).get(0),
            _ => near.get(0),
        };
        let targets = match s.reach {
            SkillReach::Enemy | SkillReach::Friend => Group::one(target),
            _ => pool,
        };
        let label = if self.trace { s.label.clone() } else { String::new() };
        self.film("foe", f, label, 0);
        self.blame = self.units[f].foe.then_some((f, s.ability));
        let d = self.den();
        let saved = (d.skill, d.energy);
        (d.skill, d.energy) = (name, s.energy);
        d.attack = Group::EMPTY;
        self.skill_begins(f, s.kind, targets);
        self.cast(f, s.ability, Some(b), target, targets, &[]);
        let hits = self.den().attack;
        self.land_volley(f);
        if hits.len() > 0 {
            self.after_attack(f, Group::EMPTY);
        }
        self.skill_ends(f, targets);
        self.blame = None;
        let d = self.den();
        (d.skill, d.energy) = saved;
        self.cut();
    }

    // -----------------------------------------------------------------------
    // Intervenants
    // -----------------------------------------------------------------------

    /// Fait entrer un intervenant, sauf s'il est déjà là.
    fn invite(&mut self, id: u32, vars: Vec<(i32, f64)>, c: &Cx<'a>) -> usize {
        let Some(b) = self.book().events.get(&id) else { return NONE };
        if self.guests().any(|u| self.units[u].active && self.units[u].foe_id == id) {
            return NONE;
        }
        let Some(u) = self.guests().find(|&u| !self.units[u].active) else {
            self.den().snag(|| "trop d'intervenants".into());
            return NONE;
        };
        let mut unit = Self::blank(0);
        unit.foe_id = id;
        unit.active = true;
        unit.hp = 1.0;
        unit.st.base_hp = 1.0;
        unit.st.base_atk = b.base[0] * self.fight.guest_atk;
        unit.st.base_spd = b.base[1] * self.fight.guest_spd;
        unit.paused = b.base[1] <= 0.0;
        unit.rem = GAUGE;
        self.units[u] = unit;
        let mut s = Soul { born: self.souls[u].born + 1, beast: Some(&**b), summoner: c.caster, counted: false, ..Soul::new() };
        s.vars = b.vars.clone();
        for (k, x) in vars {
            write(&mut s.vars, k, x);
        }
        self.souls[u] = s;
        self.awaken(u);
        self.tell(On::ListenCharacterCreate, Ev::of(u));
        u
    }

    fn dismiss(&mut self, u: usize) {
        self.units[u].active = false;
        self.drop_marks(u, |_| true);
    }

    /// Tour d'un intervenant placé sur l'ordre d'action.
    pub(super) fn guest_turn(&mut self, u: usize) {
        let label = self.souls[u].beast.map_or(String::new(), |b| b.name.clone());
        self.current = u;
        self.film("event", u, label, 0);
        self.units[u].rem = GAUGE;
        self.turn_begins(u);
        self.turn_opens(u);
        self.settle();
        if self.units[u].active {
            self.action_begins(u);
            if self.souls[u].beast.is_some_and(|b| b.joins) {
                self.extra_action(u, 0);
            }
            self.emit(On::ActionEnd, u, Ev::of(u));
            self.turn_ends(u);
        }
        self.current = NONE;
        self.cut();
        self.bury(NONE);
        self.ults();
    }

    /// Action offerte à une unité ; un intervenant suit les choix du jeu automatique.
    fn extra_action(&mut self, u: usize, name: Sym) {
        let Some(b) = self.souls[u].beast else {
            if u < self.n_chars {
                self.act(u, true);
            }
            return;
        };
        let mut want = if name == 0 { self.souls[u].next } else { name };
        for _ in 0..20 {
            self.den().again = false;
            // S'il n'y a plus de bon choix, ce qui reste permis.
            let allowed = |strict: bool| {
                b.skills.iter().find(|s| {
                    let k = self.den.as_ref().unwrap().known;
                    let barred = |n: Sym, i: usize| s.kind == n && self.souls[u].no[i];
                    let v = |key: i32| self.den.as_ref().and_then(|d| d.scopes.iter().filter(|x| x.unit == u).find_map(|x| read(&x.vars, key)));
                    !(barred(k.ultra, 0) || barred(k.skill, 1) || barred(k.normal, 2))
                        && (want == 0 || s.kind != k.ultra)
                        && (!strict
                            || s.when.iter().all(|w| {
                                (v(w.0).or_else(|| read(&self.souls[u].vars, w.0)).unwrap_or(0.0) == w.1) == w.2
                            }))
                })
            };
            let pick = b.skills.iter().find(|s| s.name == want).or_else(|| allowed(true)).or_else(|| allowed(false));
            let Some(s) = pick else { return };
            self.use_skill(u, s.name);
            if !self.den().again || !self.units[u].active || self.over {
                return;
            }
            // Choix suivant : plus celui qui a ouvert le jeu.
            want = Sym::MAX;
        }
    }

    /// Jauges pleines : l'intervenant se déclenche aussitôt.
    fn full_guests(&mut self) {
        for u in self.guests() {
            let Some(b) = self.souls[u].beast else { continue };
            let cap = b.base[2];
            if self.units[u].active && cap > 0.0 && self.units[u].energy >= cap {
                self.units[u].energy = 0.0;
                if let Some(s) = b.skills.first() {
                    self.use_skill(u, s.name);
                }
            }
        }
    }

    /// Ceux qui jouent juste après cet ennemi.
    pub(super) fn followers(&self, f: usize) -> Group {
        (self.foe0..self.foe0 + FIELD).filter(|&u| self.units[u].active && self.souls[u].leader == f && !self.units[u].paused).collect()
    }

    /// États visibles d'une unité, pour l'affichage.
    pub(super) fn shown(&self, u: usize) -> Vec<(String, f64, i32, bool)> {
        let Some(d) = &self.den else { return Vec::new() };
        self.souls[u]
            .marks
            .iter()
            .filter(|m| !m.dying)
            .map(|m| {
                let bad = m.caster != u && !self.is_abstract(m.caster) && self.is_dark(m.caster) != self.is_dark(u);
                (d.book.name(m.def.name).to_string(), m.layer, m.life as i32, bad)
            })
            .collect()
    }
}

/// Même contexte, avec cette unité en paramètre.
fn with<'a>(c: &Cx<'a>, u: usize) -> Cx<'a> {
    let mut c = *c;
    (c.ev.param, c.ev.list) = (u, Group::one(u));
    c
}
