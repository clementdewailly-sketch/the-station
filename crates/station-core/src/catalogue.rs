//! Catalogue du jeu : ce que le jeu contient (personnages, cônes, reliques,
//! succès…), identique pour tous les joueurs et en lecture seule.
//!
//! Le catalogue est construit à partir des fichiers JSON de StarRailRes
//! (dépôt communautaire Mar-7th/StarRailRes, licence AGPL-3.0) puis réduit à
//! un « paquet » compact, versionné par la révision de la source. L'app
//! embarque un paquet de secours et télécharge les suivants d'elle-même.

use std::collections::{BTreeMap, HashMap};

use serde::{Deserialize, Serialize};

use crate::error::{Error, Result};

/// Version du format de paquet. À incrémenter si la structure change.
pub const PACK_FORMAT: u32 = 1;

/// Fichiers StarRailRes nécessaires pour construire un paquet.
pub const SOURCE_FILES: &[&str] = &[
    "characters",
    "light_cones",
    "relic_sets",
    "relics",
    "relic_main_affixes",
    "relic_sub_affixes",
    "properties",
    "paths",
    "elements",
    "achievements",
];

/// Dépôt source des données.
pub const SOURCE_REPO: &str = "Mar-7th/StarRailRes";

// ---------------------------------------------------------------------------
// Paquet (format stocké et envoyé à l'interface)
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Character {
    pub id: u32,
    pub name: String,
    pub rarity: u8,
    pub path: String,
    pub element: String,
    pub icon: String,
    pub portrait: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LightCone {
    pub id: u32,
    pub name: String,
    pub rarity: u8,
    pub path: String,
    pub icon: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RelicSet {
    pub id: u32,
    pub name: String,
    /// Effets 2 et 4 pièces (ou 2 pièces seulement pour les ornements).
    pub desc: Vec<String>,
    pub icon: String,
    /// Ornement planaire (sphère + corde) plutôt que relique de caverne.
    pub planar: bool,
}

/// Emplacement d'une relique, dans l'ordre du jeu.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Slot {
    Head,
    Hands,
    Body,
    Feet,
    Sphere,
    Rope,
}

impl Slot {
    pub fn from_source(s: &str) -> Option<Self> {
        Some(match s {
            "HEAD" => Slot::Head,
            "HAND" => Slot::Hands,
            "BODY" => Slot::Body,
            "FOOT" => Slot::Feet,
            "NECK" => Slot::Sphere,
            "OBJECT" => Slot::Rope,
            _ => return None,
        })
    }

    /// Numéro d'emplacement utilisé par le jeu (et par Enka) : 1 à 6.
    pub fn from_index(i: u8) -> Option<Self> {
        Some(match i {
            1 => Slot::Head,
            2 => Slot::Hands,
            3 => Slot::Body,
            4 => Slot::Feet,
            5 => Slot::Sphere,
            6 => Slot::Rope,
            _ => return None,
        })
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Slot::Head => "head",
            Slot::Hands => "hands",
            Slot::Body => "body",
            Slot::Feet => "feet",
            Slot::Sphere => "sphere",
            Slot::Rope => "rope",
        }
    }
}

/// Une pièce de relique précise (un identifiant par ensemble, emplacement et rareté).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RelicPiece {
    pub id: u32,
    pub set_id: u32,
    pub name: String,
    pub rarity: u8,
    pub slot: Slot,
    pub max_level: u8,
    pub main_group: u32,
    pub sub_group: u32,
    pub icon: String,
}

/// Une statistique possible dans un groupe d'affixes, avec ses paliers.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Affix {
    pub id: u32,
    pub property: String,
    pub base: f64,
    pub step: f64,
    /// Nombre de paliers par jet (sous-stats uniquement).
    #[serde(default, skip_serializing_if = "is_zero")]
    pub step_num: u32,
}

fn is_zero(v: &u32) -> bool {
    *v == 0
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AffixGroup {
    pub id: u32,
    pub affixes: Vec<Affix>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Property {
    pub id: String,
    pub name: String,
    pub percent: bool,
    pub order: i32,
    pub icon: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PathInfo {
    pub id: String,
    /// Nom court (« Destruction »).
    pub text: String,
    /// Nom complet (« La Destruction »).
    pub name: String,
    pub icon: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Element {
    pub id: String,
    pub name: String,
    pub color: String,
    pub icon: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Achievement {
    pub id: u32,
    pub series: u32,
    pub title: String,
    pub desc: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub hide_desc: String,
    pub hidden: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AchievementSeries {
    pub id: u32,
    pub name: String,
    pub count: u32,
}

/// Informations sur l'origine et la version d'un paquet.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct PackInfo {
    pub format: u32,
    pub lang: String,
    pub source: String,
    /// Révision (commit) de la source utilisée.
    pub revision: String,
    /// Date de construction, en secondes depuis 1970 (UTC).
    pub built_at: u64,
    /// Empreinte du contenu source (FNV-1a 64 bits, en hexadécimal) : deux
    /// paquets de même empreinte ont exactement les mêmes données.
    #[serde(default)]
    pub fingerprint: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Pack {
    pub info: PackInfo,
    pub characters: Vec<Character>,
    pub light_cones: Vec<LightCone>,
    pub relic_sets: Vec<RelicSet>,
    pub relics: Vec<RelicPiece>,
    pub main_affixes: Vec<AffixGroup>,
    pub sub_affixes: Vec<AffixGroup>,
    pub properties: Vec<Property>,
    pub paths: Vec<PathInfo>,
    pub elements: Vec<Element>,
    pub achievement_series: Vec<AchievementSeries>,
    pub achievements: Vec<Achievement>,
}

// ---------------------------------------------------------------------------
// Catalogue chargé, avec index pour des recherches en temps constant
// ---------------------------------------------------------------------------

pub struct Catalogue {
    pub pack: Pack,
    characters: HashMap<u32, usize>,
    light_cones: HashMap<u32, usize>,
    relic_sets: HashMap<u32, usize>,
    relics: HashMap<u32, usize>,
    main_affixes: HashMap<u32, usize>,
    sub_affixes: HashMap<u32, usize>,
    achievements: HashMap<u32, usize>,
}

fn index<T>(items: &[T], key: impl Fn(&T) -> u32) -> HashMap<u32, usize> {
    let mut map = HashMap::with_capacity(items.len());
    for (i, item) in items.iter().enumerate() {
        map.insert(key(item), i);
    }
    map
}

impl Catalogue {
    pub fn new(pack: Pack) -> Self {
        Self {
            characters: index(&pack.characters, |c| c.id),
            light_cones: index(&pack.light_cones, |c| c.id),
            relic_sets: index(&pack.relic_sets, |c| c.id),
            relics: index(&pack.relics, |c| c.id),
            main_affixes: index(&pack.main_affixes, |c| c.id),
            sub_affixes: index(&pack.sub_affixes, |c| c.id),
            achievements: index(&pack.achievements, |c| c.id),
            pack,
        }
    }

    /// Lit un paquet sérialisé et vérifie qu'il est utilisable.
    pub fn from_json(bytes: &[u8]) -> Result<Self> {
        let pack: Pack = serde_json::from_slice(bytes)?;
        validate(&pack)?;
        Ok(Self::new(pack))
    }

    pub fn info(&self) -> &PackInfo {
        &self.pack.info
    }

    pub fn character(&self, id: u32) -> Option<&Character> {
        self.characters.get(&id).map(|&i| &self.pack.characters[i])
    }

    pub fn light_cone(&self, id: u32) -> Option<&LightCone> {
        self.light_cones.get(&id).map(|&i| &self.pack.light_cones[i])
    }

    pub fn relic_set(&self, id: u32) -> Option<&RelicSet> {
        self.relic_sets.get(&id).map(|&i| &self.pack.relic_sets[i])
    }

    pub fn relic(&self, id: u32) -> Option<&RelicPiece> {
        self.relics.get(&id).map(|&i| &self.pack.relics[i])
    }

    pub fn achievement(&self, id: u32) -> Option<&Achievement> {
        self.achievements.get(&id).map(|&i| &self.pack.achievements[i])
    }

    pub fn main_affix(&self, group: u32, affix: u32) -> Option<&Affix> {
        let g = &self.pack.main_affixes[*self.main_affixes.get(&group)?];
        g.affixes.iter().find(|a| a.id == affix)
    }

    pub fn sub_affix(&self, group: u32, affix: u32) -> Option<&Affix> {
        let g = &self.pack.sub_affixes[*self.sub_affixes.get(&group)?];
        g.affixes.iter().find(|a| a.id == affix)
    }
}

/// Contrôles de cohérence : un paquet incomplet ou vide est refusé, pour ne
/// jamais remplacer un bon catalogue par un mauvais.
pub fn validate(pack: &Pack) -> Result<()> {
    if pack.info.format != PACK_FORMAT {
        return Err(Error::Catalogue(format!(
            "format de paquet {} non pris en charge (attendu {})",
            pack.info.format, PACK_FORMAT
        )));
    }
    let checks = [
        ("personnages", pack.characters.len(), 50),
        ("cônes de lumière", pack.light_cones.len(), 100),
        ("ensembles de reliques", pack.relic_sets.len(), 30),
        ("pièces de reliques", pack.relics.len(), 300),
        ("succès", pack.achievements.len(), 1000),
    ];
    for (what, n, min) in checks {
        if n < min {
            return Err(Error::Catalogue(format!(
                "paquet incomplet : {n} {what} (au moins {min} attendus)"
            )));
        }
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// Construction d'un paquet depuis les fichiers StarRailRes
// ---------------------------------------------------------------------------

mod src {
    use std::collections::BTreeMap;

    use serde::{Deserialize, Deserializer};

    pub fn nullable_list<'de, D: Deserializer<'de>>(d: D) -> Result<Vec<String>, D::Error> {
        Ok(Option::<Vec<Option<String>>>::deserialize(d)?
            .unwrap_or_default()
            .into_iter()
            .map(Option::unwrap_or_default)
            .collect())
    }

    /// Certains champs texte valent `null` dans la source : on les lit comme vides.
    pub fn nullable<'de, D: Deserializer<'de>>(d: D) -> Result<String, D::Error> {
        Ok(Option::<String>::deserialize(d)?.unwrap_or_default())
    }

    #[derive(Deserialize)]
    pub struct Character {
        pub id: String,
        #[serde(default, deserialize_with = "nullable")]
        pub name: String,
        pub rarity: u8,
        #[serde(default, deserialize_with = "nullable")]
        pub path: String,
        #[serde(default, deserialize_with = "nullable")]
        pub element: String,
        #[serde(default, deserialize_with = "nullable")]
        pub icon: String,
        #[serde(default, deserialize_with = "nullable")]
        pub portrait: String,
    }

    #[derive(Deserialize)]
    pub struct LightCone {
        pub id: String,
        #[serde(default, deserialize_with = "nullable")]
        pub name: String,
        pub rarity: u8,
        #[serde(default, deserialize_with = "nullable")]
        pub path: String,
        #[serde(default, deserialize_with = "nullable")]
        pub icon: String,
    }

    #[derive(Deserialize)]
    pub struct RelicSet {
        pub id: String,
        #[serde(default, deserialize_with = "nullable")]
        pub name: String,
        #[serde(default, deserialize_with = "nullable_list")]
        pub desc: Vec<String>,
        #[serde(default, deserialize_with = "nullable")]
        pub icon: String,
    }

    #[derive(Deserialize)]
    pub struct Relic {
        pub id: String,
        pub set_id: String,
        #[serde(default, deserialize_with = "nullable")]
        pub name: String,
        pub rarity: u8,
        #[serde(rename = "type")]
        pub kind: String,
        pub max_level: u8,
        pub main_affix_id: String,
        pub sub_affix_id: String,
        #[serde(default, deserialize_with = "nullable")]
        pub icon: String,
    }

    #[derive(Deserialize)]
    pub struct Affix {
        pub affix_id: String,
        #[serde(default, deserialize_with = "nullable")]
        pub property: String,
        pub base: f64,
        pub step: f64,
        #[serde(default)]
        pub step_num: u32,
    }

    #[derive(Deserialize)]
    pub struct AffixGroup {
        pub id: String,
        pub affixes: BTreeMap<String, Affix>,
    }

    #[derive(Deserialize)]
    pub struct Property {
        #[serde(rename = "type")]
        pub kind: String,
        #[serde(default, deserialize_with = "nullable")]
        pub name: String,
        #[serde(default)]
        pub percent: bool,
        #[serde(default)]
        pub order: i32,
        #[serde(default, deserialize_with = "nullable")]
        pub icon: String,
    }

    #[derive(Deserialize)]
    pub struct Path {
        pub id: String,
        #[serde(default, deserialize_with = "nullable")]
        pub text: String,
        #[serde(default, deserialize_with = "nullable")]
        pub name: String,
        #[serde(default, deserialize_with = "nullable")]
        pub icon: String,
    }

    #[derive(Deserialize)]
    pub struct Element {
        pub id: String,
        #[serde(default, deserialize_with = "nullable")]
        pub name: String,
        #[serde(default, deserialize_with = "nullable")]
        pub color: String,
        #[serde(default, deserialize_with = "nullable")]
        pub icon: String,
    }

    #[derive(Deserialize)]
    pub struct Achievement {
        pub id: String,
        pub series_id: String,
        #[serde(default, deserialize_with = "nullable")]
        pub title: String,
        #[serde(default, deserialize_with = "nullable")]
        pub desc: String,
        #[serde(default, deserialize_with = "nullable")]
        pub hide_desc: String,
        #[serde(default)]
        pub hide: bool,
    }
}

/// Noms des séries de succès. Ce sont des libellés descriptifs choisis pour
/// l'app (la source ne fournit que des numéros).
pub fn series_name(id: u32) -> String {
    match id {
        1 => "Progression du compte",
        2 => "Collection",
        3 => "Trame principale",
        4 => "Exploration",
        5 => "Missions et histoires",
        6 => "Ressources et défis",
        7 => "Exploits en combat",
        8 => "Curiosités",
        9 => "Univers simulé",
        _ => return format!("Série {id}"),
    }
    .to_string()
}

/// Nom court d'une voie dans la langue du paquet : « La Chasse » → « Chasse ».
/// (Le champ court de la source est resté en anglais dans certaines langues.)
fn short_name(name: &str, fallback: &str) -> String {
    let trimmed = ["La ", "Le ", "Les ", "L'", "L’"]
        .iter()
        .find_map(|a| name.strip_prefix(a))
        .unwrap_or(name)
        .trim();
    if trimmed.is_empty() {
        fallback.to_string()
    } else {
        trimmed.to_string()
    }
}

fn parse_id(s: &str) -> Result<u32> {
    s.parse()
        .map_err(|_| Error::Catalogue(format!("identifiant invalide : {s:?}")))
}

fn map_of<T: for<'de> Deserialize<'de>>(
    files: &HashMap<String, Vec<u8>>,
    name: &str,
) -> Result<BTreeMap<String, T>> {
    let bytes = files
        .get(name)
        .ok_or_else(|| Error::Catalogue(format!("fichier manquant : {name}.json")))?;
    serde_json::from_slice(bytes)
        .map_err(|e| Error::Catalogue(format!("{name}.json illisible : {e}")))
}

/// Trie par identifiant numérique pour un paquet stable (même source, même octets).
fn sorted<T>(mut v: Vec<T>, key: impl Fn(&T) -> u32) -> Vec<T> {
    v.sort_by_key(|x| key(x));
    v
}

fn affix_groups(raw: BTreeMap<String, src::AffixGroup>) -> Result<Vec<AffixGroup>> {
    let mut out = Vec::with_capacity(raw.len());
    for g in raw.into_values() {
        let mut affixes = Vec::with_capacity(g.affixes.len());
        for a in g.affixes.into_values() {
            affixes.push(Affix {
                id: parse_id(&a.affix_id)?,
                property: a.property,
                base: a.base,
                step: a.step,
                step_num: a.step_num,
            });
        }
        affixes.sort_by_key(|a| a.id);
        out.push(AffixGroup { id: parse_id(&g.id)?, affixes });
    }
    Ok(sorted(out, |g| g.id))
}

/// Construit un paquet à partir des fichiers StarRailRes (nom sans extension → contenu).
pub fn build_pack(
    files: &HashMap<String, Vec<u8>>,
    lang: &str,
    revision: &str,
    built_at: u64,
) -> Result<Pack> {
    let characters = map_of::<src::Character>(files, "characters")?
        .into_values()
        .map(|c| {
            Ok(Character {
                id: parse_id(&c.id)?,
                name: c.name,
                rarity: c.rarity,
                path: c.path,
                element: c.element,
                icon: c.icon,
                portrait: c.portrait,
            })
        })
        .collect::<Result<Vec<_>>>()?;

    let light_cones = map_of::<src::LightCone>(files, "light_cones")?
        .into_values()
        .map(|c| {
            Ok(LightCone {
                id: parse_id(&c.id)?,
                name: c.name,
                rarity: c.rarity,
                path: c.path,
                icon: c.icon,
            })
        })
        .collect::<Result<Vec<_>>>()?;

    let relic_sets = map_of::<src::RelicSet>(files, "relic_sets")?
        .into_values()
        .map(|s| {
            let id = parse_id(&s.id)?;
            Ok(RelicSet {
                id,
                name: s.name,
                desc: s.desc.into_iter().filter(|d| !d.is_empty()).collect(),
                icon: s.icon,
                // Les ornements planaires ont des identifiants à partir de 300.
                planar: id >= 300,
            })
        })
        .collect::<Result<Vec<_>>>()?;

    let mut relics = Vec::new();
    for r in map_of::<src::Relic>(files, "relics")?.into_values() {
        // Certaines entrées de la source ne sont pas des reliques équipables.
        let Some(slot) = Slot::from_source(&r.kind) else { continue };
        relics.push(RelicPiece {
            id: parse_id(&r.id)?,
            set_id: parse_id(&r.set_id)?,
            name: r.name,
            rarity: r.rarity,
            slot,
            max_level: r.max_level,
            main_group: parse_id(&r.main_affix_id)?,
            sub_group: parse_id(&r.sub_affix_id)?,
            icon: r.icon,
        });
    }

    let main_affixes = affix_groups(map_of(files, "relic_main_affixes")?)?;
    let sub_affixes = affix_groups(map_of(files, "relic_sub_affixes")?)?;

    let mut properties: Vec<Property> = map_of::<src::Property>(files, "properties")?
        .into_values()
        .map(|p| Property {
            id: p.kind,
            name: p.name,
            percent: p.percent,
            order: p.order,
            icon: p.icon,
        })
        .collect();
    properties.sort_by(|a, b| a.order.cmp(&b.order).then_with(|| a.id.cmp(&b.id)));

    let paths = map_of::<src::Path>(files, "paths")?
        .into_values()
        .map(|p| PathInfo { id: p.id, text: short_name(&p.name, &p.text), name: p.name, icon: p.icon })
        .collect();

    let elements = map_of::<src::Element>(files, "elements")?
        .into_values()
        .map(|e| Element { id: e.id, name: e.name, color: e.color, icon: e.icon })
        .collect();

    let achievements = map_of::<src::Achievement>(files, "achievements")?
        .into_values()
        .map(|a| {
            Ok(Achievement {
                id: parse_id(&a.id)?,
                series: parse_id(&a.series_id)?,
                title: a.title,
                desc: a.desc,
                hide_desc: a.hide_desc,
                hidden: a.hide,
            })
        })
        .collect::<Result<Vec<_>>>()?;
    let achievements = sorted(achievements, |a| a.id);

    let mut counts: BTreeMap<u32, u32> = BTreeMap::new();
    for a in &achievements {
        *counts.entry(a.series).or_default() += 1;
    }
    let achievement_series = counts
        .into_iter()
        .map(|(id, count)| AchievementSeries { id, name: series_name(id), count })
        .collect();

    let pack = Pack {
        info: PackInfo {
            format: PACK_FORMAT,
            lang: lang.to_string(),
            source: SOURCE_REPO.to_string(),
            revision: revision.to_string(),
            built_at,
            fingerprint: fingerprint(files),
        },
        characters: sorted(characters, |c| c.id),
        light_cones: sorted(light_cones, |c| c.id),
        relic_sets: sorted(relic_sets, |c| c.id),
        relics: sorted(relics, |c| c.id),
        main_affixes,
        sub_affixes,
        properties,
        paths,
        elements,
        achievement_series,
        achievements,
    };
    validate(&pack)?;
    Ok(pack)
}

/// Empreinte FNV-1a 64 bits des fichiers sources, dans l'ordre de
/// [`SOURCE_FILES`]. Sert à détecter un changement, pas à sécuriser.
pub fn fingerprint(files: &HashMap<String, Vec<u8>>) -> String {
    fingerprint_of(files, SOURCE_FILES)
}

/// Même empreinte, pour une autre liste de fichiers.
pub fn fingerprint_of(files: &HashMap<String, Vec<u8>>, names: &[&str]) -> String {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for name in names {
        let bytes = files.get(*name).map(Vec::as_slice).unwrap_or(&[]);
        for &b in name.as_bytes().iter().chain(bytes) {
            h ^= b as u64;
            h = h.wrapping_mul(0x0100_0000_01b3);
        }
    }
    format!("{h:016x}")
}

/// Adresse d'un fichier source brut pour une révision donnée.
pub fn source_url(revision: &str, lang: &str, file: &str) -> String {
    format!("https://raw.githubusercontent.com/{SOURCE_REPO}/{revision}/index_new/{lang}/{file}.json")
}

/// Adresse d'une image (icône, portrait) pour une révision donnée.
pub fn asset_url(revision: &str, path: &str) -> String {
    format!("https://raw.githubusercontent.com/{SOURCE_REPO}/{revision}/{path}")
}
