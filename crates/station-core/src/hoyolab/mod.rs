//! Lecture du compte du joueur sur HoYoLAB : personnages, résultats de fin de
//! jeu, énergie, succès et vœux.
//!
//! Ce sont les adresses qu'appelle la page « Chronique de combat » du site ;
//! elles ne sont ni documentées ni garanties. Règles suivies ici :
//! - lecture seule (que des demandes GET, sauf l'échange de jeton décrit dans
//!   [`tools`]), jamais de pointage, de code ni de
//!   changement de réglage du compte ;
//! - peu de demandes, espacées, et arrêt immédiat au premier contrôle demandé
//!   par HoYoLAB : c'est au joueur de le passer, sur le site ;
//! - la session ne quitte cette partie de l'app que vers HoYoLAB, et n'apparaît
//!   dans aucun message ni aucune trace.
//!
//! L'interprétation accepte les champs absents : une page qui change ne doit
//! pas faire perdre le reste.

pub mod chests;
#[cfg(feature = "net")]
mod client;
pub mod secret;
mod shape;
pub mod tools;

#[cfg(feature = "net")]
pub use client::Client;
pub use shape::shape;
pub use tools::{collect_tools, Pass, Tool, ToolHarvest, WarpFive, WarpRead};

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::catalogue::{Affix, Catalogue, RelicPiece, Slot};
use crate::enka::{main_value, sub_value, CharacterState, LightConeState, Relic, Stat, SubStat, Upgrades};
use crate::screen::relic::solve_subs;
use crate::screen::sheet::Shown;
use crate::screen::{EndgameMode, EndgameResult, Stats};

/// Session ouverte par le joueur sur la page de HoYoLAB. Seuls les
/// témoins utiles à la lecture sont gardés.
#[derive(Clone, Serialize, Deserialize, PartialEq)]
pub struct Session {
    pub ltuid: String,
    pub ltoken: String,
    #[serde(default)]
    pub ltmid: String,
    /// Jetons des outils « succès » et « vœux », un par compte de jeu.
    #[serde(default)]
    pub tools: Vec<Tool>,
    /// Gardé seulement si le joueur l'a demandé (voir [`tools`]).
    #[serde(default)]
    pub pass: Option<Pass>,
}

/// Jamais le contenu, même dans un message d'erreur.
impl std::fmt::Debug for Session {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Session(…)")
    }
}

impl Session {
    /// Session complète tirée des cookies (nom, valeur) de HoYoLAB, si le
    /// joueur est connecté.
    pub fn from_cookies<'a>(cookies: impl Iterator<Item = (&'a str, &'a str)>) -> Option<Self> {
        let (mut ltuid, mut ltoken, mut ltmid) = (String::new(), String::new(), String::new());
        for (name, value) in cookies {
            match name {
                "ltuid_v2" => ltuid = value.into(),
                "ltoken_v2" => ltoken = value.into(),
                "ltmid_v2" => ltmid = value.into(),
                _ => {}
            }
        }
        let ok = !ltoken.is_empty() && ltuid.parse::<u64>().is_ok() && tools::clean(&ltoken) && tools::clean(&ltmid);
        ok.then_some(Self { ltuid, ltoken, ltmid, tools: Vec::new(), pass: None })
    }

    /// Vrai si c'est la même connexion, quels que soient les jetons des outils.
    pub fn same(&self, other: &Self) -> bool {
        self.ltuid == other.ltuid && self.ltoken == other.ltoken
    }

    /// Les succès et les vœux peuvent être relus sans se reconnecter.
    pub fn opens_tools(&self, now: u64) -> bool {
        self.pass.is_some() || self.tools.iter().any(|t| t.alive(now))
    }

    #[cfg(feature = "net")]
    fn cookie(&self) -> String {
        let mut out = format!("ltuid_v2={}; ltoken_v2={}", self.ltuid, self.ltoken);
        if !self.ltmid.is_empty() {
            out += &format!("; ltmid_v2={}", self.ltmid);
        }
        out
    }
}

/// Ce qui empêche une lecture.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Problem {
    /// Le joueur doit se reconnecter.
    Expired,
    /// HoYoLAB demande un contrôle (captcha), que seul le joueur peut passer.
    Check,
    TooMany,
    /// Masqué par un réglage du compte HoYoLAB.
    Hidden,
    Network(String),
    Refused(i64),
}

impl Problem {
    /// Vrai s'il ne faut plus rien demander d'autre pour l'instant.
    pub fn stops(&self) -> bool {
        matches!(self, Self::Expired | Self::Check | Self::TooMany | Self::Network(_))
    }

    pub fn code(&self) -> &'static str {
        match self {
            Self::Expired => "expired",
            Self::Check => "check",
            Self::TooMany => "too_many",
            Self::Hidden => "hidden",
            Self::Network(_) => "network",
            Self::Refused(_) => "refused",
        }
    }
}

/// Contenu utile d'une réponse, ou la raison du refus.
pub fn open(body: &[u8]) -> Result<Value, Problem> {
    let mut v: Value =
        serde_json::from_slice(body).map_err(|_| Problem::Network("réponse de HoYoLAB illisible".into()))?;
    match v.get("retcode").and_then(Value::as_i64) {
        Some(0) => Ok(v["data"].take()),
        Some(10001 | 10103 | -100) => Err(Problem::Expired),
        Some(1034 | 5003 | 10035 | 10041) => Err(Problem::Check),
        Some(10101 | -110 | 1028) => Err(Problem::TooMany),
        Some(10102 | 10104) => Err(Problem::Hidden),
        code => Err(Problem::Refused(code.unwrap_or(0))),
    }
}

/// Code du serveur attendu par HoYoLAB. Les comptes chinois passent par un
/// autre site, non pris en charge.
pub fn region(uid: &str) -> Option<&'static str> {
    match uid.as_bytes().first()? {
        b'6' => Some("prod_official_usa"),
        b'7' => Some("prod_official_eur"),
        b'8' => Some("prod_official_asia"),
        b'9' => Some("prod_official_cht"),
        _ => None,
    }
}

/// Décalage du serveur par rapport à l'heure universelle, en heures : HoYoLAB
/// donne les dates à l'heure du serveur.
fn server_hours(uid: &str) -> i64 {
    match uid.as_bytes().first() {
        Some(b'6') => -5,
        Some(b'7') => 1,
        _ => 8,
    }
}

// ---------------------------------------------------------------------------
// Lecture tolérante
// ---------------------------------------------------------------------------

/// Nombre, écrit comme tel ou entre guillemets.
fn int(v: &Value) -> Option<i64> {
    v.as_i64().or_else(|| v.as_str()?.trim().parse().ok())
}

fn num(v: &Value, key: &str) -> u32 {
    int(&v[key]).and_then(|n| u32::try_from(n).ok()).unwrap_or(0)
}

fn list<'a>(v: &'a Value, key: &str) -> &'a [Value] {
    v[key].as_array().map_or(&[], Vec::as_slice)
}

fn text(v: &Value, key: &str) -> String {
    v[key].as_str().unwrap_or("").to_string()
}

/// « 705 », « 43.2% », « 25,1 ».
fn shown(v: &Value) -> Option<Shown> {
    let t = v.as_str()?.trim().replace(',', ".");
    let (n, percent) = match t.strip_suffix('%') {
        Some(n) => (n.trim_end(), true),
        None => (t.as_str(), false),
    };
    let value: f64 = n.parse().ok()?;
    let value = if percent { (value * 10.0).round() / 1000.0 } else { value };
    (value.is_finite() && value >= 0.0).then_some(Shown { value, percent, badge: None })
}

/// {année, mois, jour, heure, minute} à l'heure du serveur → secondes depuis 1970.
fn timestamp(v: &Value, uid: &str) -> Option<u64> {
    let part = |k: &str| int(&v[k]);
    let (y, m, d) = (part("year")?, part("month")?, part("day")?);
    if !(2023..2100).contains(&y) || !(1..=12).contains(&m) || !(1..=31).contains(&d) {
        return None;
    }
    // Jours depuis 1970 (algorithme de Howard Hinnant, années de mars à février).
    let y = if m <= 2 { y - 1 } else { y };
    let (era, yoe) = (y / 400, y % 400);
    let doy = (153 * ((m + 9) % 12) + 2) / 5 + d - 1;
    let days = era * 146_097 + yoe * 365 + yoe / 4 - yoe / 100 + doy - 719_468;
    let secs = days * 86_400 + (part("hour").unwrap_or(0) - server_hours(uid)) * 3600 + part("minute").unwrap_or(0) * 60;
    u64::try_from(secs).ok()
}

// ---------------------------------------------------------------------------
// Comptes de jeu liés
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Role {
    pub uid: String,
    pub nickname: String,
    pub level: u32,
}

/// Comptes Star Rail liés au compte HoYoLAB.
pub fn roles(data: &Value) -> Vec<Role> {
    list(data, "list")
        .iter()
        .filter(|c| num(c, "game_id") == 6)
        .filter_map(|c| {
            let uid = int(&c["game_role_id"])?.to_string();
            region(&uid)?;
            Some(Role { uid, nickname: text(c, "nickname"), level: num(c, "level") })
        })
        .collect()
}

// ---------------------------------------------------------------------------
// Énergie et tâches du jour
// ---------------------------------------------------------------------------

/// État au moment de la lecture ; l'énergie du moment s'en déduit (voir
/// [`Note::full_at`]), sans rien redemander.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct Note {
    pub at: u64,
    pub energy: u32,
    pub energy_max: u32,
    /// Heure à laquelle l'énergie sera pleine.
    pub full_at: u64,
    pub reserve: u32,
    pub daily: u32,
    pub daily_max: u32,
    /// Échos de guerre encore récompensés cette semaine.
    pub echoes: u32,
    pub echoes_max: u32,
    /// Points de la semaine dans l'Univers.
    pub universe: u32,
    pub universe_max: u32,
    /// Fin de chaque mission d'expédition.
    pub expeditions: Vec<u64>,
    pub expeditions_max: u32,
}

pub fn note(data: &Value, now: u64) -> Note {
    Note {
        at: now,
        energy: num(data, "current_stamina"),
        energy_max: num(data, "max_stamina"),
        full_at: now + num(data, "stamina_recover_time") as u64,
        reserve: num(data, "current_reserve_stamina"),
        daily: num(data, "current_train_score"),
        daily_max: num(data, "max_train_score"),
        echoes: num(data, "weekly_cocoon_cnt"),
        echoes_max: num(data, "weekly_cocoon_limit"),
        universe: num(data, "current_rogue_score"),
        universe_max: num(data, "max_rogue_score"),
        expeditions: list(data, "expeditions").iter().map(|e| now + num(e, "remaining_time") as u64).collect(),
        expeditions_max: num(data, "total_expedition_num"),
    }
}

// ---------------------------------------------------------------------------
// Personnages
// ---------------------------------------------------------------------------

/// Personnage lu, avec les stats finales affichées.
#[derive(Debug, Clone, PartialEq)]
pub struct ReadCharacter {
    pub state: CharacterState,
    /// Vide si la page ne les donne pas.
    pub stats: Stats,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Characters {
    pub list: Vec<ReadCharacter>,
    /// Personnages ou pièces absents du catalogue.
    pub skipped: u32,
}

/// Numéro d'une propriété chez HoYoLAB (celui du jeu) → propriété d'une relique.
fn relic_property(id: u32) -> Option<&'static str> {
    Some(match id {
        27 => "HPDelta",
        29 => "AttackDelta",
        31 => "DefenceDelta",
        32 => "HPAddedRatio",
        33 => "AttackAddedRatio",
        34 => "DefenceAddedRatio",
        51 => "SpeedDelta",
        52 => "CriticalChanceBase",
        53 => "CriticalDamageBase",
        54 => "SPRatioBase",
        55 => "HealRatioBase",
        56 => "StatusProbabilityBase",
        57 => "StatusResistanceBase",
        59 => "BreakDamageAddedRatioBase",
        _ => return element(id),
    })
}

fn element(id: u32) -> Option<&'static str> {
    Some(match id {
        12 => "PhysicalAddedRatio",
        14 => "FireAddedRatio",
        16 => "IceAddedRatio",
        18 => "ThunderAddedRatio",
        20 => "WindAddedRatio",
        22 => "QuantumAddedRatio",
        24 => "ImaginaryAddedRatio",
        _ => return None,
    })
}

fn final_stat(id: u32) -> Option<&'static str> {
    Some(match id {
        1 => "MaxHP",
        2 => "Attack",
        3 => "Defence",
        4 => "Speed",
        5 => "CriticalChance",
        6 => "CriticalDamage",
        7 => "HealRatio",
        8 => "MaxSP",
        9 => "SPRatio",
        10 => "StatusProbability",
        11 => "StatusResistance",
        58 => "BreakDamageAddedRatio",
        _ => return element(id),
    })
}

/// Sous-stat reprise telle qu'affichée, quand aucun calcul ne la retrouve.
fn as_shown(a: &Affix, value: Shown, rolls: u32) -> SubStat {
    let rolls = rolls.clamp(1, 6);
    let steps = if a.step > 0.0 { ((value.value - a.base * rolls as f64) / a.step).round() } else { 0.0 };
    let steps = steps.clamp(0.0, (a.step_num * rolls) as f64) as u32;
    // Un écart d'arrondi garde la valeur du jeu ; au-delà, celle affichée.
    let exact = sub_value(a.base, a.step, rolls, steps);
    let near = (exact - value.value).abs() <= if value.percent { 0.0015 } else { 1.0 };
    SubStat { property: a.property.clone(), value: if near { exact } else { value.value }, rolls, steps }
}

fn relic(cat: &Catalogue, v: &Value) -> Option<Relic> {
    let piece: &RelicPiece = cat.relic(num(v, "id"))?;
    let level = num(v, "level").min(piece.max_level as u32);
    let main_property = relic_property(num(&v["main_property"], "property_type"))?;
    let group = cat.pack.main_affixes.iter().find(|g| g.id == piece.main_group)?;
    let main = group.affixes.iter().find(|a| a.property == main_property)?;

    // Les sous-stats annoncées mais pas encore obtenues ne comptent pas.
    let subs: Vec<(&'static str, Shown, u32)> = list(v, "properties")
        .iter()
        .filter(|p| p["is_preview"].as_bool() != Some(true))
        .map(|p| {
            let times = num(p, "times").max(1);
            let mut value = shown(&p["value"])?;
            // Le nombre de jets est donné : il lève les doutes sur les valeurs arrondies.
            value.badge = Some(times - 1);
            Some((relic_property(num(p, "property_type"))?, value, times))
        })
        .collect::<Option<_>>()?;
    let labelled: Vec<(&str, Shown)> = subs.iter().map(|s| (s.0, s.1)).collect();
    let subs = match solve_subs(cat, piece, level, &labelled) {
        Some(solved) => solved,
        None => {
            let group = cat.pack.sub_affixes.iter().find(|g| g.id == piece.sub_group)?;
            subs.iter()
                .map(|(p, value, times)| Some(as_shown(group.affixes.iter().find(|a| a.property == *p)?, *value, *times)))
                .collect::<Option<_>>()?
        }
    };
    Some(Relic {
        piece_id: piece.id,
        set_id: piece.set_id,
        slot: u8::try_from(num(v, "pos")).ok().and_then(Slot::from_index).unwrap_or(piece.slot),
        rarity: piece.rarity,
        level,
        main: Stat { property: main_property.into(), value: main_value(main.base, main.step, level) },
        subs,
    })
}

/// Trace améliorable : limite sans eidolon et bonus de l'eidolon qui l'élève.
fn trace_limit(point: u32) -> (u32, u32) {
    if matches!(point % 1000, 1 | 301 | 302) {
        (6, 1)
    } else {
        (10, 2)
    }
}

/// Point de trace et niveau affiché, avec la marque d'un eidolon qui l'élève.
fn traces(v: &Value) -> Vec<(u32, u32, bool)> {
    let id = num(v, "id");
    let mut out: Vec<(u32, u32, bool)> = Vec::new();
    for s in list(v, "skills") {
        // Un personnage amélioré a des numéros à lui (un chiffre de plus devant).
        let point = id * 1000 + num(s, "point_id") % 1000;
        let level = num(s, "level");
        let on = s["is_activated"].as_bool().unwrap_or(level > 0);
        if on && level > 0 && num(s, "point_id") > 0 && !out.iter().any(|t| t.0 == point) {
            out.push((point, level, s["is_rank_work"].as_bool() == Some(true)));
        }
    }
    out
}

/// Ex-eidolon et Novaflare. Un champ absent ne dit rien.
fn upgrades(v: &Value) -> Upgrades {
    let ex = v["ex_ranks"].as_array().filter(|l| !l.is_empty());
    Upgrades {
        ex_eidolon: ex.map(|l| l.iter().any(|r| r["is_unlocked"].as_bool() == Some(true))),
        novaflare: v.get("cur_enhanced_id").map(|_| num(v, "cur_enhanced_id") > 0),
    }
}

/// Tous les personnages du compte (réponse « avatar/info »).
pub fn characters(cat: &Catalogue, data: &Value) -> Characters {
    let mut out = Characters::default();
    let avatars = list(data, "avatar_list");
    // Les niveaux enregistrés sont ceux des traces seules. HoYoLAB ne dit pas
    // si les siens comptent le bonus des eidolons : un niveau hors limite,
    // n'importe où dans le compte, le prouve.
    let read: Vec<_> = avatars.iter().map(traces).collect();
    let with_bonus = read.iter().flatten().any(|&(point, level, up)| up && level > trace_limit(point).0);
    for (v, points) in avatars.iter().zip(read) {
        let id = num(v, "id");
        if cat.character(id).is_none() {
            out.skipped += 1;
            continue;
        }
        let cone = &v["equip"];
        let light_cone = match num(cone, "id") {
            0 => None,
            c if cat.light_cone(c).is_none() => {
                out.skipped += 1;
                None
            }
            c => Some(LightConeState {
                id: c,
                level: num(cone, "level").clamp(1, 80),
                // Non donnée par HoYoLAB.
                promotion: 0,
                superimposition: num(cone, "rank").clamp(1, 5),
            }),
        };
        let mut relics = Vec::with_capacity(6);
        for r in list(v, "relics").iter().chain(list(v, "ornaments")) {
            match relic(cat, r) {
                Some(r) => relics.push(r),
                None => out.skipped += 1,
            }
        }
        relics.sort_by_key(|r| r.slot as u8);
        let traces = points
            .into_iter()
            .map(|(point, level, up)| {
                let bonus = if up && with_bonus { trace_limit(point).1 } else { 0 };
                (point, level.saturating_sub(bonus).max(1))
            })
            .collect();
        let stats = list(v, "properties")
            .iter()
            .filter_map(|p| {
                let id = num(p, "property_type");
                let value = shown(&p["final"])?.value;
                // Le jeu n'affiche que l'élément du personnage.
                (value > 0.0 || element(id).is_none()).then_some((final_stat(id)?.to_string(), value))
            })
            .collect();
        out.list.push(ReadCharacter {
            state: CharacterState {
                id,
                level: num(v, "level").clamp(1, 80),
                promotion: 0,
                eidolon: num(v, "rank").min(6),
                upgrades: upgrades(v),
                light_cone,
                traces,
                relics,
            },
            stats,
        });
    }
    out
}

// ---------------------------------------------------------------------------
// Fin de jeu
// ---------------------------------------------------------------------------

/// Combattant au moment du défi. Son build complet se retrouve à cette date
/// dans l'historique des builds.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Fighter {
    pub id: u32,
    pub level: u32,
    pub eidolon: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct NodeDetail {
    pub at: Option<u64>,
    pub team: Vec<Fighter>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub score: Option<u32>,
    /// Bonus choisi (numéro du jeu).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub buff: Option<u32>,
    /// Boss vaincu (Ombre).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub defeated: Option<bool>,
}

/// De quoi rejouer un défi dans le simulateur.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct RunDetail {
    /// Rotation et étage, avec les numéros du jeu (ceux de rotations.json).
    pub season: u32,
    pub maze: u32,
    pub nodes: Vec<NodeDetail>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ReadRun {
    pub at: u64,
    pub result: EndgameResult,
    pub stars: u32,
    pub detail: RunDetail,
}

/// Page HoYoLAB de chaque mode.
pub const MODES: [(EndgameMode, &str); 4] = [
    (EndgameMode::MemoryOfChaos, "challenge"),
    (EndgameMode::PureFiction, "challenge_story"),
    (EndgameMode::ApocalypticShadow, "challenge_boss"),
    (EndgameMode::AnomalyArbitration, "challenge_peak"),
];

fn node(v: &Value, uid: &str) -> Option<NodeDetail> {
    let team: Vec<Fighter> = list(v, "avatars")
        .iter()
        .map(|a| Fighter { id: num(a, "id"), level: num(a, "level"), eidolon: num(a, "rank") })
        .filter(|f| f.id > 0)
        .collect();
    if team.is_empty() {
        return None;
    }
    Some(NodeDetail {
        at: timestamp(&v["challenge_time"], uid),
        team,
        score: v.get("score").and_then(int).and_then(|n| u32::try_from(n).ok()),
        buff: Some(num(&v["buff"], "id")).filter(|b| *b > 0),
        defeated: v["boss_defeated"].as_bool(),
    })
}

/// Étage : le numéro qui finit le nom (« (XII) », « difficulté 4 »), à défaut
/// la fin du numéro interne.
fn stage(mode: EndgameMode, name: &str, maze: u32) -> Option<u32> {
    const ROMAN: [&str; 15] =
        ["I", "II", "III", "IV", "V", "VI", "VII", "VIII", "IX", "X", "XI", "XII", "XIII", "XIV", "XV"];
    let last = name.trim_end_matches([')', '）', ' ']).rsplit(|c: char| !c.is_ascii_alphanumeric()).next().unwrap_or("");
    let by_name = last.parse().ok().or_else(|| ROMAN.iter().position(|r| *r == last).map(|i| i as u32 + 1));
    let by_id = maze % if mode == EndgameMode::MemoryOfChaos { 100 } else { 10 };
    by_name.or(Some(by_id)).filter(|s| (1..=15).contains(s))
}

/// Un étage n'est gardé que si HoYoLAB en donne les équipes : les victoires
/// rapides, sans combat, n'apprennent rien.
fn run(mode: EndgameMode, uid: &str, season: u32, floor: &Value, nodes: Vec<NodeDetail>, stage: Option<u32>) -> Option<ReadRun> {
    let at = nodes.iter().filter_map(|n| n.at).max().or_else(|| timestamp(&floor["last_update_time"], uid))?;
    let by_cycles = matches!(mode, EndgameMode::MemoryOfChaos | EndgameMode::AnomalyArbitration);
    let scores: Vec<u32> = if by_cycles { vec![] } else { nodes.iter().filter_map(|n| n.score).collect() };
    let stars = num(floor, "star_num") + num(floor, "extra_star_num");
    Some(ReadRun {
        at,
        result: EndgameResult {
            mode,
            success: stars > 0,
            stage,
            cycles: by_cycles.then(|| num(floor, "round_num")),
            score: (!scores.is_empty()).then(|| scores.iter().sum()),
            nodes: scores,
        },
        stars,
        detail: RunDetail { season, maze: num(floor, "maze_id"), nodes },
    })
}

/// Résultats d'un mode, tels que renvoyés par sa page.
pub fn runs(mode: EndgameMode, uid: &str, data: &Value) -> Vec<ReadRun> {
    let mut out = Vec::new();
    if mode == EndgameMode::AnomalyArbitration {
        for r in list(data, "challenge_peak_records") {
            let season = num(&r["group"], "group_id");
            for m in list(r, "mob_records") {
                let place = num(m, "maze_id") % 100;
                if let Some(n) = node(m, uid) {
                    out.extend(run(mode, uid, season, m, vec![n], Some(place).filter(|p| (1..=3).contains(p))));
                }
            }
            let boss = &r["boss_record"];
            if let Some(n) = node(boss, uid) {
                // Dans l'ordre de l'app : trois cavaliers, le roi, puis le roi en difficile.
                let place = if boss["hard_mode"].as_bool() == Some(true) { 5 } else { 4 };
                out.extend(run(mode, uid, season, boss, vec![n], Some(place)));
            }
        }
        return out;
    }
    // Un étage ne dit pas sa rotation ; une réponse n'en couvre qu'une. Les
    // étages de Fiction et d'Ombre portent son numéro, plus un chiffre.
    let groups = list(data, "groups");
    let first = groups.first().map_or(0, |g| num(g, "schedule_id"));
    for floor in list(data, "all_floor_detail") {
        let maze = num(floor, "maze_id");
        let nodes: Vec<NodeDetail> =
            ["node_1", "node_2", "node_3"].iter().filter_map(|k| node(&floor[*k], uid)).collect();
        if nodes.is_empty() || floor["is_fast"].as_bool() == Some(true) {
            continue;
        }
        let season = match mode {
            EndgameMode::MemoryOfChaos => num(data, "schedule_id").max(first),
            _ if groups.iter().any(|g| num(g, "schedule_id") == maze / 10) => maze / 10,
            _ => first,
        };
        out.extend(run(mode, uid, season, floor, nodes, stage(mode, &text(floor, "name"), maze)));
    }
    out
}

// ---------------------------------------------------------------------------
// Lecture complète
// ---------------------------------------------------------------------------

/// Tout ce qu'une lecture a rapporté.
#[derive(Debug, Default)]
pub struct Harvest {
    pub note: Option<Note>,
    /// Nombre de succès accomplis.
    pub achievements: Option<u32>,
    pub characters: Characters,
    pub runs: Vec<ReadRun>,
    /// Pages refusées, avec leur raison.
    pub problems: Vec<(String, Problem)>,
    /// Forme de chaque réponse, sans donnée personnelle, pour le diagnostic.
    pub shapes: Vec<(String, String)>,
}

/// Lit un compte, une page après l'autre. `get` fait une demande (et attend
/// entre deux). S'arrête dès que HoYoLAB le demande ; ce qui est lu est gardé.
/// `previous` : lire aussi la rotation d'avant.
pub fn collect(
    cat: &Catalogue,
    uid: &str,
    previous: bool,
    now: u64,
    mut get: impl FnMut(&str, &[(&str, &str)]) -> Result<Value, Problem>,
) -> Harvest {
    let mut out = Harvest::default();
    let mut pages: Vec<(&str, Vec<(&str, &str)>, Option<EndgameMode>)> =
        vec![("note", vec![], None), ("index", vec![], None), ("avatar/info", vec![("need_wiki", "false")], None)];
    for (mode, page) in MODES {
        if mode == EndgameMode::AnomalyArbitration {
            // Une seule demande donne les trois dernières rotations.
            pages.push((page, vec![("schedule_type", "3")], Some(mode)));
            continue;
        }
        for kind in if previous { &["1", "2"][..] } else { &["1"][..] } {
            pages.push((page, vec![("schedule_type", kind), ("need_all", "true")], Some(mode)));
        }
    }
    for (page, params, mode) in pages {
        match get(page, &params) {
            Ok(data) => {
                out.shapes.push((page.into(), shape(&data)));
                match mode {
                    Some(m) => out.runs.extend(runs(m, uid, &data)),
                    None if page == "note" => out.note = Some(note(&data, now)),
                    None if page == "index" => out.achievements = Some(num(&data["stats"], "achievement_num")).filter(|n| *n > 0),
                    None => out.characters = characters(cat, &data),
                }
            }
            Err(p) => {
                let stop = p.stops();
                out.problems.push((page.into(), p));
                if stop {
                    break;
                }
            }
        }
    }
    out
}
