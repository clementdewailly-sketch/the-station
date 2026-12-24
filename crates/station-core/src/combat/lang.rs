//! Petit langage qui décrit le comportement des kits en combat.
//!
//! Chaque personnage, cône, ensemble de reliques ou effet de mode est écrit en
//! quelques lignes dans `catalogue/combat.txt` : compétences, effets passifs et
//! réactions aux événements. Les multiplicateurs ne sont pas recopiés : `$1`
//! renvoie au premier paramètre de la compétence, lu dans les fiches au niveau
//! de trace du joueur. Le fichier se met à jour sans changer l'app.
//!
//! La syntaxe complète est décrite dans `tools/combat/LISEZMOI.md`.

use std::collections::HashMap;
use std::sync::Arc;

use crate::error::{Error, Result};

// ---------------------------------------------------------------------------
// Étiquettes et stats
// ---------------------------------------------------------------------------

/// Étiquettes de dégâts (bits 0 à 15) et éléments (bits 16 à 22).
pub type Mask = u32;

pub mod tag {
    use super::Mask;
    pub const BASIC: Mask = 1;
    pub const SKILL: Mask = 1 << 1;
    pub const ULT: Mask = 1 << 2;
    /// Attaque de suivi.
    pub const FUA: Mask = 1 << 3;
    pub const DOT: Mask = 1 << 4;
    pub const BREAK: Mask = 1 << 5;
    pub const SUPER: Mask = 1 << 6;
    /// Dégâts additionnels : ne comptent pas comme une attaque.
    pub const ADD: Mask = 1 << 7;
    pub const MEMO: Mask = 1 << 8;
    /// Dégâts d'allégresse.
    pub const ELA: Mask = 1 << 9;
    /// Compétence d'allégresse.
    pub const ELS: Mask = 1 << 10;
    pub const TAGS: Mask = 0xffff;
    pub const ELEMENTS: Mask = !TAGS;

    pub const NAMES: [(&str, Mask); 11] = [
        ("basic", BASIC),
        ("skill", SKILL),
        ("ult", ULT),
        ("fua", FUA),
        ("dot", DOT),
        ("brk", BREAK),
        ("sb", SUPER),
        ("add", ADD),
        ("memo", MEMO),
        ("ela", ELA),
        ("els", ELS),
    ];

    pub const ELEMENT_NAMES: [&str; 7] =
        ["Physical", "Fire", "Ice", "Thunder", "Wind", "Quantum", "Imaginary"];

    /// `ANY` (255), une faiblesse à tout élément, compte pour les sept.
    pub fn element(i: u8) -> Mask {
        if i == u8::MAX { 0x7f << 16 } else { 1 << (16 + i) }
    }

    pub fn element_index(name: &str) -> Option<u8> {
        ELEMENT_NAMES.iter().position(|e| *e == name).map(|i| i as u8)
    }

    pub fn by_name(name: &str) -> Option<Mask> {
        NAMES
            .iter()
            .find(|(n, _)| *n == name)
            .map(|(_, m)| *m)
            .or_else(|| element_index(name).map(element))
    }
}

macro_rules! stats {
    ($($variant:ident $name:literal),* $(,)?) => {
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
        #[repr(u8)]
        pub enum Stat { $($variant),* }
        impl Stat {
            pub const ALL: &'static [Stat] = &[$(Stat::$variant),*];
            pub fn by_name(s: &str) -> Option<Stat> {
                Some(match s { $($name => Stat::$variant,)* _ => return None })
            }
        }
    };
}

stats! {
    // Atk, Hp, Def et Spd valent un ajout fixe ; les bases sont à part.
    Atk "atk", AtkP "atk%", Hp "hp", HpP "hp%", Def "def", DefP "def%", Spd "spd", SpdP "spd%",
    Cr "cr", Cd "cd", Dmg "dmg", Pen "pen", DefIgn "defign",
    // Sur les ennemis.
    Vuln "vuln", DefDown "defdown", ResDown "resdown", DmgDown "dmgdown",
    Be "be", Wbe "wbe", BrkDmg "brkdmg", SBreak "sbreak", NoWeak "noweak",
    Err "err", Ehr "ehr", Eres "eres", Ohb "ohb", InHeal "inheal", ShieldB "shieldb",
    // Chances de résister à un effet de contrôle.
    Steady "steady",
    True "true", Ela "elation", ElaConv "elaconv", Merry "merry", Mult "mult",
    Dr "dr", Aggro "aggro", AhaSpd "ahaspd", Exo "exo", Debt "debt",
    // La robustesse retirée compte aussi en super faille avant la rupture.
    SbAny "sbany",
    // Simple marque, sans effet chiffré.
    Mark "mark",
}

pub const N_STATS: usize = Stat::ALL.len();

// ---------------------------------------------------------------------------
// Arbre
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Who {
    Me,
    /// Le personnage à qui appartient l'unité (lui-même pour un personnage).
    Owner,
    Memo,
    /// Le personnage que l'équipe met en avant.
    Carry,
    /// Le mémosprite de l'attaquant principal.
    CarryMemo,
    /// Le deuxième attaquant, s'il existe.
    Sub,
    /// L'auteur de l'événement en cours.
    Src,
    /// La cible principale de l'action ou de l'événement.
    Tgt,
    /// L'unité examinée par un effet passif ou un filtre.
    U,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Sel {
    One(Who),
    /// Tous les alliés présents, mémosprites compris.
    Allies,
    /// Alliés sauf soi.
    Others,
    /// Personnages seulement.
    Chars,
    /// Personnages sauf soi.
    Mates,
    Memos,
    /// Soi et son mémosprite.
    Pair,
    /// L'allié qui a le moins de PV.
    Low,
    /// Le personnage le plus rapide, le plus lent.
    Fast,
    /// Les deux plus rapides.
    FastTwo,
    Slow,
    Foes,
    /// Ennemis voisins de la cible.
    Adj,
    /// Ennemis autres que la cible.
    Rest,
    /// Cible et voisins.
    Blast,
    /// Un ennemi au hasard : moyenne sur tous les ennemis présents.
    Rnd,
    /// Réparti à parts égales entre tous les ennemis.
    Split,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Op {
    Add,
    Sub,
    Mul,
    Div,
    Lt,
    Le,
    Gt,
    Ge,
    Eq,
    Ne,
    And,
    Or,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Func {
    Min,
    Max,
    Floor,
    /// Nombre d'ennemis présents.
    NFoes,
    /// Ennemis sur le point d'agir.
    NReady,
    /// PV restants, en fraction : hpp(qui).
    Hpp,
    /// PV restants du personnage le plus mal en point, en fraction.
    LowHp,
    /// Punchlines prises en compte par la compétence d'allégresse en cours.
    Taken,
    /// Dégâts de l'action qui vient de se terminer.
    Dealt,
    /// Dégâts infligés depuis le début de l'instant d'Aha.
    AhaDmg,
    MaxHp,
    CurHp,
    Atk,
    Def,
    Spd,
    BaseSpd,
    Cr,
    /// Sans les passifs qui complètent ce taux en le lisant (Score caché).
    CrBare,
    Cd,
    Be,
    Ehr,
    Eres,
    Ela,
    /// Sans la part convertie.
    ElaBase,
    Ohb,
    Energy,
    MaxEnergy,
    /// La cible est en faille.
    Broken,
    /// Nombre d'affaiblissements sur l'unité.
    NDebuff,
    NDot,
    /// Cumuls d'un effet nommé : stk(qui, nom).
    Stk,
    /// L'effet nommé est présent.
    Has,
    Eidolon,
    Trace,
    /// L'action en cours porte l'étiquette donnée.
    Is,
    /// Voie : path(qui, Nihility).
    Path,
    /// Nombre de personnages d'une voie dans l'équipe.
    NPath,
    NElement,
    /// Même élément que soi, etc. : el(qui, Fire).
    El,
    Weak,
    /// Même unité.
    Same,
    /// Personnage précis : id(qui, 1015).
    Id,
    Active,
    IsMemo,
    IsAlly,
    Punch,
    Banger,
    MaxTough,
    CarryRole,
    /// Rang d'un ennemi : 0 ordinaire, 1 élite, 2 boss.
    Rank,
    /// Un personnage donné est dans l'équipe.
    Present,
    Shielded,
}

#[derive(Debug, Clone)]
pub enum Expr {
    Num(f64),
    /// (suffixe de compétence, indice) ; 0 : la compétence en cours.
    Param(u32, u8),
    Var(u16),
    /// Valeur portée par l'événement : quantité.
    N,
    /// Poids (probabilité) de l'événement.
    W,
    /// Nombre d'ennemis touchés par l'attaque.
    NHit,
    Sp,
    /// Points de compétence disponibles après réserve pour le personnage mis en avant.
    Spare,
    SpMax,
    Time,
    Call(Func, Who, u32),
    Fn2(Func, Box<Expr>, Box<Expr>),
    Bin(Op, Box<Expr>, Box<Expr>),
    Not(Box<Expr>),
    If(Box<Expr>, Box<Expr>, Box<Expr>),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Scale {
    Atk,
    Hp,
    Def,
    /// Dégâts d'allégresse.
    Ela,
    /// Multiple des dégâts de faille de base.
    Break,
    /// Multiple des dégâts de super faille.
    Super,
    /// Valeur directe, avec multiplicateurs.
    Flat,
    /// Dégâts bruts.
    True,
}

#[derive(Debug, Clone)]
pub struct Mod {
    pub stat: Stat,
    pub mask: Mask,
    pub value: Expr,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tick {
    /// Fin du tour du porteur.
    Holder,
    /// Début du tour de l'auteur.
    Source,
}

#[derive(Debug, Clone)]
pub enum Stmt {
    Hit {
        sel: Sel,
        mult: Expr,
        scale: Scale,
        tags: Mask,
        element: Option<u8>,
        tough: Option<Expr>,
        /// Critique imposé : (taux, dégâts).
        crit: Option<(Expr, Expr)>,
        /// L'unité dont les stats servent au calcul.
        by: Who,
        /// Punchlines prises en compte (dégâts d'allégresse).
        punch: Option<Expr>,
        /// Nombre de coups identiques.
        times: Option<Expr>,
    },
    Buff {
        sel: Sel,
        filter: Option<Expr>,
        mods: Vec<Mod>,
        dur: Option<Expr>,
        tick: Tick,
        id: u16,
        max: Option<Expr>,
        add: Option<Expr>,
        chance: Option<Expr>,
        /// Un exemplaire par lanceur : deux porteurs du même cône se cumulent.
        own: bool,
        debuff: bool,
    },
    Dot {
        sel: Sel,
        id: u16,
        element: Option<u8>,
        mult: Expr,
        scale: Scale,
        dur: Expr,
        chance: Option<Expr>,
        max: Expr,
        add: Expr,
    },
    /// Déclenche aussitôt une part des dégâts continus de la cible.
    Proc { sel: Sel, frac: Expr, id: Option<u16> },
    Drop { sel: Sel, id: u16 },
    Extend { sel: Sel, id: Option<u16>, n: Expr },
    Set { var: u16, op: SetOp, value: Expr },
    If { cond: Expr, yes: Block, no: Block },
    Repeat { n: Expr, body: Block },
    Do { ab: u16 },
    Adv { sel: Sel, filter: Option<Expr>, by: Expr },
    Energy { sel: Sel, filter: Option<Expr>, n: Expr, raw: bool },
    Sp(Expr),
    SpMax(Expr),
    Heal { sel: Sel, n: Expr },
    /// `cap` : les boucliers reçus de la même source s'ajoutent jusqu'à ce total.
    Shield { sel: Sel, n: Expr, dur: Expr, id: u16, cap: Option<Expr> },
    /// Retire une part des dégâts en train d'être subis (pendant « hurting »).
    Absorb(Expr),
    /// Dégâts reportés sur une autre unité : ni réduits, ni reportés à nouveau.
    Suffer { sel: Sel, n: Expr },
    /// Retire des affaiblissements posés par l'ennemi, les plus récents d'abord.
    Cleanse { sel: Sel, n: Expr },
    /// Effets de contrôle que l'unité ignorera ; `team` : dépensé par toute
    /// l'équipe à la fin de l'action qui en a posé un.
    Ward { sel: Sel, n: Expr, team: bool },
    Lose { sel: Sel, n: Expr },
    /// Dégâts bruts du niveau lui-même : des frappes au hasard, qui n'appartiennent à personne.
    Quake { n: Expr, times: Expr },
    Punch(Expr),
    Banger { sel: Sel, filter: Option<Expr>, n: Expr, dur: Expr },
    Extra { sel: Sel },
    Summon { memo: u16 },
    Dismiss { memo: u16 },
    /// Met des unités hors du combat, ou les y remet.
    Pause { sel: Sel, on: bool },
    /// Retrait : comme une pause, et les ennemis ne peuvent plus viser ces alliés.
    Away { sel: Sel, on: bool },
    /// Relance la dernière compétence utilisée, sans son coût.
    Again { sel: Sel },
    Implant { sel: Sel, element: Option<u8>, dur: Expr },
    /// Aha joue aussitôt, avec un nombre fixe de punchlines.
    Aha { n: Expr, mult: Expr },
    /// Avance l'action d'Aha, sans déclencher de Moment d'Aha.
    AhaAdv(Expr),
    /// Fait lancer sa compétence d'allégresse à une unité.
    Els { sel: Sel, filter: Option<Expr>, n: Expr },
    /// Fait lancer son ultime à une unité, sans condition.
    FreeUlt { sel: Sel },
    /// `fixed` : robustesse retirée telle quelle, sans bonus ni super faille.
    Tough { sel: Sel, filter: Option<Expr>, n: Expr, fixed: bool },
    /// Inflige des dégâts de faille comme si l'ennemi venait d'être brisé.
    Shatter { sel: Sel, mult: Expr },
}

pub type Block = Arc<[Stmt]>;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SetOp {
    Set,
    Add,
    Sub,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum Event {
    Start,
    Wave,
    /// Début de son propre tour.
    Turn,
    TurnEnd,
    /// Début du tour d'un allié (soi compris).
    AllyTurn,
    AllyTurnEnd,
    FoeTurn,
    FoeTurnEnd,
    /// Avant une de ses propres actions.
    Before,
    AllyBefore,
    /// Après une de ses propres actions.
    Cast,
    AllyCast,
    /// Après une de ses propres attaques.
    Attack,
    AllyAttack,
    /// Un allié vient de poser une faiblesse sur un ennemi.
    Implant,
    /// Une attaque touche un ennemi pour la première fois, avant ses dégâts.
    Touch,
    /// Touché par un ennemi.
    Struck,
    AllyStruck,
    /// Un ennemi vient d'être brisé.
    Break,
    Kill,
    /// Un allié perd des PV.
    HpLoss,
    Healed,
    SpUsed,
    SpGain,
    /// Un allié vient d'infliger un affaiblissement (une fois par action).
    Debuffed,
    PunchGain,
    BangerGain,
    EnergyGain,
    AhaStart,
    AhaEnd,
    MemoGone,
    MemoCome,
    FoeAttack,
    Cycle,
    DotTick,
    /// Un allié va subir des dégâts, avant ses boucliers.
    Hurting,
    /// Un allié subit un coup fatal : le soigner ici le sauve.
    Fatal,
    /// Un allié reçoit un bouclier.
    Shielded,
}

pub const N_EVENTS: usize = 38;

const EVENTS: [(&str, Event); N_EVENTS] = [
    ("start", Event::Start),
    ("wave", Event::Wave),
    ("turn", Event::Turn),
    ("turnend", Event::TurnEnd),
    ("allyturn", Event::AllyTurn),
    ("allyturnend", Event::AllyTurnEnd),
    ("foeturn", Event::FoeTurn),
    ("foeturnend", Event::FoeTurnEnd),
    ("before", Event::Before),
    ("allybefore", Event::AllyBefore),
    ("cast", Event::Cast),
    ("allycast", Event::AllyCast),
    ("attack", Event::Attack),
    ("allyattack", Event::AllyAttack),
    ("implant", Event::Implant),
    ("touch", Event::Touch),
    ("struck", Event::Struck),
    ("allystruck", Event::AllyStruck),
    ("break", Event::Break),
    ("kill", Event::Kill),
    ("hploss", Event::HpLoss),
    ("healed", Event::Healed),
    ("spused", Event::SpUsed),
    ("spgain", Event::SpGain),
    ("debuffed", Event::Debuffed),
    ("punchgain", Event::PunchGain),
    ("bangergain", Event::BangerGain),
    ("energygain", Event::EnergyGain),
    ("ahastart", Event::AhaStart),
    ("ahaend", Event::AhaEnd),
    ("memogone", Event::MemoGone),
    ("memocome", Event::MemoCome),
    ("foeattack", Event::FoeAttack),
    ("cycle", Event::Cycle),
    ("dottick", Event::DotTick),
    ("hurting", Event::Hurting),
    ("fatal", Event::Fatal),
    ("shielded", Event::Shielded),
];

/// Condition d'activation d'un élément : eidolon ou trace majeure.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Gate {
    Always,
    Eidolon(u8),
    /// Trace majeure 1 à 3.
    Trace(u8),
    /// Nombre de pièces (ensembles de reliques).
    Pieces(u8),
}

#[derive(Debug, Clone)]
pub struct Passive {
    pub gate: Gate,
    pub mods: Vec<Mod>,
    pub sel: Sel,
    pub cond: Option<Expr>,
}

#[derive(Debug, Clone)]
pub struct Handler {
    pub gate: Gate,
    pub event: Event,
    pub cond: Option<Expr>,
    pub body: Block,
}

/// Technique utilisée juste avant le combat.
#[derive(Debug, Clone)]
pub struct Tech {
    pub kind: TechKind,
    /// Départage deux techniques qui s'excluent : la plus haute l'emporte.
    pub rank: u8,
    /// Se répète au début de chaque vague.
    pub each: bool,
    pub body: Block,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TechKind {
    /// S'ajoute à toutes les autres.
    Free,
    /// Crée une dimension : une seule à la fois.
    Zone,
    /// Attaque l'ennemi pour lancer le combat : une seule aussi.
    Hit,
}

#[derive(Debug, Clone)]
pub struct Ability {
    pub name: u16,
    pub tags: Mask,
    /// Suffixe de la compétence dans les fiches (2 pour 130802).
    pub skill: u32,
    /// Points de compétence gagnés (positif) ou dépensés (négatif).
    pub sp: Option<Expr>,
    pub energy: Option<Expr>,
    pub body: Block,
}

#[derive(Debug, Clone)]
pub struct Use {
    pub gate: Gate,
    pub ab: u16,
    pub cond: Option<Expr>,
}

/// Une unité jouable : le personnage, son mémosprite ou un compte à rebours.
#[derive(Debug, Clone, Default)]
pub struct Entity {
    pub name: u16,
    /// Ni ciblable ni soigné, sans stats propres.
    pub timer: bool,
    pub hp: Option<Expr>,
    pub spd: Option<Expr>,
    pub abilities: Vec<Ability>,
    pub uses: Vec<Use>,
    pub passives: Vec<Passive>,
    pub handlers: Vec<Handler>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Role {
    #[default]
    Dps,
    /// Attaquant secondaire : utile sans être mis en avant.
    Sub,
    Support,
    Sustain,
}

#[derive(Debug, Clone, Default)]
pub struct Script {
    pub id: u32,
    pub role: Role,
    pub main: Entity,
    pub memos: Vec<Entity>,
    pub vars: Vec<(String, Expr, Option<Expr>)>,
    /// Ressource d'ultime propre au personnage : l'énergie ordinaire n'y touche pas.
    pub special: bool,
    pub cap: Option<Expr>,
    pub overflow: Option<Expr>,
    pub ult_if: Option<Expr>,
    /// L'ultime reste utilisable pendant un état qui suspend ses tours.
    pub ult_paused: bool,
    pub techs: Vec<Tech>,
    /// Ce que le script ne reproduit pas : montré dans l'app.
    pub notes: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Kind {
    Character,
    Cone,
    Set,
    /// Effet de mode de jeu ou de boss.
    Mode,
}

pub struct Library {
    pub scripts: HashMap<(Kind, u32), Arc<Script>>,
    pub names: Names,
}

/// Noms d'effets, de compétences et de mémosprites, numérotés.
#[derive(Debug, Default, Clone)]
pub struct Names {
    list: Vec<String>,
    index: HashMap<String, u16>,
}

impl Names {
    pub fn id(&mut self, s: &str) -> u16 {
        if let Some(&i) = self.index.get(s) {
            return i;
        }
        let i = self.list.len() as u16;
        self.list.push(s.to_string());
        self.index.insert(s.to_string(), i);
        i
    }

    pub fn get(&self, i: u16) -> &str {
        self.list.get(i as usize).map_or("", String::as_str)
    }

    pub fn find(&self, s: &str) -> Option<u16> {
        self.index.get(s).copied()
    }
}

pub const BASIC: u16 = 0;
pub const SKILL: u16 = 1;
pub const ULT: u16 = 2;
pub const ELS: u16 = 3;

// ---------------------------------------------------------------------------
// Lecture
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq)]
enum Tok {
    Id(String),
    Num(f64),
    /// $1 ou $02.1
    Param(u32, u8),
    Str(String),
    Sym(&'static str),
}

struct Parser {
    toks: Vec<(Tok, u32)>,
    pos: usize,
    names: Names,
    vars: Vec<(String, Expr, Option<Expr>)>,
    /// Lecture d'un ensemble ou d'un mode : pas de compétence par défaut.
    err_id: u32,
}

fn lex(src: &str) -> Result<Vec<(Tok, u32)>> {
    const SYMS: [&str; 25] = [
        "<=", ">=", "==", "!=", "&&", "||", "+=", "-=", "{", "}", "(", ")", ",", "+", "-", "*", "/", "<", ">", "=",
        "!", "?", ":", ".", ";",
    ];
    let mut out = Vec::new();
    for (n, line) in src.lines().enumerate() {
        let n = n as u32 + 1;
        let line = match line.find('#') {
            Some(i) => &line[..i],
            None => line,
        };
        let b = line.as_bytes();
        let mut i = 0;
        while i < b.len() {
            let c = b[i] as char;
            if c.is_whitespace() {
                i += 1;
            } else if c == '"' {
                let end = line[i + 1..].find('"').ok_or_else(|| bad(n, "guillemet non fermé"))?;
                out.push((Tok::Str(line[i + 1..i + 1 + end].to_string()), n));
                i += end + 2;
            } else if c.is_ascii_digit() {
                let s = i;
                while i < b.len() && (b[i].is_ascii_digit() || b[i] == b'.') {
                    i += 1;
                }
                let v: f64 = line[s..i].parse().map_err(|_| bad(n, "nombre illisible"))?;
                if i < b.len() && b[i] == b'%' {
                    i += 1;
                    out.push((Tok::Num(v / 100.0), n));
                } else {
                    out.push((Tok::Num(v), n));
                }
            } else if c == '$' {
                let s = i + 1;
                i = s;
                while i < b.len() && b[i].is_ascii_digit() {
                    i += 1;
                }
                let a: u32 = line[s..i].parse().map_err(|_| bad(n, "paramètre illisible"))?;
                if i + 1 < b.len() && b[i] == b'.' && b[i + 1].is_ascii_digit() {
                    let s = i + 1;
                    i = s;
                    while i < b.len() && b[i].is_ascii_digit() {
                        i += 1;
                    }
                    let p: u8 = line[s..i].parse().map_err(|_| bad(n, "paramètre illisible"))?;
                    out.push((Tok::Param(a, p), n));
                } else {
                    out.push((Tok::Param(0, a as u8), n));
                }
            } else if c.is_ascii_alphabetic() || c == '_' {
                let s = i;
                while i < b.len() && (b[i].is_ascii_alphanumeric() || b[i] == b'_') {
                    i += 1;
                }
                if i < b.len() && b[i] == b'%' {
                    i += 1;
                }
                out.push((Tok::Id(line[s..i].to_string()), n));
            } else {
                let sym = SYMS
                    .iter()
                    .find(|s| line[i..].starts_with(**s))
                    .ok_or_else(|| bad(n, &format!("caractère inattendu : {c}")))?;
                out.push((Tok::Sym(sym), n));
                i += sym.len();
            }
        }
    }
    Ok(out)
}

fn bad(line: u32, what: &str) -> Error {
    Error::Catalogue(format!("combat.txt, ligne {line} : {what}"))
}

/// Lit la bibliothèque complète.
pub fn parse(src: &str) -> Result<Library> {
    let mut names = Names::default();
    for n in ["basic", "skill", "ult", "els"] {
        names.id(n);
    }
    let mut p = Parser { toks: lex(src)?, pos: 0, names, vars: Vec::new(), err_id: 0 };
    let mut scripts = HashMap::new();
    while p.pos < p.toks.len() {
        let kind = match p.ident()?.as_str() {
            "char" => Kind::Character,
            "cone" => Kind::Cone,
            "set" => Kind::Set,
            "mode" => Kind::Mode,
            other => return Err(p.fail(&format!("bloc inconnu : {other}"))),
        };
        // Plusieurs identifiants peuvent partager le même comportement.
        let mut ids = Vec::new();
        while let Some(Tok::Num(v)) = p.peek() {
            ids.push(*v as u32);
            p.pos += 1;
        }
        let Some(&first) = ids.first() else { return Err(p.fail("identifiant attendu")) };
        p.err_id = first;
        p.vars = Vec::new();
        let mut s = Script { id: first, ..Default::default() };
        p.script(&mut s)?;
        s.vars = std::mem::take(&mut p.vars);
        for id in ids {
            let s = Script { id, ..s.clone() };
            if scripts.insert((kind, id), Arc::new(s)).is_some() {
                return Err(p.fail(&format!("{id} décrit deux fois")));
            }
        }
    }
    Ok(Library { scripts, names: p.names })
}

impl Parser {
    fn line(&self) -> u32 {
        self.toks.get(self.pos.min(self.toks.len().saturating_sub(1))).map_or(0, |t| t.1)
    }

    fn fail(&self, what: &str) -> Error {
        bad(self.line(), &format!("{what} (bloc {})", self.err_id))
    }

    fn peek(&self) -> Option<&Tok> {
        self.toks.get(self.pos).map(|t| &t.0)
    }

    fn is_sym(&self, s: &str) -> bool {
        matches!(self.peek(), Some(Tok::Sym(x)) if *x == s)
    }

    fn eat(&mut self, s: &str) -> bool {
        let ok = self.is_sym(s);
        if ok {
            self.pos += 1;
        }
        ok
    }

    fn need(&mut self, s: &str) -> Result<()> {
        if self.eat(s) {
            Ok(())
        } else {
            Err(self.fail(&format!("« {s} » attendu, trouvé {:?}", self.peek())))
        }
    }

    fn is_word(&self, s: &str) -> bool {
        matches!(self.peek(), Some(Tok::Id(x)) if x == s)
    }

    fn word(&mut self, s: &str) -> bool {
        let ok = self.is_word(s);
        if ok {
            self.pos += 1;
        }
        ok
    }

    fn ident(&mut self) -> Result<String> {
        match self.peek() {
            Some(Tok::Id(s)) => {
                let s = s.clone();
                self.pos += 1;
                Ok(s)
            }
            other => Err(self.fail(&format!("mot attendu, trouvé {other:?}"))),
        }
    }

    fn name(&mut self) -> Result<u16> {
        let s = self.ident()?;
        Ok(self.names.id(&s))
    }

    fn script(&mut self, s: &mut Script) -> Result<()> {
        self.need("{")?;
        self.declare();
        let mut main = Entity::default();
        self.items(&mut main, Some(s), Gate::Always)?;
        s.main = main;
        Ok(())
    }

    /// Repère les variables du bloc, utilisables avant leur déclaration.
    fn declare(&mut self) {
        let mut depth = 1;
        let mut i = self.pos;
        while depth > 0 && i + 1 < self.toks.len() {
            match (&self.toks[i].0, &self.toks[i + 1].0) {
                (Tok::Sym("{"), _) => depth += 1,
                (Tok::Sym("}"), _) => depth -= 1,
                (Tok::Id(v), Tok::Id(n)) if v == "var" => self.vars.push((n.clone(), Expr::Num(0.0), None)),
                _ => {}
            }
            i += 1;
        }
    }

    /// Éléments d'une entité jusqu'à l'accolade fermante.
    fn items(&mut self, ent: &mut Entity, mut top: Option<&mut Script>, gate: Gate) -> Result<()> {
        loop {
            if self.eat("}") {
                return Ok(());
            }
            if self.eat(";") {
                continue;
            }
            // 2 { … } et 4 { … } : effets d'ensemble.
            if let Some(Tok::Num(v)) = self.peek() {
                let v = *v as u8;
                self.pos += 1;
                self.need("{")?;
                self.items(ent, top.as_deref_mut(), Gate::Pieces(v))?;
                continue;
            }
            let w = self.ident()?;
            match w.as_str() {
                "e1" | "e2" | "e4" | "e6" => {
                    let n = w.as_bytes()[1] - b'0';
                    self.need("{")?;
                    self.items(ent, top.as_deref_mut(), Gate::Eidolon(n))?;
                }
                "t1" | "t2" | "t3" => {
                    let n = w.as_bytes()[1] - b'0';
                    self.need("{")?;
                    self.items(ent, top.as_deref_mut(), Gate::Trace(n))?;
                }
                "var" => {
                    let n = self.ident()?;
                    let init = if self.eat("=") { self.expr()? } else { Expr::Num(0.0) };
                    let max = if self.word("max") { Some(self.expr()?) } else { None };
                    if self.vars.iter().filter(|v| v.0 == n).count() != 1 {
                        return Err(self.fail(&format!("variable {n} déclarée deux fois")));
                    }
                    if let Some(v) = self.vars.iter_mut().find(|v| v.0 == n) {
                        (v.1, v.2) = (init, max);
                    }
                }
                "pass" => {
                    let mods = self.mods()?;
                    let sel = if self.word("to") { self.sel()? } else { Sel::One(Who::Me) };
                    let cond = self.cond()?;
                    ent.passives.push(Passive { gate, mods, sel, cond });
                }
                "on" => {
                    let e = self.ident()?;
                    let event = EVENTS
                        .iter()
                        .find(|(n, _)| *n == e)
                        .map(|(_, e)| *e)
                        .ok_or_else(|| self.fail(&format!("événement inconnu : {e}")))?;
                    let cond = self.cond()?;
                    let body = self.block()?;
                    ent.handlers.push(Handler { gate, event, cond, body });
                }
                "use" => {
                    let ab = self.name()?;
                    let cond = self.cond()?;
                    ent.uses.push(Use { gate, ab, cond });
                }
                "ab" | "basic" | "skill" | "ult" | "els" => {
                    let (name, mut tags, mut skill) = match w.as_str() {
                        "basic" => (BASIC, tag::BASIC, 1),
                        "skill" => (SKILL, tag::SKILL, 2),
                        "ult" => (ULT, tag::ULT, 3),
                        "els" => (ELS, tag::ELS | tag::ELA, 20),
                        _ => (self.name()?, 0, 0),
                    };
                    let (mut sp, mut energy) = (None, None);
                    loop {
                        if self.word("sp") {
                            sp = Some(self.expr()?);
                        } else if self.word("en") {
                            energy = Some(self.expr()?);
                        } else if let Some(&Tok::Param(0, n)) = self.peek() {
                            skill = n as u32;
                            self.pos += 1;
                        } else if let Some(&Tok::Num(n)) = self.peek() {
                            skill = n as u32;
                            self.pos += 1;
                        } else if self.is_sym("{") {
                            break;
                        } else {
                            let t = self.ident()?;
                            tags |= tag::by_name(&t).ok_or_else(|| self.fail(&format!("étiquette inconnue : {t}")))?;
                        }
                    }
                    if gate != Gate::Always {
                        return Err(self.fail("une compétence ne peut pas dépendre d'un eidolon : utiliser e(n)"));
                    }
                    let body = self.block()?;
                    ent.abilities.push(Ability { name, tags, skill, sp, energy, body });
                }
                _ => {
                    let Some(s) = top.as_deref_mut() else { return Err(self.fail(&format!("élément inconnu : {w}"))) };
                    match w.as_str() {
                        "role" => {
                            s.role = match self.ident()?.as_str() {
                                "dps" => Role::Dps,
                                "sub" => Role::Sub,
                                "support" => Role::Support,
                                "sustain" => Role::Sustain,
                                r => return Err(self.fail(&format!("rôle inconnu : {r}"))),
                            }
                        }
                        "special" => s.special = true,
                        "cap" => s.cap = Some(self.expr()?),
                        "over" => s.overflow = Some(self.expr()?),
                        "ultpaused" => s.ult_paused = true,
                        "ultif" => s.ult_if = Some(self.expr()?),
                        "tech" => {
                            let kind = if self.word("zone") {
                                TechKind::Zone
                            } else if self.word("hit") {
                                TechKind::Hit
                            } else {
                                TechKind::Free
                            };
                            let rank = if self.word("first") { 1 } else { 0 };
                            let each = self.word("each");
                            s.techs.push(Tech { kind, rank, each, body: self.block()? });
                        }
                        "note" => match self.peek() {
                            Some(Tok::Str(t)) => {
                                s.notes.push(t.clone());
                                self.pos += 1;
                            }
                            _ => return Err(self.fail("texte attendu après note")),
                        },
                        "memo" | "timer" => {
                            let mut m = Entity { name: self.name()?, timer: w == "timer", ..Default::default() };
                            loop {
                                if self.word("hp") {
                                    m.hp = Some(self.expr()?);
                                } else if self.word("spd") {
                                    m.spd = Some(self.expr()?);
                                } else {
                                    break;
                                }
                            }
                            self.need("{")?;
                            self.items(&mut m, None, Gate::Always)?;
                            s.memos.push(m);
                        }
                        _ => return Err(self.fail(&format!("élément inconnu : {w}"))),
                    }
                }
            }
        }
    }

    fn cond(&mut self) -> Result<Option<Expr>> {
        if self.word("if") {
            Ok(Some(self.expr()?))
        } else {
            Ok(None)
        }
    }

    fn block(&mut self) -> Result<Block> {
        self.need("{")?;
        let mut out = Vec::new();
        loop {
            if self.eat("}") {
                return Ok(out.into());
            }
            if self.eat(";") {
                continue;
            }
            out.push(self.stmt()?);
        }
    }

    /// Liste d'effets : `atk% 0.4, cd.fua 0.2`.
    fn mods(&mut self) -> Result<Vec<Mod>> {
        let mut out = Vec::new();
        loop {
            let s = self.ident()?;
            let stat = Stat::by_name(&s).ok_or_else(|| self.fail(&format!("stat inconnue : {s}")))?;
            let mut mask = 0;
            if self.eat(".") {
                loop {
                    let t = self.ident()?;
                    mask |= tag::by_name(&t).ok_or_else(|| self.fail(&format!("étiquette inconnue : {t}")))?;
                    // « + » suivi d'une étiquette prolonge la liste.
                    let more = self.is_sym("+")
                        && matches!(self.toks.get(self.pos + 1), Some((Tok::Id(n), _)) if tag::by_name(n).is_some());
                    if !more {
                        break;
                    }
                    self.pos += 1;
                }
            }
            let value = if stat == Stat::Mark { Expr::Num(1.0) } else { self.expr()? };
            out.push(Mod { stat, mask, value });
            if !self.eat(",") {
                return Ok(out);
            }
        }
    }

    fn who_opt(s: &str) -> Option<Who> {
        Some(match s {
            "self" => Who::Me,
            "owner" => Who::Owner,
            "mem" => Who::Memo,
            "carry" => Who::Carry,
            "cmem" => Who::CarryMemo,
            "sub" => Who::Sub,
            "src" => Who::Src,
            "tgt" | "one" => Who::Tgt,
            "u" => Who::U,
            _ => return None,
        })
    }

    fn sel(&mut self) -> Result<Sel> {
        let s = self.ident()?;
        Ok(match s.as_str() {
            "allies" => Sel::Allies,
            "others" => Sel::Others,
            "chars" => Sel::Chars,
            "mates" => Sel::Mates,
            "memos" => Sel::Memos,
            "pair" => Sel::Pair,
            "low" => Sel::Low,
            "fast" => Sel::Fast,
            "fasttwo" => Sel::FastTwo,
            "slow" => Sel::Slow,
            "foes" => Sel::Foes,
            "adj" => Sel::Adj,
            "rest" => Sel::Rest,
            "blast" => Sel::Blast,
            "rnd" => Sel::Rnd,
            "split" => Sel::Split,
            s => Sel::One(Self::who_opt(s).ok_or_else(|| self.fail(&format!("cible inconnue : {s}")))?),
        })
    }

    fn filter(&mut self) -> Result<Option<Expr>> {
        if self.word("where") {
            Ok(Some(self.expr()?))
        } else {
            Ok(None)
        }
    }

    fn element(&mut self) -> Result<u8> {
        let e = self.ident()?;
        tag::element_index(&e).ok_or_else(|| self.fail(&format!("élément inconnu : {e}")))
    }

    fn scale(&mut self) -> Result<Scale> {
        let s = self.ident()?;
        Ok(match s.as_str() {
            "atk" => Scale::Atk,
            "hp" => Scale::Hp,
            "def" => Scale::Def,
            "ela" => Scale::Ela,
            "brk" => Scale::Break,
            "sb" => Scale::Super,
            "flat" => Scale::Flat,
            "true" => Scale::True,
            s => return Err(self.fail(&format!("échelle inconnue : {s}"))),
        })
    }

    fn stmt(&mut self) -> Result<Stmt> {
        let w = self.ident()?;
        Ok(match w.as_str() {
            "hit" => {
                let sel = self.sel()?;
                let mult = self.expr()?;
                let scale = self.scale()?;
                let (mut tags, mut element, mut tough, mut crit, mut by, mut punch, mut times) =
                    (0, None, None, None, Who::Me, None, None);
                loop {
                    if self.word("as") {
                        loop {
                            let t = self.ident()?;
                            tags |= tag::by_name(&t).ok_or_else(|| self.fail(&format!("étiquette inconnue : {t}")))?;
                            if !self.eat("+") {
                                break;
                            }
                        }
                    } else if self.word("el") {
                        element = Some(self.element()?);
                    } else if self.word("t") {
                        tough = Some(self.expr()?);
                    } else if self.word("crit") {
                        let r = self.expr()?;
                        self.need(",")?;
                        crit = Some((r, self.expr()?));
                    } else if self.word("by") {
                        let s = self.ident()?;
                        by = Self::who_opt(&s).ok_or_else(|| self.fail("unité attendue après by"))?;
                    } else if self.word("punch") {
                        punch = Some(self.expr()?);
                    } else if self.word("x") {
                        times = Some(self.expr()?);
                    } else {
                        break;
                    }
                }
                Stmt::Hit { sel, mult, scale, tags, element, tough, crit, by, punch, times }
            }
            "buff" | "debuff" => {
                let sel = self.sel()?;
                let filter = self.filter()?;
                let line = self.line();
                let mods = self.mods()?;
                let (mut dur, mut tick, mut id, mut max, mut add, mut chance) =
                    (None, Tick::Holder, None, None, None, None);
                let mut own = false;
                loop {
                    if self.word("dur") {
                        dur = Some(self.expr()?);
                    } else if self.word("own") {
                        own = true;
                    } else if self.word("srctick") {
                        tick = Tick::Source;
                    } else if self.word("id") {
                        id = Some(self.name()?);
                    } else if self.word("max") {
                        max = Some(self.expr()?);
                    } else if self.word("add") {
                        add = Some(self.expr()?);
                    } else if self.word("chance") {
                        chance = Some(self.expr()?);
                    } else {
                        break;
                    }
                }
                let id = match id {
                    Some(i) => i,
                    None => self.names.id(&format!("_{line}_{}", self.pos)),
                };
                Stmt::Buff { sel, filter, mods, dur, tick, id, max, add, chance, own, debuff: w == "debuff" }
            }
            "dot" => {
                let sel = self.sel()?;
                let id = self.name()?;
                let mult = self.expr()?;
                let scale = self.scale()?;
                let (mut element, mut dur, mut chance, mut max, mut add) =
                    (None, Expr::Num(2.0), None, Expr::Num(1.0), Expr::Num(1.0));
                loop {
                    if self.word("el") {
                        element = Some(self.element()?);
                    } else if self.word("dur") {
                        dur = self.expr()?;
                    } else if self.word("chance") {
                        chance = Some(self.expr()?);
                    } else if self.word("max") {
                        max = self.expr()?;
                    } else if self.word("add") {
                        add = self.expr()?;
                    } else {
                        break;
                    }
                }
                Stmt::Dot { sel, id, element, mult, scale, dur, chance, max, add }
            }
            "proc" => {
                let sel = self.sel()?;
                let frac = self.expr()?;
                let id = if self.word("id") { Some(self.name()?) } else { None };
                Stmt::Proc { sel, frac, id }
            }
            "drop" => Stmt::Drop { sel: self.sel()?, id: self.name()? },
            "extend" => {
                let sel = self.sel()?;
                let id = if self.word("id") { Some(self.name()?) } else { None };
                Stmt::Extend { sel, id, n: self.expr()? }
            }
            "if" => {
                let cond = self.expr()?;
                let yes = self.block()?;
                let no = if self.word("else") {
                    if self.is_word("if") {
                        vec![self.stmt()?].into()
                    } else {
                        self.block()?
                    }
                } else {
                    Vec::new().into()
                };
                Stmt::If { cond, yes, no }
            }
            "repeat" => Stmt::Repeat { n: self.expr()?, body: self.block()? },
            "do" => Stmt::Do { ab: self.name()? },
            "adv" => {
                let sel = self.sel()?;
                let filter = self.filter()?;
                Stmt::Adv { sel, filter, by: self.expr()? }
            }
            "energy" => {
                let sel = self.sel()?;
                let filter = self.filter()?;
                let n = self.expr()?;
                Stmt::Energy { sel, filter, n, raw: self.word("raw") }
            }
            "sp" => Stmt::Sp(self.expr()?),
            "spmax" => Stmt::SpMax(self.expr()?),
            "heal" => Stmt::Heal { sel: self.sel()?, n: self.expr()? },
            "shield" => {
                let sel = self.sel()?;
                let n = self.expr()?;
                let dur = if self.word("dur") { self.expr()? } else { Expr::Num(2.0) };
                let cap = if self.word("cap") { Some(self.expr()?) } else { None };
                Stmt::Shield { sel, n, dur, cap, id: self.names.id(&format!("bouclier{}", self.err_id)) }
            }
            "absorb" => Stmt::Absorb(self.expr()?),
            "suffer" => Stmt::Suffer { sel: self.sel()?, n: self.expr()? },
            "cleanse" => Stmt::Cleanse { sel: self.sel()?, n: self.expr()? },
            "ward" => Stmt::Ward { sel: self.sel()?, n: self.expr()?, team: self.word("team") },
            "quake" => {
                let n = self.expr()?;
                Stmt::Quake { n, times: if self.word("x") { self.expr()? } else { Expr::Num(1.0) } }
            }
            "lose" => Stmt::Lose { sel: self.sel()?, n: self.expr()? },
            "punch" => Stmt::Punch(self.expr()?),
            "banger" => {
                let sel = self.sel()?;
                let filter = self.filter()?;
                let n = self.expr()?;
                let dur = if self.word("dur") { self.expr()? } else { Expr::Num(2.0) };
                Stmt::Banger { sel, filter, n, dur }
            }
            "extra" => Stmt::Extra { sel: self.sel()? },
            "summon" => Stmt::Summon { memo: self.name()? },
            "dismiss" => Stmt::Dismiss { memo: self.name()? },
            "pause" => Stmt::Pause { sel: self.sel()?, on: true },
            "retire" => Stmt::Away { sel: self.sel()?, on: true },
            "rejoin" => Stmt::Away { sel: self.sel()?, on: false },
            "resume" => Stmt::Pause { sel: self.sel()?, on: false },
            "again" => Stmt::Again { sel: self.sel()? },
            "implant" => {
                let sel = self.sel()?;
                // « any » : faiblesse à tous les éléments.
                let element = match self.word("el") {
                    true if self.word("any") => Some(255),
                    true => Some(self.element()?),
                    false => None,
                };
                let dur = if self.word("dur") { self.expr()? } else { Expr::Num(2.0) };
                Stmt::Implant { sel, element, dur }
            }
            "aha" => {
                let n = self.expr()?;
                let mult = if self.word("mult") { self.expr()? } else { Expr::Num(1.0) };
                Stmt::Aha { n, mult }
            }
            "ahaadv" => Stmt::AhaAdv(self.expr()?),
            "useels" => Stmt::Els { sel: self.sel()?, filter: self.filter()?, n: self.expr()? },
            "freeult" => Stmt::FreeUlt { sel: self.sel()? },
            "tough" => Stmt::Tough { sel: self.sel()?, filter: self.filter()?, n: self.expr()?, fixed: self.word("fixed") },
            "shatter" => Stmt::Shatter { sel: self.sel()?, mult: self.expr()? },
            v => {
                let Some(var) = self.vars.iter().position(|x| x.0 == v) else {
                    return Err(self.fail(&format!("instruction ou variable inconnue : {v}")));
                };
                let op = if self.eat("=") {
                    SetOp::Set
                } else if self.eat("+=") {
                    SetOp::Add
                } else if self.eat("-=") {
                    SetOp::Sub
                } else {
                    return Err(self.fail("affectation attendue"));
                };
                Stmt::Set { var: var as u16, op, value: self.expr()? }
            }
        })
    }

    // Expressions, par priorité croissante.
    fn expr(&mut self) -> Result<Expr> {
        let c = self.or()?;
        if self.eat("?") {
            let a = self.expr()?;
            self.need(":")?;
            let b = self.expr()?;
            return Ok(Expr::If(c.into(), a.into(), b.into()));
        }
        Ok(c)
    }

    fn or(&mut self) -> Result<Expr> {
        let mut a = self.and()?;
        while self.eat("||") {
            a = Expr::Bin(Op::Or, a.into(), self.and()?.into());
        }
        Ok(a)
    }

    fn and(&mut self) -> Result<Expr> {
        let mut a = self.cmp()?;
        while self.eat("&&") {
            a = Expr::Bin(Op::And, a.into(), self.cmp()?.into());
        }
        Ok(a)
    }

    fn cmp(&mut self) -> Result<Expr> {
        let a = self.sum()?;
        for (s, op) in
            [("<=", Op::Le), (">=", Op::Ge), ("==", Op::Eq), ("!=", Op::Ne), ("<", Op::Lt), (">", Op::Gt)]
        {
            if self.eat(s) {
                return Ok(Expr::Bin(op, a.into(), self.sum()?.into()));
            }
        }
        Ok(a)
    }

    fn sum(&mut self) -> Result<Expr> {
        let mut a = self.product()?;
        loop {
            if self.eat("+") {
                a = Expr::Bin(Op::Add, a.into(), self.product()?.into());
            } else if self.eat("-") {
                a = Expr::Bin(Op::Sub, a.into(), self.product()?.into());
            } else {
                return Ok(a);
            }
        }
    }

    fn product(&mut self) -> Result<Expr> {
        let mut a = self.unary()?;
        loop {
            if self.eat("*") {
                a = Expr::Bin(Op::Mul, a.into(), self.unary()?.into());
            } else if self.eat("/") {
                a = Expr::Bin(Op::Div, a.into(), self.unary()?.into());
            } else {
                return Ok(a);
            }
        }
    }

    fn unary(&mut self) -> Result<Expr> {
        if self.eat("!") {
            return Ok(Expr::Not(self.unary()?.into()));
        }
        if self.eat("-") {
            return Ok(Expr::Bin(Op::Sub, Expr::Num(0.0).into(), self.unary()?.into()));
        }
        self.atom()
    }

    fn who(&mut self) -> Result<Who> {
        let s = self.ident()?;
        Self::who_opt(&s).ok_or_else(|| self.fail(&format!("unité inconnue : {s}")))
    }

    fn atom(&mut self) -> Result<Expr> {
        if self.eat("(") {
            let e = self.expr()?;
            self.need(")")?;
            return Ok(e);
        }
        match self.peek().cloned() {
            Some(Tok::Num(v)) => {
                self.pos += 1;
                Ok(Expr::Num(v))
            }
            Some(Tok::Param(s, i)) => {
                self.pos += 1;
                Ok(Expr::Param(s, i))
            }
            Some(Tok::Id(s)) => {
                self.pos += 1;
                if self.is_sym("(") {
                    return self.call(&s);
                }
                if let Some(v) = self.vars.iter().position(|x| x.0 == s) {
                    return Ok(Expr::Var(v as u16));
                }
                // qui.stat
                if let Some(w) = Self::who_opt(&s) {
                    self.need(".")?;
                    let f = self.ident()?;
                    let func = Self::unit_func(&f).ok_or_else(|| self.fail(&format!("propriété inconnue : {f}")))?;
                    return Ok(Expr::Call(func, w, 0));
                }
                Ok(match s.as_str() {
                    "n" => Expr::N,
                    "w" => Expr::W,
                    "nhit" => Expr::NHit,
                    "sp" => Expr::Sp,
                    "spare" => Expr::Spare,
                    "spmax" => Expr::SpMax,
                    "time" => Expr::Time,
                    "nready" => Expr::Call(Func::NReady, Who::Me, 0),
                    "nfoes" => Expr::Call(Func::NFoes, Who::Me, 0),
                    "lowhp" => Expr::Call(Func::LowHp, Who::Me, 0),
                    "taken" => Expr::Call(Func::Taken, Who::Me, 0),
                    "dealt" => Expr::Call(Func::Dealt, Who::Me, 0),
                    "ahadmg" => Expr::Call(Func::AhaDmg, Who::Me, 0),
                    "punch" => Expr::Call(Func::Punch, Who::Me, 0),
                    _ => return Err(self.fail(&format!("valeur inconnue : {s}"))),
                })
            }
            other => Err(self.fail(&format!("valeur attendue, trouvé {other:?}"))),
        }
    }

    fn unit_func(s: &str) -> Option<Func> {
        Some(match s {
            "hpp" => Func::Hpp,
            "hp" => Func::MaxHp,
            "curhp" => Func::CurHp,
            "atk" => Func::Atk,
            "def" => Func::Def,
            "spd" => Func::Spd,
            "basespd" => Func::BaseSpd,
            "cr" => Func::Cr,
            "crbare" => Func::CrBare,
            "cd" => Func::Cd,
            "be" => Func::Be,
            "ehr" => Func::Ehr,
            "eres" => Func::Eres,
            "elation" => Func::Ela,
            "elabase" => Func::ElaBase,
            "ohb" => Func::Ohb,
            "energy" => Func::Energy,
            "maxenergy" => Func::MaxEnergy,
            "broken" => Func::Broken,
            "ndebuff" => Func::NDebuff,
            "ndot" => Func::NDot,
            "active" => Func::Active,
            "ismemo" => Func::IsMemo,
            "isally" => Func::IsAlly,
            "banger" => Func::Banger,
            "maxtough" => Func::MaxTough,
            "isdps" => Func::CarryRole,
            "rank" => Func::Rank,
            "shielded" => Func::Shielded,
            _ => return None,
        })
    }

    fn call(&mut self, f: &str) -> Result<Expr> {
        self.need("(")?;
        let e = match f {
            "min" | "max" => {
                let a = self.expr()?;
                self.need(",")?;
                let b = self.expr()?;
                Expr::Fn2(if f == "min" { Func::Min } else { Func::Max }, a.into(), b.into())
            }
            "floor" => Expr::Fn2(Func::Floor, self.expr()?.into(), Expr::Num(0.0).into()),
            "e" | "tr" => {
                let Some(Tok::Num(v)) = self.peek().cloned() else { return Err(self.fail("rang attendu")) };
                self.pos += 1;
                Expr::Call(if f == "e" { Func::Eidolon } else { Func::Trace }, Who::Me, v as u32)
            }
            "is" => {
                let mut m = 0;
                loop {
                    let t = self.ident()?;
                    m |= tag::by_name(&t).ok_or_else(|| self.fail(&format!("étiquette inconnue : {t}")))?;
                    if !self.eat("+") {
                        break;
                    }
                }
                Expr::Call(Func::Is, Who::Me, m)
            }
            "stk" | "has" => {
                let w = self.who()?;
                self.need(",")?;
                let id = self.name()?;
                Expr::Call(if f == "stk" { Func::Stk } else { Func::Has }, w, id as u32)
            }
            "path" => {
                let w = self.who()?;
                self.need(",")?;
                let p = self.ident()?;
                Expr::Call(Func::Path, w, path_index(&p).ok_or_else(|| self.fail("voie inconnue"))?)
            }
            "npath" => {
                let p = self.ident()?;
                Expr::Call(Func::NPath, Who::Me, path_index(&p).ok_or_else(|| self.fail("voie inconnue"))?)
            }
            "present" => {
                let Some(Tok::Num(v)) = self.peek().cloned() else { return Err(self.fail("numéro attendu")) };
                self.pos += 1;
                Expr::Call(Func::Present, Who::Me, v as u32)
            }
            "nelement" => Expr::Call(Func::NElement, Who::Me, self.element()? as u32),
            "el" | "weak" => {
                let w = self.who()?;
                self.need(",")?;
                Expr::Call(if f == "el" { Func::El } else { Func::Weak }, w, self.element()? as u32)
            }
            "same" => {
                let a = self.who()?;
                self.need(",")?;
                let b = self.who()?;
                Expr::Call(Func::Same, a, b as u32)
            }
            "charid" => {
                let a = self.who()?;
                self.need(",")?;
                let Some(Tok::Num(v)) = self.peek().cloned() else { return Err(self.fail("identifiant attendu")) };
                self.pos += 1;
                Expr::Call(Func::Id, a, v as u32)
            }
            _ => return Err(self.fail(&format!("fonction inconnue : {f}"))),
        };
        self.need(")")?;
        Ok(e)
    }
}

pub const PATHS: [&str; 9] =
    ["Warrior", "Rogue", "Mage", "Shaman", "Warlock", "Knight", "Priest", "Memory", "Elation"];

/// Voie, par le nom du jeu (identifiant interne) ou son nom anglais courant.
pub fn path_index(s: &str) -> Option<u32> {
    let s = match s {
        "Destruction" => "Warrior",
        "Hunt" => "Rogue",
        "Erudition" => "Mage",
        "Harmony" => "Shaman",
        "Nihility" => "Warlock",
        "Preservation" => "Knight",
        "Abundance" => "Priest",
        "Remembrance" => "Memory",
        s => s,
    };
    PATHS.iter().position(|p| *p == s).map(|i| i as u32)
}

impl Who {
    pub const ALL: [Who; 9] = [
        Who::Me,
        Who::Owner,
        Who::Memo,
        Who::Carry,
        Who::CarryMemo,
        Who::Sub,
        Who::Src,
        Who::Tgt,
        Who::U,
    ];
}
