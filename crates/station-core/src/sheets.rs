//! Fiches détaillées : tout ce que le jeu dit d'un personnage (stats de base,
//! compétences, eidolons, traces, matériaux) et les stats des cônes.
//!
//! Même source que le catalogue (StarRailRes), mais dans un paquet à part : le
//! catalogue reste léger au démarrage, les fiches ne sont lues que par les
//! pages de personnages et les calculs.

use std::collections::{BTreeMap, HashMap, HashSet};

use serde::{Deserialize, Serialize};

use crate::catalogue::SOURCE_REPO;
use crate::error::{Error, Result};

/// Version du format de paquet. À incrémenter si la structure change.
pub const SHEETS_FORMAT: u32 = 1;

/// Fichiers StarRailRes nécessaires pour construire les fiches.
pub const SOURCE_FILES: &[&str] = &[
    "characters",
    "character_ranks",
    "character_skills",
    "character_skill_trees",
    "character_promotions",
    "light_cone_promotions",
    "light_cone_ranks",
    "items",
];

// ---------------------------------------------------------------------------
// Paquet
// ---------------------------------------------------------------------------

/// Valeur au niveau 1 de l'ascension, et gain par niveau.
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
pub struct Growth(pub f64, pub f64);

impl Growth {
    pub fn at(self, level: u32) -> f64 {
        self.0 + self.1 * level.saturating_sub(1) as f64
    }
}

/// Matériaux : (objet, quantité).
pub type Cost = Vec<(u32, u32)>;

/// Stats de base d'une ascension (0 à 6).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Promotion {
    pub hp: Growth,
    pub atk: Growth,
    pub def: Growth,
    /// Coût pour passer à l'ascension suivante.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub cost: Cost,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Skill {
    pub id: u32,
    pub name: String,
    /// Type du jeu : Normal, BPSkill, Ultra, Talent, Maze, MemospriteSkill,
    /// MemospriteTalent, ElationDamage, Assist.
    pub kind: String,
    pub kind_text: String,
    /// Portée (« Cible unique », « Propagation »…), vide si sans objet.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub effect: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub element: String,
    pub max_level: u32,
    /// Texte avec repères : « #1[i]% » vaut le 1er paramètre du niveau choisi.
    pub desc: String,
    /// Un tableau de paramètres par niveau.
    pub params: Vec<Vec<f64>>,
    pub icon: String,
    /// Trace qui fait monter cette compétence (0 : aucune).
    #[serde(default)]
    pub point: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Eidolon {
    pub rank: u32,
    pub name: String,
    pub desc: String,
    pub icon: String,
    /// Compétences dont il monte le niveau : (compétence, niveaux gagnés).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub boosts: Vec<(u32, u32)>,
}

/// Ex-eidolon (« Eidolon d'affinité ») : un renforcement à part, qui ne dépend
/// pas des six eidolons. Vient du complément (voir [`crate::complement`]).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ExEidolon {
    pub name: String,
    pub desc: String,
    pub icon: String,
    /// Valeurs du jeu, dans l'ordre : `$900.1`, `$900.2`… dans combat.txt.
    pub params: Vec<f64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PointLevel {
    /// Ascension requise.
    #[serde(default)]
    pub promotion: u32,
    /// Niveau de personnage requis (0 : aucun).
    #[serde(default)]
    pub level: u32,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub stats: Vec<(String, f64)>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub cost: Cost,
}

/// Point de l'arbre des traces.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Point {
    pub id: u32,
    pub name: String,
    /// Texte des capacités bonus, vide pour les compétences et les stats.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub desc: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub params: Vec<f64>,
    pub icon: String,
    pub max_level: u32,
    /// Points à débloquer avant celui-ci.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub after: Vec<u32>,
    pub levels: Vec<PointLevel>,
}

impl Point {
    /// Bonus de stat (petit point de l'arbre).
    pub fn is_stat(&self) -> bool {
        self.levels.iter().any(|l| !l.stats.is_empty())
    }
}

/// Compétences, eidolons et traces d'une version du personnage.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Variant {
    pub skills: Vec<Skill>,
    pub eidolons: Vec<Eidolon>,
    pub points: Vec<Point>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Sheet {
    pub id: u32,
    /// Énergie de l'ultime (absente pour les personnages qui n'en utilisent pas).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub energy: Option<f64>,
    pub preview: String,
    pub speed: f64,
    pub crit_rate: f64,
    pub crit_dmg: f64,
    /// Provocation de base : plus elle est haute, plus il est visé.
    pub taunt: f64,
    pub promotions: Vec<Promotion>,
    pub base: Variant,
    /// Version renforcée par une mise à jour du jeu, activable en jeu.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub enhanced: Option<Variant>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ex: Option<ExEidolon>,
    /// Source, quand la fiche vient du complément (voir [`crate::complement`]).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source: Option<String>,
}

impl Sheet {
    /// PV, ATQ et DÉF de base à un niveau, à l'ascension donnée.
    pub fn base_stats(&self, level: u32, promotion: u32) -> Option<[f64; 3]> {
        base_stats(&self.promotions, level, promotion)
    }

    /// La version à utiliser par défaut : la plus récente.
    pub fn latest(&self) -> &Variant {
        self.enhanced.as_ref().unwrap_or(&self.base)
    }

    /// La version en jeu : celle d'origine si le joueur a désactivé Novaflare.
    pub fn version(&self, original: bool) -> &Variant {
        if original { &self.base } else { self.latest() }
    }

    /// Identifiant de tête de ses compétences et de ses traces.
    pub fn prefix(&self, original: bool) -> u32 {
        if self.enhanced.is_some() && !original { 10_000 + self.id } else { self.id }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ConeSheet {
    pub id: u32,
    pub promotions: Vec<Promotion>,
    pub skill: String,
    pub desc: String,
    /// Un tableau de paramètres par superposition (S1 à S5).
    pub params: Vec<Vec<f64>>,
    /// Stats toujours actives, par superposition.
    pub stats: Vec<Vec<(String, f64)>>,
}

impl ConeSheet {
    pub fn base_stats(&self, level: u32, promotion: u32) -> Option<[f64; 3]> {
        base_stats(&self.promotions, level, promotion)
    }
}

fn base_stats(promotions: &[Promotion], level: u32, promotion: u32) -> Option<[f64; 3]> {
    let p = promotions.get(promotion as usize)?;
    Some([p.hp.at(level), p.atk.at(level), p.def.at(level)])
}

/// Ascension minimale d'un niveau (20 → 0, 21 → 1, 80 → 6).
pub fn promotion_for(level: u32) -> u32 {
    if level <= 20 { 0 } else { (level - 11) / 10 }.min(6)
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Item {
    pub id: u32,
    pub name: String,
    pub rarity: u8,
    pub icon: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub from: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SheetsInfo {
    pub format: u32,
    pub lang: String,
    pub source: String,
    pub revision: String,
    pub built_at: u64,
    pub fingerprint: String,
    /// Version du jeu couverte par la source (« 4.7.0 »), vide si inconnue.
    #[serde(default)]
    pub game_version: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SheetPack {
    pub info: SheetsInfo,
    pub characters: Vec<Sheet>,
    pub cones: Vec<ConeSheet>,
    pub items: Vec<Item>,
}

pub struct Sheets {
    pub pack: SheetPack,
    characters: HashMap<u32, usize>,
    cones: HashMap<u32, usize>,
}

impl Sheets {
    pub fn new(pack: SheetPack) -> Self {
        Self {
            characters: pack.characters.iter().enumerate().map(|(i, c)| (c.id, i)).collect(),
            cones: pack.cones.iter().enumerate().map(|(i, c)| (c.id, i)).collect(),
            pack,
        }
    }

    /// Lit un paquet et refuse celui qui est incomplet ou d'un autre format.
    pub fn from_json(bytes: &[u8]) -> Result<Self> {
        let pack: SheetPack = serde_json::from_slice(bytes)?;
        validate(&pack)?;
        Ok(Self::new(pack))
    }

    pub fn character(&self, id: u32) -> Option<&Sheet> {
        self.characters.get(&id).map(|&i| &self.pack.characters[i])
    }

    pub fn cone(&self, id: u32) -> Option<&ConeSheet> {
        self.cones.get(&id).map(|&i| &self.pack.cones[i])
    }

    /// Images citées par les fiches, à garder en local.
    pub fn images(&self) -> Vec<&str> {
        let mut seen = HashSet::new();
        let mut out = Vec::new();
        let mut add = |p| {
            if seen.insert(p) {
                out.push(p);
            }
        };
        for c in &self.pack.characters {
            add(c.preview.as_str());
        }
        for c in &self.pack.characters {
            for v in [Some(&c.base), c.enhanced.as_ref()].into_iter().flatten() {
                v.skills.iter().for_each(|s| add(&s.icon));
                v.eidolons.iter().for_each(|e| add(&e.icon));
                v.points.iter().for_each(|p| add(&p.icon));
            }
            c.ex.iter().for_each(|e| add(&e.icon));
        }
        self.pack.items.iter().for_each(|i| add(&i.icon));
        out.retain(|p| !p.is_empty());
        out
    }
}

/// Un paquet incomplet est refusé, pour ne jamais remplacer un bon par un mauvais.
pub fn validate(pack: &SheetPack) -> Result<()> {
    if pack.info.format != SHEETS_FORMAT {
        return Err(Error::Catalogue(format!(
            "format de fiches {} non pris en charge (attendu {SHEETS_FORMAT})",
            pack.info.format
        )));
    }
    let complete = pack
        .characters
        .iter()
        .filter(|c| c.promotions.len() == 7 && c.base.skills.len() >= 4 && c.base.eidolons.len() == 6)
        .count();
    if complete < 50 || complete * 10 < pack.characters.len() * 9 {
        return Err(Error::Catalogue(format!(
            "fiches incomplètes : {complete} personnages complets sur {}",
            pack.characters.len()
        )));
    }
    if pack.cones.len() < 100 {
        return Err(Error::Catalogue(format!("fiches incomplètes : {} cônes", pack.cones.len())));
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// Construction depuis StarRailRes
// ---------------------------------------------------------------------------

mod src {
    use std::collections::BTreeMap;

    use serde::{Deserialize, Deserializer};

    /// Beaucoup de champs valent `null` dans la source : on lit la valeur par défaut.
    fn or_default<'de, D: Deserializer<'de>, T: Deserialize<'de> + Default>(d: D) -> Result<T, D::Error> {
        Ok(Option::<T>::deserialize(d)?.unwrap_or_default())
    }

    #[derive(Deserialize)]
    pub struct Character {
        pub id: String,
        pub max_sp: Option<f64>,
        #[serde(default, deserialize_with = "or_default")]
        pub ranks: Vec<String>,
        #[serde(default, deserialize_with = "or_default")]
        pub skills: Vec<String>,
        #[serde(default, deserialize_with = "or_default")]
        pub skill_trees: Vec<String>,
        #[serde(default, deserialize_with = "or_default")]
        pub preview: String,
    }

    #[derive(Deserialize)]
    pub struct Rank {
        pub rank: u32,
        #[serde(default, deserialize_with = "or_default")]
        pub name: String,
        #[serde(default, deserialize_with = "or_default")]
        pub desc: String,
        #[serde(default, deserialize_with = "or_default")]
        pub icon: String,
        #[serde(default, deserialize_with = "or_default")]
        pub level_up_skills: Vec<Material>,
    }

    #[derive(Deserialize)]
    pub struct Skill {
        #[serde(default, deserialize_with = "or_default")]
        pub name: String,
        #[serde(default)]
        pub max_level: u32,
        #[serde(default, deserialize_with = "or_default")]
        pub element: String,
        #[serde(rename = "type", default, deserialize_with = "or_default")]
        pub kind: String,
        #[serde(default, deserialize_with = "or_default")]
        pub type_text: String,
        #[serde(default, deserialize_with = "or_default")]
        pub effect_text: String,
        #[serde(default, deserialize_with = "or_default")]
        pub desc: String,
        #[serde(default, deserialize_with = "or_default")]
        pub params: Vec<Vec<f64>>,
        #[serde(default, deserialize_with = "or_default")]
        pub icon: String,
    }

    #[derive(Deserialize)]
    pub struct Ref {
        pub id: String,
    }

    #[derive(Deserialize)]
    pub struct Material {
        pub id: String,
        pub num: u32,
    }

    #[derive(Deserialize)]
    pub struct Stat {
        #[serde(rename = "type")]
        pub kind: String,
        pub value: f64,
    }

    #[derive(Deserialize)]
    pub struct TreeLevel {
        #[serde(default, deserialize_with = "or_default")]
        pub promotion: u32,
        #[serde(default, deserialize_with = "or_default")]
        pub level: u32,
        #[serde(default, deserialize_with = "or_default")]
        pub properties: Vec<Stat>,
        #[serde(default, deserialize_with = "or_default")]
        pub materials: Vec<Material>,
    }

    #[derive(Deserialize)]
    pub struct Tree {
        #[serde(default, deserialize_with = "or_default")]
        pub name: String,
        #[serde(default)]
        pub max_level: u32,
        #[serde(default, deserialize_with = "or_default")]
        pub desc: String,
        #[serde(default, deserialize_with = "or_default")]
        pub params: Vec<Vec<f64>>,
        #[serde(default, deserialize_with = "or_default")]
        pub pre_points: Vec<String>,
        #[serde(default, deserialize_with = "or_default")]
        pub level_up_skills: Vec<Ref>,
        #[serde(default, deserialize_with = "or_default")]
        pub levels: Vec<TreeLevel>,
        #[serde(default, deserialize_with = "or_default")]
        pub icon: String,
    }

    #[derive(Deserialize, Clone, Copy)]
    pub struct Growth {
        pub base: f64,
        pub step: f64,
    }

    #[derive(Deserialize)]
    pub struct Promotions {
        pub values: Vec<BTreeMap<String, Growth>>,
        #[serde(default, deserialize_with = "or_default")]
        pub materials: Vec<Vec<Material>>,
    }

    #[derive(Deserialize)]
    pub struct ConeRank {
        #[serde(default, deserialize_with = "or_default")]
        pub skill: String,
        #[serde(default, deserialize_with = "or_default")]
        pub desc: String,
        #[serde(default, deserialize_with = "or_default")]
        pub params: Vec<Vec<f64>>,
        #[serde(default, deserialize_with = "or_default")]
        pub properties: Vec<Vec<Stat>>,
    }

    #[derive(Deserialize)]
    pub struct Item {
        #[serde(default, deserialize_with = "or_default")]
        pub name: String,
        #[serde(default, deserialize_with = "or_default")]
        pub rarity: u8,
        #[serde(default, deserialize_with = "or_default")]
        pub icon: String,
        #[serde(default, deserialize_with = "or_default")]
        pub come_from: Vec<String>,
    }
}

type Files = HashMap<String, Vec<u8>>;

fn read<T: for<'de> Deserialize<'de>>(files: &Files, name: &str) -> Result<BTreeMap<String, T>> {
    let bytes = files
        .get(name)
        .ok_or_else(|| Error::Catalogue(format!("fichier manquant : {name}.json")))?;
    serde_json::from_slice(bytes).map_err(|e| Error::Catalogue(format!("{name}.json illisible : {e}")))
}

fn id(s: &str) -> Result<u32> {
    s.parse().map_err(|_| Error::Catalogue(format!("identifiant invalide : {s:?}")))
}

fn cost(list: &[src::Material]) -> Result<Cost> {
    list.iter().map(|m| Ok((id(&m.id)?, m.num))).collect()
}

fn stats(list: Vec<src::Stat>) -> Vec<(String, f64)> {
    list.into_iter().map(|s| (s.kind, s.value)).collect()
}

/// Retire du texte les balises de mise en forme et les renvois internes au jeu.
fn clean(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(i) = rest.find(['<', '{']) {
        let (before, tail) = rest.split_at(i);
        out.push_str(before);
        let (close, keep) = if tail.starts_with('<') {
            // « <color=…> », « </b> » : une balise ne contient ni espace initial ni chiffre.
            let tag = tail[1..].starts_with(|c: char| c == '/' || c.is_ascii_alphabetic());
            ('>', !tag)
        } else {
            // Les variantes {M#…}{F#…} et {NICKNAME} sont résolues par l'interface.
            ('}', !tail.starts_with("{series_ref"))
        };
        match tail.find(close) {
            Some(end) if !keep => rest = &tail[end + close.len_utf8()..],
            _ => {
                out.push_str(&tail[..1]);
                rest = &tail[1..];
            }
        }
    }
    out.push_str(rest);
    out.replace("\\n", "\n").trim().to_string()
}

fn promotions(raw: &src::Promotions) -> Result<Vec<Promotion>> {
    raw.values
        .iter()
        .enumerate()
        .map(|(i, v)| {
            let g = |k: &str| v.get(k).map(|g| Growth(g.base, g.step)).unwrap_or_default();
            Ok(Promotion {
                hp: g("hp"),
                atk: g("atk"),
                def: g("def"),
                cost: raw.materials.get(i).map(|m| cost(m)).transpose()?.unwrap_or_default(),
            })
        })
        .collect()
}

struct Raw {
    ranks: BTreeMap<String, src::Rank>,
    skills: BTreeMap<String, src::Skill>,
    trees: BTreeMap<String, src::Tree>,
}

/// Assemble une version d'un personnage à partir de ses identifiants.
fn variant(raw: &Raw, ranks: &[String], skills: &[&String], trees: &[&String]) -> Result<Variant> {
    let mut point_of = HashMap::new();
    let mut points = Vec::with_capacity(trees.len());
    for tid in trees {
        let Some(t) = raw.trees.get(*tid) else { continue };
        let pid = id(tid)?;
        for s in &t.level_up_skills {
            point_of.insert(s.id.as_str(), pid);
        }
        points.push(Point {
            id: pid,
            name: clean(&t.name),
            desc: clean(&t.desc),
            params: t.params.first().cloned().unwrap_or_default(),
            icon: t.icon.clone(),
            max_level: t.max_level,
            after: t.pre_points.iter().map(|p| id(p)).collect::<Result<_>>()?,
            levels: t
                .levels
                .iter()
                .map(|l| {
                    Ok(PointLevel {
                        promotion: l.promotion,
                        level: l.level,
                        stats: l.properties.iter().map(|s| (s.kind.clone(), s.value)).collect(),
                        cost: cost(&l.materials)?,
                    })
                })
                .collect::<Result<_>>()?,
        });
    }
    let mut out = Vec::with_capacity(skills.len());
    for sid in skills {
        let Some(s) = raw.skills.get(*sid) else { continue };
        // L'attaque hors combat est la même pour tous, et certaines étapes
        // internes du jeu n'ont pas de texte : rien à montrer.
        if s.kind == "MazeNormal" || s.desc.is_empty() {
            continue;
        }
        out.push(Skill {
            id: id(sid)?,
            name: clean(&s.name),
            kind: s.kind.clone(),
            kind_text: s.type_text.clone(),
            effect: s.effect_text.clone(),
            element: s.element.clone(),
            max_level: s.max_level,
            desc: clean(&s.desc),
            params: s.params.clone(),
            icon: s.icon.clone(),
            point: point_of.get(sid.as_str()).copied().unwrap_or(0),
        });
    }
    let mut eidolons: Vec<Eidolon> = ranks
        .iter()
        .filter_map(|r| raw.ranks.get(r))
        .map(|r| {
            Ok(Eidolon {
                rank: r.rank,
                name: clean(&r.name),
                desc: clean(&r.desc),
                icon: r.icon.clone(),
                boosts: cost(&r.level_up_skills)?,
            })
        })
        .collect::<Result<_>>()?;
    eidolons.sort_by_key(|e| e.rank);
    Ok(Variant { skills: out, eidolons, points })
}

/// Construit les fiches à partir des fichiers StarRailRes (nom sans extension → contenu).
pub fn build(files: &Files, lang: &str, revision: &str, game_version: &str, built_at: u64) -> Result<SheetPack> {
    let raw = Raw {
        ranks: read(files, "character_ranks")?,
        skills: read(files, "character_skills")?,
        trees: read(files, "character_skill_trees")?,
    };
    let growth: BTreeMap<String, src::Promotions> = read(files, "character_promotions")?;

    let mut characters = Vec::new();
    for c in read::<src::Character>(files, "characters")?.into_values() {
        let Some(g) = growth.get(&c.id) else { continue };
        // Version renforcée : mêmes identifiants précédés de « 1 ». Seul un
        // arbre de traces complet le prouve, car les compétences de
        // mnémesprit portent elles aussi ce préfixe.
        let prefix = format!("1{}", c.id);
        let is_enhanced = |t: &str| t.len() == prefix.len() + 3 && t.starts_with(&prefix);
        let (new_trees, trees): (Vec<_>, Vec<_>) = c.skill_trees.iter().partition(|t| is_enhanced(t));
        let has_enhanced = !new_trees.is_empty();
        // La source ne donne les compétences de Mem qu'à l'un des deux pionniers
        // du Souvenir, alors qu'elles sont les mêmes pour les deux.
        let twin = id(&c.id)?.checked_sub(1).filter(|t| c.id.starts_with("800") && t % 2 == 1);
        let memo: Vec<String> = match twin {
            Some(t) if !c.skills.iter().any(|s| s.starts_with(&prefix)) => {
                let start = format!("1{t}");
                raw.skills.keys().filter(|s| s.len() == start.len() + 2 && s.starts_with(&start)).cloned().collect()
            }
            _ => Vec::new(),
        };
        let (new_skills, skills): (Vec<_>, Vec<_>) =
            c.skills.iter().chain(&memo).partition(|s| has_enhanced && s.len() == prefix.len() + 2 && s.starts_with(&prefix));
        let enhanced = if has_enhanced {
            let new_ranks: Vec<String> = c.ranks.iter().map(|r| format!("1{r}")).collect();
            let ranks = if new_ranks.iter().all(|r| raw.ranks.contains_key(r)) { &new_ranks } else { &c.ranks };
            Some(variant(&raw, ranks, &new_skills, &new_trees)?)
        } else {
            None
        };
        let fixed = |k: &str| g.values.first().and_then(|v| v.get(k)).map_or(0.0, |g| g.base);
        characters.push(Sheet {
            id: id(&c.id)?,
            energy: c.max_sp.filter(|e| *e > 0.0),
            preview: c.preview,
            speed: fixed("spd"),
            crit_rate: fixed("crit_rate"),
            crit_dmg: fixed("crit_dmg"),
            taunt: fixed("taunt"),
            promotions: promotions(g)?,
            base: variant(&raw, &c.ranks, &skills, &trees)?,
            enhanced,
            ex: None,
            source: None,
        });
    }
    characters.sort_by_key(|c| c.id);

    let mut ranks: BTreeMap<String, src::ConeRank> = read(files, "light_cone_ranks")?;
    let mut cones = Vec::new();
    for (cid, g) in read::<src::Promotions>(files, "light_cone_promotions")? {
        let Some(r) = ranks.remove(&cid) else { continue };
        cones.push(ConeSheet {
            id: id(&cid)?,
            promotions: promotions(&g)?,
            skill: clean(&r.skill),
            desc: clean(&r.desc),
            params: r.params,
            stats: r.properties.into_iter().map(stats).collect(),
        });
    }
    cones.sort_by_key(|c| c.id);

    // Seuls les objets cités par un coût sont gardés.
    let mut used = HashSet::new();
    for p in characters.iter().flat_map(|c| &c.promotions).chain(cones.iter().flat_map(|c| &c.promotions)) {
        used.extend(p.cost.iter().map(|m| m.0));
    }
    for c in &characters {
        for v in [Some(&c.base), c.enhanced.as_ref()].into_iter().flatten() {
            used.extend(v.points.iter().flat_map(|p| &p.levels).flat_map(|l| &l.cost).map(|m| m.0));
        }
    }
    let mut items = Vec::new();
    for (iid, i) in read::<src::Item>(files, "items")? {
        let iid = id(&iid)?;
        if used.contains(&iid) {
            items.push(Item { id: iid, name: clean(&i.name), rarity: i.rarity, icon: i.icon, from: i.come_from });
        }
    }
    items.sort_by_key(|i| i.id);

    let pack = SheetPack {
        info: SheetsInfo {
            format: SHEETS_FORMAT,
            lang: lang.to_string(),
            source: SOURCE_REPO.to_string(),
            revision: revision.to_string(),
            built_at,
            fingerprint: crate::catalogue::fingerprint_of(files, SOURCE_FILES),
            game_version: game_version.to_string(),
        },
        characters,
        cones,
        items,
    };
    validate(&pack)?;
    Ok(pack)
}
