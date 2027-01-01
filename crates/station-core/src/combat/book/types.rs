//! Instructions des scripts, telles que le moteur les joue.

use super::*;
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
    /// Bonus d'un ennemi qu'une capacité peut dissiper (Pela, Luka, Luocha).
    pub good: bool,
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
            pub(super) fn by_name(s: &str) -> Option<On> {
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
pub(super) const KNOWN_FLAGS: [&str; 24] = [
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
