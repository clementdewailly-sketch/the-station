//! Accès réseau : uniquement des sources publiques en lecture
//! (StarRailRes sur GitHub, vitrine Enka). Jamais les serveurs du jeu. La
//! lecture de HoYoLAB, avec la session du joueur, est à part : [`crate::hoyolab`].

use std::collections::HashMap;
use std::time::Duration;

use crate::catalogue::{self, Pack, SOURCE_FILES, SOURCE_REPO};
use crate::enka;
use crate::error::{Error, Result};
use crate::sheets::{self, SheetPack};

/// User-Agent identifiable, demandé par Enka et poli envers GitHub.
pub fn user_agent() -> String {
    format!("TheStation/{} (private tracker app)", env!("CARGO_PKG_VERSION"))
}

pub(crate) fn agent() -> ureq::Agent {
    ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(30)))
        .user_agent(user_agent())
        .http_status_as_error(false)
        // Certificats du système (Windows, macOS…) plutôt qu'une liste figée :
        // fonctionne aussi derrière un antivirus ou un proxy d'entreprise.
        .tls_config(
            ureq::tls::TlsConfig::builder()
                .root_certs(ureq::tls::RootCerts::PlatformVerifier)
                .build(),
        )
        .build()
        .into()
}

fn get(agent: &ureq::Agent, url: &str, accept: Option<&str>) -> Result<(u16, Vec<u8>)> {
    let mut req = agent.get(url);
    if let Some(a) = accept {
        req = req.header("Accept", a);
    }
    let mut resp = req
        .call()
        .map_err(|e| Error::Network(format!("connexion impossible ({e})")))?;
    let status = resp.status().as_u16();
    let body = resp
        .body_mut()
        .with_config()
        .limit(32 * 1024 * 1024)
        .read_to_vec()
        .map_err(|e| Error::Network(format!("lecture interrompue ({e})")))?;
    Ok((status, body))
}

/// Branche suivie quand l'API de GitHub ne répond pas (limite de requêtes).
pub const FALLBACK_REVISION: &str = "master";

/// Révision (commit) la plus récente de la source du catalogue, ou la
/// branche principale si GitHub ne donne pas l'information.
pub fn latest_revision_or_branch() -> String {
    latest_revision().unwrap_or_else(|_| FALLBACK_REVISION.to_string())
}

/// Révision (commit) la plus récente de la source du catalogue.
pub fn latest_revision() -> Result<String> {
    let url = format!("https://api.github.com/repos/{SOURCE_REPO}/commits/HEAD");
    let (status, body) = get(&agent(), &url, Some("application/vnd.github.sha"))?;
    if status != 200 {
        return Err(Error::Network(format!(
            "GitHub n'a pas donné la dernière version des données (code {status})"
        )));
    }
    let sha = String::from_utf8_lossy(&body).trim().to_string();
    if sha.len() != 40 || !sha.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err(Error::Network("réponse inattendue de GitHub".into()));
    }
    Ok(sha)
}

/// Version du jeu et date de la source, publiées par StarRailRes à chaque
/// mise à jour. Servies par le réseau de diffusion de GitHub, sans limite de
/// requêtes : utile quand [`latest_revision`] est refusée.
#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Deserialize)]
pub struct SourceVersion {
    #[serde(default)]
    pub version: String,
    #[serde(default)]
    pub timestamp: u64,
}

pub fn source_version(revision: &str) -> Result<SourceVersion> {
    let (status, body) = get(&agent(), &catalogue::asset_url(revision, "info.json"), None)?;
    if status != 200 {
        return Err(Error::Network(format!("version de la source indisponible (code {status})")));
    }
    Ok(serde_json::from_slice(&body)?)
}

/// Télécharge les fichiers source d'une révision et construit le catalogue et
/// les fiches détaillées, qui restent ainsi toujours accordés.
pub fn download_packs(revision: &str, lang: &str) -> Result<(Pack, SheetPack)> {
    let agent = agent();
    let mut names: Vec<&str> = SOURCE_FILES.iter().chain(sheets::SOURCE_FILES).copied().collect();
    names.sort_unstable();
    names.dedup();
    let mut files = HashMap::with_capacity(names.len());
    for name in names {
        let url = catalogue::source_url(revision, lang, name);
        let (status, body) = get(&agent, &url, None)?;
        if status != 200 {
            return Err(Error::Network(format!(
                "téléchargement de {name}.json refusé (code {status})"
            )));
        }
        files.insert(name.to_string(), body);
    }
    let version = source_version(revision).unwrap_or_default().version;
    let now = crate::now_secs();
    Ok((
        catalogue::build_pack(&files, lang, revision, now)?,
        sheets::build(&files, lang, revision, &version, now)?,
    ))
}

/// Télécharge des images de la source en réutilisant la même connexion.
pub struct Images {
    agent: ureq::Agent,
}

impl Default for Images {
    fn default() -> Self {
        Self { agent: agent() }
    }
}

/// Dépôt des textures du jeu, pour les images des ennemis.
const TEXTURES: &str = "umaichanuwu/StarRailTextures/main/assets/asbres/spriteoutput";

/// Adresse d'une image : `monster/icon/…` et `monster/figure/…` viennent des
/// textures du jeu, le reste de la source du catalogue.
fn image_url(revision: &str, path: &str) -> String {
    match path.strip_prefix("monster/").and_then(|p| p.split_once('/')) {
        Some(("icon", file)) => format!("https://raw.githubusercontent.com/{TEXTURES}/monsterroundicon/{file}"),
        Some(("figure", file)) => format!("https://raw.githubusercontent.com/{TEXTURES}/monsterfigure/{file}"),
        _ => catalogue::asset_url(revision, path),
    }
}

impl Images {
    /// Contenu d'une image, ou `None` si aucune source ne l'a. `others` :
    /// adresses de secours, pour ce que la source habituelle n'a pas encore.
    pub fn fetch(&self, revision: &str, path: &str, others: &[String]) -> Result<Option<Vec<u8>>> {
        let url = crate::carte::image_url(path).or_else(|| crate::artwork::image_url(path)).unwrap_or_else(|| image_url(revision, path));
        let (status, body) = get(&self.agent, &url, None)?;
        match status {
            200 if image_type(&body).is_some() => return Ok(Some(body)),
            404 => {}
            _ => return Err(Error::Network(format!("image refusée (code {status})"))),
        }
        // Un hébergeur de secours en panne ne bloque pas les autres, mais son
        // refus passager ne prouve pas que l'image n'existe pas.
        let mut refused = None;
        for url in others {
            match get(&self.agent, url, None) {
                Ok((200, body)) if image_type(&body).is_some() => return Ok(Some(body)),
                Ok((429 | 500.., _)) => refused = Some(Error::Network("image refusée par l'hébergeur de secours".into())),
                Ok(_) => {}
                Err(e) => refused = Some(e),
            }
        }
        refused.map_or(Ok(None), Err)
    }
}

/// Type d'une image d'après ses premiers octets (`None` : pas une image attendue).
pub fn image_type(bytes: &[u8]) -> Option<&'static str> {
    if bytes.starts_with(b"\x89PNG") {
        Some("image/png")
    } else if bytes.starts_with(b"RIFF") && bytes.get(8..12) == Some(b"WEBP") {
        Some("image/webp")
    } else {
        None
    }
}

/// Dépôt de l'app, qui publie aussi le paquet des kits recommandés.
pub const APP_REPO: &str = "clementdewailly-sketch/the-station";

/// Télécharge un fichier de données publié sur la branche principale de l'app.
fn download_data(file: &str) -> Result<Vec<u8>> {
    let url = format!("https://raw.githubusercontent.com/{APP_REPO}/main/src-tauri/catalogue/{file}");
    let (status, body) = get(&agent(), &url, None)?;
    if status != 200 {
        return Err(Error::Network(format!("téléchargement de {file} refusé (code {status})")));
    }
    Ok(body)
}

/// Paquet des kits recommandés.
pub fn download_kits() -> Result<Vec<u8>> {
    download_data("kits.json")
}

/// Univers parallèle et Guerres des monnaies.
pub fn download_modes() -> Result<Vec<u8>> {
    download_data("modes.json")
}

/// Carte d'exploration.
pub fn download_carte() -> Result<Vec<u8>> {
    download_data("carte.json")
}

/// Effets des kits, lus dans les scripts du jeu.
pub fn download_reference() -> Result<Vec<u8>> {
    download_data("reference.json")
}

/// Fiches des ennemis.
pub fn download_enemies() -> Result<Vec<u8>> {
    download_data("ennemis.json")
}

/// Personnages, cônes et succès tout juste sortis (voir [`crate::complement`]).
pub fn download_complement() -> Result<Vec<u8>> {
    download_data("complement.json")
}

/// Paquet du suivi : bannières et succès.
pub fn download_suivi() -> Result<Vec<u8>> {
    download_data("suivi.json")
}

/// Actualités officielles et équipes de joueurs.
pub fn download_actus() -> Result<Vec<u8>> {
    download_data("actus.json")
}

/// Noms anglais du jeu, pour lire un jeu réglé dans cette langue.
pub fn download_names() -> Result<Vec<u8>> {
    download_data("noms-en.json")
}

/// Rotations de fin de jeu, comportement des ennemis et description des effets
/// pour la simulation.
pub struct CombatFiles {
    pub rotations: Vec<u8>,
    /// Comportement des ennemis.
    pub scripts: Vec<u8>,
    pub library: String,
}

pub fn download_combat() -> Result<CombatFiles> {
    let rotations = download_data("rotations.json")?;
    let scripts = download_data("comportements.json")?;
    let library = String::from_utf8(download_data("combat.txt")?)
        .map_err(|_| Error::Network("description des combats illisible".into()))?;
    Ok(CombatFiles { rotations, scripts, library })
}

/// Résultat brut d'une demande à Enka.
pub enum EnkaReply {
    Ok(Vec<u8>),
    Failed { status: u16, message: String },
}

/// Demande la vitrine d'un UID à Enka.
pub fn fetch_enka(uid: &str) -> Result<EnkaReply> {
    enka::validate_uid(uid)?;
    let url = format!("{}{}", enka::API_BASE, uid);
    let (status, body) = get(&agent(), &url, Some("application/json"))?;
    if status == 200 {
        Ok(EnkaReply::Ok(body))
    } else {
        Ok(EnkaReply::Failed { status, message: enka::http_error_message(status) })
    }
}
