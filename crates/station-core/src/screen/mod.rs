//! Interprétation des écrans du jeu : à partir du texte lu sur l'image de la
//! fenêtre (et de lui seul), reconnaît la fiche d'un personnage, une relique,
//! un cône, les traces ou un résultat de fin de jeu.
//!
//! Ce module ne capture rien et ne lit aucune image : il reçoit des lignes de
//! texte avec leur position. Règle générale : une lecture douteuse est
//! ignorée (elle sera refaite à l'image suivante), jamais devinée.
//!
//! Toutes les positions sont exprimées dans l'interface de référence du jeu,
//! 1920 × 1080 ; voir [`Viewport`] pour le passage aux pixels réels.

mod achievements;
pub mod currency;
mod endgame;
mod lineup;
mod names;
pub(crate) mod relic;
#[cfg(feature = "db")]
mod recorder;
mod session;
pub(crate) mod sheet;
mod teams;
mod text;

pub use achievements::{is_achievements, parse_achievements};
pub use endgame::{mode_on_screen, parse_result, result_title, EndgameMode, EndgameResult};
pub use lineup::{parse_lineup, teams_of_run, Lineup};
pub use names::{ExtraNames, Names, Who};
pub use relic::{is_bag, is_equipped, parse_relic, RelicError};
#[cfg(feature = "db")]
pub use recorder::{Recorder, Target};
pub use session::{Pending, Session};
pub use teams::{is_team_page, menu_tiles, parse_game_team, team_name, Tile, MENU, TEAM_MEMBERS};
pub use text::normalize;
pub use sheet::{
    eidolon_rings, eidolons, ex_eidolon, original_eidolons, is_character_page, is_worn, parse_header, parse_light_cone, parse_popup, parse_summary,
    parse_traces, sidebar_tabs, trace_points, Header, Summary, Tab,
};

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

use crate::enka::{LightConeState, Relic};

/// Ligne de texte lue ; `x`, `y` désignent son centre.
#[derive(Debug, Clone, PartialEq)]
pub struct Line {
    pub text: String,
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    pub confidence: f32,
}

impl Line {
    pub fn left(&self) -> f32 {
        self.x - self.w / 2.0
    }
}

/// Zone de l'interface de référence (1920 × 1080).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Zone {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    pub anchor: Anchor,
}

/// Bord auquel le jeu accroche un élément quand l'écran n'est pas en 16:9.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Anchor {
    Left,
    Center,
    Right,
}

const fn zone(x: f32, y: f32, w: f32, h: f32, anchor: Anchor) -> Zone {
    Zone { x, y, w, h, anchor }
}

/// Titre de la page et « Voie / Nom », en haut à gauche.
pub const HEADER: Zone = zone(96.0, 28.0, 350.0, 78.0, Anchor::Left);
/// Onglets de la fiche (Détails, Traces, Reliques…).
pub const SIDEBAR: Zone = zone(120.0, 130.0, 300.0, 530.0, Anchor::Left);
/// Panneau de droite : résumé, cône ou relique sélectionnée.
pub const PANEL: Zone = zone(1470.0, 105.0, 430.0, 530.0, Anchor::Right);
/// Bouton d'action sous le panneau (« Retirer », « Changer »…).
pub const ACTION: Zone = zone(1470.0, 940.0, 430.0, 90.0, Anchor::Right);
/// Relique choisie dans le Sac, puis la ligne « Équipé » en dessous.
pub const BAG_PANEL: Zone = zone(1396.0, 118.0, 462.0, 530.0, Anchor::Right);
pub const BAG_OWNER: Zone = zone(1396.0, 850.0, 462.0, 90.0, Anchor::Right);
/// Arbre des traces : seuls les niveaux affichés sous les nœuds comptent.
pub const TRACE_TREE: Zone = zone(930.0, 310.0, 520.0, 530.0, Anchor::Center);
/// Fenêtre « Détails des stats ».
pub const POPUP: Zone = zone(430.0, 270.0, 1000.0, 540.0, Anchor::Center);
/// Bandeau de fin de combat (« Défi réussi »).
pub const RESULT_TITLE: Zone = zone(560.0, 60.0, 800.0, 430.0, Anchor::Center);
/// Tout l'écran.
pub const FULL: Zone = zone(0.0, 0.0, 1920.0, 1080.0, Anchor::Center);
/// UID, en bas à gauche.
pub const UID: Zone = zone(20.0, 1030.0, 230.0, 46.0, Anchor::Left);
/// Noms des quatre membres de l'équipe, à droite pendant l'exploration.
pub const TEAM: Zone = zone(1480.0, 190.0, 430.0, 550.0, Anchor::Right);
/// « Activé » ou « Non activé », sur la page de l'Ex-eidolon.
pub const EX_STATUS: Zone = zone(1480.0, 322.0, 420.0, 50.0, Anchor::Right);
/// Centres des six nœuds d'eidolon, de E1 à E6.
pub const EIDOLON_NODES: [(f32, f32); 6] =
    [(669.0, 232.0), (1065.0, 219.0), (1538.0, 425.0), (1320.0, 902.0), (841.0, 870.0), (394.0, 783.0)];

/// Passage de l'interface de référence aux pixels de la fenêtre.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Viewport {
    pub width: f32,
    pub height: f32,
    pub scale: f32,
    /// L'interface reste en 16:9 au milieu de l'image, au lieu de s'accrocher
    /// aux bords.
    pub centered: bool,
}

impl Viewport {
    pub fn new(width: usize, height: usize) -> Self {
        let (w, h) = (width as f32, height as f32);
        Self { width: w, height: h, scale: (w / 1920.0).min(h / 1080.0), centered: false }
    }

    /// Image plus large que 16:9 (21:9, 32:9).
    pub fn is_wide(&self) -> bool {
        self.width / self.scale > 1930.0
    }

    /// Hauteur en trop de chaque côté, sur une image moins large que 16:9
    /// (16:10, 4:3), dans l'unité de l'interface de référence.
    pub fn margin(&self) -> f32 {
        let extra = (self.height / self.scale - 1080.0) / 2.0;
        if extra > 5.0 { extra } else { 0.0 }
    }

    /// Zone à lire : agrandie de la marge, car on ne sait pas à quel bord un
    /// élément est accroché.
    pub fn grown(&self, z: Zone) -> Zone {
        let m = self.margin();
        Zone { y: z.y - m, h: z.h + 2.0 * m, ..z }
    }

    /// Fenêtre trop petite pour que le texte reste lisible.
    pub fn too_small(&self) -> bool {
        self.scale < 0.6
    }

    fn offset(&self, anchor: Anchor) -> (f32, f32) {
        let extra = self.width - 1920.0 * self.scale;
        let x = match anchor {
            _ if self.centered => extra / 2.0,
            Anchor::Left => 0.0,
            Anchor::Center => extra / 2.0,
            Anchor::Right => extra,
        };
        (x, (self.height - 1080.0 * self.scale) / 2.0)
    }

    /// Rectangle en pixels (x, y, largeur, hauteur) d'une zone.
    pub fn to_pixels(&self, z: Zone) -> (f32, f32, f32, f32) {
        let (ox, oy) = self.offset(z.anchor);
        (ox + z.x * self.scale, oy + z.y * self.scale, z.w * self.scale, z.h * self.scale)
    }

    /// Ligne lue en pixels (coin haut gauche + taille) → interface de référence.
    pub fn line(&self, anchor: Anchor, text: String, rect: (f32, f32, f32, f32), confidence: f32) -> Line {
        let (ox, oy) = self.offset(anchor);
        let (w, h) = (rect.2 / self.scale, rect.3 / self.scale);
        Line {
            text,
            x: (rect.0 - ox) / self.scale + w / 2.0,
            y: (rect.1 - oy) / self.scale + h / 2.0,
            w,
            h,
            confidence,
        }
    }
}

/// Stats finales telles que le jeu les affiche (propriété → valeur ; les
/// pourcentages sont des fractions : 81,1 % → 0,811).
pub type Stats = BTreeMap<String, f64>;

/// Ce qu'un écran apprend sur un personnage.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Reading {
    Summary { level: u32, promotion: u32, stats: Stats },
    Stats { stats: Stats },
    /// `None` : l'écran indique qu'aucun cône n'est équipé.
    LightCone { light_cone: Option<LightConeState> },
    Relic { relic: Relic },
    /// Niveaux hors bonus d'eidolon, par identifiant de point.
    Traces { traces: Vec<(u32, u32)> },
    Eidolon { eidolon: u32 },
    ExEidolon { unlocked: bool },
}

impl Reading {
    /// Deux lectures de même clé se remplacent l'une l'autre.
    pub(crate) fn key(&self) -> u8 {
        match self {
            Reading::Summary { .. } => 0,
            Reading::Stats { .. } => 1,
            Reading::LightCone { .. } => 2,
            Reading::Traces { .. } => 3,
            Reading::Eidolon { .. } => 4,
            Reading::ExEidolon { .. } => 5,
            Reading::Relic { relic } => 10 + relic.slot as u8,
        }
    }

    /// Nom court de ce qui a été lu, pour l'interface (« relic:head »…).
    pub fn part(&self) -> String {
        match self {
            Reading::Summary { .. } => "summary".into(),
            Reading::Stats { .. } => "stats".into(),
            Reading::LightCone { .. } => "light_cone".into(),
            Reading::Traces { .. } => "traces".into(),
            Reading::Eidolon { .. } => "eidolon".into(),
            Reading::ExEidolon { .. } => "ex_eidolon".into(),
            Reading::Relic { relic } => format!("relic:{}", relic.slot.as_str()),
        }
    }
}
