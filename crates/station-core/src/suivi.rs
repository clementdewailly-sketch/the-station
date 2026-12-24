//! Paquet du suivi des vœux et des succès : bannières datées, objet vedette de
//! chaque bannière, jades et titres anglais des succès. Construit par
//! tools/suivi et publié avec l'app.

use std::collections::{BTreeMap, HashMap};

use serde::{Deserialize, Serialize};

use crate::error::{Error, Result};

pub const SUIVI_FORMAT: u32 = 1;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct SuiviInfo {
    pub format: u32,
    pub fingerprint: String,
    pub built_at: u64,
}

/// Date : secondes, et vrai si c'est l'heure du serveur du joueur.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
pub struct Moment(pub i64, pub bool);

impl Moment {
    /// En secondes UTC, pour un serveur décalé de `offset` secondes.
    pub fn at(self, offset: i64) -> i64 {
        self.0 - if self.1 { offset } else { 0 }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum BannerKind {
    Character,
    LightCone,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Banner {
    pub id: u32,
    pub kind: BannerKind,
    pub item: u32,
    pub begin: Moment,
    pub end: Moment,
    pub rerun: bool,
    pub fours: Vec<u32>,
}

/// Bannière avec ses dates en secondes UTC.
#[derive(Debug, Clone, Serialize)]
pub struct DatedBanner {
    pub id: u32,
    pub kind: BannerKind,
    pub item: u32,
    pub begin: i64,
    pub end: i64,
    pub rerun: bool,
    pub fours: Vec<u32>,
}

/// De quoi afficher un objet absent du catalogue.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Item {
    pub id: u32,
    pub name: String,
    pub path: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub element: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Gift {
    pub id: u32,
    pub text: String,
}

/// Jades ou sauts offerts une seule fois.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Income {
    pub id: String,
    pub name: String,
    pub jades: u32,
    pub passes: u32,
    pub until: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct News {
    pub text: String,
    pub url: String,
    pub until: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Series {
    pub id: u32,
    pub name: String,
    pub order: i32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct French {
    pub series: u32,
    pub title: String,
    pub desc: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hide_desc: Option<String>,
    pub hidden: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AchievementExtra {
    pub id: u32,
    pub jades: u32,
    /// Titre et description en anglais.
    pub title: String,
    pub desc: String,
    /// Version d'arrivée, à partir de la 4.8.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub since: Option<String>,
    /// Texte français d'un succès pas encore au catalogue.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fr: Option<French>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Suivi {
    pub info: SuiviInfo,
    pub version: String,
    pub banners: Vec<Banner>,
    pub items: Vec<Item>,
    /// Objet vedette de chaque bannière.
    pub featured: HashMap<u32, u32>,
    /// Cône de signature de chaque personnage limité.
    pub signatures: BTreeMap<u32, u32>,
    pub gifts: Vec<Gift>,
    pub income: Vec<Income>,
    pub news: Vec<News>,
    pub series: Vec<Series>,
    /// Dans l'ordre du jeu.
    pub achievements: Vec<AchievementExtra>,
}

impl Suivi {
    pub fn from_json(bytes: &[u8]) -> Result<Self> {
        let s: Suivi = serde_json::from_slice(bytes)?;
        if s.info.format != SUIVI_FORMAT {
            return Err(Error::Catalogue(format!("format de suivi {} non pris en charge", s.info.format)));
        }
        if s.featured.len() < 250 || s.achievements.len() < 1900 || s.series.len() < 9 {
            return Err(Error::Catalogue("paquet du suivi incomplet".into()));
        }
        Ok(s)
    }

    /// Bannières en cours et annoncées, les premières à finir d'abord.
    pub fn banners(&self, now: i64, offset: i64) -> Vec<DatedBanner> {
        let mut out: Vec<DatedBanner> = self
            .banners
            .iter()
            .map(|b| DatedBanner {
                id: b.id,
                kind: b.kind,
                item: b.item,
                begin: b.begin.at(offset),
                end: b.end.at(offset),
                rerun: b.rerun,
                fours: b.fours.clone(),
            })
            .filter(|b| b.end > now)
            .collect();
        out.sort_by_key(|b| (b.begin.max(now), b.id));
        out
    }
}
