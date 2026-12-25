//! Ce que la base échange avec l'interface.

use serde::{Deserialize, Serialize};

use crate::enka::{LightConeState, Stat, SubStat, Upgrades};
use crate::hoyolab::RunDetail;
use crate::provenance::{Source, Stamp};
use crate::screen::{EndgameResult, Stats};

/// Partie jouée (« run »), composition gardée (« plan ») ou objectif atteint
/// (« goal ») d'un mode à construction de partie. Le détail appartient à l'interface.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ModeEntry {
    #[serde(default)]
    pub id: String,
    /// « universe » ou « currency ».
    pub mode: String,
    pub kind: String,
    #[serde(default)]
    pub at: u64,
    pub data: serde_json::Value,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Account {
    pub id: String,
    pub uid: String,
    pub server: String,
    pub nickname: String,
    pub level: u32,
    pub world_level: u32,
    pub signature: String,
    pub achievement_count: u32,
    pub character_count: u32,
    pub showcase_at: Option<u64>,
    pub showcase_next_at: Option<u64>,
    pub created_at: u64,
    pub updated_at: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct OwnedLightCone {
    pub id: u32,
    pub level: u32,
    pub promotion: u32,
    pub superimposition: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct OwnedRelic {
    pub id: String,
    pub piece_id: u32,
    pub set_id: u32,
    pub slot: String,
    pub rarity: u8,
    pub level: u32,
    pub main: Stat,
    pub subs: Vec<SubStat>,
    /// D'où elle vient, et la dernière fois qu'elle a été vue ou déplacée.
    #[serde(flatten)]
    pub stamp: Stamp,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct OwnedCharacter {
    pub id: String,
    pub character_id: u32,
    pub level: u32,
    pub promotion: u32,
    pub eidolon: u32,
    #[serde(flatten)]
    pub upgrades: Upgrades,
    pub light_cone: Option<OwnedLightCone>,
    pub traces: Vec<(u32, u32)>,
    pub relics: Vec<OwnedRelic>,
    #[serde(flatten)]
    pub stamp: Stamp,
    /// Stats finales vues sur la fiche en jeu (propriété → valeur, les
    /// pourcentages en fraction), et date de cette lecture.
    pub stats: Option<Stats>,
    pub stats_at: Option<u64>,
}

/// Effet de l'ajout d'une relique non portée.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum BagEffect {
    Added,
    /// La même relique était connue à un niveau inférieur.
    Updated,
    /// Déjà connue, dans le sac ou portée par un personnage.
    Known,
}

/// Build d'un personnage à un moment donné : ce qui se compare dans le temps.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct BuildData {
    pub level: u32,
    pub eidolon: u32,
    #[serde(flatten)]
    pub upgrades: Upgrades,
    pub light_cone: Option<OwnedLightCone>,
    /// Triées par identifiant de point.
    pub traces: Vec<(u32, u32)>,
    /// Dans l'ordre des emplacements.
    pub relics: Vec<BuildRelic>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stats: Option<Stats>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct BuildRelic {
    pub piece_id: u32,
    pub set_id: u32,
    pub slot: String,
    pub rarity: u8,
    pub level: u32,
    pub main: Stat,
    pub subs: Vec<SubStat>,
}

/// Étape de l'historique des builds.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct BuildEntry {
    pub id: String,
    pub started_at: u64,
    #[serde(flatten)]
    pub stamp: Stamp,
    pub data: BuildData,
}

/// Résultat d'un défi de fin de jeu enregistré.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct EndgameRun {
    pub id: String,
    pub at: u64,
    pub source: Source,
    /// Relu par le joueur (toujours vrai pour une saisie manuelle).
    pub checked: bool,
    #[serde(flatten)]
    pub result: EndgameResult,
    /// Étoiles obtenues : elles ne sont pas lues à l'écran.
    pub stars: Option<u32>,
    /// Équipes jouées, dans l'ordre des nœuds.
    #[serde(default)]
    pub teams: Vec<Vec<u32>>,
    /// Rotation, niveaux et bonus, quand HoYoLAB les donne.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub detail: Option<RunDetail>,
}

#[derive(Serialize, Deserialize)]
pub(super) struct RunData {
    #[serde(flatten)]
    pub result: EndgameResult,
    pub stars: Option<u32>,
    #[serde(default)]
    pub teams: Vec<Vec<u32>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub detail: Option<RunDetail>,
}

/// Équipe vue en jeu.
#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct SeenLineup {
    pub id: String,
    /// Dans l'ordre de l'écran.
    pub characters: Vec<u32>,
    pub first_at: u64,
    pub last_at: u64,
}

/// Équipe enregistrée : composée dans l'app, ou relevée dans un emplacement du jeu.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Team {
    /// Vide pour une nouvelle équipe.
    #[serde(default)]
    pub id: String,
    /// Nom choisi par le joueur dans l'app ; vide s'il n'en a pas donné.
    #[serde(default)]
    pub name: String,
    /// Emplacement dans le jeu, à partir de 1. Ses membres suivent alors le jeu.
    #[serde(default)]
    pub game_slot: Option<u32>,
    /// Nom affiché par le jeu.
    #[serde(default)]
    pub game_name: String,
    /// De un à quatre personnages, dans l'ordre.
    pub characters: Vec<u32>,
    #[serde(default)]
    pub note: String,
    #[serde(default)]
    pub favorite: bool,
    #[serde(default)]
    pub created_at: u64,
    #[serde(flatten)]
    pub stamp: Stamp,
}

/// Effet d'une lecture à l'écran.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ReadingEffect {
    /// Personnage ajouté au compte.
    Added,
    Updated,
    /// Rien de nouveau par rapport à ce qui est enregistré.
    Unchanged,
    /// Personnage pas encore connu : il faut d'abord voir l'onglet Détails.
    NeedsSummary,
}

/// Saisie manuelle d'un personnage.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CharacterInput {
    pub character_id: u32,
    pub level: u32,
    pub eidolon: u32,
    #[serde(flatten)]
    pub upgrades: Upgrades,
    pub light_cone: Option<OwnedLightCone>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct ShowcaseReport {
    pub added: u32,
    pub updated: u32,
    pub relics: u32,
    pub skipped: u32,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct PullImportReport {
    pub added: u32,
    pub already_known: u32,
}

impl From<&LightConeState> for OwnedLightCone {
    fn from(l: &LightConeState) -> Self {
        Self { id: l.id, level: l.level, promotion: l.promotion, superimposition: l.superimposition }
    }
}
