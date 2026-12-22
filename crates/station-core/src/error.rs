//! Erreurs du cœur, avec des messages en français prêts à afficher.

use thiserror::Error;

#[derive(Debug, Error)]
pub enum Error {
    #[error("catalogue : {0}")]
    Catalogue(String),
    #[error("données illisibles : {0}")]
    Json(#[from] serde_json::Error),
    #[error("fichier : {0}")]
    Io(#[from] std::io::Error),
    #[cfg(feature = "db")]
    #[error("base locale : {0}")]
    Db(#[from] rusqlite::Error),
    #[error("réseau : {0}")]
    Network(String),
    #[error("{0}")]
    Import(String),
    #[error("{0}")]
    Invalid(String),
    #[error("introuvable : {0}")]
    NotFound(String),
}

pub type Result<T, E = Error> = std::result::Result<T, E>;
