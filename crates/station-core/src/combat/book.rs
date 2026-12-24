//! Scripts des ennemis, prêts à être joués par [`super::foes`].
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

/// Rang des intervenants parmi les morceaux cités.
const EVENT: u8 = 4;
/// Clé réservée : la jauge de Panache, surveillée comme une variable.
pub const PUNCH: i32 = i32::MIN;

pub const BOOK_FORMAT: u32 = 1;

pub type Sym = u32;
/// Un bit par marque de comportement (« brisé », « contrôlé »…).
pub type Flags = u128;

// ---------------------------------------------------------------------------
// Instructions
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Tok {
    K(f64),
    V(i32),
    Add,
    Sub,
    Mul,
    Div,
    /// Reste de la division.
    Mod,
    Neg,
    Max,
    Min,
    Floor,
    Ceil,
    Round,
    Abs,
    Trunc,
    Pow,
    Clamp,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Val {
    K(f64),
    X(Box<[Tok]>),
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Cmp {
    Eq,
    Ne,
    Lt,
    Le,
    Gt,
    Ge,
}

impl Cmp {
    pub fn test(self, a: f64, b: f64) -> bool {
        const E: f64 = 1e-6;
        match self {
            Cmp::Eq => (a - b).abs() < E,
            Cmp::Ne => (a - b).abs() >= E,
            Cmp::Lt => a < b - E,
            Cmp::Le => a <= b + E,
            Cmp::Gt => a > b + E,
            Cmp::Ge => a >= b - E,
        }
    }
}

/// Où vit une variable.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Scope {
    /// L'état en cours s'il la définit, sinon l'unité.
    Auto,
    Unit,
    Mod,
    Caster,
    Owner,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Aim {
    Caster,
    /// Le porteur de l'état qui parle, sinon le lanceur.
    Here,
    Owner,
    Param,
    ParamList,
    ParamAt(usize),
    AbilityTarget,
    SkillTargets,
    /// Voisins de la cible de la compétence.
    SubTargets,
    AttackTargets,
    Attacker,
    Defender,
    Light,
    Dark,
    Level,
    TurnOwner,
    TurnActor,
    LastSummons,
    Unselectable,
    /// Intervenants qui ne sont pas des ennemis.
    Events,
    Taunt,
    Unique(Sym),
    /// L'ennemi le plus haut placé.
    MainMonster,
    None,
    Seq(Box<[Step]>),
    Concat(Box<[Aim]>),
    Minus(Box<Aim>, Box<Aim>),
    /// Définition citée par son nom, résolue à l'exécution.
    Named(Sym),
    Unknown(Sym),
}

#[derive(Debug, Clone, PartialEq)]
pub enum Step {
    From(Aim),
    Members,
    EnemyTeam,
    Team,
    Minions,
    Summoner,
    Servants,
    WithServants,
    NoServant,
    NoUnselectable,
    WithUnselectable,
    AliveOrLimbo,
    AliveOnly,
    Neighbours(i8),
    Filter(Box<Test>),
    Index(Val),
    Last,
    First,
    Take(Val),
    SortLine(bool),
    SortRank(bool),
    SortStat(Prop, bool),
    Shuffle,
    /// Un seul, selon l'attention qu'il attire.
    Aggro,
    Actual,
    /// Cibles de la compétence de l'unité.
    SkillTargets,
    AttackTargets,
    Attacker,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Life {
    Alive,
    Limbo,
    AliveOrLimbo,
    Deathrattle,
    Any,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Kind {
    Avatar,
    Servant,
    Monster,
    BattleEvent,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Slot {
    Layer,
    Life,
    MaxLayer,
    Count,
    Shield,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Place {
    Left,
    Right,
    Pos(usize),
    Max,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Test {
    Const(bool),
    All(Box<[Test]>),
    Any(Box<[Test]>),
    Not(Box<Test>),
    Has { who: Aim, name: Sym, by: Option<Aim> },
    Flag { who: Aim, flags: Flags, all: bool },
    Var { who: Aim, key: i32, scope: Scope, cmp: Cmp, value: Val },
    /// Variable non nulle de l'unité.
    Custom { who: Aim, key: i32 },
    Phase { who: Aim, cmp: Cmp, value: Val },
    Rank { who: Aim, cmp: Cmp, value: Val },
    Template(Aim, u32),
    Monster(Aim, u32),
    Group(Aim, u32),
    IsEvent(Aim),
    Character(Aim, u32),
    HpRatio { who: Aim, cmp: Cmp, value: Val },
    Hp { who: Aim, cmp: Cmp, value: Val },
    Prop { who: Aim, prop: Prop, cmp: Cmp, value: Val },
    /// Les PV baissent à cause d'un coup.
    Wounded,
    /// Porte la valeur la plus haute (ou la plus basse) d'un groupe.
    Extreme { who: Aim, among: Aim, prop: Prop, max: bool },
    Count { who: Aim, alive: bool, filter: Option<Box<Test>>, cmp: Cmp, value: Val },
    Valid(Aim),
    Team(Aim, bool),
    Life(Aim, Life),
    Same(Aim, Aim),
    Meets(Aim, Aim),
    AnyOf(Aim, Box<Test>),
    ModIs(Sym),
    ModFlag(Flags),
    ModVar { key: i32, cmp: Cmp, value: Val },
    ModLayer { cmp: Cmp, value: Val },
    ModValue { who: Aim, name: Option<Sym>, slot: Slot, cmp: Cmp, value: Val },
    Wave { cmp: Cmp, value: Val },
    Stage(Sym),
    Chance(Val),
    Place { who: Aim, light: bool, at: Place },
    SkillKind(Sym),
    SkillName(Sym),
    Param { cmp: Cmp, value: Val },
    ParamText(Sym),
    Summoned { by: Aim, who: Aim },
    TurnOwner(Aim),
    TurnActor(Aim),
    /// Pendant une action insérée.
    Inserted,
    /// L'action insérée est une comicompétence.
    Comic,
    TurnStart,
    Kind(Aim, Kind),
    Element(Aim, u8),
    HitElement(u8),
    HitKind(Box<[Sym]>),
    Bars { who: Aim, cmp: Cmp, value: Val },
    Hidden(Aim),
    Usable { skill: Sym, first: f64, every: f64 },
    /// Pas réutilisée avant un certain temps sur l'ordre d'action.
    Rested { skill: Sym, every: f64 },
    /// En état d'agir.
    Able(Aim),
    /// Du même camp, sans être le lanceur.
    Mate(Aim),
    /// Nature du signal reçu.
    Signal(i64),
    Unknown(Sym),
}

/// Propriété d'une unité modifiée ou lue par un script.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Prop {
    Stat(Stat),
    /// Réduction de dégâts, multiplicative.
    Reduce,
    /// Part des PV max qui ne peut plus être soignée.
    Dirty,
    /// Dégâts infligés réduits.
    Fatigue,
    /// PV en dessous de zéro.
    Debt,
    BaseSpeed,
    /// Vitesse imposée.
    SpeedIs,
    Res(u8),
    MaxHp,
    Hp,
    Attack,
    BaseAttack,
    Defence,
    Speed,
    Stance,
    MaxStance,
    /// Valeur d'action restante.
    Delay,
    Energy,
    MaxEnergy,
    /// Jauge des personnages sans énergie, nulle pour les autres.
    Gauge,
    MaxGauge,
    /// Part des PV qu'une attaque peut rendre.
    Rally,
    /// Taux critique imposé pour le coup en cours.
    CritIs,
    Other(Sym),
}

#[derive(Debug, Clone, PartialEq)]
pub enum Base {
    Attack,
    SelfHp,
    TargetHp,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Hit {
    pub el: u8,
    pub ratio: Val,
    pub flat: Val,
    pub base: Base,
    pub split: Val,
    pub energy: Val,
    pub kind: Sym,
    pub stance: Val,
    /// Dégâts de base livrés tels quels : ni défense, ni résistance, ni bonus.
    pub bare: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct AddMod {
    pub who: Aim,
    pub name: Sym,
    pub life: Option<Val>,
    pub layers: Option<Val>,
    pub max: Option<Val>,
    pub count: Option<Val>,
    pub chance: Option<Val>,
    pub now: bool,
    /// L'état appartient à sa cible, ou à celui qui portait l'état d'origine.
    pub inherit: Option<bool>,
    pub vars: Box<[(i32, Val)]>,
    pub done: Block,
    pub failed: Block,
    pub any_state: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub enum MonsterRef {
    Var(i32),
    Id(Val),
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Spot {
    First,
    Last,
    Before,
    After,
    Edge,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Op {
    Add(Box<AddMod>),
    Remove { who: Aim, name: Sym, mine: bool },
    RemoveSelf,
    RemoveFlag { who: Aim, flags: Flags },
    Dispel { who: Aim, flags: Flags },
    If { test: Test, yes: Block, no: Block },
    Set { who: Aim, key: i32, scope: Scope, value: Val },
    AddVar { who: Aim, key: i32, scope: Scope, value: Val, min: Option<Val>, max: Option<Val> },
    ReadProp { who: Aim, key: i32, scope: Scope, prop: Prop },
    ReadHp { who: Aim, key: i32 },
    ReadCount { who: Aim, key: i32, scope: Scope, alive: bool, filter: Option<Box<Test>> },
    ReadMod { who: Aim, name: Option<Sym>, key: i32, slot: Slot, k: Val },
    ReadVar { from: Aim, key: i32, name: Option<Sym>, to: Aim, into: i32 },
    ReadWave(i32),
    ReadParam(i32),
    /// Temps écoulé sur l'ordre d'action.
    ReadClock(i32),
    ReadPhases { who: Aim, key: i32 },
    ReadId { who: Aim, key: i32 },
    ReadPlace { who: Aim, key: i32 },
    ReadDamage { key: i32, scope: Scope },
    ReadSp { key: i32, scope: Scope },
    SetModVar { who: Aim, name: Sym, key: i32, value: Val, add: bool },
    SetModSlot { who: Aim, name: Option<Sym>, slot: Slot, value: Val, add: bool },
    Each { who: Aim, filter: Option<Test>, max: Option<Val>, random: bool, limbo: bool, body: Block, none: Block },
    List { who: Aim, filter: Option<Test>, max: Option<Val>, random: bool, body: Block, none: Block },
    Loop { n: Val, body: Block },
    Switch { on: Val, cases: Box<[(Val, Block)]>, other: Block },
    SwitchElement { cases: Box<[(u8, Block)]> },
    Random { odds: Box<[Val]>, bodies: Box<[Block]>, n: Option<Val> },
    Block(Block),
    Template { name: Sym, param: Option<Aim>, vars: Box<[(i32, Val)]> },
    Cast { who: Aim, target: Option<Aim>, ability: Sym, vars: Box<[(i32, Val)]> },
    Insert(Box<Insert>),
    /// Fait entrer un intervenant qui n'est pas un ennemi : compte à rebours, choix du joueur…
    Event { id: u32, vars: Box<[(i32, Val)]>, then: Block },
    /// L'intervenant qui agit choisit encore une fois.
    Again,
    /// Moment d'Aha offert par un ennemi.
    Aha(Val),
    AbortInsert { who: Aim, ability: Sym },
    Damage { who: Aim, hit: Box<Hit> },
    LoseHp { who: Aim, ratio: Val, floor: Option<Val>, blocked: bool },
    Heal { who: Aim, ratio: Val, flat: Val, by_healer: bool },
    SetHp { who: Aim, ratio: Option<Val>, value: Option<Val> },
    LockHp { floor: Val },
    /// Seuil posé sur une unité jusqu'à ce que quelqu'un le retire.
    LockUnit { who: Aim, key: Sym, floor: Option<Val> },
    /// PV perdus, portés au compte de `by`.
    LoseFlat { who: Aim, by: Aim, value: Val },
    /// Le porteur peut continuer à agir avec des PV négatifs.
    BelowZero,
    /// `tied` : les membres tombent avec le principal.
    ShareHp { main: Aim, subs: Aim, tied: bool },
    UnshareHp(Aim),
    Property { who: Aim, prop: Prop, value: Val },
    Resist { who: Aim, list: Box<[(u8, Val)]> },
    FlagResist { who: Aim, flag: Flags, value: Val },
    Delay { who: Aim, by: Val },
    SetDelay { who: Aim, to: Val, raw: bool },
    TurnCost(Val),
    Link { main: Aim, follower: Aim },
    LockDelay { who: Aim, on: bool },
    Playable { who: Aim, on: bool },
    Summon { list: Box<[(MonsterRef, Spot)]>, delay: Option<Val> },
    Kill { who: Aim, silent: bool },
    Vanish(Aim),
    Phase { who: Aim, set: Option<Val> },
    Weak { who: Aim, els: u8 },
    Unweak { who: Aim, els: u8 },
    /// Faiblesses protégées : la robustesse ne baisse plus.
    Guard { who: Aim, els: u8 },
    Unguard { who: Aim, els: u8 },
    EndBreak(Aim),
    Break(Aim),
    ResetStance(Aim),
    Stance { who: Aim, value: Val },
    Energy { who: Aim, value: Val, share: bool, set: bool },
    Sp(Val),
    SpMax(Val),
    Punch(Val),
    Shield { who: Aim, value: Val, add: bool },
    NoSkill { who: Aim, ult: bool, skill: bool, basic: bool },
    Unique { who: Aim, name: Sym },
    Move { who: Aim, spot: Spot },
    Leave(Aim),
    Join(Aim),
    Untargetable { who: Option<Aim>, when: Option<Test> },
    ScaleHit(Box<[(Prop, Val)]>),
    /// Dégâts finaux imposés pour le coup en cours.
    FinalHit(Val),
    Passive(Sym),
    Learn(Sym),
    Custom { who: Aim, kind: i64, key: Option<i32>, value: Option<Val> },
    OnMod { who: Aim, name: Sym, by: Option<Aim>, filter: Option<Test>, max: Option<Val>, body: Block, none: Block },
    While { test: Test, body: Block },
    ReadSpMax(i32),
    ReadPunch { key: i32, scope: Scope },
    /// Ce qui vient de changer (de combien le Panache a bougé).
    ReadChange(i32),
    /// Compétence que l'unité utilisera quand on lui laissera la main.
    Prefer { who: Aim, name: Sym },
    /// Soin reçu, en plus ou en moins, pour le soin en cours.
    ScaleHeal(Val),
    /// Robustesse retirée d'emblée, en part du maximum.
    CutStance { who: Aim, ratio: Val },
    RawDelay { who: Aim, by: Val },
    /// Joue juste après une autre unité.
    Follow { who: Aim, lead: Aim },
    /// Ennemis tenus d'attaquer une cible désignée.
    Command { by: Test, on: Test },
    /// La robustesse ne baisse plus.
    LockStance,
    Pick { skill: Sym, by: Selector },
    Use(Sym),
    UseSequence,
    Unknown(Sym),
}

pub type Block = Arc<[Op]>;

#[derive(Debug, Clone, PartialEq)]
pub struct Insert {
    pub ability: Sym,
    pub who: Option<Aim>,
    pub target: Option<Aim>,
    pub priority: u8,
    pub abort: Flags,
    pub limbo: bool,
    pub check: Option<Test>,
    /// Nombre maximal d'exemplaires en attente.
    pub unused: Option<Val>,
    pub vars: Box<[(i32, Val)]>,
    /// Tour supplémentaire plutôt qu'une capacité : compétence à utiliser.
    pub act: Option<Sym>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Selector {
    Has { name: Sym, not: bool },
    In { who: Aim, not: bool },
    Ids { ids: Box<[u32]>, not: bool },
    All(Box<[Selector]>),
    Any(Box<[Selector]>),
    Rank,
    Free,
}

/// Une décision : à prendre quand ses conditions sont réunies.
#[derive(Debug, Clone, PartialEq)]
pub struct Choice {
    pub score: Box<[(Test, f64)]>,
    pub weight: f64,
    pub what: Plan,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Plan {
    Do(Block),
    /// Décisions prises l'une après l'autre ; le numéro sert à retenir où l'on en est.
    Steps(usize, Box<[Choice]>),
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Stacking {
    /// Remplace, quel que soit l'auteur.
    Replace,
    /// Un exemplaire par auteur.
    PerCaster,
    /// Un exemplaire de plus à chaque fois.
    Many,
    /// Garde l'exemplaire en place.
    Keep,
    Prolong,
    /// Remplace mais garde la durée.
    KeepLife,
    /// Un seul exemplaire sur tout le terrain.
    OnlyOne,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Reaction {
    pub on: On,
    pub priority: i32,
    pub body: Block,
}

/// État posé sur une unité.
#[derive(Debug, Clone, PartialEq)]
pub struct Modifier {
    pub name: Sym,
    pub flags: Flags,
    /// Affaiblissement qu'un soigneur peut retirer.
    pub bad: bool,
    pub stacking: Stacking,
    pub max: Option<Val>,
    pub layers: Option<Val>,
    pub life: Option<Val>,
    pub count: Option<Val>,
    /// La durée baisse au début du tour, et non à la fin.
    pub at_start: bool,
    pub vars: Box<[(i32, Read)]>,
    pub on: Box<[Reaction]>,
    /// Un bit par moment écouté.
    pub hears: u128,
    /// États que celui-ci pose autour de lui tant qu'il dure.
    pub aura: Box<[AddMod]>,
    /// Réactions au changement d'une variable.
    pub watch: Box<[Watch]>,
    /// Réactions au changement d'une propriété.
    pub sense: Box<[(Prop, Watch)]>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Watch {
    pub key: i32,
    /// La variable est celle de l'unité, et non de l'état.
    pub unit: bool,
    pub min: Val,
    pub max: Val,
    pub enter: Block,
    pub change: Block,
    pub exit: Block,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Read {
    Param(String, usize),
    Val(Val),
}

#[derive(Debug, Clone, PartialEq)]
pub struct Ability {
    pub name: Sym,
    pub target: Reach,
    pub add: Block,
    pub start: Block,
    pub vars: Box<[(i32, Read)]>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Reach {
    Caster,
    Skill,
    Inherent,
    Enemies,
    Allies,
    Light,
    Dark,
}

macro_rules! moments {
    ($($variant:ident),* $(,)?) => {
        /// Moment auquel un état réagit.
        #[derive(Debug, Clone, Copy, PartialEq, Eq)]
        pub enum On { $($variant),* }
        impl On {
            #[inline]
            pub fn bit(self) -> u128 {
                1 << self as u32
            }
            fn by_name(s: &str) -> Option<On> {
                $(if s == concat!("On", stringify!($variant)) { return Some(On::$variant); })*
                None
            }
        }
    };
}

moments! {
    Create, Stack, Destroy, EnterBattle, ActionEnd, AllowAction, Phase1, Phase2,
    BeingBreak, BeforeBeingBreak, EndBreak, EnterRedStance, RedStanceBeingBreak,
    AfterBeingHit, AfterBeingHitAll, BeforeBeingHitAll, BeforeBeingHit, AfterBeingAttacked, BeforeBeingAttacked, AfterBeingAttackedEnd,
    BeforeAttack, AfterAttack, AfterAttackEnd, AfterHit, AfterHitAll, BeforeHitAll, BeforeDying, Deathrattle, BeingLimbo, LimboWaitHeal, TriggerDeath, BeforeMortallyWonded,
    HPChange, LockHPThresholdReached, BeforeSkillUse, AfterSkillUse, UltraSkillPrepare, BeforeAction, AfterAction, ActionPhaseBegin,
    ModifierAdd, ModifierRemove, ModifierOnStack, CustomEvent, MonsterPhaseChanged, InsertAbilityFinish, InsertAbilityAbort, InsertActionStart,
    BeforeWaveMonster, LeaveBattle, BeforeInsertActionPrepare, AfterBeingHeal, BeforeUltraSkillPrepare, BeforeBeingHeal, UnselectableStart, UnselectableEnd,
    ListenAllowAction, ListenCharacterDie, ListenCharacterLimbo, ListenCharacterEscape, ListenCharacterCreate,
    ListenTurnBegin, ListenTurnEnd, ListenTurnPhase1Begin, ListenBeforeTurnPhase1End, ListenTurnPhase2Begin, ListenActionPhaseBegin,
    ListenAfterSkillUse, ListenBeforeSkillUse, ListenBeforeAttack, ListenAfterAttack, ListenAfterAttackEnd, ListenAfterBeingHitAll,
    ListenModifierAdd, ListenModifierRemove, ListenModifierOnStack, ListenHPChange, ListenInsertAbilityStart, ListenInsertAbilityFinish,
    ListenInsertActionStart, ListenInsertActionFinish, ListenBreak, ListenEndBreak, ListenUltraSkillPrepare, ListenBeforeAction, ListenAfterAction,
    ListenBpChange, ListenElationTimeStart, ListenElationTimeEnd, ListenShieldChange, ListenDepartedStart,
    ListenGlobalActionDelayChanged, WaveMonster, Dispel, InsertActionFinish, BeforeBeingLoseHP,
}

// ---------------------------------------------------------------------------
// Marques connues du moteur
// ---------------------------------------------------------------------------

/// Marques que le moteur interprète ; les autres servent seulement à être testées.
const KNOWN_FLAGS: [&str; 24] = [
    "Break", "STAT_CTRL", "DisableAction", "OneMore", "LifeStepImmediately", "Deathrattle", "MuteBreak", "Endurance",
    "STAT_DOT", "RemoveWhenCasterDead", "STAT_ForceDisableAction", "KeepOnDeathrattle", "Taunt", "BlockDamage",
    "BlockDamageExcludeDot", "RemoveWhenCasterUnstage", "MuteAttachWeakness", "STAT_SuperArmor", "MuteSpeed", "Stealth",
    "AlwaysSuccess", "ImmuneDebuff", "AvatarBreak", "STAT_ForceActionable",
];

pub mod flag {
    use super::Flags;
    pub const BREAK: Flags = 1;
    pub const CTRL: Flags = 1 << 1;
    pub const IDLE: Flags = 1 << 2;
    pub const ONE_MORE: Flags = 1 << 3;
    pub const LIFE_NOW: Flags = 1 << 4;
    pub const RATTLE: Flags = 1 << 5;
    pub const NO_BREAK: Flags = 1 << 6;
    pub const ENDURE: Flags = 1 << 7;
    pub const DOT: Flags = 1 << 8;
    pub const WITH_CASTER: Flags = 1 << 9;
    pub const FORCE_IDLE: Flags = 1 << 10;
    pub const KEEP_DEAD: Flags = 1 << 11;
    pub const TAUNT: Flags = 1 << 12;
    pub const BLOCK: Flags = 1 << 13;
    pub const BLOCK_HIT: Flags = 1 << 14;
    pub const WITH_CASTER_STAGE: Flags = 1 << 15;
    pub const STEALTH: Flags = 1 << 19;
}

// ---------------------------------------------------------------------------
// Ennemi
// ---------------------------------------------------------------------------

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
            m.bad = b.book.titles.get(n).or_else(|| b.book.titles.get(n.split('~').next()?)).is_some_and(|t| t.1 == 1);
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
            while let Some((k, s)) = todo.pop() {
                let s = beast.rename.get(&s).copied().unwrap_or(s);
                if !done.insert((k, s)) {
                    continue;
                }
                if let Some(p) = parts.get(&(k, s)) {
                    gaps.extend(&p.gaps);
                    known = (known.0 + p.known.0, known.1 + p.known.1);
                    todo.extend(p.cites.iter().copied());
                }
            }
            beast.gaps = gaps.into_iter().map(|s| b.book.name(s).to_string()).collect();
            beast.gaps.sort();
            beast.known = known;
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

// ---------------------------------------------------------------------------
// Traduction
// ---------------------------------------------------------------------------

/// Ce qu'un morceau de script cite, et ce qu'on n'y comprend pas.
#[derive(Default, Clone)]
struct Seen {
    cites: BTreeSet<(u8, Sym)>,
    gaps: BTreeSet<Sym>,
    known: (u32, u32),
}

#[derive(Default)]
struct Reader {
    book: Book,
    seen: Seen,
    groups: usize,
}

fn key(j: &J) -> i32 {
    j.as_str().and_then(|s| s.strip_prefix('#')).and_then(|s| s.parse::<i64>().ok()).unwrap_or(0) as i32
}

fn element(s: &str) -> Option<u8> {
    tag::element_index(s)
}

/// Un bit par élément.
fn elements(j: &J) -> u8 {
    let Some(l) = j.as_array() else { return 0x7f };
    l.iter().filter_map(J::as_str).fold(0, |a, e| a | element(e).map_or(if e == "AllType" { 0x7f } else { 0 }, |i| 1 << i))
}

impl Reader {
    fn sym(&mut self, s: &str) -> Sym {
        self.book.sym(s)
    }

    fn take(&mut self) -> Seen {
        std::mem::take(&mut self.seen)
    }

    fn miss(&mut self, what: &str) -> Sym {
        let s = self.sym(what);
        self.seen.gaps.insert(s);
        self.seen.known.0 -= 1;
        s
    }

    /// Marque un intervenant comme utilisé.
    fn call(&mut self, id: u32) -> u32 {
        self.seen.cites.insert((EVENT, id as Sym));
        id
    }

    fn cite(&mut self, kind: u8, name: &str) -> Sym {
        let s = self.sym(name);
        self.seen.cites.insert((kind, s));
        s
    }

    fn flag(&mut self, s: &str) -> Flags {
        let n = self.book.flags.len() as u8;
        let i = *self.book.flags.entry(s.to_string()).or_insert(n);
        if i < 128 {
            1 << i
        } else {
            0
        }
    }

    fn flags(&mut self, j: &J) -> Flags {
        match j {
            J::String(s) => self.flag(s),
            J::Array(l) => l.iter().filter_map(J::as_str).map(str::to_string).collect::<Vec<_>>().iter().fold(0, |a, s| a | self.flag(s)),
            _ => 0,
        }
    }

    fn val(&mut self, j: &J) -> Val {
        match j {
            J::Number(n) => Val::K(n.as_f64().unwrap_or(0.0)),
            J::Bool(b) => Val::K(*b as u8 as f64),
            J::Object(o) => match o.get("x").and_then(J::as_array) {
                Some(l) => {
                    let mut out = Vec::with_capacity(l.len());
                    for t in l {
                        out.push(match t {
                            J::Number(n) => Tok::K(n.as_f64().unwrap_or(0.0)),
                            J::String(s) => match s.as_str() {
                                "+" => Tok::Add,
                                "-" => Tok::Sub,
                                "*" => Tok::Mul,
                                "/" => Tok::Div,
                                "mod" => Tok::Mod,
                                "neg" => Tok::Neg,
                                "max" => Tok::Max,
                                "min" => Tok::Min,
                                "floor" => Tok::Floor,
                                "ceil" => Tok::Ceil,
                                "round" => Tok::Round,
                                "abs" => Tok::Abs,
                                "int" => Tok::Trunc,
                                "pow" => Tok::Pow,
                                "clamp" => Tok::Clamp,
                                s if s.starts_with('#') => Tok::V(key(t)),
                                _ => {
                                    self.miss("formule");
                                    return Val::K(0.0);
                                }
                            },
                            _ => Tok::K(0.0),
                        });
                    }
                    Val::X(out.into())
                }
                None => Val::K(0.0),
            },
            _ => Val::K(0.0),
        }
    }

    fn opt(&mut self, j: &J) -> Option<Val> {
        (!j.is_null()).then(|| self.val(j))
    }

    fn vars(&mut self, j: &J) -> Box<[(i32, Val)]> {
        let Some(o) = j.as_object() else { return Box::default() };
        o.iter().map(|(k, x)| (key(&J::String(k.clone())), self.val(x))).collect()
    }

    fn reads(&mut self, j: &J) -> Box<[(i32, Read)]> {
        let Some(o) = j.as_object() else { return Box::default() };
        o.iter()
            .map(|(k, x)| {
                let r = match x.get("p").and_then(J::as_array) {
                    Some(p) => Read::Param(p[0].as_str().unwrap_or("").into(), p[1].as_u64().unwrap_or(0) as usize),
                    None => Read::Val(self.val(x)),
                };
                (key(&J::String(k.clone())), r)
            })
            .collect()
    }

    fn cmp(&self, j: &J) -> Cmp {
        match j.as_str().unwrap_or("") {
            "NotEqual" => Cmp::Ne,
            "Less" => Cmp::Lt,
            "LessEqual" => Cmp::Le,
            "Greater" => Cmp::Gt,
            "GreaterEqual" => Cmp::Ge,
            _ => Cmp::Eq,
        }
    }

    fn scope(&self, j: &J) -> Scope {
        match j.as_str().unwrap_or("") {
            "TargetEntity" => Scope::Unit,
            "ContextModifier" => Scope::Mod,
            "ContextCaster" => Scope::Caster,
            "ContextOwner" => Scope::Owner,
            _ => Scope::Auto,
        }
    }

    // --- cibles ------------------------------------------------------------

    fn aim(&mut self, j: &J) -> Aim {
        self.aim_or(j, Aim::Caster)
    }

    fn aim_or(&mut self, j: &J, default: Aim) -> Aim {
        match j {
            J::String(s) if s.starts_with('@') => {
                let s = s[1..].to_string();
                self.alias(&s)
            }
            J::Array(l) if !l.is_empty() => {
                let t = l[0].as_str().unwrap_or("").to_string();
                let null = J::Null;
                let a = l.get(1).unwrap_or(&null);
                self.target(&t, a)
            }
            _ => default,
        }
    }

    fn alias(&mut self, s: &str) -> Aim {
        // « A + B - C » se lit de gauche à droite.
        if let Some(i) = s.rfind([' ']).and_then(|_| s.rfind(" + ").max(s.rfind(" - ")).max(s.rfind(" | "))) {
            let (l, r) = (self.alias(s[..i].trim()), self.alias(s[i + 3..].trim()));
            return if s[i..].starts_with(" - ") { Aim::Minus(l.into(), r.into()) } else { Aim::Concat([l, r].into()) };
        }
        let mut it = s.split('.');
        let head = it.next().unwrap_or("");
        let base = match head {
            "Caster" => Aim::Caster,
            "ModifierOwnerEntity" => Aim::Owner,
            "ParamEntity" => Aim::Param,
            "ParamEntityList" => Aim::ParamList,
            "ParamEntity2" => Aim::ParamAt(1),
            "AbilityTargetEntity" => Aim::AbilityTarget,
            "LevelEntity" => Aim::Level,
            "None" => Aim::None,
            _ => Aim::Named(self.cite(0, head)),
        };
        let mut steps = vec![Step::From(base)];
        for m in it {
            steps.push(match m {
                "RemoveServant" => Step::NoServant,
                "GetServant" => Step::Servants,
                "WithServant" => Step::WithServants,
                "GetSummoner" | "GetCreator" => Step::Summoner,
                "RemoveUnselectable" => Step::NoUnselectable,
                "RemoveBattleEvent" => continue,
                "Shuffle" => Step::Shuffle,
                "GetAliveOrLimbo" => Step::AliveOrLimbo,
                "GetAlive" | "GetAliveOnly" => Step::AliveOnly,
                "GetBattleEvent" | "GetDummyEntity" | "WithBEServant" => return Aim::None,
                _ => return Aim::Unknown(self.miss(&format!("cible {m}"))),
            });
        }
        if steps.len() == 1 {
            let Some(Step::From(a)) = steps.pop() else { unreachable!() };
            return a;
        }
        Aim::Seq(steps.into())
    }

    fn target(&mut self, t: &str, a: &J) -> Aim {
        match t {
            "TargetSequence" => {
                let mut steps = Vec::new();
                for (i, x) in a["Sequence"].as_array().cloned().unwrap_or_default().iter().enumerate() {
                    let one = x.as_array().filter(|l| !l.is_empty());
                    let t = one.and_then(|l| l[0].as_str()).unwrap_or("").to_string();
                    let null = J::Null;
                    let y = one.and_then(|l| l.get(1)).unwrap_or(&null).clone();
                    let desc = y["HighestFirst"].as_bool().unwrap_or(false);
                    let step = match t.as_str() {
                        _ if i == 0 => Step::From(self.aim(x)),
                        "TargetMapAllTeamMember" => Step::Members,
                        "TargetMapEnemyTeamEntity" => Step::EnemyTeam,
                        "TargetMapTeamEntity" => Step::Team,
                        "TargetMapAllTeamMemberFromFirstEntity" if y["SelectEnemyTeam"] == true => {
                            steps.push(Step::EnemyTeam);
                            Step::Members
                        }
                        "TargetMapAllTeamMemberFromFirstEntity" => {
                            steps.push(Step::Team);
                            Step::Members
                        }
                        "TargetMapSummonedMinions" => Step::Minions,
                        "TargetMapSummoner" => Step::Summoner,
                        "TargetFetchActualOwner" => Step::Actual,
                        "TargetMapAdjoinEntity" => Step::Neighbours(match y["SideType"].as_str() {
                            Some("Left") => -1,
                            Some("Right") => 1,
                            _ => 0,
                        }),
                        "TargetFilter" => Step::Filter(self.test(&y["Predicate"]).into()),
                        "TargetFilterAliveState" if y["Mask"] == "Bit_Alive" => Step::AliveOnly,
                        "TargetFilterAliveState" => Step::AliveOrLimbo,
                        "TargetIndex" if y["IndexType"] == "First" => Step::First,
                        "TargetIndex" if y["IndexType"] == "Last" => Step::Last,
                        "TargetIndex" => Step::Index(self.val(&y["IndexValue"])),
                        "TargetTake" => Step::Take(self.val(&y["Count"])),
                        "TargetSortByFormation" => Step::SortLine(desc),
                        "TargetSortMonsterRank" => Step::SortRank(desc),
                        "TargetSortByProperty" => Step::SortStat(self.prop(y["PropertyType"].as_str().unwrap_or("")), desc),
                        "TargetMapSkillTarget" | "TargetMapSkillIndicatorTarget" => Step::SkillTargets,
                        "TargetMapAttackTargetList" => Step::AttackTargets,
                        "TargetMapDamageAttacker" => Step::Attacker,
                        "TargetFetchByTauntAndAggro" => Step::Aggro,
                        "TargetFetchAliveSourceEntity" => continue,
                        "TargetAliasModifier" => continue,
                        _ => {
                            let s = self.miss(&t);
                            return Aim::Unknown(s);
                        }
                    };
                    steps.push(step);
                }
                Aim::Seq(steps.into())
            }
            "TargetConcat" => Aim::Concat(a["Targets"].as_array().cloned().unwrap_or_default().iter().map(|x| self.aim(x)).collect()),
            "TargetFetchUniqueNameEntity" => {
                let n = a["UniqueName"].as_str().unwrap_or("").to_string();
                Aim::Unique(self.sym(&n))
            }
            "TargetFetchCaster" => Aim::Caster,
            "TargetFetchModifierOwner" => Aim::Owner,
            "TargetFetchParamEntity" => Aim::Param,
            "TargetFetchPassiveEntity" => Aim::ParamAt(1),
            "TargetFetchNextSkillCaster" => Aim::TurnActor,
            "TargetCompute" if a["ComputeType"] == "Minus" => {
                let l = &a["Targets"];
                Aim::Minus(self.aim(&l[0]).into(), self.aim(&l[1]).into())
            }
            // Le modèle reçoit ses cibles comme un événement reçoit les siennes.
            "TargetFetchParamEntityList" | "TargetFetchTemplateEntityList" => Aim::ParamList,
            "TargetFetchParamEntityByIndex" => Aim::ParamAt(a["Index"].as_u64().unwrap_or(0) as usize),
            "TargetFetchAbilityTarget" | "TargetFetchAbilityTargetLeader" | "TargetFetchProjectileHitEntity" => Aim::AbilityTarget,
            "TargetMapSkillTarget" | "TargetFetchAimAtTargetList" => Aim::SkillTargets,
            "TargetMapSkillSubTarget" => Aim::SubTargets,
            "TargetMapAttackTargetList" => Aim::AttackTargets,
            "TargetMapDamageAttacker" | "TargetFetchCurrentDamageAttacker" => Aim::Attacker,
            "TargetMapDamageDefender" | "TargetFetchCurrentDamageDefender" => Aim::Defender,
            "TargetFetchTeamEntity" if a["TeamType"] == "TeamDark" => Aim::Dark,
            "TargetFetchTeamEntity" => Aim::Light,
            "TargetFetchLevelEntity" => Aim::Level,
            "TargetFetchTurnOwnerEntity" => Aim::TurnOwner,
            "TargetFetchTurnActionEntity" => Aim::TurnActor,
            "TargetFetchSummonMonsters" => Aim::LastSummons,
            "TargetFetchAllUnselectable" => Aim::Unselectable,
            "TargetFetchByTauntAndAggro" => Aim::Taunt,
            "TargetFetchMainMonster" => Aim::MainMonster,
            "TargetFetchBattleEventEntityList" => Aim::Events,
            "TargetFetchNone" | "TargetFetchPartner" | "TargetFetchAidDefender"
            | "TargetFetchAidProtector" => Aim::None,
            "TargetQuery" if a["AliveStateMask"] == "Bit_Deathrattle" || a["EntityTypeMask"] == "BattleEvent" => Aim::None,
            "TargetQuery" => {
                let mut steps = vec![Step::From(match a["TeamTypeMask"].as_str() {
                    Some("TeamLight") => Aim::Light,
                    Some("TeamDark") => Aim::Dark,
                    _ => Aim::Concat([Aim::Light, Aim::Dark].into()),
                })];
                steps.push(Step::Members);
                match a["EntityTypeMask"].as_str() {
                    Some("Avatar") => steps.push(Step::NoServant),
                    Some("Servant") => steps.push(Step::Servants),
                    _ => {}
                }
                if !a["Predicate"].is_null() {
                    steps.push(Step::Filter(self.test(&a["Predicate"]).into()));
                }
                Aim::Seq(steps.into())
            }
            _ => {
                let s = self.miss(t);
                Aim::Unknown(s)
            }
        }
    }

    // --- propriétés --------------------------------------------------------

    fn prop(&mut self, s: &str) -> Prop {
        if let Some(e) = s.strip_suffix("ResistanceDelta").and_then(element) {
            return Prop::Res(e);
        }
        Prop::Stat(match s {
            "AllDamageReduce" => return Prop::Reduce,
            "DirtyHPRatio" => return Prop::Dirty,
            "FatigueRatio" => return Prop::Fatigue,
            "BaseSpeed" => return Prop::BaseSpeed,
            "SpeedOverride" => return Prop::SpeedIs,
            "MaxHP" => return Prop::MaxHp,
            "CurrentHP" => return Prop::Hp,
            "NegativeHP" => return Prop::Debt,
            "Attack" => return Prop::Attack,
            "BaseAttack" => return Prop::BaseAttack,
            "Defence" => return Prop::Defence,
            "Speed" => return Prop::Speed,
            "CurrentStance" => return Prop::Stance,
            "MaxStance" => return Prop::MaxStance,
            "ActionDelay" => return Prop::Delay,
            "CurrentSP" => return Prop::Energy,
            "MaxSP" => return Prop::MaxEnergy,
            "CurrentSpecialSP" => return Prop::Gauge,
            "MaxSpecialSP" => return Prop::MaxGauge,
            "RallyHP" => return Prop::Rally,
            "FixedCriticalChance" => return Prop::CritIs,
            "AllDamageTypeTakenRatio" => Stat::Vuln,
            "AllDamageTypeAddedRatio" => Stat::Dmg,
            "AllDamageTypePenetrate" => Stat::Pen,
            "SpeedAddedRatio" => Stat::SpdP,
            "SpeedDelta" => Stat::Spd,
            "DefenceAddedRatio" => Stat::DefP,
            "DefenceDelta" => Stat::Def,
            "AttackAddedRatio" => Stat::AtkP,
            "AttackDelta" | "AttackConvert" => Stat::Atk,
            "HPAddedRatio" => Stat::HpP,
            "HPDelta" | "HPConvert" => Stat::Hp,
            "CriticalChanceBase" | "CriticalChance" => Stat::Cr,
            "CriticalDamageBase" | "CriticalDamage" => Stat::Cd,
            "SPRatioBase" | "SPRatio" => Stat::Err,
            "HealTakenRatio" => Stat::InHeal,
            "HealRatioBase" => Stat::Ohb,
            "StatusResistanceBase" | "StatusResistance" => Stat::Eres,
            "StatusProbabilityBase" | "StatusProbability" => Stat::Ehr,
            "BreakDamageAddedRatioBase" | "BreakDamageAddedRatio" => Stat::Be,
            "ElationDamageAddedRatioConvert" => Stat::ElaConv,
            "ElationDamageAddedRatioBase" | "ElationDamageAddedRatio" => Stat::Ela,
            "Level_FinalDamageAddedRatio" => Stat::Mult,
            "StanceBreakAddedRatio" => Stat::Wbe,
            _ => {
                let s = self.miss(&format!("propriété {s}"));
                return Prop::Other(s);
            }
        })
    }

    // --- conditions --------------------------------------------------------

    fn tests(&mut self, j: &J) -> Box<[Test]> {
        j.as_array().cloned().unwrap_or_default().iter().map(|x| self.test(x)).collect()
    }

    fn some_test(&mut self, j: &J) -> Option<Test> {
        (!j.is_null()).then(|| self.test(j))
    }

    fn test(&mut self, j: &J) -> Test {
        let Some(l) = j.as_array().filter(|l| !l.is_empty()) else { return Test::Const(true) };
        let null = J::Null;
        let a = l.get(1).unwrap_or(&null);
        let t = l[0].as_str().unwrap_or("").to_string();
        self.seen.known.0 += 1;
        self.seen.known.1 += 1;
        let r = self.test_of(&t, a);
        if a["Inverse"] == true {
            Test::Not(r.into())
        } else {
            r
        }
    }

    fn test_of(&mut self, t: &str, a: &J) -> Test {
        let who = |me: &mut Self| me.aim_or(&a["TargetType"], Aim::Caster);
        let text = |k: &str| a[k].as_str().unwrap_or("").to_string();
        let cmp = self.cmp(&a["CompareType"]);
        match t {
            "ByAnd" => Test::All(self.tests(&a["PredicateList"])),
            "ByAny" => Test::Any(self.tests(&a["PredicateList"])),
            "ByNot" => Test::Not(self.test(&a["Predicate"]).into()),
            "ByIsContainModifier" => {
                let n = text("ModifierName");
                let by = (!a["CasterFilter"].is_null()).then(|| self.aim(&a["CasterFilter"]));
                Test::Has { who: who(self), name: self.sym(&n), by }
            }
            "ByContainBehaviorFlag" => {
                let flags = if a["Flags"].is_null() { self.flags(&a["Flag"]) } else { self.flags(&a["Flags"]) };
                Test::Flag { who: who(self), flags, all: a["ContainType"] == "And" }
            }
            "ByCompareDynamicValue" => Test::Var {
                who: who(self),
                key: key(&a["DynamicKey"]),
                scope: self.scope(&a["ContextScope"]),
                cmp,
                value: self.val(&a["CompareValue"]),
            },
            "ByCheckCustomValueBool" => Test::Custom { who: who(self), key: key(&a["Key"]) },
            "ByCompareMonsterPhase" => Test::Phase { who: who(self), cmp, value: self.val(&a["CompareValue"]) },
            "ByCompareMonsterRank" => Test::Rank { who: who(self), cmp, value: self.val(&a["CompareValue"]) },
            "ByCompareMonsterTemplateID" => Test::Template(who(self), a["TargetMonsterTemplateID"].as_u64().unwrap_or(0) as u32),
            "ByCompareMonsterID" => Test::Monster(who(self), a["TargetMonsterID"].as_u64().unwrap_or(0) as u32),
            "ByIsBattleEventEntity" => Test::IsEvent(who(self)),
            "ByCompareBattleEventID" => Test::Monster(who(self), a["TargetBattleEventID"].as_u64().unwrap_or(0) as u32),
            "ByCompareMonsterUniqueID" => Test::Group(who(self), a["TargetMonsterUniqueID"].as_u64().unwrap_or(0) as u32),
            "ByCompareCharacterID" => Test::Character(who(self), a["TargetCharacterID"].as_u64().unwrap_or(0) as u32),
            "ByCompareHPRatio" => Test::HpRatio { who: who(self), cmp, value: self.val(&a["CompareValue"]) },
            "ByCompareHP" => Test::Hp { who: who(self), cmp, value: self.val(&a["CompareValue"]) },
            "ByCompareAbilityProperty" => {
                let p = text("Property");
                Test::Prop { who: who(self), prop: self.prop(&p), cmp, value: self.val(&a["CompareValue"]) }
            }
            "ByIsPropertyValueMinOrMax" => Test::Extreme {
                who: who(self),
                among: self.aim(&a["CompareTargetType"]),
                prop: self.prop(&text("PropertyType")),
                max: text("MinOrMax") == "Max",
            },
            "ByCompareCharacterNumber" => Test::Count {
                who: who(self),
                alive: a["AliveOnly"] != false,
                filter: self.some_test(&a["Predicate"]).map(Box::new),
                cmp,
                value: self.val(&a["CompareNumber"]),
            },
            "ByCompareTargetCount" => Test::Count {
                who: who(self),
                alive: a["AliveOnly"] == true,
                filter: None,
                cmp,
                value: self.val(&a["Number"]),
            },
            "ByCompareAliveEnemyNumber" => {
                let n = self.cite(0, "AllEnemy");
                Test::Count { who: Aim::Named(n), alive: true, filter: None, cmp, value: self.val(&a["CompareValue"]) }
            }
            "ByIsTargetValid" => Test::Valid(who(self)),
            "ByTargetTeam" => Test::Team(who(self), a["Team"] == "TeamLight"),
            "ByTargetAliveState" => Test::Life(
                who(self),
                match a["AliveStateMask"].as_str().unwrap_or("") {
                    "Bit_Limbo" => Life::Limbo,
                    "Bit_Deathrattle" => Life::Deathrattle,
                    "Mask_AliveOrLimbo" => Life::AliveOrLimbo,
                    "Bit_Alive" => Life::Alive,
                    _ => Life::Any,
                },
            ),
            "ByCompareTarget" => Test::Same(who(self), self.aim(&a["CompareType"])),
            "ByTargetListIntersects" => Test::Meets(self.aim(&a["FirstTargetType"]), self.aim(&a["SecondTargetType"])),
            "ByTargetListAny" => Test::AnyOf(who(self), self.test(&a["Predicate"]).into()),
            "ByCheckModifierCallBackName" => {
                let n = text("ModifierName");
                Test::ModIs(self.sym(&n))
            }
            "ByCheckModifierCallBackBehaviorFlag" => Test::ModFlag(self.flags(&a["Flag"])),
            "ByCompareModifierCallBackDynamicValue" => {
                Test::ModVar { key: key(&a["DynamicKey"]), cmp, value: self.val(&a["CompareValue"]) }
            }
            "ByCheckModifierCallBackModifierValue" => Test::ModLayer { cmp, value: self.val(&a["CompareValue"]) },
            "ByCompareModifierValue" => Test::ModValue {
                who: self.aim_or(&a["TargetType"], Aim::Owner),
                name: a["ModifierName"].as_str().map(str::to_string).map(|n| self.sym(&n)),
                slot: self.slot(&a["ValueType"], Slot::Count),
                cmp,
                value: self.val(&a["CompareValue"]),
            },
            "ByCompareWaveCount" => Test::Wave { cmp, value: self.val(&a["CompareValue"]) },
            "ByCompareStageType" => {
                let n = text("CurrentStageType");
                Test::Stage(self.sym(&n))
            }
            "ByRandomChance" => Test::Chance(self.val(&a["Chance"])),
            "ByIsTeamLocationIndexType" => Test::Place {
                who: who(self),
                light: a["TeamType"] == "TeamLight",
                at: match a["Type"].as_str().unwrap_or("") {
                    "Right" => Place::Right,
                    "Max" => Place::Max,
                    s if s.starts_with("Pos") => Place::Pos(s[3..].parse().unwrap_or(1)),
                    _ => Place::Left,
                },
            },
            "ByCurrentSkillType" => {
                let n = text("SkillType");
                Test::SkillKind(self.sym(if n.is_empty() { "Normal" } else { &n }))
            }
            "ByCurrentSkillName" => {
                let n = text("SkillName");
                Test::SkillName(self.sym(&n))
            }
            "ByCompareParamValue" => Test::Param { cmp, value: self.val(&a["CompareValue"]) },
            "ByCompareParamString" => {
                let n = text("CompareValue");
                Test::ParamText(self.sym(&n))
            }
            "ByHasSummonRelation" => Test::Summoned { by: self.aim(&a["SummonerType"]), who: self.aim(&a["ServantType"]) },
            "ByIsTurnOwnerEntity" => Test::TurnOwner(who(self)),
            "ByIsTurnActionEntity" => Test::TurnActor(who(self)),
            "ByIsElationSkillInsert" => Test::Comic,
            "ByCurrentTurnState" => {
                let l: Vec<&str> = a["TurnStates"].as_array().map_or(Vec::new(), |l| l.iter().filter_map(J::as_str).collect());
                if l.iter().any(|s| s.contains("Phase1")) {
                    Test::TurnStart
                } else {
                    Test::Inserted
                }
            }
            "ByTargetEntityType" => Test::Kind(
                who(self),
                match a["EntityTypeMask"].as_str().unwrap_or("") {
                    "Avatar" => Kind::Avatar,
                    "Servant" => Kind::Servant,
                    "Monster" => Kind::Monster,
                    _ => Kind::BattleEvent,
                },
            ),
            "ByCharacterDamageType" => Test::Element(who(self), element(&text("DamageType")).unwrap_or(0)),
            "ByIsDamageType" => Test::HitElement(elements(&a["DamageTypeList"])),
            "ByAttackType" => {
                let l = a["AttackTypes"].as_array().cloned().unwrap_or_default();
                Test::HitKind(l.iter().filter_map(J::as_str).map(|s| self.sym(s)).collect())
            }
            "ByCompareRedStanceCount" => Test::Bars { who: who(self), cmp, value: self.val(&a["CompareValue"]) },
            "ByIsTargetUnselectable" => Test::Hidden(who(self)),
            "ByIsTargetAbleToAction" => Test::Able(who(self)),
            "ByIsTeammate" => Test::Mate(who(self)),
            "ByCompareModifierCustomEvent" => Test::Signal(a["EventType"]["Value"].as_i64().unwrap_or(0)),
            "ByCompareSkillUsageLimit" => {
                Test::Rested { skill: self.sym(&text("IDFromTriggerKey")), every: a["ActionDelay"].as_f64().unwrap_or(0.0) }
            }
            // Avancer l'action en cours ou la prochaine revient au même : la jauge est déjà remise à zéro.
            "ByTurnOwnerActionPhaseEnd" => Test::Const(true),
            // Tout coup reçu consomme une parade tant qu'il en reste.
            "ByIsTriggeredBlockDamage" => Test::Const(true),
            // Toujours en combat ; pas d'autre invité ni de variante d'histoire.
            "ByInTurnBasedGameModeState" => Test::Const(true),
             "ByContainsParamFlag" if a["Flag"] == "IsHPChangeByDamage" => Test::Wounded,
             "ByCheckCharacterFly" | "ByContainsParamFlag"
            | "ByCompareGridFightProperty" | "ByIsSplitDamage" | "ByCompareDamageTag" | "ByIsGenderType" | "ByIsControlSkillDisable" | "ByCheckBloodLinkDead" => Test::Const(false),
            "ByCompareSomatoType" | "ByCharacterSomatoWidthType" => Test::Const(false),
            _ => {
                let s = self.miss(t);
                Test::Unknown(s)
            }
        }
    }

    fn slot(&self, j: &J, default: Slot) -> Slot {
        match j.as_str().unwrap_or("") {
            "Layer" => Slot::Layer,
            "LifeTime" => Slot::Life,
            "MaxLayer" => Slot::MaxLayer,
            "CurrentShield" => Slot::Shield,
            "Count" => Slot::Count,
            _ => default,
        }
    }

    // --- instructions ------------------------------------------------------

    pub fn block(&mut self, j: &J) -> Block {
        let mut out = Vec::new();
        for x in j.as_array().cloned().unwrap_or_default().iter() {
            let Some(l) = x.as_array().filter(|l| !l.is_empty()) else { continue };
            let null = J::Null;
            let a = l.get(1).unwrap_or(&null);
            let t = l[0].as_str().unwrap_or("").to_string();
            self.seen.known.0 += 1;
            self.seen.known.1 += 1;
            self.op(&t, a, &mut out);
        }
        out.into()
    }

    fn add_mod(&mut self, name: Sym, who: Aim, a: &J) -> AddMod {
        AddMod {
            who,
            name,
            life: self.opt(&a["LifeTime"]),
            layers: self.opt(&a["LayerAddWhenStack"]),
            max: self.opt(&a["MaxLayer"]),
            count: self.opt(&a["Count"]),
            chance: self.opt(&a["Chance"]),
            now: a["LifeStepImmediately"] == true,
            inherit: match a["InheritCaster"].as_str() {
                Some("TargetSelf") => Some(true),
                Some("CasterSelf") => Some(false),
                _ => None,
            },
            vars: self.vars(&a["DynamicValues"]),
            done: self.block(&a["SuccessTaskList"]),
            failed: self.block(&a["FailTaskList"]),
            any_state: a["AliveOnly"] == false,
        }
    }

    fn op(&mut self, t: &str, a: &J, out: &mut Vec<Op>) {
        let text = |k: &str| a[k].as_str().unwrap_or("").to_string();
        let who = |me: &mut Self| me.aim_or(&a["TargetType"], Aim::Caster);
        let on = |me: &mut Self| me.aim_or(&a["TargetType"], Aim::Owner);
        let add = a["ModifyFunction"] == "Add";
        let op = match t {
            "AddModifier" => {
                let name = self.cite(2, &text("ModifierName"));
                let who = who(self);
                Op::Add(Box::new(self.add_mod(name, who, a)))
            }
            "RemoveModifier" => Op::Remove { who: who(self), name: self.sym(&text("ModifierName")), mine: a["OnlyRemoveCasterAdded"] == true },
            "RemoveSelfModifier" => Op::RemoveSelf,
            "RemoveModifierByBehaviorFlag" => Op::RemoveFlag { who: who(self), flags: self.flags(&a["ModifierBehaviorFlags"]) },
            "DispelStatus" => Op::Dispel { who: who(self), flags: self.flags(&a["BehaviorFlags"]) },
            "PredicateTaskList" => Op::If {
                test: self.test(&a["Predicate"]),
                yes: self.block(&a["SuccessTaskList"]),
                no: self.block(&a["FailedTaskList"]),
            },
            "DefineDynamicValue" => Op::Set {
                who: self.aim_or(&a["TargetType"], Aim::Here),
                key: key(&a["DynamicKey"]),
                scope: if a["ContextScope"].is_null() { Scope::Auto } else { self.scope(&a["ContextScope"]) },
                value: self.val(&a["ResetValue"]),
            },
            "SetDynamicValue" => Op::Set {
                who: self.aim_or(&a["TargetType"], Aim::Here),
                key: key(&a["DynamicKey"]),
                scope: self.scope(&a["ContextScope"]),
                value: self.val(&a["Value"]),
            },
            "SetDynamicValueByAddValue" => Op::AddVar {
                who: self.aim_or(&a["TargetType"], Aim::Here),
                key: key(&a["Key"]),
                scope: self.scope(&a["ContextScope"]),
                value: self.val(&a["AddValue"]),
                min: self.opt(&a["Min"]),
                max: self.opt(&a["Max"]),
            },
            "SetDynamicValueByProperty" => Op::ReadProp {
                who: self.aim_or(&a["ReadTargetType"], Aim::Caster),
                key: key(&a["DynamicKey"]),
                scope: self.scope(&a["ContextScope"]),
                prop: self.prop(&text("Value")),
            },
            "SetDynamicValueByHPRatio" => Op::ReadHp { who: self.aim(&a["ReadTargetType"]), key: key(&a["DynamicKey"]) },
            "SetDynamicValueByCharacterCount" => Op::ReadCount {
                who: self.aim(&a["ReadTargetType"]),
                key: key(&a["DynamicKey"]),
                scope: self.scope(&a["ContextScope"]),
                alive: a["AliveOnly"] == true,
                filter: self.some_test(&a["Predicate"]).map(Box::new),
            },
            "SetDynamicValueByModifierValue" => Op::ReadMod {
                who: self.aim_or(&a["ReadTargetType"], Aim::Owner),
                name: a["ModifierName"].as_str().map(str::to_string).map(|n| self.sym(&n)),
                key: key(&a["DynamicKey"]),
                slot: self.slot(&a["ValueType"], Slot::Layer),
                k: self.opt(&a["Multiplier"]).unwrap_or(Val::K(1.0)),
            },
            "SetDynamicValueByCopying" => Op::ReadVar {
                from: self.aim(&a["FromTargetType"]),
                key: key(&a["FromDynamicKey"]),
                name: a["FromModifierName"].as_str().map(str::to_string).map(|n| self.sym(&n)),
                to: self.aim_or(&a["ToTargetType"], Aim::Caster),
                into: key(&a["ToDynamicKey"]),
            },
            "SetDynamicValueByVariateType" => {
                let k = key(&a["DynamicKey"]);
                match a["VariateType"].as_str().unwrap_or("") {
                    "CurWaveIndex" => Op::ReadWave(k),
                    "ParamValue" => Op::ReadParam(k),
                    "ParamValue2" => Op::ReadClock(k),
                    "MaxMonsterPhase" => Op::ReadPhases { who: self.aim(&a["ReadTargetType"]), key: k },
                    "TargetCharacterID" => Op::ReadId { who: self.aim(&a["ReadTargetType"]), key: k },
                    _ => Op::Unknown(self.miss(t)),
                }
            }
            "SetDynamicValueByFormationIndex" => Op::ReadPlace { who: self.aim(&a["ReadTargetType"]), key: key(&a["DynamicKey"]) },
            "SetDynamicValueByDamageDataProperty" => {
                Op::ReadDamage { key: key(&a["DynamicKey"]), scope: self.scope(&a["ContextScope"]) }
            }
            "SetDynamicValueByBPChange" => Op::ReadSp { key: key(&a["DynamicKey"]), scope: self.scope(&a["ContextScope"]) },
            "SetModifierDynamicValue" => Op::SetModVar {
                who: on(self),
                name: self.sym(&text("ModifierName")),
                key: key(&a["DynamicKey"]),
                value: self.val(&a["NewValue"]),
                add,
            },
            "SetModifierValue" => Op::SetModSlot {
                who: on(self),
                name: a["ModifierName"].as_str().map(str::to_string).map(|n| self.sym(&n)),
                slot: self.slot(&a["ValueType"], Slot::Count),
                value: self.opt(&a["Value"]).unwrap_or(Val::K(-1.0)),
                add,
            },
            "Retarget" => Op::Each {
                who: who(self),
                filter: self.some_test(&a["Predicate"]),
                max: self.opt(&a["MaxNumber"]),
                random: a["ByRandom"] == true,
                limbo: a["IncludeLimbo"] == true,
                body: self.block(&a["TaskList"]),
                none: self.block(&a["FailedTaskList"]),
            },
            "RetargetList" => Op::List {
                who: who(self),
                filter: self.some_test(&a["Predicate"]),
                max: self.opt(&a["MaxNumber"]),
                random: a["ByRandom"] == true,
                body: self.block(&a["TaskList"]),
                none: self.block(&a["FailedTaskList"]),
            },
            "Remodifier" => Op::OnMod {
                who: who(self),
                name: self.sym(&text("ModifierName")),
                by: (!a["CasterFilter"].is_null()).then(|| self.aim(&a["CasterFilter"])),
                filter: self.some_test(&a["PredicateFilter"]),
                max: self.opt(&a["MaxNumber"]),
                body: self.block(&a["TaskList"]),
                none: self.block(&a["FailedTaskList"]),
            },
            "ConditionLoopExecuteTaskList" => Op::While { test: self.test(&a["Predicate"]), body: self.block(&a["TaskList"]) },
            "SetDynamicValueByMaxBP" => Op::ReadSpMax(key(&a["DynamicKey"])),
            "SetDynamicValueByElationPoint" => Op::ReadPunch { key: key(&a["DynamicKey"]), scope: self.scope(&a["ContextScope"]) },
            "SetDynamicValueByChangeValue" => Op::ReadChange(key(&a["DynamicKey"])),
            "SetControlSkillMapping" => Op::Prefer { who: on(self), name: self.sym(&text("SkillTriggerKey")) },
            "ModifyHealData" => Op::ScaleHeal(self.val(&a["Target_HealTakenRatio"])),
            "ReduceStanceRatio" => Op::CutStance { who: who(self), ratio: self.val(&a["ReduceValue"]) },
            "TriggerStanceCountDown" => Op::Break(who(self)),
            "RemoveShield" => Op::Shield { who: who(self), value: Val::K(0.0), add: false },
            "HitDamageSplit" if a["SelfSplitRatio"] == 0 && a["TargetSplitRatio"] == 1 => {
                Op::ShareHp { main: self.aim(&a["SplitTarget"]), subs: Aim::Owner, tied: false }
            }
            "LoopExecuteTaskList" | "LoopExecuteTaskListWithInterval" => {
                Op::Loop { n: self.val(&a["MaxLoopCount"]), body: self.block(&a["TaskList"]) }
            }
            "SwitchCaseByDynamicValue" => {
                let l = a["CaseTaskList"].as_array().cloned().unwrap_or_default();
                Op::Switch {
                    on: self.val(&a["Switch"]),
                    cases: l.iter().map(|c| (self.val(&c["Case"]), self.block(&c["TaskList"]))).collect(),
                    other: self.block(&a["DefaultTaskList"]),
                }
            }
            "SwitchCaseByAttackDamageType" => {
                let l = a["CaseTaskList"].as_array().cloned().unwrap_or_default();
                Op::SwitchElement {
                    cases: l
                        .iter()
                        .filter_map(|c| Some((element(c["Case"].as_str()?)?, self.block(&c["TaskList"]))))
                        .collect(),
                }
            }
            "RandomConfig" => {
                let (o, l) = (a["OddsList"].as_array().cloned().unwrap_or_default(), a["TaskList"].as_array().cloned().unwrap_or_default());
                // Une branche réduite à de l'affichage a disparu : la liste n'est plus alignée.
                if !l.is_empty() && l.len() != o.len() {
                    self.miss("tirage incomplet");
                }
                Op::Random {
                    odds: o.iter().map(|x| self.val(x)).collect(),
                    bodies: l.iter().map(|x| self.block(&J::Array(vec![x.clone()]))).collect(),
                    n: self.opt(&a["RandomCount"]),
                }
            }
            "PerformDelayExecute" => Op::Block(self.block(&a["PerformTaskList"])),
            "AddBuffPerform" | "SequenceConfig" => Op::Block(self.block(&a["TaskList"])),
            // Le moteur joue lui-même les Moments d'Aha.
            "IncludeTaskListTemplate" if a["Name"] == "Elation_StartElationTime" => {
                Op::Aha(self.vars(&a["DynamicValues"]).first().map_or(Val::K(0.0), |v| v.1.clone()))
            }
            "IncludeTaskListTemplate" => Op::Template {
                name: self.cite(1, &text("Name")),
                param: (!a["ParamTarget"].is_null()).then(|| self.aim(&a["ParamTarget"])),
                vars: self.vars(&a["DynamicValues"]),
            },
            "TriggerAbility" => {
                if text("AbilityName").contains("Camera") {
                    return;
                }
                Op::Cast {
                    who: who(self),
                    target: (!a["AbilityInherentTargetType"].is_null()).then(|| self.aim(&a["AbilityInherentTargetType"])),
                    ability: self.cite(3, &text("AbilityName")),
                    vars: self.vars(&a["DynamicValues"]),
                }
            }
            "TriggerParallelAbility" => {
                for x in a["ParallelAbilityList"].as_array().cloned().unwrap_or_default() {
                    let n = x["AbilityName"].as_str().unwrap_or("").to_string();
                    let op = Op::Cast {
                        who: self.aim(&x["TargetType"]),
                        target: (!x["AbilityInherentTargetType"].is_null()).then(|| self.aim(&x["AbilityInherentTargetType"])),
                        ability: self.cite(3, &n),
                        vars: Box::default(),
                    };
                    out.push(op);
                }
                return;
            }
            "TurnInsertAbility" => Op::Insert(Box::new(Insert {
                ability: self.cite(3, &text("AbilityName")),
                who: (!a["TargetType"].is_null()).then(|| self.aim(&a["TargetType"])),
                target: (!a["AbilityTarget"].is_null()).then(|| self.aim(&a["AbilityTarget"])),
                priority: match a["InsertAbilityPriority"].as_str().unwrap_or("") {
                    "MonsterForceKill" => 0,
                    "MonsterDeathRattle" | "MonsterDeathRattleTogether" => 1,
                    "MonsterChangePhase" => 2,
                    "MonsterReviveSelf" | "MonsterReviveOthers" => 3,
                    "MonsterChangeState" => 4,
                    "MonsterBattleCry" => 5,
                    "MonsterBuffSelf" | "MonsterBuffOthers" => 6,
                    "MonsterInsertAttackSelf" | "MonsterInsertAttackOthers" => 7,
                    _ => 8,
                },
                abort: self.flags(&a["AbortBehaviorFlags"]),
                limbo: matches!(a["OwnerAliveState"].as_str(), Some("Mask_AliveOrLimbo" | "Mask_AliveOrRevivable" | "Anyone")),
                check: self.some_test(&a["ActivePredicate"]),
                unused: (a["PreCheck"][0] == "TurnInsertAbilityCondition").then(|| self.val(&a["PreCheck"][1]["Count"])),
                vars: self.vars(&a["DynamicValues"]),
                act: None,
            })),
            "TurnInsertAction" => Op::Insert(Box::new(Insert {
                ability: 0,
                who: (!a["TargetType"].is_null()).then(|| self.aim(&a["TargetType"])),
                target: None,
                priority: 8,
                abort: 0,
                limbo: false,
                check: None,
                unused: None,
                vars: self.vars(&a["DynamicValues"]),
                act: Some(self.sym(a["SkillType"].as_str().and_then(|s| s.strip_prefix("Control")).unwrap_or(""))),
            })),
            "UseSkillOneMore" => Op::Again,
            "CreateBattleEvent" => Op::Event {
                id: self.call(a["EventID"].as_u64().unwrap_or(0) as u32),
                vars: self.vars(&a["DynamicValues"]),
                then: self.block(&a["OnBattleEventCreate"]),
            },
            "AbortInsertAbility" => Op::AbortInsert { who: self.aim(&a["TargetFilter"]), ability: self.sym(&text("AbilityName")) },
            "DamageByAttackProperty" => {
                let h = &a["AttackProperty"][1];
                let base = match h["FormulaType"].as_str() {
                    Some("ByMaxHP") => Base::SelfHp,
                    Some("ByDefenderMaxHP") => Base::TargetHp,
                    None => Base::Attack,
                    Some(o) => {
                        self.miss(&format!("formule {o}"));
                        Base::Attack
                    }
                };
                let kind = h["AttackType"].as_str().unwrap_or("Normal").to_string();
                let one = |me: &mut Self, k: &str, d: f64| me.opt(&h[k]).unwrap_or(Val::K(d));
                Op::Damage {
                    who: self.aim_or(&a["TargetType"], Aim::AbilityTarget),
                    hit: Box::new(Hit {
                        el: h["DamageType"].as_str().and_then(element).unwrap_or(0),
                        ratio: one(self, "DamagePercentage", 0.0),
                        flat: one(self, "DamageValue", 0.0),
                        base,
                        split: one(self, "HitSplitRatio", 1.0),
                        energy: one(self, "SPHitRatio", if h["HitSplitRatio"].is_null() { 1.0 } else { 0.0 }),
                        kind: self.sym(&kind),
                        stance: one(self, "StanceValue", 0.0),
                        bare: h["FinalFormulaType"] == "ByBaseDamage",
                    }),
                }
            }
            "LoseHPByRatio" => Op::LoseHp { who: who(self), ratio: self.val(&a["Ratio"]), floor: self.opt(&a["Floor"]), blocked: a["ConsumeShield"] == true },
            "HealHP" => Op::Heal {
                who: who(self),
                ratio: self.val(&a["HealPercentage"]),
                flat: self.val(&a["ModifyValue"]),
                by_healer: a["FormulaType"] == "HealByHealerMaxHP",
            },
            "SetHP" => Op::SetHp { who: who(self), ratio: self.opt(&a["ModifyRatio"]), value: self.opt(&a["ModifyValue"]) },
            "EnableNegativeHP" => Op::BelowZero,
            "LockTargetHP" => Op::LockUnit { who: who(self), key: self.sym(&text("LockKey")), floor: Some(self.val(&a["Threshold"])) },
            "UnlockTargetHP" => Op::LockUnit { who: who(self), key: self.sym(&text("LockKey")), floor: None },
            "LoseHP" => Op::LoseFlat { who: who(self), by: self.aim_or(&a["SourceType"], Aim::Caster), value: self.val(&a["DamageValue"]) },
            "LockHP" => Op::LockHp { floor: self.val(&a["Threshold"]) },
            "DefineHPSharedGroup" => Op::ShareHp { main: self.aim(&a["MainTarget"]), subs: self.aim(&a["SubTargets"]), tied: a["CanMakeSubDie"] != false },
            "ClearHPSharedGroup" => Op::UnshareHp(self.aim(&a["MainTarget"])),
            "StackProperty" => {
                let prop = self.prop(&text("Property"));
                Op::Property { who: on(self), prop, value: self.val(&a["PropertyValue"]) }
            }
            "StackWeakResistance" => {
                let l = a["StackResistanceList"].as_array().cloned().unwrap_or_default();
                Op::Resist {
                    who: on(self),
                    list: l.iter().filter_map(|x| Some((element(x["DamageType"].as_str()?)?, self.val(&x["Value"])))).collect(),
                }
            }
            "StackStatusResistance" => {
                Op::FlagResist { who: on(self), flag: self.flags(&a["BehaviorFlag"]), value: self.val(&a["Resistance"]) }
            }
            "ModifyActionDelay" => {
                if a["AddNormalizedValue"].is_null() {
                    Op::RawDelay { who: who(self), by: self.val(&a["AddValue"]) }
                } else {
                    Op::Delay { who: who(self), by: self.val(&a["AddNormalizedValue"]) }
                }
            }
            "ResetActionDelay" => Op::SetDelay { who: who(self), to: Val::K(1.0), raw: false },
            "SetActionDelay" if a["NormalizedValue"].is_null() => Op::SetDelay { who: who(self), to: self.val(&a["Value"]), raw: true },
            "SetActionDelay" => Op::SetDelay { who: who(self), to: self.val(&a["NormalizedValue"]), raw: false },
            "ModifyCurrentSkillDelayCost" => Op::TurnCost(self.val(&a["NormalizedValue"])),
            "LockTargetActionDelay" => Op::LockDelay { who: who(self), on: a["Lock"] != false },
            "SetupActionDelayLink" | "ForceSyncActionDelayLink" => {
                Op::Link { main: self.aim(&a["LinkOwner"]), follower: self.aim(&a["Follower"]) }
            }
            "ReleaseActionDelayLink" => Op::Link { main: Aim::None, follower: self.aim(&a["Follower"]) },
            "LockActionDelayChange" => Op::LockDelay { who: self.aim(&a["LockTargetType"]), on: a["IsLock"] != false },
            "SetEntityActionState" => Op::Playable { who: who(self), on: a["ActionState"] != false },
            "SummonMonster" => {
                let l = a["SummonMonsterDataList"].as_array().cloned().unwrap_or_default();
                Op::Summon {
                    list: l
                        .iter()
                        .map(|x| {
                            let m = if x["MonsterIDFromCustomValue"].is_null() {
                                MonsterRef::Id(self.val(&x["MonsterID"]))
                            } else {
                                MonsterRef::Var(key(&x["MonsterIDFromCustomValue"]))
                            };
                            (m, spot(&x["LocationType"]))
                        })
                        .collect(),
                    delay: self.opt(&a["DelayRatio"]),
                }
            }
            "ForceKill" => Op::Kill { who: who(self), silent: a["MuteAllTriggerDeath"] == true },
            "SetDieImmediately" => Op::Vanish(who(self)),
            "SetMonsterPhase" => Op::Phase { who: who(self), set: (a["SetMode"] != "Inc").then(|| self.opt(&a["PhaseNum"]).unwrap_or(Val::K(1.0))) },
            "StackWeakness" if a["OPType"] == "Protected" => Op::Guard { who: who(self), els: elements(&a["WeakList"]) },
            "StackWeakness" => Op::Weak { who: who(self), els: elements(&a["WeakList"]) },
            "ClearWeakness" if a["OPType"] == "Protected" => Op::Unguard { who: who(self), els: elements(&a["WeakList"]) },
            "ClearWeakness" => Op::Unweak { who: who(self), els: elements(&a["WeakList"]) },
            "ExitBreakState" => Op::EndBreak(who(self)),
            "TriggerBreak" => Op::Break(who(self)),
            "ResetStance" => Op::ResetStance(who(self)),
            "DamageStance" => Op::Stance { who: self.aim_or(&a["DefenderTargetType"], Aim::Owner), value: self.val(&a["StanceValue"]) },
            "ModifySPNew" => {
                let who = who(self);
                for (k, share, set) in [
                    ("AddValue", false, false),
                    ("FixedAddValue", false, false),
                    ("AddMaxSPRatio", true, false),
                    ("FixedAddMaxSPRatio", true, false),
                    ("SetMaxSPRatio", true, true),
                ] {
                    if let Some(value) = self.opt(&a[k]) {
                        out.push(Op::Energy { who: who.clone(), value, share, set });
                    }
                }
                return;
            }
            "ModifySpecialSP" => Op::Energy {
                who: who(self),
                value: self.val(if a["FixedAddValue"].is_null() { &a["AddValue"] } else { &a["FixedAddValue"] }),
                share: false,
                set: false,
            },
            "SetActionDelayNearTarget" => Op::Follow { who: who(self), lead: self.aim(&a["NearTargetType"]) },
            "TeamAction" if a["Activated"] == false => return,
            "TeamAction" => Op::Command { by: self.test(&a["ActorPredicate"]), on: self.test(&a["TargetPredicate"]) },
            "LockStance" if a["StanceValueRatio"] == 0 => Op::LockStance,
            "ModifyTeamBoostPoint" => Op::Sp(self.val(&a["ModifyValue"])),
            "ModifyTeamBoostPointMax" => Op::SpMax(self.val(&a["ModifyValue"])),
            "ModifyPunchline" => Op::Punch(self.val(&a["Value"])),
            "InitShield" => Op::Shield { who: who(self), value: self.val(&a["ShieldValue"]), add: false },
            "ModifyShield" => Op::Shield { who: who(self), value: self.val(&a["FormulaValue"]), add: true },
            "AttachSkillTypeDisable" => {
                let l = a["Types"].as_array().cloned().unwrap_or_default();
                let has = |s: &str| l.iter().any(|x| x == s);
                Op::NoSkill { who: on(self), ult: has("Ultra"), skill: has("Skill"), basic: has("Normal") }
            }
            "SetTargetUniqueName" => Op::Unique { who: who(self), name: self.sym(&text("UniqueName")) },
            "SetTargetTeamLocation" => Op::Move { who: who(self), spot: spot(&a["Location"]) },
            // Reste dans son camp : seul son placement à l'écran change.
            "RemoveEntityFromTeamFormation" if a["RemainInTeam"] == true => return,
            "RemoveEntityFromTeamFormation" => Op::Leave(who(self)),
            "AddEntityToTeamFormation" => Op::Join(who(self)),
            "AttachEntityUnselectable" => Op::Untargetable { who: Some(on(self)), when: None },
            "StackCustomUnselectable" => Op::Untargetable { who: None, when: self.some_test(&a["Condition"]) },
            "ModifyDamageData" => {
                if let Some(v) = self.opt(&a["AttackData_ConstFinalDamage"]) {
                    out.push(Op::FinalHit(v));
                }
                let l: Vec<_> = a
                    .as_object()
                    .into_iter()
                    .flatten()
                    .filter_map(|(k, x)| k.split_once('_').filter(|(s, _)| *s != "AttackData").map(|(_, p)| (p.to_string(), x.clone())))
                    .collect();
                if l.is_empty() {
                    return;
                }
                Op::ScaleHit(l.iter().map(|(p, x)| (self.prop(p), self.val(x))).collect())
            }
            "AddStageAbilityByName" => Op::Passive(self.cite(3, &text("StageAbilityName"))),
            "OwnerEntityAddAbility" => Op::Learn(self.cite(3, &text("AbilityName"))),
            "TriggerModifierCustomEvent" => Op::Custom {
                who: who(self),
                kind: a["EventType"]["Value"].as_i64().unwrap_or(0),
                key: (!a["DynamicKey"].is_null()).then(|| key(&a["DynamicKey"])),
                value: self.opt(&a["Value"]),
            },
            "SelectAISkillTarget" => Op::Pick { skill: self.sym(&text("SkillName")), by: self.selector(&a["Selector"]) },
            "UseSkill" => Op::Use(self.sym(&text("SkillName"))),
            "UseSequencedSkill" => Op::UseSequence,
            // Le moteur lance lui-même l'attaque d'un intervenant dont la jauge est pleine.
            "AutoUseUltraSkill" => return,
            // Sans effet sur l'issue du combat.
            "SkillExecutionStart" | "CharacterChangePhase" | "SetResilience" | "WaitFor" | "ToggleSkillPreShow" | "AbortModifierPhasePerform"
            | "SetStanceCount" | "ResetTeammateAttackPerform" | "StackAttackSign" | "OverrideMonsterRankScore" | "LockBattleOperation"
            | "SetBpFeature" | "RemoveBpFeature" | "SetSignedAngleByTarget" | "StartAim" | "StopAim" | "TutorialTaskUnlock"
            | "ChangeMonsterHeadIcon" | "ChangeCharacterConfigParam" | "SwitchBattleArea" | "SetBaseHitStateSpeed"
            | "PlayMonsterHPBarTween" | "ModifyCharacterOutlineTargetRender" | "WaitSkillPerformAbilityFinish"
            | "DestroyBattleCharacter" | "RetargetPerSequence" | "SetDynamicEntityParam" | "ModifyShieldMax"
            | "SetTriggeredFormationAssetAutoCenter" | "ClearEntityUniqueName" | "SetTeammateAttackFormation" | "ReinitProperty"
            | "ModifierRefreshProperty" | "ShowBossHint" | "SetMonsterNameBoardMaxBuffCount" | "ShowAttackTime"
            // Noms masqués par la source : message à l'écran, capture d'image, points de Fiction pure.
            | "ShowBattleSkillEnhanced" | "CLMMOEFOCNP" | "MJHAGGNNBIK" | "DCMCOOMJFNC" | "IHJOIKOLCBG" | "PlayAndWaitRogueSimpleTalk" => return,
            _ => Op::Unknown(self.miss(t)),
        };
        out.push(op);
    }

    fn selector(&mut self, j: &J) -> Selector {
        let null = J::Null;
        let a = j.get(1).unwrap_or(&null);
        let not = a["InverseResultFlag"] == true;
        let t = j[0].as_str().unwrap_or("").to_string();
        match t.as_str() {
            "AIModifierNameSelector" => Selector::Has { name: self.sym(a["ModifierName"].as_str().unwrap_or("")), not },
            "AITaskTargetTypeSelector" => Selector::In { who: self.aim(&a["TargetType"]), not },
            "AIMonsterIDSelector" => Selector::Ids {
                ids: a["MonsterIDList"].as_array().map_or(Box::default(), |l| l.iter().filter_map(|x| x.as_u64().map(|x| x as u32)).collect()),
                not,
            },
            "AIComposeSelector" => {
                let l: Box<[Selector]> = a["SelectorList"].as_array().cloned().unwrap_or_default().iter().map(|x| self.selector(x)).collect();
                if a["ComposeType"] == "ByOr" {
                    Selector::Any(l)
                } else {
                    Selector::All(l)
                }
            }
            "AIMonsterRankSelector" => Selector::Rank,
            "AIComplexSkillAISelector" => Selector::Free,
            _ => {
                self.miss(&t);
                Selector::Free
            }
        }
    }

    fn choice(&mut self, j: &J) -> Choice {
        let a = &j[1];
        let score = a["ConsiderAxisList"]
            .as_array()
            .cloned()
            .unwrap_or_default()
            .iter()
            .map(|x| {
                let b = &x[1];
                match x[0].as_str().unwrap_or("") {
                    "CheckPredicateAxis" => (self.test(&b["Predicate"]), b["SuccessScore"].as_f64().unwrap_or(1.0)),
                    "CheckSkillUsabilityAxis" => (
                        Test::Usable {
                            skill: self.sym(b["SkillName"].as_str().unwrap_or("")),
                            first: b["InitialCD"].as_f64().unwrap_or(1.0),
                            every: b["CD"].as_f64().unwrap_or(1.0),
                        },
                        b["CheckScore"].as_f64().unwrap_or(1.0),
                    ),
                    "ChoseSequencedSkillAxis" => (Test::Const(true), b["CheckScore"].as_f64().unwrap_or(1.0)),
                    t => {
                        let t = t.to_string();
                        (Test::Unknown(self.miss(&t)), 1.0)
                    }
                }
            })
            .collect();
        let what = match a["DecisionList"].as_array() {
            Some(l) => {
                let k = self.groups;
                self.groups += 1;
                Plan::Steps(k, l.clone().iter().map(|x| self.choice(x)).collect())
            }
            None => Plan::Do(self.block(&J::Array(vec![a["RootTask"].clone()]))),
        };
        Choice { score, weight: a["Weight"].as_f64().unwrap_or(1.0), what }
    }

    // --- états et ennemis --------------------------------------------------

    fn modifier(&mut self, name: Sym, j: &J) -> Modifier {
        let stacking = match j["Stacking"].as_str().unwrap_or("") {
            "ReplaceByCaster" => Stacking::PerCaster,
            "Multiple" => Stacking::Many,
            "Merge" | "Refresh" => Stacking::Keep,
            "Prolong" => Stacking::Prolong,
            "ReplaceButKeepLifeTime" => Stacking::KeepLife,
            "RetainGlobalLatestUnique" => Stacking::OnlyOne,
            _ => Stacking::Replace,
        };
        let mut on = Vec::new();
        for c in j["on"].as_array().cloned().unwrap_or_default() {
            let n = c[0].as_str().unwrap_or("").to_string();
            if n.ends_with("_CL") {
                continue;
            }
            match On::by_name(&n) {
                Some(on_) => on.push(Reaction { on: on_, priority: c[1].as_i64().unwrap_or(0) as i32, body: self.block(&c[2]) }),
                None => {
                    self.seen.known.1 += 1;
                    self.seen.known.0 += 1;
                    self.miss(&format!("moment {n}"));
                }
            }
        }
        let aura = j["AdditionConfig"]["SubModifierList"]
            .as_array()
            .cloned()
            .unwrap_or_default()
            .iter()
            .map(|x| {
                let (name, who) = (self.cite(2, x["Name"].as_str().unwrap_or("")), self.aim(&x["TargetType"]));
                self.add_mod(name, who, x)
            })
            .collect();
        let mut watch = Vec::new();
        let list = |v: &J| v.as_array().cloned().unwrap_or_default();
        let vars = list(&j["OnDynamicValueChange"]);
        let vars = vars.iter().flat_map(|w| {
            let unit = matches!(w["ContextScope"].as_str(), Some("ContextOwner" | "TargetEntity"));
            list(&w["Ranges"]).into_iter().map(move |r| (key(&w["Key"]), unit, r))
        });
        let punch = list(&j["OnElationPointChange"]).into_iter().map(|r| (PUNCH, true, r));
        for (key, unit, r) in vars.chain(punch).collect::<Vec<_>>() {
            let w = Watch {
                key,
                unit,
                min: self.val(&r["Min"]),
                max: self.val(&r["Max"]),
                enter: self.block(&r["OnEnterRange"]),
                change: self.block(&r["OnChange"]),
                exit: self.block(&r["OnExitRange"]),
            };
            if !(w.enter.is_empty() && w.change.is_empty() && w.exit.is_empty()) {
                watch.push(w);
            }
        }
        let mut sense = Vec::new();
        for w in list(&j["OnAbilityPropertyChange"]) {
            let prop = self.prop(w["Property"].as_str().unwrap_or(""));
            for r in list(&w["Ranges"]) {
                let w = Watch {
                    key: 0,
                    unit: true,
                    min: self.val(&r["Min"]),
                    max: self.val(&r["Max"]),
                    enter: self.block(&r["OnEnterRange"]),
                    change: self.block(&r["OnChange"]),
                    exit: self.block(&r["OnExitRange"]),
                };
                sense.push((prop, w));
            }
        }
        Modifier {
            name,
            bad: false,
            flags: self.flags(&j["BehaviorFlagList"]),
            stacking,
            max: self.opt(&j["MaxLayer"]),
            layers: self.opt(&j["LayerAddWhenStack"]),
            life: self.opt(&j["LifeTime"]),
            count: self.opt(&j["Count"]),
            at_start: j["LifeStepMoment"] == "ModifierPhase1End",
            vars: self.reads(&j["DynamicValues"]),
            hears: on.iter().fold(0, |a, r| a | r.on.bit()),
            on: on.into(),
            aura,
            watch: watch.into(),
            sense: sense.into(),
        }
    }

    fn beast(&mut self, id: u32, r: RawBeast) -> Beast {
        self.groups = 0;
        let mut skills: Vec<_> = r.skills.into_iter().collect();
        skills.sort_by(|a, b| a.0.cmp(&b.0));
        let skills = skills
            .into_iter()
            .map(|(n, s)| Skill {
                name: self.sym(&n),
                label: s.name,
                ability: self.sym(&s.ability),
                reach: match s.target.as_str() {
                    "AllEnemy" => SkillReach::Enemies,
                    "Caster" => SkillReach::Caster,
                    "FriendSelect" | "LightSelect" => SkillReach::Friend,
                    "AllTeamMember" | "AllLightMember" => SkillReach::Friends,
                    _ => SkillReach::Enemy,
                },
                kind: self.sym(if s.kind.is_empty() { "Normal" } else { &s.kind }),
                energy: s.energy,
                filter: (!s.filter.is_null()).then(|| self.aim(&s.filter)),
                when: s.when.iter().map(|(k, v, yes)| (key(&J::String(k.clone())), *v, *yes == 1)).collect(),
                cd: [s.cd.first().copied().unwrap_or(1.0), s.cd.get(1).copied().unwrap_or(1.0)],
            })
            .collect();
        Beast {
            id,
            name: r.name,
            template: r.template,
            group: r.group,
            rank: r.rank,
            delay: r.delay,
            bars: r.stances.max(1),
            phases: r.phases.max(1),
            bulk: r.bulk,
            resist: r.resist.iter().map(|(k, v)| (self.flag(k), *v)).collect(),
            skills,
            passives: r.passives.iter().map(|s| self.sym(s)).collect(),
            stock: r.stock.iter().map(|s| self.sym(s)).collect(),
            vars: r.vars.iter().map(|(k, v)| (key(&J::String(k.clone())), *v)).collect(),
            params: r.params,
            ai: r.ai.iter().map(|x| self.choice(x)).collect(),
            groups: self.groups,
            sequence: r.sequence.iter().map(|s| self.sym(s)).collect(),
            gaps: Vec::new(),
            known: (0, 0),
            rename: r
                .rename
                .values()
                .flatten()
                .map(|(a, b)| (self.sym(a), self.sym(b)))
                .collect(),
            base: [1, 2, 3].map(|i| r.base.get(i).copied().unwrap_or(0.0)),
            joins: r.kind == "DummyCharacter",
            dark: r.team == "TeamDark",
        }
    }
}

fn spot(j: &J) -> Spot {
    match j.as_str().unwrap_or("") {
        "First" | "KeepOnFirst" => Spot::First,
        "BeforeCaster" | "AroundCaster" => Spot::Before,
        "AfterCaster" => Spot::After,
        "KeepOnEdge" => Spot::Edge,
        _ => Spot::Last,
    }
}
