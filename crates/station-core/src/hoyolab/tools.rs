//! Succès et vœux : deux outils de HoYoLAB à part de la chronique de combat.
//!
//! Ils demandent leur propre jeton, valable environ deux jours et limité à ces
//! outils. HoYoLAB le donne en échange du témoin de connexion du joueur
//! ([`Pass`]), qui ouvre bien plus de droits : il n'est gardé que si le joueur
//! l'a demandé, et ne sert jamais qu'à obtenir ce jeton.

use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::{int, list, num, shape, text, Problem};
use crate::catalogue::Catalogue;
use crate::gacha::Pool;

/// Durée pendant laquelle HoYoLAB accepte le jeton des outils.
const TOOL_LIFE: u64 = 48 * 3600;
const TOKEN: &str = "e_hkrpg_token";
/// Rattachent la suite à une machine de HoYoLAB : valables pour un seul site.
const PER_HOST: &[&str] = &["SERVERID", "SERVERCORSID"];
/// Le jeton et ceux qui l'accompagnent : ils se renouvellent ensemble.
const KEPT: &[&str] = &[TOKEN, "e_lrsag", "SERVERID", "SERVERCORSID"];
/// Pages de 5★ lues au plus par bannière.
const MAX_PAGES: usize = 15;

pub const ACHIEVEMENTS: &str = "achievements";
pub const WARPS: &str = "warps";
/// Accès aux deux outils, quand c'est lui qui manque.
pub const ACCESS: &str = "tools";
pub const PAGES: [&str; 3] = [ACHIEVEMENTS, WARPS, ACCESS];

const POOLS: [(Pool, &str); 6] = [
    (Pool::Character, "GachaType_AvatarUp"),
    (Pool::LightCone, "GachaType_EquipmentUp"),
    (Pool::Standard, "GachaType_Standard"),
    (Pool::CollabCharacter, "GachaType_CollabAvatarUp"),
    (Pool::CollabLightCone, "GachaType_CollabEquipmentUp"),
    (Pool::Departure, "GachaType_Newbie"),
];

/// Rien qui puisse déborder de l'en-tête où ces valeurs seront placées.
pub(super) fn clean(v: &str) -> bool {
    v.bytes().all(|b| b.is_ascii_graphic() && b != b';' && b != b',')
}

/// Témoin de connexion du joueur, échangé contre le jeton des outils.
#[derive(Clone, Serialize, Deserialize, PartialEq)]
pub struct Pass {
    token: String,
    id: String,
    #[serde(default)]
    mid: String,
}

/// Jamais le contenu, même dans un message d'erreur.
impl std::fmt::Debug for Pass {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Pass(…)")
    }
}

impl Pass {
    pub fn from_cookies<'a>(cookies: impl Iterator<Item = (&'a str, &'a str)>) -> Option<Self> {
        let (mut token, mut id, mut mid) = (String::new(), String::new(), String::new());
        for (name, value) in cookies {
            match name {
                "cookie_token_v2" => token = value.into(),
                "account_id_v2" => id = value.into(),
                "account_mid_v2" => mid = value.into(),
                _ => {}
            }
        }
        let ok = !token.is_empty() && id.parse::<u64>().is_ok() && clean(&token) && clean(&mid);
        ok.then_some(Self { token, id, mid })
    }

    #[cfg(feature = "net")]
    pub(super) fn cookie(&self) -> String {
        let mut out = format!("cookie_token_v2={}; account_id_v2={}", self.token, self.id);
        if !self.mid.is_empty() {
            out += &format!("; account_mid_v2={}", self.mid);
        }
        out
    }
}

/// Jeton des outils pour un compte de jeu.
#[derive(Clone, Serialize, Deserialize, PartialEq)]
pub struct Tool {
    pub uid: String,
    cookies: Vec<(String, String)>,
    at: u64,
}

impl std::fmt::Debug for Tool {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Tool(…)")
    }
}

impl Tool {
    /// Jeton trouvé dans les en-têtes « Set-Cookie » d'une réponse.
    pub fn from_headers<'a>(uid: &str, now: u64, headers: impl Iterator<Item = &'a str>) -> Option<Self> {
        let mut out = Self { uid: uid.into(), cookies: Vec::new(), at: now };
        out.absorb(now, true, headers);
        out.cookies.iter().any(|(n, _)| n == TOKEN).then_some(out)
    }

    /// Reprend ce que HoYoLAB a renouvelé en répondant.
    /// `home` : réponse du site qui a donné le jeton, et non d'un site voisin.
    pub fn absorb<'a>(&mut self, now: u64, home: bool, headers: impl Iterator<Item = &'a str>) {
        for h in headers {
            let Some((name, value)) = h.split(';').next().and_then(|c| c.split_once('=')) else { continue };
            let (name, value) = (name.trim(), value.trim());
            if !KEPT.contains(&name) || (!home && PER_HOST.contains(&name)) || value.is_empty() || !clean(value) {
                continue;
            }
            if name == TOKEN {
                self.at = now;
            }
            self.cookies.retain(|(n, _)| n != name);
            self.cookies.push((name.into(), value.into()));
        }
    }

    pub fn alive(&self, now: u64) -> bool {
        now < self.at + TOOL_LIFE
    }

    #[cfg(feature = "net")]
    pub(super) fn cookie(&self, home: bool) -> String {
        self.cookies.iter().filter(|(n, _)| home || !PER_HOST.contains(&n.as_str())).map(|(n, v)| format!("{n}={v}")).collect::<Vec<_>>().join("; ")
    }
}

// ---------------------------------------------------------------------------
// Contenu
// ---------------------------------------------------------------------------

/// 5★ d'une bannière, du plus ancien au plus récent, et sauts depuis le dernier.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct WarpRead {
    pub pool: Pool,
    pub pity: u32,
    pub fives: Vec<WarpFive>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct WarpFive {
    pub item: u32,
    pub name: String,
    /// Vedette de la bannière.
    pub up: bool,
    pub count: u32,
}

/// Numéros des succès obtenus.
pub fn achievements(data: &Value) -> Vec<u32> {
    let yes = |v: &Value| v.as_bool().unwrap_or_else(|| int(v).is_some_and(|n| n > 0));
    let mut out: Vec<u32> =
        list(data, "achievement_list").iter().filter(|a| yes(&a["finished"])).map(|a| num(a, "id")).filter(|id| *id > 0).collect();
    out.sort_unstable();
    out.dedup();
    out
}

/// Vœux d'une bannière, à partir de ses pages dans l'ordre reçu.
pub fn warps(cat: &Catalogue, pool: Pool, rows: &[Value]) -> WarpRead {
    // La ligne sans objet est la série en cours.
    let got = |r: &Value| r["got_item"].as_bool().unwrap_or(num(&r["item"], "item_id") > 0);
    let pity = rows.iter().find(|r| !got(r)).map_or(0, |r| num(r, "gacha_count"));
    let mut fives: Vec<(Option<i64>, WarpFive)> = rows
        .iter()
        .filter(|r| got(r))
        .map(|r| {
            let item = num(&r["item"], "item_id");
            let known = cat.character(item).map(|c| &c.name).or_else(|| cat.light_cone(item).map(|l| &l.name));
            let name = known.cloned().unwrap_or_else(|| text(&r["item"], "name"));
            let up = r["is_up"].as_bool().unwrap_or(false);
            (int(&r["id"]), WarpFive { item, name, up, count: num(r, "gacha_count") })
        })
        .collect();
    // HoYoLAB commence par le plus récent. Si ses numéros disent l'inverse, ils
    // l'emportent.
    if !fives.windows(2).all(|w| matches!((w[0].0, w[1].0), (Some(a), Some(b)) if a < b)) {
        fives.reverse();
    }
    WarpRead { pool, pity, fives: fives.into_iter().map(|f| f.1).collect() }
}

#[derive(Debug, Default)]
pub struct ToolHarvest {
    /// Absent : la page n'a pas pu être lue.
    pub achievements: Option<Vec<u32>>,
    pub warps: Vec<WarpRead>,
    pub problems: Vec<(String, Problem)>,
    pub shapes: Vec<(String, String)>,
}

impl ToolHarvest {
    /// Le jeton n'est plus accepté.
    pub fn refused(&self) -> bool {
        self.problems.iter().any(|(_, p)| *p == Problem::Expired)
    }
}

/// Lit les succès puis les vœux. `get` fait une demande (et attend entre deux).
/// S'arrête au premier refus qui vaudrait aussi pour la suite.
pub fn collect_tools(
    cat: &Catalogue,
    mut get: impl FnMut(&str, &[(&str, &str)]) -> Result<Value, Problem>,
) -> ToolHarvest {
    let mut out = ToolHarvest::default();
    match get(ACHIEVEMENTS, &[]) {
        Ok(data) => {
            out.shapes.push((ACHIEVEMENTS.into(), shape(&data)));
            // Une liste vide dit que la page a changé, pas que rien n'est obtenu.
            if list(&data, "achievement_list").is_empty() {
                out.problems.push((ACHIEVEMENTS.into(), Problem::Refused(0)));
            } else {
                out.achievements = Some(achievements(&data));
            }
        }
        Err(p) => {
            let stop = p.stops();
            out.problems.push((ACHIEVEMENTS.into(), p));
            if stop {
                return out;
            }
        }
    }
    for (pool, kind) in POOLS {
        match rows(kind, &mut get, &mut out.shapes) {
            Ok(rows) => {
                let read = warps(cat, pool, &rows);
                if read.pity > 0 || !read.fives.is_empty() {
                    out.warps.push(read);
                }
            }
            Err(p) => {
                // Refusée pour une bannière, la page le serait pour les autres.
                out.problems.push((WARPS.into(), p));
                return out;
            }
        }
    }
    // Aucune bannière : HoYoLAB n'a pas encore préparé la page, il faut y revenir.
    if out.warps.is_empty() {
        out.problems.push((WARPS.into(), Problem::Refused(0)));
    }
    out
}

/// Toutes les lignes d'une bannière, ou rien : une liste coupée fausserait les compteurs.
fn rows(
    kind: &str,
    get: &mut impl FnMut(&str, &[(&str, &str)]) -> Result<Value, Problem>,
    shapes: &mut Vec<(String, String)>,
) -> Result<Vec<Value>, Problem> {
    let mut out = Vec::new();
    let mut next: Option<(String, String)> = None;
    for _ in 0..MAX_PAGES {
        let mut params = vec![("gacha_type", kind)];
        if let Some((version, max)) = &next {
            params.extend([("version_id", version.as_str()), ("max_id", max.as_str())]);
        }
        let data = get(WARPS, &params)?;
        if !shapes.iter().any(|(p, _)| p == kind) {
            shapes.push((kind.into(), shape(&data)));
        }
        out.extend_from_slice(list(&data, "list"));
        if !data["has_more"].as_bool().unwrap_or(false) {
            return Ok(out);
        }
        let id = |key: &str| int(&data[key]).map(|n| n.to_string()).ok_or(Problem::Refused(0));
        let following = (id("version_id")?, id("next_max_id")?);
        if next.as_ref() == Some(&following) {
            return Err(Problem::Refused(0));
        }
        next = Some(following);
    }
    Err(Problem::Refused(0))
}
