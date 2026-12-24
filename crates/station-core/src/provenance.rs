//! D'où vient une information du joueur, et de quand elle date.
//!
//! Tout ce que l'app sait du compte porte ces deux repères, au même endroit et
//! sous la même forme : personnages, reliques, étapes de build, résultats.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Source {
    /// Vitrine publique du compte : valeurs exactes.
    Enka,
    /// Compte HoYoLAB : valeurs arrondies comme en jeu.
    Hoyolab,
    /// Lecture de l'écran du jeu : valeurs telles qu'affichées.
    Ecran,
    /// Saisi par le joueur.
    Manuel,
    /// Écrit par une version plus récente de l'app.
    #[serde(other)]
    Autre,
}

impl Source {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Enka => "enka",
            Self::Hoyolab => "hoyolab",
            Self::Ecran => "ecran",
            Self::Manuel => "manuel",
            Self::Autre => "autre",
        }
    }

    pub fn parse(s: &str) -> Self {
        [Self::Enka, Self::Hoyolab, Self::Ecran, Self::Manuel].into_iter().find(|k| k.as_str() == s).unwrap_or(Self::Autre)
    }
}

/// Origine et date (secondes depuis 1970) d'une information.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Stamp {
    pub source: Source,
    pub updated_at: u64,
}

impl Stamp {
    pub fn new(source: Source, updated_at: u64) -> Self {
        Self { source, updated_at }
    }
}
