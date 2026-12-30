//! Paquets de données publiés avec l'app (kits, suivi, modes) : celui de l'app au
//! départ, puis celui téléchargé s'il est valide et plus récent.

use std::path::{Path, PathBuf};
use std::sync::{Arc, RwLock};

use serde::Serialize;
use station_core::carte::{self, CarteInfo};
use station_core::kits::Kits;
use station_core::modes::{self, ModesInfo};
use station_core::reference::{self, ReferenceInfo};
use station_core::suivi::Suivi;
use station_core::{net, now_secs};
use tauri::ipc::Response;
use tauri::State;

use crate::{lock_db, write_atomic, AppState, CheckedOnce, Res, UiError};

/// Ce qui distingue une version publiée d'une autre.
pub struct Edition {
    pub built_at: u64,
    pub fingerprint: String,
}

/// Une sorte de paquet.
pub struct Kind<T> {
    /// Nom du fichier, et du réglage qui garde la date de vérification.
    pub name: &'static str,
    pub embedded: &'static [u8],
    pub read: fn(&[u8]) -> station_core::Result<T>,
    pub edition: fn(&T) -> Edition,
    pub download: fn() -> station_core::Result<Vec<u8>>,
}

struct Loaded<T> {
    data: Arc<T>,
    /// Paquet tel que reçu, envoyé sans le réécrire à l'interface.
    json: Arc<Vec<u8>>,
}

pub struct Base<T: 'static> {
    kind: &'static Kind<T>,
    loaded: RwLock<Loaded<T>>,
    checked: CheckedOnce,
    path: PathBuf,
}

#[derive(Serialize)]
pub struct Update {
    /// « updated », « up_to_date » ou « skipped » (vérifié il y a peu).
    pub status: &'static str,
}

impl<T> Base<T> {
    pub fn new(data_dir: &Path, kind: &'static Kind<T>) -> Self {
        let path = data_dir.join("catalogue").join(format!("{}.json", kind.name));
        let mut json = kind.embedded.to_vec();
        let mut data = (kind.read)(&json).expect("paquet embarqué valide");
        if let Ok(bytes) = std::fs::read(&path) {
            if let Ok(disk) = (kind.read)(&bytes) {
                if (kind.edition)(&disk).built_at >= (kind.edition)(&data).built_at {
                    (data, json) = (disk, bytes);
                }
            }
        }
        let loaded = RwLock::new(Loaded { data: Arc::new(data), json: Arc::new(json) });
        Self { kind, loaded, checked: CheckedOnce::default(), path }
    }

    pub fn get(&self) -> Arc<T> {
        self.loaded.read().map(|l| l.data.clone()).unwrap_or_else(|p| p.into_inner().data.clone())
    }

    /// Le paquet, en JSON brut.
    pub fn pack(&self) -> Response {
        Response::new(self.json().as_ref().clone())
    }

    pub fn json(&self) -> Arc<Vec<u8>> {
        self.loaded.read().map(|l| l.json.clone()).unwrap_or_else(|p| p.into_inner().json.clone())
    }

    /// Télécharge le paquet publié s'il est plus récent que celui de l'app.
    pub async fn update(&self, state: &AppState, force: bool) -> Res<Update> {
        let key = format!("{}.checked_at", self.kind.name);
        let last: u64 = lock_db(state)?.setting(&key)?.and_then(|v| v.parse().ok()).unwrap_or(0);
        if !force && !self.checked.is_due(last) {
            return Ok(Update { status: "skipped" });
        }
        let bytes = tauri::async_runtime::spawn_blocking(self.kind.download).await.map_err(|e| UiError(e.to_string()))??;
        let fresh = (self.kind.read)(&bytes)?;
        lock_db(state)?.set_setting(&key, &now_secs().to_string())?;
        self.checked.done();
        let (new, current) = ((self.kind.edition)(&fresh), (self.kind.edition)(&self.get()));
        if new.fingerprint == current.fingerprint || new.built_at <= current.built_at {
            return Ok(Update { status: "up_to_date" });
        }
        write_atomic(&self.path, &bytes)?;
        *self.loaded.write().unwrap_or_else(|p| p.into_inner()) = Loaded { data: Arc::new(fresh), json: Arc::new(bytes) };
        Ok(Update { status: "updated" })
    }
}

/// Kits recommandés (construits par tools/kits).
pub static KITS: Kind<Kits> = Kind {
    name: "kits",
    embedded: include_bytes!("../catalogue/kits.json"),
    read: Kits::from_json,
    edition: |k| Edition { built_at: k.pack.info.built_at, fingerprint: k.pack.info.fingerprint.clone() },
    download: net::download_kits,
};

/// Bannières et compléments des succès.
pub static SUIVI: Kind<Suivi> = Kind {
    name: "suivi",
    embedded: include_bytes!("../catalogue/suivi.json"),
    read: Suivi::from_json,
    edition: |s| Edition { built_at: s.info.built_at, fingerprint: s.info.fingerprint.clone() },
    download: net::download_suivi,
};

/// Univers parallèle et Guerres des monnaies : données de la saison.
pub static MODES: Kind<ModesInfo> = Kind {
    name: "modes",
    embedded: include_bytes!("../catalogue/modes.json"),
    read: modes::check,
    edition: |m| Edition { built_at: m.built_at, fingerprint: m.fingerprint.clone() },
    download: net::download_modes,
};

/// Carte d'exploration.
pub static CARTE: Kind<CarteInfo> = Kind {
    name: "carte",
    embedded: include_bytes!("../catalogue/carte.json"),
    read: carte::check,
    edition: |c| Edition { built_at: c.built_at, fingerprint: c.fingerprint.clone() },
    download: net::download_carte,
};

/// Effets des kits, lus dans les scripts du jeu.
pub static REFERENCE: Kind<ReferenceInfo> = Kind {
    name: "reference",
    embedded: include_bytes!("../catalogue/reference.json"),
    read: reference::check_kits,
    edition: |r| Edition { built_at: r.built_at, fingerprint: r.fingerprint.clone() },
    download: net::download_reference,
};

/// Fiches des ennemis.
pub static ENNEMIS: Kind<ReferenceInfo> = Kind {
    name: "ennemis",
    embedded: include_bytes!("../catalogue/ennemis.json"),
    read: reference::check_enemies,
    edition: |r| Edition { built_at: r.built_at, fingerprint: r.fingerprint.clone() },
    download: net::download_enemies,
};

#[tauri::command]
pub fn kits_pack(state: State<AppState>) -> Response {
    state.kits.pack()
}

#[tauri::command]
pub async fn kits_update(state: State<'_, AppState>, force: bool) -> Res<Update> {
    state.kits.update(&state, force).await
}

#[tauri::command]
pub fn modes_pack(state: State<AppState>) -> Response {
    state.modes.pack()
}

#[tauri::command]
pub async fn modes_update(state: State<'_, AppState>, force: bool) -> Res<Update> {
    state.modes.update(&state, force).await
}

#[tauri::command]
pub fn carte_pack(state: State<AppState>) -> Response {
    state.carte.pack()
}

#[tauri::command]
pub async fn carte_update(state: State<'_, AppState>, force: bool) -> Res<Update> {
    state.carte.update(&state, force).await
}

#[tauri::command]
pub fn suivi_pack(state: State<AppState>) -> Response {
    state.suivi.pack()
}

#[tauri::command]
pub async fn suivi_update(state: State<'_, AppState>, force: bool) -> Res<Update> {
    state.suivi.update(&state, force).await
}

#[tauri::command]
pub fn reference_pack(state: State<AppState>) -> Response {
    state.reference.pack()
}

#[tauri::command]
pub async fn reference_update(state: State<'_, AppState>, force: bool) -> Res<Update> {
    state.reference.update(&state, force).await
}

#[tauri::command]
pub fn ennemis_pack(state: State<AppState>) -> Response {
    state.ennemis.pack()
}

#[tauri::command]
pub async fn ennemis_update(state: State<'_, AppState>, force: bool) -> Res<Update> {
    state.ennemis.update(&state, force).await
}
