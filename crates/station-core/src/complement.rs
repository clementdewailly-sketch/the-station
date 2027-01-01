//! Complément du catalogue : les personnages, cônes, reliques et succès tout
//! juste sortis que StarRailRes ne connaît pas encore.
//!
//! Construit par `tools/complement/construire.mjs`, publié sur la branche
//! principale de l'app et fusionné au chargement. Il n'ajoute que ce qui
//! manque : dès que la source habituelle a rattrapé le jeu, c'est elle qui fait foi.

use std::collections::{BTreeMap, HashMap, HashSet};

use serde::{Deserialize, Serialize};

use crate::catalogue::{Achievement, AchievementSeries, Character, LightCone, Pack, RelicPiece, RelicSet, series_name};
use crate::error::{Error, Result};
use crate::screen::ExtraNames;
use crate::sheets::{ConeSheet, ExEidolon, Item, Sheet, SheetPack};

/// Version du format. À incrémenter si la structure change.
pub const COMPLEMENT_FORMAT: u32 = 1;

/// Hébergeurs d'où une image du complément peut venir.
const IMAGE_HOSTS: &[&str] = &[
    "https://raw.githubusercontent.com/fribbels/hsr-optimizer/",
    "https://raw.githubusercontent.com/umaichanuwu/StarRailTextures/",
    "https://enka.network/ui/hsr/",
    "https://static.wikia.nocookie.net/houkai-star-rail/",
];

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ComplementInfo {
    pub format: u32,
    pub fingerprint: String,
    pub built_at: u64,
    pub source: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Additions {
    pub characters: Vec<Character>,
    pub light_cones: Vec<LightCone>,
    pub relic_sets: Vec<RelicSet>,
    pub relics: Vec<RelicPiece>,
    pub achievements: Vec<Achievement>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct SheetAdditions {
    pub characters: Vec<Sheet>,
    pub cones: Vec<ConeSheet>,
    pub items: Vec<Item>,
    /// Ex-eidolons, par personnage : la source habituelle n'en a aucun.
    #[serde(default)]
    pub ex: BTreeMap<u32, ExEidolon>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Complement {
    pub info: ComplementInfo,
    pub catalogue: Additions,
    pub sheets: SheetAdditions,
    /// Noms anglais des nouveautés, pour lire l'écran d'un jeu en anglais.
    #[serde(default)]
    pub names_en: ExtraNames,
    /// Image du catalogue → adresses où la trouver, par ordre de préférence.
    #[serde(default)]
    pub images: HashMap<String, Vec<String>>,
}

/// Ajoute les éléments absents, en gardant la liste triée. Rend vrai si elle a changé.
fn add_missing<T: Clone>(list: &mut Vec<T>, extra: &[T], id: impl Fn(&T) -> u32) -> bool {
    let known: HashSet<u32> = list.iter().map(&id).collect();
    let before = list.len();
    list.extend(extra.iter().filter(|x| !known.contains(&id(x))).cloned());
    let changed = list.len() > before;
    if changed {
        list.sort_by_key(id);
    }
    changed
}

impl Complement {
    pub fn from_json(bytes: &[u8]) -> Result<Self> {
        let mut c: Self = serde_json::from_slice(bytes)?;
        if c.info.format != COMPLEMENT_FORMAT {
            return Err(Error::Catalogue(format!("format de complément {} non pris en charge", c.info.format)));
        }
        // Un personnage n'est utile qu'avec sa fiche, et inversement.
        let sheets: HashSet<u32> = c.sheets.characters.iter().map(|s| s.id).collect();
        if let Some(x) = c.catalogue.characters.iter().find(|x| !sheets.contains(&x.id)) {
            return Err(Error::Catalogue(format!("complément incomplet : pas de fiche pour {}", x.name)));
        }
        for urls in c.images.values_mut() {
            urls.retain(|u| IMAGE_HOSTS.iter().any(|h| u.starts_with(h)));
        }
        Ok(c)
    }

    /// Complète le catalogue. Rend vrai s'il a changé.
    pub fn fill_pack(&self, pack: &mut Pack) -> bool {
        let add = &self.catalogue;
        let mut changed = add_missing(&mut pack.characters, &add.characters, |c| c.id);
        changed |= add_missing(&mut pack.light_cones, &add.light_cones, |c| c.id);
        changed |= add_missing(&mut pack.relic_sets, &add.relic_sets, |s| s.id);
        changed |= add_missing(&mut pack.relics, &add.relics, |r| r.id);
        if add_missing(&mut pack.achievements, &add.achievements, |a| a.id) {
            changed = true;
            for a in &add.achievements {
                if !pack.achievement_series.iter().any(|s| s.id == a.series) {
                    pack.achievement_series.push(AchievementSeries { id: a.series, name: series_name(a.series), count: 0 });
                }
            }
            for s in &mut pack.achievement_series {
                s.count = pack.achievements.iter().filter(|a| a.series == s.id).count() as u32;
            }
        }
        changed
    }

    /// Complète les fiches. Rend vrai si elles ont changé.
    pub fn fill_sheets(&self, pack: &mut SheetPack) -> bool {
        let mut changed = add_missing(&mut pack.characters, &self.sheets.characters, |c| c.id);
        changed |= add_missing(&mut pack.cones, &self.sheets.cones, |c| c.id);
        changed |= add_missing(&mut pack.items, &self.sheets.items, |i| i.id);
        for c in &mut pack.characters {
            let ex = self.sheets.ex.get(&c.id);
            if ex.is_some() && c.ex.as_ref() != ex {
                c.ex = ex.cloned();
                changed = true;
            }
        }
        changed
    }

    /// Adresses de secours d'une image.
    pub fn image_urls(&self, path: &str) -> &[String] {
        self.images.get(path).map_or(&[], Vec::as_slice)
    }
}
