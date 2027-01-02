//! Plan de jeu : ce qu'un joueur décide tour par tour, à la place des règles
//! simples de l'équipe. Tout ce que le plan ne dit pas suit ces règles.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

/// Ce que le personnage fait à son tour.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Play {
    /// Comme l'équipe le jouerait seule.
    #[default]
    Free,
    Basic,
    Skill,
}

/// Une décision : elle porte sur le n-ième tour ou le n-ième ultime d'un personnage.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Order {
    pub play: Play,
    /// Ultime prêt : occasions à laisser passer avant de le lancer. Il s'en
    /// présente une au début et à la fin de chaque tour, allié ou ennemi.
    pub wait: u8,
    /// Ennemi visé, de gauche à droite ; rien : le choix habituel.
    pub aim: Option<u8>,
}

/// Décisions, par personnage (indice dans l'équipe) et par numéro à partir de 0.
/// Moment attendu pour lancer un ultime prêt, quel que soit le combat.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum When {
    /// L'ennemi visé est brisé.
    Broken,
    /// L'ennemi visé a encore sa robustesse.
    Whole,
    /// L'ennemi visé a encore plus que cette part de ses PV, en centièmes.
    Above(u8),
    /// Son porteur vient d'agir, ou agit : l'ultime ne coupe pas le tour d'un autre.
    Own,
}

/// Règles et décisions d'un joueur.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Plan {
    /// Attente de chaque ultime, valable tout le combat.
    pub when: [Option<When>; 4],
    /// Points de compétence à partir desquels chacun joue sa compétence, même
    /// si son effet court encore.
    pub spend: [Option<u8>; 4],
    pub turns: BTreeMap<(u8, u16), Order>,
    pub ults: BTreeMap<(u8, u16), Order>,
}

/// Où en est chaque personnage dans son plan.
#[derive(Debug, Clone, Copy, Default)]
pub struct Progress {
    pub turns: u16,
    pub ults: u16,
    /// Occasions déjà laissées passer pour l'ultime en attente.
    pub held: u8,
    /// Ultimes de chaque équipier déjà lancés lors du dernier sien.
    pub seen: [u16; 4],
}
