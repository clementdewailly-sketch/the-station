//! Demandes à HoYoLAB, une par une et espacées.

use std::time::Duration;

use serde_json::Value;

use super::tools::{Pass, Tool, ACHIEVEMENTS};
use super::{open, region, Problem, Role, Session};

const RECORD: &str = "https://bbs-api-os.hoyolab.com/game_record";
/// Échange du témoin de connexion contre le jeton des outils : la seule demande
/// qui ne soit pas une simple lecture, et elle ne change rien au compte.
const TOOL_LOGIN: &str = "https://sg-act-public-api.hoyolab.com/common/badge/v1/login/account";
const ACHIEVEMENT_LIST: &str = "https://sg-public-api.hoyolab.com/event/rpgcultivate/achievement/list";
const FIVE_STAR_LIST: &str = "https://sg-act-public-api.hoyolab.com/event/rpg_gacha_record/five_star_list";
/// Coffres ouverts dans une zone, pour la carte interactive.
const CHESTS: &str = "https://sg-act-public-api.hoyolab.com/common/srmap/sr_map/v1/map/get_user_treasure_count";
/// Site des outils, d'où leurs demandes partent.
const TOOL_PAGE: &str = "https://act.hoyolab.com";
const GAME: &str = "hkrpg_global";
/// Le site signe ses demandes avec cette clé, la même pour tout le monde et
/// publique (elle est dans le code de ses pages). Ce n'est pas un secret du
/// joueur.
const SALT: &str = "6s25p5ox5y14umn1p61aqyyvbvvl3lrt";
/// Attente entre deux demandes.
const PAUSE: Duration = Duration::from_millis(1500);

pub struct Client {
    agent: ureq::Agent,
    session: Session,
    asked: bool,
}

/// Signature « heure, mot au hasard, empreinte » attendue par HoYoLAB.
fn sign(now: u64, word: &str) -> String {
    format!("{now},{word},{:x}", md5::compute(format!("salt={SALT}&t={now}&r={word}")))
}

/// Six lettres au hasard (tirées du hachage aléatoire de Rust : rien à protéger ici).
fn word() -> String {
    use std::hash::{BuildHasher, Hasher};
    let mut n = std::collections::hash_map::RandomState::new().build_hasher().finish();
    (0..6)
        .map(|_| {
            let c = b'a' + (n % 26) as u8;
            n /= 26;
            c as char
        })
        .collect()
}

/// L'erreur d'origine n'est pas recopiée : elle pourrait citer la demande.
fn lost(_: ureq::Error) -> Problem {
    Problem::Network("HoYoLAB ne répond pas".into())
}

fn answer(mut resp: ureq::http::Response<ureq::Body>) -> Result<Value, Problem> {
    match resp.status().as_u16() {
        200 => {}
        429 => return Err(Problem::TooMany),
        s => return Err(Problem::Network(format!("HoYoLAB a répondu avec le code {s}"))),
    }
    open(&resp.body_mut().with_config().limit(32 * 1024 * 1024).read_to_vec().map_err(lost)?)
}

/// Cookies donnés par une réponse.
fn given(resp: &ureq::http::Response<ureq::Body>) -> impl Iterator<Item = &str> {
    resp.headers().get_all("set-cookie").iter().filter_map(|v| v.to_str().ok())
}

impl Client {
    pub fn new(session: Session) -> Self {
        Self { agent: crate::net::agent(), session, asked: false }
    }

    /// Attend entre deux demandes.
    fn pace(&mut self) {
        if std::mem::replace(&mut self.asked, true) {
            std::thread::sleep(PAUSE);
        }
    }

    fn get(&mut self, path: &str, params: &[(&str, &str)]) -> Result<Value, Problem> {
        self.pace();
        let mut req = self
            .agent
            .get(format!("{RECORD}/{path}"))
            .header("Cookie", self.session.cookie())
            .header("DS", sign(crate::now_secs(), &word()))
            .header("x-rpc-app_version", "1.5.0")
            .header("x-rpc-client_type", "5")
            .header("x-rpc-language", "fr-fr")
            // Une redirection enverrait la session ailleurs.
            .config()
            .max_redirects(0)
            .build();
        for (k, v) in params {
            req = req.query(k, v);
        }
        answer(req.call().map_err(lost)?)
    }

    /// Demande le jeton des outils pour un compte de jeu.
    pub fn open_tools(&mut self, uid: &str, pass: &Pass) -> Result<Tool, Problem> {
        let server = region(uid).ok_or(Problem::Refused(0))?;
        self.pace();
        let body = serde_json::json!({ "game_biz": GAME, "lang": "fr-fr", "region": server, "uid": uid });
        let resp = self
            .agent
            .post(TOOL_LOGIN)
            .header("Cookie", format!("{}; {}", self.session.cookie(), pass.cookie()))
            .header("Content-Type", "application/json")
            .header("Origin", TOOL_PAGE)
            .header("Referer", format!("{TOOL_PAGE}/"))
            .header("x-rpc-lang", "fr-fr")
            .header("x-rpc-language", "fr-fr")
            .config()
            .max_redirects(0)
            .build()
            .send(body.to_string())
            .map_err(lost)?;
        let tool = Tool::from_headers(uid, crate::now_secs(), given(&resp));
        answer(resp)?;
        tool.ok_or(Problem::Refused(0))
    }

    /// Une page des outils : succès, ou 5★ d'une bannière.
    pub fn tool_page(&mut self, tool: &mut Tool, page: &str, params: &[(&str, &str)]) -> Result<Value, Problem> {
        let uid = tool.uid.clone();
        let server = region(&uid).ok_or(Problem::Refused(0))?;
        self.pace();
        let (url, fixed) = if page == ACHIEVEMENTS {
            (ACHIEVEMENT_LIST, vec![("game", "hkrpg"), ("badge_region", server), ("badge_uid", &*uid), ("show_hide", "false"), ("need_all", "true")])
        } else {
            (FIVE_STAR_LIST, vec![("region", server), ("uid", &*uid)])
        };
        // Les succès sont sur un site voisin de celui qui donne le jeton.
        let home = page != ACHIEVEMENTS;
        let mut req = self
            .agent
            .get(url)
            .header("Cookie", format!("{}; {}", self.session.cookie(), tool.cookie(home)))
            .header("Origin", TOOL_PAGE)
            .header("Referer", format!("{TOOL_PAGE}/"))
            .header("x-rpc-lang", "fr-fr")
            .header("x-rpc-language", "fr-fr")
            .config()
            .max_redirects(0)
            .build()
            .query("game_biz", GAME);
        for (k, v) in fixed.iter().chain(params) {
            req = req.query(k, v);
        }
        let resp = req.call().map_err(lost)?;
        tool.absorb(crate::now_secs(), home, given(&resp));
        answer(resp)
    }

    /// Coffres du joueur dans une zone de la carte. `revision` : version de la
    /// page, exigée par HoYoLAB. `tool` : jeton des outils, s'il faut le montrer.
    pub fn chests(&mut self, uid: &str, zone: u32, revision: &str, tool: Option<&Tool>) -> Result<Value, Problem> {
        let server = region(uid).ok_or(Problem::Refused(0))?;
        self.pace();
        let mut cookie = self.session.cookie();
        if let Some(t) = tool {
            cookie += &format!("; {}", t.cookie(true));
        }
        let req = self
            .agent
            .get(CHESTS)
            .header("Cookie", cookie)
            .header("Origin", TOOL_PAGE)
            .header("Referer", format!("{TOOL_PAGE}/"))
            .config()
            .max_redirects(0)
            .build()
            .query("uid", uid)
            .query("server", server)
            .query("map_id", zone.to_string())
            .query("app_sn", "sr_map")
            .query("lang", "fr-fr")
            .query("app_version", revision);
        answer(req.call().map_err(lost)?)
    }

    /// Comptes Star Rail liés au compte HoYoLAB.
    pub fn roles(&mut self) -> Result<Vec<Role>, Problem> {
        let id = self.session.ltuid.clone();
        Ok(super::roles(&self.get("card/wapi/getGameRecordCard", &[("uid", &id)])?))
    }

    /// Une page de la chronique de combat de Star Rail.
    pub fn page(&mut self, uid: &str, page: &str, params: &[(&str, &str)]) -> Result<Value, Problem> {
        let server = region(uid).ok_or(Problem::Refused(0))?;
        let mut all = vec![("role_id", uid), ("server", server)];
        all.extend_from_slice(params);
        self.get(&format!("hkrpg/api/{page}"), &all)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn signature() {
        let s = sign(1_700_000_000, "abcdef");
        // Valeur calculée à part, avec md5sum.
        assert_eq!(s, "1700000000,abcdef,52ac4768378434146675f980be7d092a");
        let w = word();
        assert!(w.len() == 6 && w.bytes().all(|b| b.is_ascii_lowercase()));
    }
}
