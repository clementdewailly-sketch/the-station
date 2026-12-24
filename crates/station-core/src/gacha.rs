//! Historique de vœux (« sauts ») : import de fichiers SRGF v1 et UIGF v4,
//! formats d'échange communautaires produits par les outils d'export
//! d'historique. Calcul des compteurs de pitié et des statistiques.

use std::collections::{BTreeMap, HashMap};

use serde::{Deserialize, Serialize};

use crate::catalogue::Catalogue;
use crate::error::{Error, Result};
use crate::hoyolab::WarpRead;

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
    /// Facultatif dans UIGF v4 : retrouvé alors par le catalogue.
    #[serde(default)]
    rank_type: Option<NumOrStr>,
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
            rank: match &it.rank_type {
                Some(r) => r.to_u32().filter(|r| (3..=5).contains(r)).ok_or_else(bad)? as u8,
                None => 0,
            },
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

/// Complète les lignes sans rareté ni nom, que UIGF v4 autorise.
pub fn complete(pulls: &mut [Pull], cat: &Catalogue) -> Result<()> {
    for p in pulls {
        let known = cat
            .character(p.item_id)
            .map(|c| (c.rarity, &c.name))
            .or_else(|| cat.light_cone(p.item_id).map(|l| (l.rarity, &l.name)));
        if p.rank == 0 {
            p.rank = known.map(|k| k.0).ok_or_else(|| {
                Error::Import(format!("le fichier ne donne pas la rareté de l'objet {}, inconnu du catalogue", p.item_id))
            })?;
        }
        if p.name.is_empty() {
            p.name = known.map(|k| k.1.clone()).unwrap_or_default();
        }
    }
    Ok(())
}

/// Fuseau du serveur d'un UID, en heures : les dates de l'historique y sont écrites.
pub fn server_timezone(uid: &str) -> i8 {
    (crate::combat::rotations::server_offset(uid) / 3600) as i8
}

/// Historique d'un compte au format UIGF v4, relisible par les autres outils.
pub fn to_uigf(uid: &str, pulls: &[Pull], now: u64) -> serde_json::Value {
    let list: Vec<_> = pulls
        .iter()
        .map(|p| {
            serde_json::json!({
                "id": p.id,
                "gacha_id": p.gacha_id,
                "gacha_type": p.gacha_type.to_string(),
                "item_id": p.item_id.to_string(),
                "count": "1",
                "time": p.time,
                "name": p.name,
                "item_type": p.item_type,
                "rank_type": p.rank.to_string(),
            })
        })
        .collect();
    serde_json::json!({
        "info": {
            "export_timestamp": now,
            "export_app": "The Station",
            "export_app_version": env!("CARGO_PKG_VERSION"),
            "version": "v4.0",
        },
        "hkrpg": [{ "uid": uid, "timezone": server_timezone(uid), "lang": "fr-fr", "list": list }],
    })
}

// ---------------------------------------------------------------------------
// Statistiques
// ---------------------------------------------------------------------------

/// Bannières dont la pitié est commune. Les bannières de la collaboration Fate
/// ont leurs propres compteurs, indépendants de toutes les autres (règles
/// affichées en jeu : « calculées indépendamment de tous les autres types »).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Pool {
    Character,
    LightCone,
    CollabCharacter,
    CollabLightCone,
    Standard,
    Departure,
    Other,
}

impl Pool {
    pub fn of(gacha_type: u32) -> Pool {
        match gacha_type {
            11 => Pool::Character,
            12 => Pool::LightCone,
            21 => Pool::CollabCharacter,
            22 => Pool::CollabLightCone,
            1 => Pool::Standard,
            2 => Pool::Departure,
            _ => Pool::Other,
        }
    }

    /// Nombre de sauts garantissant un 5 étoiles.
    pub fn hard_pity(self) -> u32 {
        match self {
            Pool::LightCone | Pool::CollabLightCone => 80,
            Pool::Departure => 50,
            _ => 90,
        }
    }

    /// Bannière avec 50/50 (ou 75/25) et garantie.
    pub fn has_guarantee(self) -> bool {
        self.is_light_cone() || matches!(self, Pool::Character | Pool::CollabCharacter)
    }

    pub fn is_light_cone(self) -> bool {
        matches!(self, Pool::LightCone | Pool::CollabLightCone)
    }
}

/// Objets 5 étoiles de la bannière permanente : en obtenir un sur une
/// bannière d'événement signifie que le 50/50 (ou 75/25) a été perdu. Ne sert
/// que si la bannière est inconnue : depuis la 3.2, le joueur peut aussi choisir
/// d'anciens personnages limités dans la liste des « perdus ».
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
    /// Obtenu grâce à la garantie : aucun 50/50 n'a été joué.
    pub was_guaranteed: bool,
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
    /// Faux si les compteurs viennent de HoYoLAB, qui ne donne que les 5 étoiles.
    pub four_stars_known: bool,
    /// Moyenne de sauts par 5 étoiles (0 s'il n'y en a pas).
    pub average_pity: f64,
    /// 50/50 joués (hors garantie), et gagnés.
    pub fifty_played: u32,
    pub fifty_won: u32,
    /// Part des joueurs qui ont eu moins de chance, de 0 à 1, avec autant de 5 étoiles.
    pub luck: Option<f64>,
    pub first_time: Option<String>,
    pub last_time: Option<String>,
}

impl PoolStats {
    fn new(pool: Pool) -> Self {
        Self {
            pool,
            total: 0,
            pity5: 0,
            pity4: 0,
            hard_pity: pool.hard_pity(),
            guaranteed: false,
            five_stars: Vec::new(),
            four_star_count: 0,
            four_stars_known: true,
            average_pity: 0.0,
            fifty_played: 0,
            fifty_won: 0,
            luck: None,
            first_time: None,
            last_time: None,
        }
    }

    fn push_five(&mut self, item_id: u32, name: String, time: String, pity: u32, lost: bool) {
        // Une garantie ne peut pas être perdue : si l'historique le dit,
        // c'est qu'il manque des sauts, et le 50/50 a bien été joué.
        let sure = self.guaranteed && !lost;
        if self.pool.has_guarantee() && !sure {
            self.fifty_played += 1;
            self.fifty_won += u32::from(!lost);
        }
        self.five_stars.push(FiveStar { item_id, name, time, pity, lost_fifty_fifty: lost, was_guaranteed: sure });
        self.guaranteed = lost;
    }

    fn averaged(mut self) -> Self {
        if !self.five_stars.is_empty() {
            let sum: u32 = self.five_stars.iter().map(|f| f.pity).sum();
            self.average_pity = sum as f64 / self.five_stars.len() as f64;
            self.luck = crate::odds::luck(self.pool, self.five_stars.len(), sum);
        }
        self
    }
}

/// Calcule les statistiques de chaque bannière. `pulls` doit être trié dans
/// l'ordre chronologique (voir [`sort_pulls`]). `featured` : objet vedette de
/// chaque bannière, par numéro.
pub fn stats(pulls: &[Pull], featured: &HashMap<u32, u32>) -> Vec<PoolStats> {
    let mut by_pool: BTreeMap<Pool, PoolStats> = BTreeMap::new();
    for p in pulls {
        let pool = Pool::of(p.gacha_type);
        let s = by_pool.entry(pool).or_insert_with(|| PoolStats::new(pool));
        s.total += 1;
        s.pity5 += 1;
        s.pity4 += 1;
        if s.first_time.is_none() {
            s.first_time = Some(p.time.clone());
        }
        s.last_time = Some(p.time.clone());
        match p.rank {
            5 => {
                let star = p.gacha_id.parse().ok().and_then(|g: u32| featured.get(&g));
                let lost = pool.has_guarantee()
                    && star.map_or_else(|| STANDARD_FIVE_STARS.contains(&p.item_id), |s| *s != p.item_id);
                s.push_five(p.item_id, p.name.clone(), p.time.clone(), s.pity5, lost);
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
        .map(PoolStats::averaged)
        .collect()
}

/// Complète les statistiques de l'historique importé avec les 5 étoiles lus sur
/// HoYoLAB. Bannière par bannière, la source la plus avancée donne les
/// compteurs ; les dates, que HoYoLAB ne donne pas, sont reprises du fichier.
pub fn with_hoyolab(mut stats: Vec<PoolStats>, reads: &[WarpRead]) -> Vec<PoolStats> {
    for r in reads {
        match stats.iter_mut().find(|s| s.pool == r.pool) {
            Some(s) => {
                if let Some(new) = merged(s, r) {
                    *s = new;
                }
            }
            None => stats.extend(merged(&PoolStats::new(r.pool), r)),
        }
    }
    stats.sort_by_key(|s| s.pool);
    stats
}

/// `None` : l'historique importé est plus récent, il est gardé tel quel.
fn merged(old: &PoolStats, read: &WarpRead) -> Option<PoolStats> {
    let (known, seen) = (&old.five_stars, &read.fives);
    let (k, s) = (known.len(), seen.len());
    // Combien de 5 étoiles de HoYoLAB, depuis le plus ancien, sont déjà couverts
    // par le fichier : les deux listes sont calées l'une sur l'autre.
    let common = if k == 0 || s == 0 {
        if k > 0 || (s == 0 && old.pity5 > read.pity) {
            return None;
        }
        0
    } else {
        let fits = |k: usize, s: usize| (1..=k.min(s)).all(|i| known[k - i].item_id == seen[s - i].item);
        let ahead = (0..s).find(|n| fits(k, s - n));
        let behind = (1..k).find(|n| fits(k - n, s));
        match (ahead, behind) {
            // Le fichier a des 5 étoiles que HoYoLAB n'avait pas encore.
            (a, Some(b)) if a.is_none_or(|a| b < a) => return None,
            (Some(0), _) if old.pity5 > read.pity => return None,
            (Some(a), _) => s - a,
            (None, _) => 0,
        }
    };
    let mut out = PoolStats::new(old.pool);
    // Ce que HoYoLAB n'a plus, avant sa première ligne.
    let earlier = if common > 0 { k.saturating_sub(common) } else { 0 };
    for f in &known[..earlier] {
        out.push_five(f.item_id, f.name.clone(), f.time.clone(), f.pity, f.lost_fifty_fifty);
    }
    for (i, f) in seen.iter().enumerate() {
        let time = (i < common && common - i <= k).then(|| known[k - (common - i)].time.clone());
        out.push_five(f.item, f.name.clone(), time.unwrap_or_default(), f.count, old.pool.has_guarantee() && !f.up);
    }
    out.pity5 = read.pity;
    out.total = read.pity + out.five_stars.iter().map(|f| f.pity).sum::<u32>();
    out.first_time.clone_from(&old.first_time);
    // Aucun saut depuis le fichier : ses 4 étoiles sont encore justes.
    out.four_stars_known = old.total > 0 && out.pity5 == old.pity5 && common == s;
    if out.four_stars_known {
        (out.pity4, out.four_star_count) = (old.pity4, old.four_star_count);
        out.last_time.clone_from(&old.last_time);
    }
    Some(out.averaged())
}
