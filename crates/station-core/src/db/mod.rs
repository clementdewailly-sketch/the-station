//! Base locale du joueur (SQLite) : comptes, personnages, reliques, vœux,
//! succès, réglages. Elle ne contient que ce que le joueur possède ou fait ;
//! le catalogue du jeu est stocké à part.
//!
//! Principes :
//! - identifiants stables UUID v7 (triables dans le temps) pour la synchro future ;
//! - chaque modification est aussi notée dans `journal` (synchro, annulation) ;
//! - migrations numérotées, avec copie de sauvegarde de la base avant chacune.

mod accounts;
mod builds;
mod characters;
mod history;
mod hoyolab;
mod migrations;
mod reading;
mod relics;
mod runs;
mod teams;
mod transfer;
mod types;

use std::path::{Path, PathBuf};

use rusqlite::{params, Connection, OptionalExtension, Transaction};

use crate::error::{Error, Result};
use crate::now_secs;
use crate::provenance::{Source, Stamp};

pub use characters::promotion_for_level;
use migrations::MIGRATIONS;
pub use migrations::SCHEMA_VERSION;
use types::RunData;
pub use types::*;

impl rusqlite::ToSql for Source {
    fn to_sql(&self) -> rusqlite::Result<rusqlite::types::ToSqlOutput<'_>> {
        Ok(self.as_str().into())
    }
}

impl rusqlite::types::FromSql for Source {
    fn column_result(v: rusqlite::types::ValueRef<'_>) -> rusqlite::types::FromSqlResult<Self> {
        v.as_str().map(Self::parse)
    }
}

fn new_id() -> String {
    uuid::Uuid::now_v7().to_string()
}

pub struct Db {
    conn: Connection,
    path: Option<PathBuf>,
}

fn journal(tx: &Transaction, entity: &str, entity_id: &str, op: &str, data: Option<String>) -> Result<()> {
    tx.execute(
        "INSERT INTO journal (at, entity, entity_id, op, data) VALUES (?1, ?2, ?3, ?4, ?5)",
        params![now_secs(), entity, entity_id, op, data],
    )?;
    Ok(())
}

impl Db {
    /// Ouvre (ou crée) la base et applique les migrations en attente.
    pub fn open(path: &Path) -> Result<Self> {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        let conn = Connection::open(path)?;
        let mut db = Self { conn, path: Some(path.to_path_buf()) };
        db.configure()?;
        db.migrate()?;
        Ok(db)
    }

    pub fn open_in_memory() -> Result<Self> {
        let mut db = Self { conn: Connection::open_in_memory()?, path: None };
        db.configure()?;
        db.migrate()?;
        Ok(db)
    }

    fn configure(&self) -> Result<()> {
        self.conn.execute_batch(
            "PRAGMA journal_mode = WAL;
             PRAGMA synchronous = NORMAL;
             PRAGMA foreign_keys = ON;
             PRAGMA busy_timeout = 5000;",
        )?;
        Ok(())
    }

    pub fn schema_version(&self) -> Result<u32> {
        Ok(self.conn.query_row("PRAGMA user_version", [], |r| r.get(0))?)
    }

    fn migrate(&mut self) -> Result<()> {
        let current = self.schema_version()?;
        if current > SCHEMA_VERSION {
            return Err(Error::Invalid(format!(
                "la base a été créée par une version plus récente de l'app (schéma {current}) : mets l'app à jour"
            )));
        }
        if current == SCHEMA_VERSION {
            return Ok(());
        }
        // Base existante : copie de sécurité avant de toucher à sa structure.
        if current > 0 {
            if let Some(path) = &self.path {
                let backup = path.with_extension(format!("avant-v{}-{}.sqlite", SCHEMA_VERSION, now_secs()));
                self.backup_to(&backup)?;
            }
        }
        let tx = self.conn.transaction()?;
        for (i, sql) in MIGRATIONS.iter().enumerate().skip(current as usize) {
            tx.execute_batch(sql)?;
            tx.pragma_update(None, "user_version", (i + 1) as u32)?;
        }
        tx.commit()?;
        Ok(())
    }

    /// Copie complète et cohérente de la base dans un fichier.
    pub fn backup_to(&self, dest: &Path) -> Result<()> {
        if dest.exists() {
            std::fs::remove_file(dest)?;
        }
        let dest = dest.to_string_lossy().to_string();
        self.conn.execute("VACUUM INTO ?1", params![dest])?;
        Ok(())
    }

    /// Remplace tout le contenu par celui d'une sauvegarde, contrôlée et mise à
    /// niveau avant de toucher à quoi que ce soit. Renvoie la copie gardée du
    /// contenu précédent, qui peut être rechargée à son tour.
    pub fn restore_from(&mut self, source: &Path) -> Result<PathBuf> {
        let path = self.path.clone().ok_or_else(|| Error::Invalid("cette base n'a pas de fichier".into()))?;
        let source = source.canonicalize()?;
        if path.canonicalize()? == source {
            return Err(Error::Invalid("ce fichier est la base utilisée en ce moment : choisis une sauvegarde".into()));
        }
        let fresh = Self::from_bytes(&std::fs::read(source)?)?;
        let kept = path.with_extension(format!("avant-rechargement-{}.sqlite", now_secs()));
        self.backup_to(&kept)?;
        // Une seule transaction : en cas d'échec, la base reste comme avant.
        rusqlite::backup::Backup::new(&fresh.conn, &mut self.conn)?.run_to_completion(1000, std::time::Duration::ZERO, None)?;
        Ok(kept)
    }

    /// Contenu complet de la base, au format d'un fichier SQLite.
    pub fn to_bytes(&mut self) -> Result<Vec<u8>> {
        Ok(self.conn.serialize("main")?.to_vec())
    }

    /// Ouvre en mémoire une base reçue en un bloc : celle d'une page web, ou la
    /// sauvegarde d'un ordinateur. Elle est contrôlée, puis mise à niveau.
    pub fn from_bytes(bytes: &[u8]) -> Result<Self> {
        let bad = || Error::Invalid("ce fichier n'est pas une sauvegarde de The Station".into());
        if bytes.len() < 100 || !bytes.starts_with(b"SQLite format 3\0") {
            return Err(bad());
        }
        // Octets 18 et 19 : une base en mémoire ne sait pas lire le mode « WAL »,
        // inscrit dans les fichiers de l'app de bureau. Le contenu est le même.
        let mut bytes = bytes.to_vec();
        bytes[18] = 1;
        bytes[19] = 1;
        let mut conn = Connection::open_in_memory()?;
        conn.deserialize_read_exact("main", &bytes[..], bytes.len(), false).map_err(|_| bad())?;
        let sound: String = conn.query_row("PRAGMA quick_check(1)", [], |r| r.get(0)).map_err(|_| bad())?;
        let ours: u32 = conn
            .query_row("SELECT count(*) FROM sqlite_master WHERE name IN ('meta', 'accounts', 'journal')", [], |r| r.get(0))
            .map_err(|_| bad())?;
        if sound != "ok" || ours != 3 {
            return Err(bad());
        }
        let mut db = Self { conn, path: None };
        db.configure()?;
        db.migrate()?;
        Ok(db)
    }

    /// Nombre de lignes modifiées depuis l'ouverture : dit s'il y a quelque chose à enregistrer.
    pub fn changes(&self) -> u64 {
        self.conn.total_changes()
    }
}
