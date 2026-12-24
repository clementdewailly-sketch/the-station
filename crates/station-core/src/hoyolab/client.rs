//! Demandes à HoYoLAB, une par une et espacées.

use std::time::Duration;

use serde_json::Value;

use super::{open, region, Problem, Role, Session};

const RECORD: &str = "https://bbs-api-os.hoyolab.com/game_record";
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

impl Client {
    pub fn new(session: Session) -> Self {
        Self { agent: crate::net::agent(), session, asked: false }
    }

    fn get(&mut self, path: &str, params: &[(&str, &str)]) -> Result<Value, Problem> {
        if std::mem::replace(&mut self.asked, true) {
            std::thread::sleep(PAUSE);
        }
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
        // L'erreur d'origine n'est pas recopiée : elle pourrait citer la demande.
        let lost = |_| Problem::Network("HoYoLAB ne répond pas".into());
        let mut resp = req.call().map_err(lost)?;
        match resp.status().as_u16() {
            200 => {}
            429 => return Err(Problem::TooMany),
            s => return Err(Problem::Network(format!("HoYoLAB a répondu avec le code {s}"))),
        }
        let body = resp.body_mut().with_config().limit(32 * 1024 * 1024).read_to_vec().map_err(lost)?;
        open(&body)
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
