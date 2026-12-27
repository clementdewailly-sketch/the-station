//! Carte d'exploration : mondes, zones, étages et points à trouver.
//!
//! Paquet construit par `tools/carte/construire.mjs`, embarqué puis tenu à jour
//! comme les kits. L'interface le lit tel quel ; le cœur vérifie seulement qu'il
//! est cohérent, et dit d'où viennent ses images.

use std::collections::HashSet;

use serde::Deserialize;

use crate::error::{Error, Result};

/// Version du format de paquet. À incrémenter si la structure change.
pub const CARTE_FORMAT: u32 = 1;

/// Hébergeurs des images de la carte officielle : aucun autre n'est demandé.
const HOSTS: [&str; 5] =
    ["act.hoyoverse.com", "act-webstatic.hoyoverse.com", "act-upload.hoyoverse.com", "webstatic.hoyoverse.com", "uploadstatic.mihoyo.com"];

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct CarteInfo {
    pub format: u32,
    pub built_at: u64,
    pub fingerprint: String,
    /// Version de la page de HoYoLAB, exigée dans chaque demande.
    #[serde(default)]
    pub revision: String,
    /// Zones et leur total de coffres d'après HoYoLAB, quand il en donne un.
    #[serde(skip)]
    pub chests: Vec<(u32, u32)>,
}

#[derive(Deserialize)]
struct Label {
    id: u32,
}

/// Numéro, sorte, x, y, capture, étage où il mène, nombre, moment.
#[derive(Deserialize)]
struct Point(u32, u32, f64, f64, String, u32, u32, u32);

#[derive(Deserialize)]
struct Floor {
    id: u32,
    img: String,
    size: [f64; 2],
    points: Vec<Point>,
}

#[derive(Deserialize)]
struct Zone {
    id: u32,
    parent: u32,
    #[serde(default)]
    chests: u32,
    floors: Vec<Floor>,
}

#[derive(Deserialize)]
struct World {
    zones: Vec<Zone>,
}

#[derive(Deserialize)]
struct Pack {
    info: CarteInfo,
    hosts: Vec<String>,
    labels: Vec<Label>,
    worlds: Vec<World>,
}

/// Vérifie un paquet et renvoie sa fiche d'identité.
pub fn check(json: &[u8]) -> Result<CarteInfo> {
    let mut pack: Pack = serde_json::from_slice(json)?;
    let bad = |what: &str| Err(Error::Invalid(format!("carte incohérente : {what}")));
    if pack.info.format != CARTE_FORMAT {
        return Err(Error::Invalid(format!("carte au format {}, l'app attend le format {CARTE_FORMAT}", pack.info.format)));
    }
    let hosted = |h: &String| h.strip_prefix("https://").and_then(|h| h.split_once('/')).is_some_and(|(h, _)| HOSTS.contains(&h));
    if !pack.hosts.iter().all(hosted) {
        return bad("images d'un autre site");
    }
    let known = |img: &str| img.split_once(':').and_then(|(n, _)| n.parse::<usize>().ok()).is_some_and(|n| n < pack.hosts.len());
    let labels: HashSet<u32> = pack.labels.iter().map(|l| l.id).collect();
    let zones: HashSet<u32> = pack.worlds.iter().flat_map(|w| &w.zones).map(|z| z.id).collect();
    let floors: Vec<&Floor> = pack.worlds.iter().flat_map(|w| &w.zones).flat_map(|z| &z.floors).collect();
    let ids: HashSet<u32> = floors.iter().map(|f| f.id).collect();
    if floors.is_empty() || ids.len() != floors.len() {
        return bad("étages");
    }
    if pack.worlds.iter().flat_map(|w| &w.zones).any(|z| z.floors.is_empty() || (z.parent != 0 && !zones.contains(&z.parent))) {
        return bad("zones");
    }
    let mut seen = HashSet::new();
    for f in floors {
        if !known(&f.img) || f.size.iter().any(|s| !(1.0..=20_000.0).contains(s)) {
            return bad("image d'un étage");
        }
        for Point(id, label, x, y, img, to, ..) in &f.points {
            let placed = x.is_finite() && y.is_finite() && labels.contains(label) && (*to == 0 || ids.contains(to));
            if !placed || !(img.is_empty() || known(img)) || !seen.insert(*id) {
                return bad(&format!("point {id}"));
            }
        }
    }
    pack.info.chests = pack.worlds.iter().flat_map(|w| &w.zones).filter(|z| z.chests > 0).map(|z| (z.id, z.chests)).collect();
    Ok(pack.info)
}

/// Adresse d'une image demandée par l'interface sous la forme
/// `carte/<taille>/<hébergeur>/<chemin>`, allégée par l'hébergeur lui-même.
/// `None` : ce n'est pas une image de la carte.
pub fn image_url(path: &str) -> Option<String> {
    let (size, rest) = path.strip_prefix("carte/")?.split_once('/')?;
    let (host, file) = rest.split_once('/')?;
    let resize = match size {
        "icone" => "resize,w_96/",
        "capture" => "resize,w_960/",
        "plan" => "",
        _ => return None,
    };
    let extension = file.rsplit_once('.')?.1.to_ascii_lowercase();
    let safe = !file.contains("..")
        && ["png", "jpg", "jpeg", "webp", "gif"].contains(&extension.as_str())
        && file.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'/' | b'_' | b'-' | b'.'));
    (safe && HOSTS.contains(&host)).then(|| format!("https://{host}/{file}?x-oss-process=image/{resize}format,webp"))
}
