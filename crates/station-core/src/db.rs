//! Base locale du joueur (SQLite) : comptes, personnages, reliques, vœux,
//! succès, réglages. Elle ne contient que ce que le joueur possède ou fait ;
//! le catalogue du jeu est stocké à part.
//!
//! Principes :
//! - identifiants stables UUID v7 (triables dans le temps) pour la synchro future ;
//! - chaque modification est aussi notée dans `journal` (synchro, annulation) ;
//! - migrations numérotées, avec copie de sauvegarde de la base avant chacune.

use std::path::{Path, PathBuf};

use rusqlite::{params, Connection, OptionalExtension, Transaction};
use serde::{Deserialize, Serialize};

use crate::enka::{Relic, Showcase, Stat, SubStat};
use crate::error::{Error, Result};
use crate::gacha::{sort_pulls, Pull};
use crate::now_secs;

fn new_id() -> String {
    uuid::Uuid::now_v7().to_string()
}

/// Migrations, dans l'ordre. Ne jamais modifier une migration publiée :
/// en ajouter une nouvelle à la fin.
const MIGRATIONS: &[&str] = &[
    // v1 : fondations.
    r#"
    CREATE TABLE meta (
        key   TEXT PRIMARY KEY,
        value TEXT NOT NULL
    ) WITHOUT ROWID;

    CREATE TABLE accounts (
        id                TEXT PRIMARY KEY,
        uid               TEXT NOT NULL UNIQUE,
        server            TEXT NOT NULL,
        nickname          TEXT NOT NULL DEFAULT '',
        level             INTEGER NOT NULL DEFAULT 0,
        world_level       INTEGER NOT NULL DEFAULT 0,
        signature         TEXT NOT NULL DEFAULT '',
        achievement_count INTEGER NOT NULL DEFAULT 0,
        character_count   INTEGER NOT NULL DEFAULT 0,
        showcase_at       INTEGER,
        showcase_next_at  INTEGER,
        created_at        INTEGER NOT NULL,
        updated_at        INTEGER NOT NULL
    );

    CREATE TABLE characters (
        id                 TEXT PRIMARY KEY,
        account_id         TEXT NOT NULL REFERENCES accounts(id) ON DELETE CASCADE,
        character_id       INTEGER NOT NULL,
        level              INTEGER NOT NULL,
        promotion          INTEGER NOT NULL,
        eidolon            INTEGER NOT NULL,
        lc_id              INTEGER,
        lc_level           INTEGER,
        lc_promotion       INTEGER,
        lc_superimposition INTEGER,
        traces             TEXT NOT NULL DEFAULT '[]',
        source             TEXT NOT NULL,
        updated_at         INTEGER NOT NULL,
        UNIQUE (account_id, character_id)
    );

    CREATE TABLE relics (
        id            TEXT PRIMARY KEY,
        account_id    TEXT NOT NULL REFERENCES accounts(id) ON DELETE CASCADE,
        equipped_by   INTEGER,
        piece_id      INTEGER NOT NULL,
        set_id        INTEGER NOT NULL,
        slot          TEXT NOT NULL,
        rarity        INTEGER NOT NULL,
        level         INTEGER NOT NULL,
        main_property TEXT NOT NULL,
        main_value    REAL NOT NULL,
        subs          TEXT NOT NULL,
        source        TEXT NOT NULL,
        updated_at    INTEGER NOT NULL
    );
    CREATE INDEX relics_by_owner ON relics (account_id, equipped_by);

    CREATE TABLE pulls (
        account_id TEXT NOT NULL REFERENCES accounts(id) ON DELETE CASCADE,
        id         TEXT NOT NULL,
        gacha_type INTEGER NOT NULL,
        gacha_id   TEXT NOT NULL,
        item_id    INTEGER NOT NULL,
        name       TEXT NOT NULL,
        item_type  TEXT NOT NULL,
        rank       INTEGER NOT NULL,
        time       TEXT NOT NULL,
        PRIMARY KEY (account_id, id)
    ) WITHOUT ROWID;

    CREATE TABLE achievements (
        account_id     TEXT NOT NULL REFERENCES accounts(id) ON DELETE CASCADE,
        achievement_id INTEGER NOT NULL,
        done_at        INTEGER NOT NULL,
        PRIMARY KEY (account_id, achievement_id)
    ) WITHOUT ROWID;

    CREATE TABLE journal (
        seq       INTEGER PRIMARY KEY AUTOINCREMENT,
        at        INTEGER NOT NULL,
        entity    TEXT NOT NULL,
        entity_id TEXT NOT NULL,
        op        TEXT NOT NULL,
        data      TEXT
    );
    "#,
];

pub const SCHEMA_VERSION: u32 = MIGRATIONS.len() as u32;

pub struct Db {
    conn: Connection,
    path: Option<PathBuf>,
}

// ---------------------------------------------------------------------------
// Types échangés avec l'interface
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Account {
    pub id: String,
    pub uid: String,
    pub server: String,
    pub nickname: String,
    pub level: u32,
    pub world_level: u32,
    pub signature: String,
    pub achievement_count: u32,
    pub character_count: u32,
    pub showcase_at: Option<u64>,
    pub showcase_next_at: Option<u64>,
    pub created_at: u64,
    pub updated_at: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct OwnedLightCone {
    pub id: u32,
    pub level: u32,
    pub promotion: u32,
    pub superimposition: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct OwnedRelic {
    pub id: String,
    pub piece_id: u32,
    pub set_id: u32,
    pub slot: String,
    pub rarity: u8,
    pub level: u32,
    pub main: Stat,
    pub subs: Vec<SubStat>,
    pub source: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct OwnedCharacter {
    pub id: String,
    pub character_id: u32,
    pub level: u32,
    pub promotion: u32,
    pub eidolon: u32,
    pub light_cone: Option<OwnedLightCone>,
    pub traces: Vec<(u32, u32)>,
    pub relics: Vec<OwnedRelic>,
    pub source: String,
    pub updated_at: u64,
}

/// Saisie manuelle d'un personnage.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CharacterInput {
    pub character_id: u32,
    pub level: u32,
    pub eidolon: u32,
    pub light_cone: Option<OwnedLightCone>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct ShowcaseReport {
    pub added: u32,
    pub updated: u32,
    pub relics: u32,
    pub skipped: u32,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct PullImportReport {
    pub added: u32,
    pub already_known: u32,
}

/// Niveau d'ascension minimal correspondant à un niveau (palier 20, 30… 70).
pub fn promotion_for_level(level: u32) -> u32 {
    match level {
        0..=20 => 0,
        21..=30 => 1,
        31..=40 => 2,
        41..=50 => 3,
        51..=60 => 4,
        61..=70 => 5,
        _ => 6,
    }
}

fn journal(tx: &Transaction, entity: &str, entity_id: &str, op: &str, data: Option<String>) -> Result<()> {
    tx.execute(
        "INSERT INTO journal (at, entity, entity_id, op, data) VALUES (?1, ?2, ?3, ?4, ?5)",
        params![now_secs(), entity, entity_id, op, data],
    )?;
    Ok(())
}

fn row_account(r: &rusqlite::Row) -> rusqlite::Result<Account> {
    Ok(Account {
        id: r.get(0)?,
        uid: r.get(1)?,
        server: r.get(2)?,
        nickname: r.get(3)?,
        level: r.get(4)?,
        world_level: r.get(5)?,
        signature: r.get(6)?,
        achievement_count: r.get(7)?,
        character_count: r.get(8)?,
        showcase_at: r.get(9)?,
        showcase_next_at: r.get(10)?,
        created_at: r.get(11)?,
        updated_at: r.get(12)?,
    })
}

const ACCOUNT_COLS: &str = "id, uid, server, nickname, level, world_level, signature, \
     achievement_count, character_count, showcase_at, showcase_next_at, created_at, updated_at";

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

    // -- Réglages ------------------------------------------------------------

    pub fn setting(&self, key: &str) -> Result<Option<String>> {
        Ok(self
            .conn
            .query_row("SELECT value FROM meta WHERE key = ?1", params![key], |r| r.get(0))
            .optional()?)
    }

    pub fn set_setting(&self, key: &str, value: &str) -> Result<()> {
        self.conn.execute(
            "INSERT INTO meta (key, value) VALUES (?1, ?2)
             ON CONFLICT (key) DO UPDATE SET value = excluded.value",
            params![key, value],
        )?;
        Ok(())
    }

    // -- Comptes -------------------------------------------------------------

    pub fn accounts(&self) -> Result<Vec<Account>> {
        let mut st = self
            .conn
            .prepare(&format!("SELECT {ACCOUNT_COLS} FROM accounts ORDER BY created_at"))?;
        let rows = st.query_map([], row_account)?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    pub fn account(&self, id: &str) -> Result<Account> {
        self.conn
            .query_row(
                &format!("SELECT {ACCOUNT_COLS} FROM accounts WHERE id = ?1"),
                params![id],
                row_account,
            )
            .optional()?
            .ok_or_else(|| Error::NotFound("compte".into()))
    }

    pub fn account_by_uid(&self, uid: &str) -> Result<Option<Account>> {
        Ok(self
            .conn
            .query_row(
                &format!("SELECT {ACCOUNT_COLS} FROM accounts WHERE uid = ?1"),
                params![uid],
                row_account,
            )
            .optional()?)
    }

    /// Renvoie le compte de cet UID, en le créant s'il n'existe pas.
    pub fn ensure_account(&mut self, uid: &str) -> Result<Account> {
        crate::enka::validate_uid(uid)?;
        if let Some(a) = self.account_by_uid(uid)? {
            return Ok(a);
        }
        let id = new_id();
        let now = now_secs();
        let tx = self.conn.transaction()?;
        tx.execute(
            "INSERT INTO accounts (id, uid, server, created_at, updated_at) VALUES (?1, ?2, ?3, ?4, ?4)",
            params![id, uid, crate::enka::server_of(uid), now],
        )?;
        journal(&tx, "account", &id, "create", Some(uid.to_string()))?;
        tx.commit()?;
        self.account(&id)
    }

    pub fn rename_account(&mut self, id: &str, nickname: &str) -> Result<()> {
        let tx = self.conn.transaction()?;
        tx.execute(
            "UPDATE accounts SET nickname = ?2, updated_at = ?3 WHERE id = ?1",
            params![id, nickname.trim(), now_secs()],
        )?;
        journal(&tx, "account", id, "rename", Some(nickname.to_string()))?;
        tx.commit()?;
        Ok(())
    }

    pub fn delete_account(&mut self, id: &str) -> Result<()> {
        let tx = self.conn.transaction()?;
        tx.execute("DELETE FROM accounts WHERE id = ?1", params![id])?;
        journal(&tx, "account", id, "delete", None)?;
        tx.commit()?;
        Ok(())
    }

    /// Enregistre une vitrine Enka : profil, personnages affichés et leurs reliques.
    /// Les personnages absents de la vitrine ne sont pas touchés.
    pub fn apply_showcase(&mut self, account_id: &str, sc: &Showcase) -> Result<ShowcaseReport> {
        let now = now_secs();
        let mut report = ShowcaseReport { skipped: sc.skipped, ..Default::default() };
        let tx = self.conn.transaction()?;
        tx.execute(
            "UPDATE accounts SET nickname = ?2, level = ?3, world_level = ?4, signature = ?5,
                 achievement_count = ?6, character_count = ?7, showcase_at = ?8,
                 showcase_next_at = ?9, updated_at = ?8
             WHERE id = ?1",
            params![
                account_id,
                sc.nickname,
                sc.level,
                sc.world_level,
                sc.signature,
                sc.achievement_count,
                sc.character_count,
                now,
                now + sc.ttl,
            ],
        )?;
        for c in &sc.characters {
            let existing: Option<String> = tx
                .query_row(
                    "SELECT id FROM characters WHERE account_id = ?1 AND character_id = ?2",
                    params![account_id, c.id],
                    |r| r.get(0),
                )
                .optional()?;
            let traces = serde_json::to_string(&c.traces)?;
            let lc = c.light_cone.as_ref();
            let row_id = match existing {
                Some(id) => {
                    tx.execute(
                        "UPDATE characters SET level = ?2, promotion = ?3, eidolon = ?4, lc_id = ?5,
                             lc_level = ?6, lc_promotion = ?7, lc_superimposition = ?8, traces = ?9,
                             source = 'enka', updated_at = ?10
                         WHERE id = ?1",
                        params![
                            id,
                            c.level,
                            c.promotion,
                            c.eidolon,
                            lc.map(|l| l.id),
                            lc.map(|l| l.level),
                            lc.map(|l| l.promotion),
                            lc.map(|l| l.superimposition),
                            traces,
                            now
                        ],
                    )?;
                    report.updated += 1;
                    id
                }
                None => {
                    let id = new_id();
                    tx.execute(
                        "INSERT INTO characters (id, account_id, character_id, level, promotion, eidolon,
                             lc_id, lc_level, lc_promotion, lc_superimposition, traces, source, updated_at)
                         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, 'enka', ?12)",
                        params![
                            id,
                            account_id,
                            c.id,
                            c.level,
                            c.promotion,
                            c.eidolon,
                            lc.map(|l| l.id),
                            lc.map(|l| l.level),
                            lc.map(|l| l.promotion),
                            lc.map(|l| l.superimposition),
                            traces,
                            now
                        ],
                    )?;
                    report.added += 1;
                    id
                }
            };
            journal(&tx, "character", &row_id, "showcase", Some(c.id.to_string()))?;

            // Les reliques portées par ce personnage sont remplacées par celles de la vitrine.
            tx.execute(
                "DELETE FROM relics WHERE account_id = ?1 AND equipped_by = ?2",
                params![account_id, c.id],
            )?;
            for r in &c.relics {
                insert_relic(&tx, account_id, Some(c.id), r, "enka", now)?;
                report.relics += 1;
            }
        }
        tx.commit()?;
        Ok(report)
    }

    // -- Personnages ---------------------------------------------------------

    pub fn characters(&self, account_id: &str) -> Result<Vec<OwnedCharacter>> {
        let mut st = self.conn.prepare(
            "SELECT id, character_id, level, promotion, eidolon, lc_id, lc_level, lc_promotion,
                    lc_superimposition, traces, source, updated_at
             FROM characters WHERE account_id = ?1",
        )?;
        let rows = st.query_map(params![account_id], |r| {
            let lc_id: Option<u32> = r.get(5)?;
            let traces: String = r.get(9)?;
            Ok(OwnedCharacter {
                id: r.get(0)?,
                character_id: r.get(1)?,
                level: r.get(2)?,
                promotion: r.get(3)?,
                eidolon: r.get(4)?,
                light_cone: match lc_id {
                    Some(id) => Some(OwnedLightCone {
                        id,
                        level: r.get::<_, Option<u32>>(6)?.unwrap_or(1),
                        promotion: r.get::<_, Option<u32>>(7)?.unwrap_or(0),
                        superimposition: r.get::<_, Option<u32>>(8)?.unwrap_or(1),
                    }),
                    None => None,
                },
                traces: serde_json::from_str(&traces).unwrap_or_default(),
                relics: Vec::new(),
                source: r.get(10)?,
                updated_at: r.get(11)?,
            })
        })?;
        let mut list: Vec<OwnedCharacter> = rows.collect::<rusqlite::Result<_>>()?;

        // Une seule requête pour toutes les reliques équipées, puis répartition.
        let mut st = self.conn.prepare(
            "SELECT id, equipped_by, piece_id, set_id, slot, rarity, level, main_property,
                    main_value, subs, source
             FROM relics WHERE account_id = ?1 AND equipped_by IS NOT NULL",
        )?;
        let relics = st.query_map(params![account_id], |r| {
            let subs: String = r.get(9)?;
            Ok((
                r.get::<_, u32>(1)?,
                OwnedRelic {
                    id: r.get(0)?,
                    piece_id: r.get(2)?,
                    set_id: r.get(3)?,
                    slot: r.get(4)?,
                    rarity: r.get(5)?,
                    level: r.get(6)?,
                    main: Stat { property: r.get(7)?, value: r.get(8)? },
                    subs: serde_json::from_str(&subs).unwrap_or_default(),
                    source: r.get(10)?,
                },
            ))
        })?;
        for row in relics {
            let (owner, relic) = row?;
            if let Some(c) = list.iter_mut().find(|c| c.character_id == owner) {
                c.relics.push(relic);
            }
        }
        for c in &mut list {
            c.relics.sort_by_key(|r| slot_order(&r.slot));
        }
        Ok(list)
    }

    /// Ajoute ou modifie un personnage à la main.
    pub fn save_character(&mut self, account_id: &str, input: &CharacterInput) -> Result<String> {
        if !(1..=80).contains(&input.level) {
            return Err(Error::Invalid("le niveau doit être compris entre 1 et 80".into()));
        }
        if input.eidolon > 6 {
            return Err(Error::Invalid("les eidolons vont de E0 à E6".into()));
        }
        if let Some(lc) = &input.light_cone {
            if !(1..=80).contains(&lc.level) || !(1..=5).contains(&lc.superimposition) {
                return Err(Error::Invalid(
                    "cône de lumière : niveau de 1 à 80, superposition de S1 à S5".into(),
                ));
            }
        }
        let now = now_secs();
        let promotion = promotion_for_level(input.level);
        let lc = input.light_cone.as_ref();
        let lc_promotion = lc.map(|l| promotion_for_level(l.level));
        let tx = self.conn.transaction()?;
        let existing: Option<String> = tx
            .query_row(
                "SELECT id FROM characters WHERE account_id = ?1 AND character_id = ?2",
                params![account_id, input.character_id],
                |r| r.get(0),
            )
            .optional()?;
        let id = match existing {
            Some(id) => {
                tx.execute(
                    "UPDATE characters SET level = ?2, promotion = ?3, eidolon = ?4, lc_id = ?5,
                         lc_level = ?6, lc_promotion = ?7, lc_superimposition = ?8,
                         source = 'manuel', updated_at = ?9
                     WHERE id = ?1",
                    params![
                        id,
                        input.level,
                        promotion,
                        input.eidolon,
                        lc.map(|l| l.id),
                        lc.map(|l| l.level),
                        lc_promotion,
                        lc.map(|l| l.superimposition),
                        now
                    ],
                )?;
                id
            }
            None => {
                let id = new_id();
                tx.execute(
                    "INSERT INTO characters (id, account_id, character_id, level, promotion, eidolon,
                         lc_id, lc_level, lc_promotion, lc_superimposition, source, updated_at)
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, 'manuel', ?11)",
                    params![
                        id,
                        account_id,
                        input.character_id,
                        input.level,
                        promotion,
                        input.eidolon,
                        lc.map(|l| l.id),
                        lc.map(|l| l.level),
                        lc_promotion,
                        lc.map(|l| l.superimposition),
                        now
                    ],
                )?;
                id
            }
        };
        journal(&tx, "character", &id, "save", Some(serde_json::to_string(input)?))?;
        tx.commit()?;
        Ok(id)
    }

    pub fn delete_character(&mut self, account_id: &str, character_id: u32) -> Result<()> {
        let tx = self.conn.transaction()?;
        tx.execute(
            "DELETE FROM relics WHERE account_id = ?1 AND equipped_by = ?2",
            params![account_id, character_id],
        )?;
        tx.execute(
            "DELETE FROM characters WHERE account_id = ?1 AND character_id = ?2",
            params![account_id, character_id],
        )?;
        journal(&tx, "character", &character_id.to_string(), "delete", Some(account_id.to_string()))?;
        tx.commit()?;
        Ok(())
    }

    // -- Vœux ----------------------------------------------------------------

    /// Ajoute des sauts ; ceux déjà connus (même identifiant) sont ignorés,
    /// on peut donc réimporter un fichier plus récent sans doublon.
    pub fn import_pulls(&mut self, account_id: &str, pulls: &[Pull]) -> Result<PullImportReport> {
        let mut report = PullImportReport::default();
        let tx = self.conn.transaction()?;
        {
            let mut st = tx.prepare_cached(
                "INSERT OR IGNORE INTO pulls
                     (account_id, id, gacha_type, gacha_id, item_id, name, item_type, rank, time)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
            )?;
            for p in pulls {
                let n = st.execute(params![
                    account_id, p.id, p.gacha_type, p.gacha_id, p.item_id, p.name, p.item_type, p.rank, p.time
                ])?;
                if n == 1 {
                    report.added += 1;
                } else {
                    report.already_known += 1;
                }
            }
        }
        journal(&tx, "pulls", account_id, "import", Some(report.added.to_string()))?;
        tx.commit()?;
        Ok(report)
    }

    /// Tous les sauts d'un compte, dans l'ordre chronologique.
    pub fn pulls(&self, account_id: &str) -> Result<Vec<Pull>> {
        let mut st = self.conn.prepare(
            "SELECT id, gacha_type, gacha_id, item_id, name, item_type, rank, time
             FROM pulls WHERE account_id = ?1",
        )?;
        let rows = st.query_map(params![account_id], |r| {
            Ok(Pull {
                id: r.get(0)?,
                gacha_type: r.get(1)?,
                gacha_id: r.get(2)?,
                item_id: r.get(3)?,
                name: r.get(4)?,
                item_type: r.get(5)?,
                rank: r.get(6)?,
                time: r.get(7)?,
            })
        })?;
        let mut list: Vec<Pull> = rows.collect::<rusqlite::Result<_>>()?;
        sort_pulls(&mut list);
        Ok(list)
    }

    // -- Succès --------------------------------------------------------------

    /// Succès obtenus : (identifiant, date d'obtention).
    pub fn achievements(&self, account_id: &str) -> Result<Vec<(u32, u64)>> {
        let mut st = self
            .conn
            .prepare("SELECT achievement_id, done_at FROM achievements WHERE account_id = ?1")?;
        let rows = st.query_map(params![account_id], |r| Ok((r.get(0)?, r.get(1)?)))?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    pub fn set_achievements(&mut self, account_id: &str, ids: &[u32], done: bool) -> Result<()> {
        let now = now_secs();
        let tx = self.conn.transaction()?;
        {
            let mut add = tx.prepare_cached(
                "INSERT OR IGNORE INTO achievements (account_id, achievement_id, done_at) VALUES (?1, ?2, ?3)",
            )?;
            let mut del = tx
                .prepare_cached("DELETE FROM achievements WHERE account_id = ?1 AND achievement_id = ?2")?;
            for id in ids {
                if done {
                    add.execute(params![account_id, id, now])?;
                } else {
                    del.execute(params![account_id, id])?;
                }
            }
        }
        journal(
            &tx,
            "achievements",
            account_id,
            if done { "done" } else { "undone" },
            Some(serde_json::to_string(ids)?),
        )?;
        tx.commit()?;
        Ok(())
    }
}

fn slot_order(slot: &str) -> u8 {
    match slot {
        "head" => 0,
        "hands" => 1,
        "body" => 2,
        "feet" => 3,
        "sphere" => 4,
        "rope" => 5,
        _ => 6,
    }
}

fn insert_relic(
    tx: &Transaction,
    account_id: &str,
    equipped_by: Option<u32>,
    r: &Relic,
    source: &str,
    now: u64,
) -> Result<()> {
    tx.execute(
        "INSERT INTO relics (id, account_id, equipped_by, piece_id, set_id, slot, rarity, level,
             main_property, main_value, subs, source, updated_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13)",
        params![
            new_id(),
            account_id,
            equipped_by,
            r.piece_id,
            r.set_id,
            r.slot.as_str(),
            r.rarity,
            r.level,
            r.main.property,
            r.main.value,
            serde_json::to_string(&r.subs)?,
            source,
            now
        ],
    )?;
    Ok(())
}
