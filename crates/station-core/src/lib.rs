//! The Station : cœur partagé par toutes les plateformes.
//!
//! Tout ce qui compte (catalogue, base locale, imports, calculs à venir) vit
//! ici, sans dépendance à l'interface. L'app de bureau (Tauri) n'est qu'une
//! coquille fine autour.

pub mod artwork;
pub mod carte;
pub mod catalogue;
pub mod combat;
pub mod complement;
pub mod enka;
pub mod error;
pub mod gacha;
pub mod hoyolab;
pub mod kits;
pub mod modes;
pub mod odds;
pub mod provenance;
pub mod reference;
pub mod relics;
pub mod screen;
pub mod sheets;
pub mod suivi;

#[cfg(feature = "db")]
pub mod commands;
#[cfg(feature = "db")]
pub mod db;
#[cfg(feature = "net")]
pub mod net;

pub use error::{Error, Result};

/// Heure actuelle en secondes depuis 1970 (UTC).
pub fn now_secs() -> u64 {
    #[cfg(target_family = "wasm")]
    return (js_sys::Date::now() / 1000.0) as u64;
    #[cfg(not(target_family = "wasm"))]
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}
