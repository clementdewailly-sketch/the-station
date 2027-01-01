//! Arbre d'un kit : ce que `combat.txt` décrit, une fois lu.

use super::*;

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
    /// Alliés présents, mnémesprits compris.
    NAllies,
    /// Personnages protégés par un bouclier.
    NShield,
    /// PV du meilleur bouclier.
    ShieldHp,
    /// Banger le plus élevé parmi les personnages.
    MaxBanger,
    MaxWeak,
    NWeak,
    /// Somme des PV max des personnages.
    TeamHp,
    /// A un mnémesprit sur le terrain.
    HasMemo,
    /// Ennemis sur le point d'agir.
    NReady,
    /// Ennemis en état de Rupture de faiblesse.
    NBroken,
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
    /// Ceux que le porteur a posés lui-même.
    MyDebuff,
    /// Le dégât sur la durée qui vient d'agir porte ce nom.
    Ticked,
    /// Bonus dissipables d'un ennemi.
    NBuff,
    NDot,
    /// Porte un dégât sur la durée d'un des éléments donnés : dotof(qui, Fire+Wind).
    DotOf,
    /// Ralenti par un malus.
    Slowed,
    /// DÉF réduite par un malus.
    DefCut,
    /// Robustesse restante.
    Tough,
    /// Alliés (mnémesprits compris) dont au moins un bonus agit sur l'unité.
    Givers,
    /// Cumuls d'un effet nommé : stk(qui, nom).
    Stk,
    /// Plus grand nombre de cumuls d'un effet parmi les ennemis : maxstk(nom).
    MaxStk,
    /// L'effet nommé est présent.
    Has,
    Eidolon,
    /// Ex-eidolon débloqué.
    Ex,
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
    /// Total de celui des coéquipiers.
    MateBanger,
    /// La compétence ou l'ultime en cours vise des alliés ; un seul allié (relevé dans le jeu : `vise`).
    Aids,
    Lone,
    MaxTough,
    /// ATQ de base (personnage et cône), que les bonus en pourcentage multiplient.
    BaseAtk,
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
    /// Tirage au sort entre 0 et 1, renouvelé à chaque lecture.
    Rand,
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
    /// Fin du tour du porteur, tour de pose compris (`LifeStepImmediately`).
    Now,
    /// Début du tour du porteur (`ModifierPhase1End`).
    Early,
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
        /// Seulement parmi les ennemis que l'attaque vient de toucher.
        among: bool,
        /// Allégresse prise en compte, si celle de l'auteur du coup est plus basse.
        least: Option<Expr>,
        /// Part de chaque coup de l'attaque, relevée dans le jeu (vide : un seul coup).
        parts: Option<Arc<[f64]>>,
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
    /// Comme `repeat`, mais chaque passage vise un ennemi debout tiré au hasard.
    Bounce { n: Expr, sel: Sel, body: Block },
    /// Fin des coups : la rupture extrême tombe ici, avant que le kit retire ses bonus passagers.
    EndAttack,
    /// Joue le bloc une fois par ennemi visé, `tgt` étant chacun à son tour.
    Each { sel: Sel, body: Block },
    /// Le lanceur, ou l'unité nommée après `by`, joue une de ses capacités.
    Do { ab: u16, by: Who },
    Adv { sel: Sel, filter: Option<Expr>, by: Expr },
    /// Pendant « recover » : l'ennemi reste en Rupture, perd ce tour et rejoue après cette part d'action.
    Stay { sel: Sel, by: Expr },
    Energy { sel: Sel, filter: Option<Expr>, n: Expr, raw: bool },
    Sp(Expr),
    SpMax(Expr),
    /// Vaut une dépense de points de compétence, sans en retirer (Frisson de Sparxie).
    Spent(Expr),
    Heal { sel: Sel, n: Expr },
    /// Rend des PV sans que ce soit un soin : ni bonus, ni réaction.
    Mend { sel: Sel, n: Expr },
    /// `cap` : les boucliers reçus de la même source s'ajoutent jusqu'à ce total.
    Shield { sel: Sel, n: Expr, dur: Expr, id: u16, cap: Option<Expr>, now: bool },
    /// Retire une part des dégâts en train d'être subis (pendant « hurting »).
    Absorb(Expr),
    /// Dégâts reportés sur une autre unité : ni réduits, ni reportés à nouveau.
    Suffer { sel: Sel, n: Expr },
    /// Retire des affaiblissements posés par l'ennemi, les plus récents d'abord.
    Cleanse { sel: Sel, n: Expr },
    /// Dissipe n bonus d'un ennemi.
    Strip { sel: Sel, n: Expr },
    /// Effets de contrôle que l'unité ignorera ; `team` : dépensé par toute
    /// l'équipe à la fin de l'action qui en a posé un.
    Ward { sel: Sel, n: Expr, team: bool },
    Lose { sel: Sel, n: Expr },
    /// Dégâts bruts du niveau lui-même : des frappes au hasard, qui n'appartiennent à personne.
    Quake { n: Expr, times: Expr },
    Punch(Expr),
    Banger { sel: Sel, filter: Option<Expr>, n: Expr, dur: Expr },
    /// Tour supplémentaire ; `free` : l'unité peut y lancer son ultime.
    Extra { sel: Sel, free: bool },
    /// L’unité a déjà utilisé l’action de ce tour (compétence de soutien de Himeko • Nova).
    Used { sel: Sel },
    Summon { memo: u16 },
    Dismiss { memo: u16 },
    /// Met des unités hors du combat, ou les y remet.
    Pause { sel: Sel, on: bool },
    /// Retrait : comme une pause, et les ennemis ne peuvent plus viser ces alliés.
    Away { sel: Sel, on: bool },
    /// Relance la dernière compétence utilisée, sans son coût.
    Again { sel: Sel },
    Implant { sel: Sel, element: Option<u8>, dur: Expr },
    /// Retire les faiblesses que le lanceur avait posées.
    Unplant { sel: Sel },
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
    /// État du jeu que les scripts des boss cherchent, posé sur le niveau ou sur des unités.
    Stage { name: u16, on: Option<Sel> },
    /// Inflige des dégâts de faille comme si l'ennemi venait d'être brisé.
    Shatter { sel: Sel, mult: Expr, upto: Option<Expr> },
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
    /// Un allié vient de blesser un ennemi : `n` = PV retirés, `nhit` = dégâts affichés, `w` = 0 pour des DGT réels.
    Harm,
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
    /// Une action, même ennemie, se termine et un ennemi a reçu un affaiblissement,
    /// y compris par un effet déclenché après l'attaque.
    Tainted,
    /// Un allié (`src`) vient de poser un affaiblissement à un ennemi (`tgt`), à chaque pose.
    Afflict,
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
    /// Un ennemi (`tgt`) change de phase.
    Phase,
    /// Un ennemi (`tgt`) va sortir de l'état de Rupture, à son tour.
    Recover,
    /// Un ennemi (`tgt`) entre en renfort, la vague déjà commencée.
    Arrive,
}

pub const N_EVENTS: usize = 44;

pub(super) const EVENTS: [(&str, Event); N_EVENTS] = [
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
    ("harm", Event::Harm),
    ("struck", Event::Struck),
    ("allystruck", Event::AllyStruck),
    ("break", Event::Break),
    ("kill", Event::Kill),
    ("hploss", Event::HpLoss),
    ("healed", Event::Healed),
    ("spused", Event::SpUsed),
    ("spgain", Event::SpGain),
    ("debuffed", Event::Debuffed),
    ("tainted", Event::Tainted),
    ("afflict", Event::Afflict),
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
    ("phase", Event::Phase),
    ("recover", Event::Recover),
    ("arrive", Event::Arrive),
];

/// Condition d'activation d'un élément : eidolon ou trace majeure.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Gate {
    Always,
    Eidolon(u8),
    /// Ex-eidolon, à part des six autres.
    Ex,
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
    /// Aura montrée au jeu comme un affaiblissement : elle compte dans `ndebuff`.
    pub shown: bool,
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
    /// Joue dès son arrivée, sans attendre une jauge.
    pub now: bool,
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
    /// Cible de la compétence et de l'ultime dans le jeu : 0 ennemis, 1 soi, 2 un allié, 3 toute l'équipe.
    pub aims: [u8; 2],
    pub techs: Vec<Tech>,
    /// Ce que le script ne reproduit pas : montré dans l'app.
    pub notes: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Kind {
    Character,
    /// Personnage dont le joueur a désactivé Novaflare : son kit d'origine.
    Former,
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
    /// Marque tenue par le moteur pour un kit : le jeu n'y voit pas un affaiblissement de plus.
    pub fn silent(&self, id: u16) -> bool {
        self.get(id).starts_with("compte_")
    }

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

/// Effet laissé par une rupture, dans l'ordre des éléments.
pub const RUPTURES: [&str; 7] = [
    "faille_saignement",
    "faille_brulure",
    "faille_gel",
    "faille_choc",
    "faille_erosion",
    "faille_enchevetrement",
    "faille_emprisonnement",
];
