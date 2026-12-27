//! Images du jeu gardées sur l'ordinateur.
//!
//! L'interface demande ses images à l'adresse `station://…` : l'app répond
//! depuis son dossier local et ne télécharge que ce qui manque. Après le
//! démarrage, un fil discret récupère d'avance toutes les petites images, pour
//! que les pages de personnages s'ouvrent même sans connexion.

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use station_core::{artwork, carte};
use station_core::catalogue::Pack;
use station_core::complement::Complement;
use station_core::net::{self, Images};
use station_core::sheets::Sheets;
use tauri::http::{header, Request, Response, StatusCode};
use tauri::{Manager, UriSchemeContext, UriSchemeResponder, Wry};

use crate::AppState;

pub const SCHEME: &str = "station";

/// Téléchargements simultanés du préchargement : assez pour finir en quelques
/// minutes, assez peu pour ne pas gêner le jeu.
const WORKERS: usize = 4;

/// Attentes entre deux essais d'une image demandée par l'écran.
const RETRIES: [Duration; 3] = [Duration::from_millis(400), Duration::from_millis(1200), Duration::from_millis(3000)];

/// Seuls les chemins d'images de la source sont acceptés, sans remontée de dossier.
fn is_safe(path: &str) -> bool {
    if path.starts_with("carte/") {
        return carte::image_url(path).is_some();
    }
    if path.starts_with("artwork/") {
        return artwork::image_url(path).is_some();
    }
    ["icon/", "image/", "monster/icon/", "monster/figure/"].iter().any(|d| path.starts_with(d))
        && path.ends_with(".png")
        && !path.contains("..")
        && path.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'/' | b'_' | b'-' | b'.'))
}

pub fn percent_decode(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        let hex = (b[i] == b'%').then(|| s.get(i + 1..i + 3)).flatten();
        if let Some(v) = hex.and_then(|h| u8::from_str_radix(h, 16).ok()) {
            out.push(v);
            i += 3;
        } else {
            out.push(b[i]);
            i += 1;
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

#[derive(Clone)]
pub struct Store {
    dir: PathBuf,
    net: Arc<Images>,
    /// Images absentes de la source : inutile de les redemander avant le prochain lancement.
    missing: Arc<Mutex<HashSet<String>>>,
}

impl Store {
    pub fn new(data_dir: &Path) -> Self {
        Self { dir: data_dir.join("images"), net: Arc::default(), missing: Arc::default() }
    }

    fn cached(&self, path: &str) -> bool {
        self.dir.join(path).is_file()
    }

    /// Oublie les images introuvables : un nouveau complément peut les apporter.
    pub fn retry_missing(&self) {
        if let Ok(mut m) = self.missing.lock() {
            m.clear();
        }
    }

    fn known_missing(&self, path: &str) -> bool {
        self.missing.lock().is_ok_and(|m| m.contains(path))
    }

    /// Télécharge une image et la garde. `None` : la source ne l'a pas.
    fn download(&self, revision: &str, extra: &Complement, path: &str) -> Result<Option<Vec<u8>>, String> {
        let bytes = self.net.fetch(revision, path, extra.image_urls(path)).map_err(|e| e.to_string())?;
        match &bytes {
            Some(b) => {
                // Une copie locale ratée (disque plein…) n'empêche pas d'afficher l'image.
                let _ = crate::write_atomic(&self.dir.join(path), b);
            }
            None => {
                if let Ok(mut m) = self.missing.lock() {
                    m.insert(path.to_string());
                }
            }
        }
        Ok(bytes)
    }

    fn get(&self, revision: &str, extra: &Complement, path: &str) -> Option<Vec<u8>> {
        if let Ok(b) = std::fs::read(self.dir.join(path)) {
            return Some(b);
        }
        if self.known_missing(path) {
            return None;
        }
        // La source refuse parfois une demande quand il y en a beaucoup d'un
        // coup : on insiste un peu avant d'afficher une image manquante.
        for wait in RETRIES {
            match self.download(revision, extra, path) {
                Ok(found) => return found,
                Err(_) => std::thread::sleep(wait),
            }
        }
        self.download(revision, extra, path).ok().flatten()
    }

    /// Comme `get`, sans insister : une seule demande, et seulement si `online`.
    pub fn quick(&self, revision: &str, extra: &Complement, path: &str, online: bool) -> Option<Vec<u8>> {
        if let Ok(b) = std::fs::read(self.dir.join(path)) {
            return Some(b);
        }
        if !online || self.known_missing(path) {
            return None;
        }
        self.download(revision, extra, path).ok().flatten()
    }

    /// Récupère les images manquantes. S'arrête si le réseau ne répond plus :
    /// la suite se fera au prochain lancement.
    fn fill(&self, revision: &str, extra: &Complement, paths: Vec<String>) {
        let queue = Mutex::new(paths.into_iter());
        let failures = Mutex::new(0u32);
        std::thread::scope(|s| {
            for _ in 0..WORKERS {
                s.spawn(|| loop {
                    if *failures.lock().unwrap_or_else(|p| p.into_inner()) >= 8 {
                        return;
                    }
                    let Some(path) = queue.lock().ok().and_then(|mut q| q.next()) else { return };
                    if self.cached(&path) || self.known_missing(&path) {
                        continue;
                    }
                    let ok = self.download(revision, extra, &path).is_ok();
                    let mut f = failures.lock().unwrap_or_else(|p| p.into_inner());
                    *f = if ok { 0 } else { *f + 1 };
                });
            }
        });
    }
}

/// Petites images à garder d'avance, les plus visibles en premier. Les grandes
/// illustrations (3 Mo chacune) ne sont gardées qu'une fois affichées.
fn wanted(pack: &Pack, sheets: &Sheets) -> Vec<String> {
    let mut seen = HashSet::new();
    pack.characters
        .iter()
        .map(|c| &c.icon)
        .chain(pack.paths.iter().map(|p| &p.icon))
        .chain(pack.elements.iter().map(|e| &e.icon))
        .chain(pack.properties.iter().map(|p| &p.icon))
        .chain(pack.light_cones.iter().map(|l| &l.icon))
        .chain(pack.relic_sets.iter().map(|r| &r.icon))
        .chain(pack.relics.iter().map(|r| &r.icon))
        .map(String::as_str)
        .chain(sheets.images())
        .filter(|p| is_safe(p) && seen.insert(p.to_string()))
        .map(str::to_string)
        .collect()
}

/// Lance le préchargement en arrière-plan (au démarrage, puis après chaque
/// nouveau catalogue).
pub fn prefetch(app: &tauri::AppHandle, delay: Duration) {
    let app = app.clone();
    std::thread::spawn(move || {
        std::thread::sleep(delay);
        let state = app.state::<AppState>();
        let cat = crate::catalogue(&state);
        let paths = wanted(&cat.pack, &crate::sheets(&state));
        state.images.fill(&cat.info().revision, &crate::complement(&state), paths);
    });
}

/// Répond à une demande d'image de l'interface, sans bloquer la fenêtre.
pub fn serve(ctx: UriSchemeContext<'_, Wry>, req: Request<Vec<u8>>, responder: UriSchemeResponder) {
    let app = ctx.app_handle().clone();
    let path = percent_decode(req.uri().path().trim_start_matches('/'));
    tauri::async_runtime::spawn_blocking(move || {
        let found = is_safe(&path)
            .then(|| {
                let state = app.try_state::<AppState>()?;
                let revision = crate::catalogue(&state).info().revision.clone();
                state.images.get(&revision, &crate::complement(&state), &path)
            })
            .flatten();
        let r = match found {
            Some(bytes) => Response::builder()
                .header(header::CONTENT_TYPE, net::image_type(&bytes).unwrap_or("image/png"))
                .header(header::CACHE_CONTROL, "max-age=604800")
                // Sans cet accord, un dessin fait avec ces images ne peut pas
                // être exporté (images à partager).
                .header(header::ACCESS_CONTROL_ALLOW_ORIGIN, "*")
                .body(bytes),
            None => Response::builder()
                .status(StatusCode::NOT_FOUND)
                .header(header::CACHE_CONTROL, "no-store")
                .body(Vec::new()),
        };
        if let Ok(r) = r {
            responder.respond(r);
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_source_images_are_served() {
        assert!(is_safe("icon/character/1310.png"));
        assert!(is_safe("image/character_preview/1310.png"));
        assert!(is_safe("monster/figure/Monster_1002011.png"));
        assert!(is_safe("carte/plan/act.hoyoverse.com/sr-wiki/2023/a_1.png"));
        assert!(is_safe("artwork/grande/community/2026/12/22/3a1f_89.jpg"));
        for bad in ["artwork/grande/../../joueur.sqlite", "carte/plan/exemple.fr/a.png", "carte/plan/act.hoyoverse.com/../../x.png", "icon/../../joueur.sqlite", "icon/..png/../x.png", "joueur.sqlite", "/etc/x.png", "icon/a b.png", "icon\\a.png"] {
            assert!(!is_safe(bad), "{bad}");
        }
        assert_eq!(percent_decode("icon%2Fcharacter%2F1310.png"), "icon/character/1310.png");
        assert_eq!(percent_decode("100%"), "100%");
        assert_eq!(percent_decode("%é"), "%é");
    }
}
