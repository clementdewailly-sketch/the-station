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

mod parse;
mod tree;

pub use parse::parse;
pub use tree::*;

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
    /// Compétence de soutien : une compétence, avec ses propres bonus en plus.
    pub const ASSIST: Mask = 1 << 11;
    pub const TAGS: Mask = 0xffff;
    pub const ELEMENTS: Mask = !TAGS;

    pub const NAMES: [(&str, Mask); 12] = [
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
        ("assist", ASSIST),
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
    Be "be", Wbe "wbe", BrkDmg "brkdmg", SBreak "sbreak", SbHit "sbhit", NoWeak "noweak",
    Err "err", Ehr "ehr", Eres "eres", Ohb "ohb", InHeal "inheal", ShieldB "shieldb",
    // Chances de résister à un effet de contrôle.
    Steady "steady", Hardy "hardy",
    True "true", Ela "elation", ElaConv "elaconv", Merry "merry", Mult "mult",
    Dr "dr", Aggro "aggro", AhaSpd "ahaspd", Exo "exo", Debt "debt",
    // La robustesse retirée compte aussi en super faille avant la rupture.
    SbAny "sbany",
    // Simple marque, sans effet chiffré.
    Mark "mark",
}

pub const N_STATS: usize = Stat::ALL.len();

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
