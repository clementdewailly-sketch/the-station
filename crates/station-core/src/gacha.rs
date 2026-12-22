//! Historique de vœux (« sauts ») : import de fichiers SRGF v1 et UIGF v4,
//! formats d'échange communautaires produits par les outils d'export
//! d'historique. Calcul des compteurs de pitié et des statistiques.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::error::{Error, Result};

/// Un saut, tel que stocké.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Pull {
    /// Identifiant unique attribué par le jeu (croissant dans le temps).
    pub id: String,
    pub gacha_type: u32,
    pub gacha_id: String,
    pub item_id: u32,
    pub name: String,
    pub item_type: String,
    pub rank: u8,
    /// Heure locale du serveur, « AAAA-MM-JJ hh:mm:ss ».
    pub time: String,
}

/// Contenu d'un fichier importé.
#[derive(Debug, Clone, PartialEq)]
pub struct ImportFile {
    pub uid: String,
    pub lang: String,
    pub format: &'static str,
    pub pulls: Vec<Pull>,
}

// Les champs numériques sont parfois écrits en texte, parfois en nombre.
#[derive(Deserialize)]
#[serde(untagged)]
enum NumOrStr {
    Num(u64),
    Str(String),
}

impl NumOrStr {
    fn into_string(self) -> String {
        match self {
            NumOrStr::Num(n) => n.to_string(),
            NumOrStr::Str(s) => s,
        }
    }
    fn to_u32(&self) -> Option<u32> {
        match self {
            NumOrStr::Num(n) => u32::try_from(*n).ok(),
            NumOrStr::Str(s) => s.trim().parse().ok(),
        }
    }
}

#[derive(Deserialize)]
struct RawItem {
    id: NumOrStr,
    gacha_type: NumOrStr,
    #[serde(default)]
    gacha_id: Option<NumOrStr>,
    item_id: NumOrStr,
    #[serde(default)]
    name: String,
    #[serde(default)]
    item_type: String,
    rank_type: NumOrStr,
    time: String,
}

#[derive(Deserialize)]
struct SrgfInfo {
    uid: NumOrStr,
    #[serde(default)]
    lang: String,
}

#[derive(Deserialize)]
struct Srgf {
    info: SrgfInfo,
    list: Vec<RawItem>,
}

#[derive(Deserialize)]
struct UigfAccount {
    uid: NumOrStr,
    #[serde(default)]
    lang: String,
    list: Vec<RawItem>,
}

#[derive(Deserialize)]
struct Uigf4 {
    hkrpg: Vec<UigfAccount>,
}

fn convert(items: Vec<RawItem>) -> Result<Vec<Pull>> {
    let mut out = Vec::with_capacity(items.len());
    for it in items {
        let bad = || Error::Import("une ligne du fichier est incomplète (type, objet ou rareté)".into());
        out.push(Pull {
            gacha_type: it.gacha_type.to_u32().ok_or_else(bad)?,
            item_id: it.item_id.to_u32().ok_or_else(bad)?,
            rank: it.rank_type.to_u32().ok_or_else(bad)? as u8,
            id: it.id.into_string(),
            gacha_id: it.gacha_id.map(NumOrStr::into_string).unwrap_or_default(),
            name: it.name,
            item_type: it.item_type,
            time: it.time,
        });
    }
    sort_pulls(&mut out);
    Ok(out)
}

/// Ordre chronologique : l'identifiant du jeu croît avec le temps, mais il
/// faut comparer des nombres (longueurs égales) et non du texte.
pub fn sort_pulls(pulls: &mut [Pull]) {
    pulls.sort_by(|a, b| a.id.len().cmp(&b.id.len()).then_with(|| a.id.cmp(&b.id)));
}

/// Lit un fichier SRGF v1 ou UIGF v4. Un fichier UIGF peut contenir
/// plusieurs comptes : chacun est renvoyé séparément.
pub fn parse_file(bytes: &[u8]) -> Result<Vec<ImportFile>> {
    let value: serde_json::Value = serde_json::from_slice(bytes)
        .map_err(|_| Error::Import("ce fichier n'est pas un JSON valide".into()))?;

    if value.get("hkrpg").is_some() {
        let f: Uigf4 = serde_json::from_value(value)
            .map_err(|e| Error::Import(format!("fichier UIGF illisible : {e}")))?;
        return f
            .hkrpg
            .into_iter()
            .map(|a| {
                Ok(ImportFile {
                    uid: a.uid.into_string(),
                    lang: a.lang,
                    format: "UIGF v4",
                    pulls: convert(a.list)?,
                })
            })
            .collect();
    }
    if value.get("info").is_some() && value.get("list").is_some() {
        let f: Srgf = serde_json::from_value(value)
            .map_err(|e| Error::Import(format!("fichier SRGF illisible : {e}")))?;
        return Ok(vec![ImportFile {
            uid: f.info.uid.into_string(),
            lang: f.info.lang,
            format: "SRGF",
            pulls: convert(f.list)?,
        }]);
    }
    Err(Error::Import(
        "format non reconnu : seuls les fichiers SRGF et UIGF v4 (Star Rail) sont acceptés".into(),
    ))
}

// ---------------------------------------------------------------------------
// Statistiques
// ---------------------------------------------------------------------------

/// Bannières dont la pitié est commune. Les bannières de collaboration
/// partagent pitié et garantie avec les bannières d'événement correspondantes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Pool {
    Character,
    LightCone,
    Standard,
    Departure,
    Other,
}

impl Pool {
    pub fn of(gacha_type: u32) -> Pool {
        match gacha_type {
            11 | 21 => Pool::Character,
            12 | 22 => Pool::LightCone,
            1 => Pool::Standard,
            2 => Pool::Departure,
            _ => Pool::Other,
        }
    }

    /// Nombre de sauts garantissant un 5 étoiles.
    pub fn hard_pity(self) -> u32 {
        match self {
            Pool::LightCone => 80,
            Pool::Departure => 50,
            _ => 90,
        }
    }

    /// Bannière avec 50/50 (ou 75/25) et garantie.
    pub fn has_guarantee(self) -> bool {
        matches!(self, Pool::Character | Pool::LightCone)
    }
}

/// Objets 5 étoiles de la bannière permanente : en obtenir un sur une
/// bannière d'événement signifie que le 50/50 (ou 75/25) a été perdu.
pub const STANDARD_FIVE_STARS: &[u32] = &[
    // Personnages : Himeko, Welt, Bronya, Gepard, Clara, Yanqing, Bailu.
    1003, 1004, 1101, 1104, 1107, 1209, 1211,
    // Cônes de lumière permanents 5 étoiles.
    23000, 23002, 23003, 23004, 23005, 23012, 23013,
];

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct FiveStar {
    pub item_id: u32,
    pub name: String,
    pub time: String,
    /// Nombre de sauts pour l'obtenir.
    pub pity: u32,
    /// Objet de la bannière permanente obtenu sur une bannière d'événement.
    pub lost_fifty_fifty: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct PoolStats {
    pub pool: Pool,
    pub total: u32,
    /// Sauts depuis le dernier 5 étoiles.
    pub pity5: u32,
    /// Sauts depuis le dernier 4 étoiles ou mieux.
    pub pity4: u32,
    pub hard_pity: u32,
    /// Le prochain 5 étoiles sera l'objet mis en avant (garantie active).
    pub guaranteed: bool,
    pub five_stars: Vec<FiveStar>,
    pub four_star_count: u32,
    /// Moyenne de sauts par 5 étoiles (0 s'il n'y en a pas).
    pub average_pity: f64,
    pub first_time: Option<String>,
    pub last_time: Option<String>,
}

/// Calcule les statistiques de chaque bannière. `pulls` doit être trié dans
/// l'ordre chronologique (voir [`sort_pulls`]).
pub fn stats(pulls: &[Pull]) -> Vec<PoolStats> {
    let mut by_pool: BTreeMap<Pool, PoolStats> = BTreeMap::new();
    for p in pulls {
        let pool = Pool::of(p.gacha_type);
        let s = by_pool.entry(pool).or_insert_with(|| PoolStats {
            pool,
            total: 0,
            pity5: 0,
            pity4: 0,
            hard_pity: pool.hard_pity(),
            guaranteed: false,
            five_stars: Vec::new(),
            four_star_count: 0,
            average_pity: 0.0,
            first_time: None,
            last_time: None,
        });
        s.total += 1;
        s.pity5 += 1;
        s.pity4 += 1;
        if s.first_time.is_none() {
            s.first_time = Some(p.time.clone());
        }
        s.last_time = Some(p.time.clone());
        match p.rank {
            5 => {
                let lost = pool.has_guarantee() && STANDARD_FIVE_STARS.contains(&p.item_id);
                s.five_stars.push(FiveStar {
                    item_id: p.item_id,
                    name: p.name.clone(),
                    time: p.time.clone(),
                    pity: s.pity5,
                    lost_fifty_fifty: lost,
                });
                s.guaranteed = lost;
                s.pity5 = 0;
                s.pity4 = 0;
            }
            4 => {
                s.four_star_count += 1;
                s.pity4 = 0;
            }
            _ => {}
        }
    }
    by_pool
        .into_values()
        .map(|mut s| {
            if !s.five_stars.is_empty() {
                let sum: u32 = s.five_stars.iter().map(|f| f.pity).sum();
                s.average_pity = sum as f64 / s.five_stars.len() as f64;
            }
            s
        })
        .collect()
}
