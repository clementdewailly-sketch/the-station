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
use crate::hoyolab::{Characters, ReadCharacter, ReadRun, RunDetail};
use crate::now_secs;
use crate::screen::{EndgameResult, Reading, Stats};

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
    // v2 : lecture à l'écran, historique des builds, résultats de fin de jeu.
    r#"
    ALTER TABLE characters ADD COLUMN stats TEXT;
    ALTER TABLE characters ADD COLUMN stats_at INTEGER;

    CREATE TABLE builds (
        id           TEXT PRIMARY KEY,
        account_id   TEXT NOT NULL REFERENCES accounts(id) ON DELETE CASCADE,
        character_id INTEGER NOT NULL,
        started_at   INTEGER NOT NULL,
        updated_at   INTEGER NOT NULL,
        source       TEXT NOT NULL,
        changed      INTEGER NOT NULL,
        data         TEXT NOT NULL
    );
    CREATE INDEX builds_by_character ON builds (account_id, character_id, started_at);

    CREATE TABLE endgame_runs (
        id         TEXT PRIMARY KEY,
        account_id TEXT NOT NULL REFERENCES accounts(id) ON DELETE CASCADE,
        at         INTEGER NOT NULL,
        mode       TEXT NOT NULL,
        source     TEXT NOT NULL,
        checked    INTEGER NOT NULL,
        data       TEXT NOT NULL
    );
    CREATE INDEX endgame_by_date ON endgame_runs (account_id, at);

    CREATE TABLE lineups (
        account_id TEXT NOT NULL REFERENCES accounts(id) ON DELETE CASCADE,
        members    TEXT NOT NULL,
        characters TEXT NOT NULL,
        first_at   INTEGER NOT NULL,
        last_at    INTEGER NOT NULL,
        PRIMARY KEY (account_id, members)
    ) WITHOUT ROWID;
    "#,
    // v3 : Univers parallèle et Guerres des monnaies (parties, compositions, objectifs).
    r#"
    CREATE TABLE mode_entries (
        id         TEXT PRIMARY KEY,
        account_id TEXT NOT NULL REFERENCES accounts(id) ON DELETE CASCADE,
        mode       TEXT NOT NULL,
        kind       TEXT NOT NULL,
        at         INTEGER NOT NULL,
        data       TEXT NOT NULL
    );
    CREATE INDEX mode_entries_by_date ON mode_entries (account_id, mode, at);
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

/// Partie jouée (« run »), composition gardée (« plan ») ou objectif atteint
/// (« goal ») d'un mode à construction de partie. Le détail appartient à l'interface.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ModeEntry {
    #[serde(default)]
    pub id: String,
    /// « universe » ou « currency ».
    pub mode: String,
    pub kind: String,
    #[serde(default)]
    pub at: u64,
    pub data: serde_json::Value,
}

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

/// Relique que personne ne porte, à notre connaissance.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct BagRelic {
    #[serde(flatten)]
    pub relic: OwnedRelic,
    /// Dernière fois qu'elle a été vue.
    pub updated_at: u64,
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
    /// Stats finales vues sur la fiche en jeu (propriété → valeur, les
    /// pourcentages en fraction), et date de cette lecture.
    pub stats: Option<Stats>,
    pub stats_at: Option<u64>,
}

/// Effet de l'ajout d'une relique non portée.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum BagEffect {
    Added,
    /// La même relique était connue à un niveau inférieur.
    Updated,
    /// Déjà connue, dans le sac ou portée par un personnage.
    Known,
}

/// Build d'un personnage à un moment donné : ce qui se compare dans le temps.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct BuildData {
    pub level: u32,
    pub eidolon: u32,
    pub light_cone: Option<OwnedLightCone>,
    /// Triées par identifiant de point.
    pub traces: Vec<(u32, u32)>,
    /// Dans l'ordre des emplacements.
    pub relics: Vec<BuildRelic>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stats: Option<Stats>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct BuildRelic {
    pub piece_id: u32,
    pub set_id: u32,
    pub slot: String,
    pub rarity: u8,
    pub level: u32,
    pub main: Stat,
    pub subs: Vec<SubStat>,
}

/// Étape de l'historique des builds.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct BuildEntry {
    pub id: String,
    pub started_at: u64,
    pub updated_at: u64,
    pub source: String,
    pub data: BuildData,
}

/// Résultat d'un défi de fin de jeu enregistré.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct EndgameRun {
    pub id: String,
    pub at: u64,
    /// « ecran », « manuel » ou « hoyolab ».
    pub source: String,
    /// Relu par le joueur (toujours vrai pour une saisie manuelle).
    pub checked: bool,
    #[serde(flatten)]
    pub result: EndgameResult,
    /// Étoiles obtenues : elles ne sont pas lues à l'écran.
    pub stars: Option<u32>,
    /// Équipes jouées, dans l'ordre des nœuds.
    #[serde(default)]
    pub teams: Vec<Vec<u32>>,
    /// Rotation, niveaux et bonus, quand HoYoLAB les donne.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub detail: Option<RunDetail>,
}

#[derive(Serialize, Deserialize)]
struct RunData {
    #[serde(flatten)]
    result: EndgameResult,
    stars: Option<u32>,
    #[serde(default)]
    teams: Vec<Vec<u32>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    detail: Option<RunDetail>,
}

/// Équipe vue en jeu.
#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct SeenLineup {
    pub id: String,
    /// Dans l'ordre de l'écran.
    pub characters: Vec<u32>,
    pub first_at: u64,
    pub last_at: u64,
}

/// Effet d'une lecture à l'écran.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ReadingEffect {
    /// Personnage ajouté au compte.
    Added,
    Updated,
    /// Rien de nouveau par rapport à ce qui est enregistré.
    Unchanged,
    /// Personnage pas encore connu : il faut d'abord voir l'onglet Détails.
    NeedsSummary,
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

    /// Nombre de succès affiché par le jeu ; ne coche rien.
    pub fn set_achievement_count(&mut self, id: &str, count: u32) -> Result<()> {
        self.conn.execute("UPDATE accounts SET achievement_count = ?2 WHERE id = ?1", params![id, count])?;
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
            keep_first_build(&tx, account_id, c.id)?;
            let before = load_characters(&tx, account_id, Some(c.id))?.pop();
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
            // Celles qui ont disparu rejoignent le sac.
            tx.execute(
                "UPDATE relics SET equipped_by = NULL, updated_at = ?3 WHERE account_id = ?1 AND equipped_by = ?2",
                params![account_id, c.id, now],
            )?;
            for r in &c.relics {
                insert_relic(&tx, account_id, Some(c.id), r, "enka", now)?;
                report.relics += 1;
            }
            if let Some(before) = &before {
                drop_stale_stats(&tx, account_id, before)?;
            }
            record_build(&tx, account_id, c.id, "enka", now)?;
        }
        // Une fois tout le monde habillé : une relique passée d'un personnage à
        // l'autre, ou restée en place, n'est pas dans le sac.
        for r in sc.characters.iter().flat_map(|c| &c.relics) {
            leave_bag(&tx, account_id, r)?;
        }
        tx.commit()?;
        Ok(report)
    }

    // -- HoYoLAB -------------------------------------------------------------

    /// Enregistre les personnages lus sur HoYoLAB. Ceux qui n'y sont pas ne
    /// sont pas touchés, et rien n'est noté pour ceux qui n'ont pas changé.
    pub fn apply_hoyolab(&mut self, account_id: &str, read: &Characters) -> Result<ShowcaseReport> {
        const SOURCE: &str = "hoyolab";
        let now = now_secs();
        let mut report = ShowcaseReport { skipped: read.skipped, ..Default::default() };
        let tx = self.conn.transaction()?;
        let before = load_characters(&tx, account_id, None)?;
        for c in &read.list {
            keep_first_build(&tx, account_id, c.state.id)?;
        }

        // Reliques : chacune est cherchée parmi celles déjà connues, dont les
        // valeurs peuvent être plus précises (vitrine).
        let seen: Vec<u32> = read.list.iter().map(|c| c.state.id).collect();
        let mut known: Vec<(Option<u32>, OwnedRelic)> = before
            .iter()
            .flat_map(|c| c.relics.iter().map(|r| (Some(c.character_id), r.clone())))
            .chain(load_bag(&tx, account_id, None)?.into_iter().map(|b| (None, b.relic)))
            .collect();
        let mut fresh = Vec::new();
        for c in &read.list {
            for r in &c.state.relics {
                // De préférence celle que ce personnage porte déjà.
                let found = known
                    .iter()
                    .enumerate()
                    .filter(|(_, (_, k))| same_relic(k, r))
                    .max_by_key(|(_, (by, _))| *by == Some(c.state.id))
                    .map(|(i, _)| i);
                match found {
                    Some(i) => {
                        let (by, k) = known.swap_remove(i);
                        if by != Some(c.state.id) {
                            tx.execute(
                                "UPDATE relics SET equipped_by = ?2, updated_at = ?3 WHERE id = ?1",
                                params![k.id, c.state.id, now],
                            )?;
                        }
                    }
                    None => fresh.push((c.state.id, r)),
                }
                report.relics += 1;
            }
        }
        for (id, r) in fresh {
            // La même, montée depuis, remplace l'ancienne.
            if let Some(i) = known.iter().position(|(_, k)| grew_into(k, r)) {
                tx.execute("DELETE FROM relics WHERE id = ?1", params![known.swap_remove(i).1.id])?;
            }
            insert_relic(&tx, account_id, Some(id), r, SOURCE, now)?;
        }
        // Ce que ces personnages ne portent plus rejoint le sac, sauf un
        // emplacement que HoYoLAB n'a pas su donner.
        for (by, k) in known {
            let Some(by) = by.filter(|b| seen.contains(b)) else { continue };
            let state = &read.list.iter().find(|c| c.state.id == by).expect("personnage lu").state;
            if state.relics.iter().any(|r| r.slot.as_str() == k.slot) {
                tx.execute(
                    "UPDATE relics SET equipped_by = NULL, updated_at = ?2 WHERE id = ?1",
                    params![k.id, now],
                )?;
            }
        }

        for ReadCharacter { state: c, stats } in &read.list {
            let old = before.iter().find(|o| o.character_id == c.id);
            // L'ascension n'est pas donnée : au palier exact, on garde celle connue.
            let promotion = |level: u32, known: Option<(u32, u32)>| match known {
                Some((l, p)) if l == level => p,
                _ => promotion_for_level(level),
            };
            let level = promotion(c.level, old.map(|o| (o.level, o.promotion)));
            let lc = c.light_cone.as_ref().map(|l| OwnedLightCone {
                id: l.id,
                level: l.level,
                promotion: promotion(
                    l.level,
                    old.and_then(|o| o.light_cone.as_ref()).filter(|k| k.id == l.id).map(|k| (k.level, k.promotion)),
                ),
                superimposition: l.superimposition,
            });
            let mut traces = old.map(|o| o.traces.clone()).unwrap_or_default();
            for (point, lv) in &c.traces {
                match traces.iter_mut().find(|t| t.0 == *point) {
                    Some(t) => t.1 = *lv,
                    None => traces.push((*point, *lv)),
                }
            }
            let row_id = old.map_or_else(new_id, |o| o.id.clone());
            let same = old.is_some_and(|o| {
                (o.level, o.promotion, o.eidolon) == (c.level, level, c.eidolon) && o.light_cone == lc && o.traces == traces
            });
            if !same {
                tx.execute(
                    "INSERT INTO characters (id, account_id, character_id, level, promotion, eidolon,
                         lc_id, lc_level, lc_promotion, lc_superimposition, traces, source, updated_at)
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13)
                     ON CONFLICT (id) DO UPDATE SET level = excluded.level, promotion = excluded.promotion,
                         eidolon = excluded.eidolon, lc_id = excluded.lc_id, lc_level = excluded.lc_level,
                         lc_promotion = excluded.lc_promotion, lc_superimposition = excluded.lc_superimposition,
                         traces = excluded.traces",
                    params![
                        row_id,
                        account_id,
                        c.id,
                        c.level,
                        level,
                        c.eidolon,
                        lc.as_ref().map(|l| l.id),
                        lc.as_ref().map(|l| l.level),
                        lc.as_ref().map(|l| l.promotion),
                        lc.as_ref().map(|l| l.superimposition),
                        serde_json::to_string(&traces)?,
                        SOURCE,
                        now
                    ],
                )?;
            }
            // Aux arrondis près, les stats déjà vues à l'écran restent.
            let close = |known: &Stats| {
                stats.iter().all(|(k, v)| known.get(k).is_some_and(|o| (o - v).abs() < if *v > 20.0 { 1.0 } else { 0.0015 }))
            };
            match old {
                Some(o) if stats.is_empty() => drop_stale_stats(&tx, account_id, o)?,
                Some(o) if o.stats.as_ref().is_some_and(close) => {}
                _ if stats.is_empty() => {}
                _ => save_stats(&tx, &row_id, stats, now)?,
            }
            let after = load_characters(&tx, account_id, Some(c.id))?.pop();
            match (old, after) {
                (None, _) => report.added += 1,
                (Some(o), Some(a)) if build_of(o) != build_of(&a) => report.updated += 1,
                _ => continue,
            }
            tx.execute(
                "UPDATE characters SET source = ?2, updated_at = ?3 WHERE id = ?1",
                params![row_id, SOURCE, now],
            )?;
            journal(&tx, "character", &row_id, SOURCE, Some(c.id.to_string()))?;
            record_build(&tx, account_id, c.id, SOURCE, now)?;
        }
        // Un personnage absent de la lecture a pu prêter une relique.
        for o in before.iter().filter(|o| !seen.contains(&o.character_id)) {
            drop_stale_stats(&tx, account_id, o)?;
            record_build(&tx, account_id, o.character_id, SOURCE, now)?;
        }
        tx.commit()?;
        Ok(report)
    }

    /// Enregistre les résultats lus sur HoYoLAB : un par étage et par rotation,
    /// remplacé s'il s'est amélioré. Renvoie le nombre de résultats nouveaux.
    pub fn apply_hoyolab_runs(&mut self, account_id: &str, read: &[ReadRun]) -> Result<u32> {
        let known = self.endgame_runs(account_id)?;
        let mut count = 0;
        for r in read {
            let mode = r.result.mode.as_str();
            let id = format!("hoyolab:{account_id}:{mode}:{}:{}", r.detail.season, r.detail.maze);
            let run = EndgameRun {
                id: id.clone(),
                at: r.at,
                source: "hoyolab".into(),
                checked: true,
                result: r.result.clone(),
                stars: Some(r.stars),
                teams: r.detail.nodes.iter().map(|n| n.team.iter().map(|f| f.id).collect()).collect(),
                detail: Some(r.detail.clone()),
            };
            // Inchangé, ou corrigé depuis par le joueur : on n'y touche pas.
            if known.iter().any(|k| k.id == id && k.detail == run.detail) {
                continue;
            }
            // Le même défi, déjà lu à l'écran quand il s'est terminé.
            let same = known.iter().find(|k| {
                k.source == "ecran"
                    && k.at.abs_diff(r.at) < 1800
                    && k.result.mode == r.result.mode
                    && (k.result.stage.is_none() || k.result.stage == r.result.stage)
                    && (k.result.cycles, k.result.score) == (r.result.cycles, r.result.score)
            });
            if let Some(k) = same {
                self.delete_endgame_run(account_id, &k.id)?;
            }
            self.write_run(account_id, &run)?;
            count += 1;
        }
        Ok(count)
    }

    // -- Personnages ---------------------------------------------------------

    pub fn characters(&self, account_id: &str) -> Result<Vec<OwnedCharacter>> {
        load_characters(&self.conn, account_id, None)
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
        keep_first_build(&tx, account_id, input.character_id)?;
        let before = load_characters(&tx, account_id, Some(input.character_id))?.pop();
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
        if let Some(before) = &before {
            drop_stale_stats(&tx, account_id, before)?;
        }
        record_build(&tx, account_id, input.character_id, "manuel", now)?;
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
        tx.execute(
            "DELETE FROM builds WHERE account_id = ?1 AND character_id = ?2",
            params![account_id, character_id],
        )?;
        journal(&tx, "character", &character_id.to_string(), "delete", Some(account_id.to_string()))?;
        tx.commit()?;
        Ok(())
    }

    // -- Lecture à l'écran ---------------------------------------------------

    /// Enregistre une lecture confirmée. Seul ce qui a été vu est modifié.
    pub fn apply_reading(&mut self, account_id: &str, character_id: u32, reading: &Reading) -> Result<ReadingEffect> {
        let now = now_secs();
        let tx = self.conn.transaction()?;
        let current = load_characters(&tx, account_id, Some(character_id))?.pop();
        let Some(current) = current else {
            // Un personnage n'est ajouté que si son niveau est connu.
            let Reading::Summary { level, promotion, stats } = reading else {
                return Ok(ReadingEffect::NeedsSummary);
            };
            let id = new_id();
            tx.execute(
                "INSERT INTO characters (id, account_id, character_id, level, promotion, eidolon, source,
                     updated_at, stats, stats_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, 0, 'ecran', ?6, ?7, ?6)",
                params![id, account_id, character_id, level, promotion, now, serde_json::to_string(stats)?],
            )?;
            journal(&tx, "character", &id, "screen", Some(serde_json::to_string(reading)?))?;
            record_build(&tx, account_id, character_id, "ecran", now)?;
            tx.commit()?;
            return Ok(ReadingEffect::Added);
        };

        keep_first_build(&tx, account_id, character_id)?;
        let id = &current.id;
        let changed = match reading {
            Reading::Summary { level, promotion, stats } => {
                // Les stats du résumé remplacent les précédentes ; celles qui ne
                // viennent que de la fenêtre détaillée ne valent plus si l'une
                // des autres a bougé.
                let known = current.stats.clone().unwrap_or_default();
                let same = stats.iter().all(|(k, v)| known.get(k) == Some(v));
                if !same {
                    save_stats(&tx, id, stats, now)?;
                }
                let raised = (current.level, current.promotion) != (*level, *promotion);
                if raised {
                    tx.execute(
                        "UPDATE characters SET level = ?2, promotion = ?3 WHERE id = ?1",
                        params![id, level, promotion],
                    )?;
                }
                raised || !same
            }
            Reading::Stats { stats } => {
                let mut merged = current.stats.clone().unwrap_or_default();
                merged.extend(stats.iter().map(|(k, v)| (k.clone(), *v)));
                let new = current.stats.as_ref() != Some(&merged);
                if new {
                    save_stats(&tx, id, &merged, now)?;
                }
                new
            }
            Reading::LightCone { light_cone } => {
                let new = light_cone.as_ref().map(|l| OwnedLightCone {
                    id: l.id,
                    level: l.level,
                    promotion: l.promotion,
                    superimposition: l.superimposition,
                });
                let lc = new.as_ref();
                tx.execute(
                    "UPDATE characters SET lc_id = ?2, lc_level = ?3, lc_promotion = ?4,
                         lc_superimposition = ?5
                     WHERE id = ?1",
                    params![
                        id,
                        lc.map(|l| l.id),
                        lc.map(|l| l.level),
                        lc.map(|l| l.promotion),
                        lc.map(|l| l.superimposition)
                    ],
                )?;
                current.light_cone != new
            }
            Reading::Eidolon { eidolon } => {
                tx.execute("UPDATE characters SET eidolon = ?2 WHERE id = ?1", params![id, eidolon])?;
                current.eidolon != *eidolon
            }
            Reading::Traces { traces } => {
                // La vitrine donne aussi les petites traces : on les garde.
                let mut merged = current.traces.clone();
                for (point, level) in traces {
                    match merged.iter_mut().find(|t| t.0 == *point) {
                        Some(t) => t.1 = *level,
                        None => merged.push((*point, *level)),
                    }
                }
                tx.execute(
                    "UPDATE characters SET traces = ?2 WHERE id = ?1",
                    params![id, serde_json::to_string(&merged)?],
                )?;
                current.traces != merged
            }
            Reading::Relic { relic } => equip_relic(&tx, account_id, &current, relic, now)?,
        };
        if !changed {
            return Ok(ReadingEffect::Unchanged);
        }
        tx.execute(
            "UPDATE characters SET source = 'ecran', updated_at = ?2 WHERE id = ?1",
            params![id, now],
        )?;
        journal(&tx, "character", id, "screen", Some(serde_json::to_string(reading)?))?;
        if !matches!(reading, Reading::Summary { .. } | Reading::Stats { .. }) {
            drop_stale_stats(&tx, account_id, &current)?;
        }
        record_build(&tx, account_id, character_id, "ecran", now)?;
        tx.commit()?;
        Ok(ReadingEffect::Updated)
    }

    /// Historique des builds d'un personnage, du plus récent au plus ancien.
    pub fn builds(&self, account_id: &str, character_id: u32) -> Result<Vec<BuildEntry>> {
        let mut st = self.conn.prepare(
            "SELECT id, started_at, updated_at, source, data FROM builds
             WHERE account_id = ?1 AND character_id = ?2 ORDER BY started_at DESC, id DESC",
        )?;
        let rows = st.query_map(params![account_id, character_id], |r| {
            Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get::<_, String>(4)?))
        })?;
        rows.map(|row| {
            let (id, started_at, updated_at, source, data) = row?;
            Ok(BuildEntry { id, started_at, updated_at, source, data: serde_json::from_str(&data)? })
        })
        .collect()
    }

    pub fn delete_build(&mut self, account_id: &str, id: &str) -> Result<()> {
        self.conn.execute("DELETE FROM builds WHERE account_id = ?1 AND id = ?2", params![account_id, id])?;
        Ok(())
    }

    // -- Reliques non portées ------------------------------------------------

    /// Reliques connues que personne ne porte, de la plus récente à la plus ancienne.
    pub fn bag(&self, account_id: &str) -> Result<Vec<BagRelic>> {
        load_bag(&self.conn, account_id, None)
    }

    /// Ajoute une relique que personne ne porte. Une relique déjà connue n'est
    /// pas ajoutée deux fois ; si elle a été montée depuis, elle est mise à jour.
    /// `source` : « ecran » ou « manuel ».
    pub fn save_bag_relic(&mut self, account_id: &str, relic: &Relic, source: &str) -> Result<BagEffect> {
        let now = now_secs();
        let tx = self.conn.transaction()?;
        let worn = load_characters(&tx, account_id, None)?;
        if worn.iter().flat_map(|c| &c.relics).any(|r| same_relic(r, relic)) {
            return Ok(BagEffect::Known);
        }
        let bag = load_bag(&tx, account_id, Some(relic.piece_id))?;
        if let Some(b) = bag.iter().find(|b| same_relic(&b.relic, relic)) {
            tx.execute("UPDATE relics SET updated_at = ?2 WHERE id = ?1", params![b.relic.id, now])?;
            tx.commit()?;
            return Ok(BagEffect::Known);
        }
        let older = bag.iter().find(|b| grew_into(&b.relic, relic));
        if let Some(b) = older {
            tx.execute("DELETE FROM relics WHERE id = ?1", params![b.relic.id])?;
        }
        insert_relic(&tx, account_id, None, relic, source, now)?;
        journal(&tx, "relic", account_id, "bag", Some(serde_json::to_string(relic)?))?;
        tx.commit()?;
        Ok(if older.is_some() { BagEffect::Updated } else { BagEffect::Added })
    }

    /// Oublie des reliques non portées (recyclées en jeu, ou mal lues).
    pub fn delete_bag_relics(&mut self, account_id: &str, ids: &[String]) -> Result<()> {
        let tx = self.conn.transaction()?;
        for id in ids {
            tx.execute(
                "DELETE FROM relics WHERE account_id = ?1 AND id = ?2 AND equipped_by IS NULL",
                params![account_id, id],
            )?;
        }
        journal(&tx, "relic", account_id, "forget", Some(serde_json::to_string(ids)?))?;
        tx.commit()?;
        Ok(())
    }

    /// Le joueur a équipé ces reliques en jeu. Comme en jeu, une relique prise à
    /// un autre personnage est échangée contre celle qu'elle remplace.
    pub fn wear_relics(&mut self, account_id: &str, character_id: u32, ids: &[String]) -> Result<()> {
        let now = now_secs();
        let tx = self.conn.transaction()?;
        let mut touched = vec![character_id];
        for id in ids {
            let (slot, from): (String, Option<u32>) = tx
                .query_row(
                    "SELECT slot, equipped_by FROM relics WHERE account_id = ?1 AND id = ?2",
                    params![account_id, id],
                    |r| Ok((r.get(0)?, r.get(1)?)),
                )
                .optional()?
                .ok_or_else(|| Error::Invalid("cette relique n'est plus dans l'app : relance le calcul".into()))?;
            if from == Some(character_id) {
                continue;
            }
            touched.extend(from);
            for c in from.into_iter().chain([character_id]) {
                keep_first_build(&tx, account_id, c)?;
            }
            tx.execute(
                "UPDATE relics SET equipped_by = ?4, updated_at = ?5
                 WHERE account_id = ?1 AND equipped_by = ?2 AND slot = ?3",
                params![account_id, character_id, slot, from, now],
            )?;
            tx.execute(
                "UPDATE relics SET equipped_by = ?2, updated_at = ?3 WHERE id = ?1",
                params![id, character_id, now],
            )?;
        }
        touched.sort_unstable();
        touched.dedup();
        for c in touched {
            // Les stats lues à l'écran ne correspondent plus.
            tx.execute(
                "UPDATE characters SET stats = NULL, stats_at = NULL WHERE account_id = ?1 AND character_id = ?2",
                params![account_id, c],
            )?;
            record_build(&tx, account_id, c, "manuel", now)?;
        }
        journal(&tx, "relic", account_id, "wear", Some(serde_json::to_string(&(character_id, ids))?))?;
        tx.commit()?;
        Ok(())
    }

    // -- Équipes -------------------------------------------------------------

    /// Tranche entre les personnages de même nom : celui que le compte possède
    /// et qui a été vu le plus récemment, sinon le premier.
    pub fn resolve_lineup(&self, account_id: &str, team: &[Vec<u32>]) -> Result<Vec<u32>> {
        let mut st = self
            .conn
            .prepare("SELECT updated_at FROM characters WHERE account_id = ?1 AND character_id = ?2")?;
        let mut out = Vec::with_capacity(team.len());
        for candidates in team {
            let mut chosen: Option<(u32, Option<u64>)> = None;
            for id in candidates {
                let seen: Option<u64> = st.query_row(params![account_id, id], |r| r.get(0)).optional()?;
                if chosen.is_none_or(|(_, best)| seen > best) {
                    chosen = Some((*id, seen));
                }
            }
            out.extend(chosen.map(|c| c.0));
        }
        Ok(out)
    }

    /// Note une équipe vue en jeu. Renvoie vrai si elle est nouvelle.
    pub fn record_lineup(&mut self, account_id: &str, team: &[u32]) -> Result<bool> {
        let now = now_secs();
        let mut members = team.to_vec();
        members.sort_unstable();
        let members = serde_json::to_string(&members)?;
        let updated = self.conn.execute(
            "UPDATE lineups SET last_at = ?3, characters = ?4 WHERE account_id = ?1 AND members = ?2",
            params![account_id, members, now, serde_json::to_string(team)?],
        )?;
        if updated > 0 {
            return Ok(false);
        }
        self.conn.execute(
            "INSERT INTO lineups (account_id, members, characters, first_at, last_at) VALUES (?1, ?2, ?3, ?4, ?4)",
            params![account_id, members, serde_json::to_string(team)?, now],
        )?;
        Ok(true)
    }

    /// Équipes vues en jeu, de la plus récente à la plus ancienne.
    pub fn lineups(&self, account_id: &str) -> Result<Vec<SeenLineup>> {
        let mut st = self.conn.prepare(
            "SELECT members, characters, first_at, last_at FROM lineups WHERE account_id = ?1
             ORDER BY last_at DESC, members",
        )?;
        let rows = st.query_map(params![account_id], |r| {
            Ok((r.get(0)?, r.get::<_, String>(1)?, r.get(2)?, r.get(3)?))
        })?;
        rows.map(|row| {
            let (id, characters, first_at, last_at) = row?;
            Ok(SeenLineup { id, characters: serde_json::from_str(&characters)?, first_at, last_at })
        })
        .collect()
    }

    pub fn delete_lineup(&mut self, account_id: &str, id: &str) -> Result<()> {
        self.conn.execute("DELETE FROM lineups WHERE account_id = ?1 AND members = ?2", params![account_id, id])?;
        Ok(())
    }

    // -- Fin de jeu ----------------------------------------------------------

    pub fn endgame_runs(&self, account_id: &str) -> Result<Vec<EndgameRun>> {
        let mut st = self.conn.prepare(
            "SELECT id, at, source, checked, data FROM endgame_runs WHERE account_id = ?1
             ORDER BY at DESC, id DESC",
        )?;
        let rows = st.query_map(params![account_id], |r| {
            Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get::<_, String>(4)?))
        })?;
        rows.map(|row| {
            let (id, at, source, checked, data) = row?;
            let RunData { result, stars, teams, detail } = serde_json::from_str(&data)?;
            Ok(EndgameRun { id, at, source, checked, result, stars, teams, detail })
        })
        .collect()
    }

    /// Ajoute un résultat lu à l'écran. Renvoie `None` s'il vient d'être
    /// enregistré (même écran affiché deux fois).
    pub fn add_endgame_run(
        &mut self,
        account_id: &str,
        result: &EndgameResult,
        teams: Vec<Vec<u32>>,
    ) -> Result<Option<String>> {
        let now = now_secs();
        let recent = self.endgame_runs(account_id)?;
        if recent.iter().any(|r| now.saturating_sub(r.at) < 120 && r.result == *result) {
            return Ok(None);
        }
        let run = EndgameRun {
            id: new_id(),
            at: now,
            source: "ecran".into(),
            checked: false,
            result: result.clone(),
            stars: None,
            teams,
            detail: None,
        };
        self.write_run(account_id, &run)?;
        Ok(Some(run.id))
    }

    /// Ajoute (identifiant vide) ou corrige un résultat à la main.
    pub fn save_endgame_run(&mut self, account_id: &str, run: &EndgameRun) -> Result<String> {
        if run.stars.is_some_and(|s| s > 9) || run.result.stage.is_some_and(|s| s > 99) || run.result.nodes.len() > 6 {
            return Err(Error::Invalid("résultat de fin de jeu : étoiles, étage ou nœuds hors limites".into()));
        }
        let mut run = run.clone();
        run.checked = true;
        if run.id.is_empty() {
            run.id = new_id();
            run.source = "manuel".into();
        }
        if run.at == 0 {
            run.at = now_secs();
        }
        self.write_run(account_id, &run)?;
        Ok(run.id)
    }

    fn write_run(&mut self, account_id: &str, run: &EndgameRun) -> Result<()> {
        let data = serde_json::to_string(&RunData {
            result: run.result.clone(),
            stars: run.stars,
            teams: run.teams.clone(),
            detail: run.detail.clone(),
        })?;
        let tx = self.conn.transaction()?;
        tx.execute(
            "INSERT INTO endgame_runs (id, account_id, at, mode, source, checked, data)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)
             ON CONFLICT (id) DO UPDATE SET at = excluded.at, mode = excluded.mode,
                 checked = excluded.checked, data = excluded.data
             WHERE account_id = excluded.account_id",
            params![run.id, account_id, run.at, run.result.mode.as_str(), run.source, run.checked, data],
        )?;
        journal(&tx, "endgame", &run.id, "save", Some(data))?;
        tx.commit()?;
        Ok(())
    }

    pub fn delete_endgame_run(&mut self, account_id: &str, id: &str) -> Result<()> {
        let tx = self.conn.transaction()?;
        tx.execute("DELETE FROM endgame_runs WHERE account_id = ?1 AND id = ?2", params![account_id, id])?;
        journal(&tx, "endgame", id, "delete", None)?;
        tx.commit()?;
        Ok(())
    }

    // -- Univers parallèle et Guerres des monnaies ---------------------------

    /// Ce que le joueur a noté pour un mode, du plus récent au plus ancien.
    pub fn mode_entries(&self, account_id: &str, mode: &str) -> Result<Vec<ModeEntry>> {
        let mut st = self.conn.prepare(
            "SELECT id, mode, kind, at, data FROM mode_entries WHERE account_id = ?1 AND mode = ?2
             ORDER BY at DESC, id DESC",
        )?;
        let rows = st.query_map(params![account_id, mode], |r| {
            Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get::<_, String>(4)?))
        })?;
        rows.map(|row| {
            let (id, mode, kind, at, data) = row?;
            Ok(ModeEntry { id, mode, kind, at, data: serde_json::from_str(&data)? })
        })
        .collect()
    }

    /// Ajoute (identifiant vide) ou remplace une entrée.
    pub fn save_mode_entry(&mut self, account_id: &str, entry: &ModeEntry) -> Result<String> {
        if !["universe", "currency"].contains(&entry.mode.as_str()) || !["run", "plan", "goal"].contains(&entry.kind.as_str()) {
            return Err(Error::Invalid("mode ou type d'entrée inconnu".into()));
        }
        let data = serde_json::to_string(&entry.data)?;
        if !entry.data.is_object() || data.len() > 20_000 {
            return Err(Error::Invalid("entrée illisible ou trop longue".into()));
        }
        let id = if entry.id.is_empty() { new_id() } else { entry.id.clone() };
        let at = if entry.at == 0 { now_secs() } else { entry.at };
        let tx = self.conn.transaction()?;
        tx.execute(
            "INSERT INTO mode_entries (id, account_id, mode, kind, at, data) VALUES (?1, ?2, ?3, ?4, ?5, ?6)
             ON CONFLICT (id) DO UPDATE SET at = excluded.at, data = excluded.data
             WHERE account_id = excluded.account_id",
            params![id, account_id, entry.mode, entry.kind, at, data],
        )?;
        journal(&tx, "mode", &id, "save", Some(data))?;
        tx.commit()?;
        Ok(id)
    }

    pub fn delete_mode_entry(&mut self, account_id: &str, id: &str) -> Result<()> {
        let tx = self.conn.transaction()?;
        tx.execute("DELETE FROM mode_entries WHERE account_id = ?1 AND id = ?2", params![account_id, id])?;
        journal(&tx, "mode", id, "delete", None)?;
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

/// Personnages d'un compte (ou un seul), avec leurs reliques.
fn load_characters(conn: &Connection, account_id: &str, only: Option<u32>) -> Result<Vec<OwnedCharacter>> {
    let mut st = conn.prepare(
        "SELECT id, character_id, level, promotion, eidolon, lc_id, lc_level, lc_promotion,
                lc_superimposition, traces, source, updated_at, stats, stats_at
         FROM characters WHERE account_id = ?1 AND (?2 IS NULL OR character_id = ?2)",
    )?;
    let rows = st.query_map(params![account_id, only], |r| {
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
            stats: r.get::<_, Option<String>>(12)?.and_then(|s| serde_json::from_str(&s).ok()),
            stats_at: r.get(13)?,
        })
    })?;
    let mut list: Vec<OwnedCharacter> = rows.collect::<rusqlite::Result<_>>()?;

    // Une seule requête pour toutes les reliques équipées, puis répartition.
    let mut st = conn.prepare(
        "SELECT id, equipped_by, piece_id, set_id, slot, rarity, level, main_property,
                main_value, subs, source
         FROM relics WHERE account_id = ?1 AND equipped_by IS NOT NULL
             AND (?2 IS NULL OR equipped_by = ?2)",
    )?;
    let relics = st.query_map(params![account_id, only], |r| {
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

fn save_stats(tx: &Transaction, id: &str, stats: &Stats, now: u64) -> Result<()> {
    tx.execute(
        "UPDATE characters SET stats = ?2, stats_at = ?3 WHERE id = ?1",
        params![id, serde_json::to_string(stats)?, now],
    )?;
    Ok(())
}

/// Même relique, aux décimales que le jeu n'affiche pas près : la vitrine
/// donne les paliers exacts, l'écran des valeurs tronquées.
fn same_relic(owned: &OwnedRelic, seen: &Relic) -> bool {
    let near = |property: &str, a: f64, b: f64| {
        let unit = if matches!(property, "HPDelta" | "AttackDelta" | "DefenceDelta" | "SpeedDelta") { 1.0 } else { 0.001 };
        (a - b).abs() < unit
    };
    owned.piece_id == seen.piece_id
        && owned.level == seen.level
        && owned.main.property == seen.main.property
        && owned.subs.len() == seen.subs.len()
        && seen.subs.iter().all(|s| {
            owned.subs.iter().any(|o| o.property == s.property && near(&s.property, o.value, s.value))
        })
}

/// Vrai si `seen` est la relique `owned`, montée depuis : une amélioration
/// ajoute une sous-stat ou en augmente une, sans jamais rien retirer.
fn grew_into(owned: &OwnedRelic, seen: &Relic) -> bool {
    owned.piece_id == seen.piece_id
        && owned.level < seen.level
        && owned.main.property == seen.main.property
        && owned.subs.len() <= seen.subs.len()
        && owned.subs.iter().all(|o| {
            let unit = if o.property.ends_with("Delta") { 1.0 } else { 0.001 };
            seen.subs.iter().any(|s| s.property == o.property && s.value > o.value - unit)
        })
        // Autant d'améliorations tombées que de paliers franchis, pas plus.
        && seen.subs.iter().map(|s| s.rolls).sum::<u32>()
            <= owned.subs.iter().map(|s| s.rolls).sum::<u32>() + (seen.level - owned.level).div_ceil(3) + 1
}

fn load_bag(conn: &Connection, account_id: &str, piece: Option<u32>) -> Result<Vec<BagRelic>> {
    let mut st = conn.prepare(
        "SELECT id, piece_id, set_id, slot, rarity, level, main_property, main_value, subs, source, updated_at
         FROM relics WHERE account_id = ?1 AND equipped_by IS NULL AND (?2 IS NULL OR piece_id = ?2)
         ORDER BY updated_at DESC, id DESC",
    )?;
    let rows = st.query_map(params![account_id, piece], |r| {
        let subs: String = r.get(8)?;
        Ok(BagRelic {
            relic: OwnedRelic {
                id: r.get(0)?,
                piece_id: r.get(1)?,
                set_id: r.get(2)?,
                slot: r.get(3)?,
                rarity: r.get(4)?,
                level: r.get(5)?,
                main: Stat { property: r.get(6)?, value: r.get(7)? },
                subs: serde_json::from_str(&subs).unwrap_or_default(),
                source: r.get(9)?,
            },
            updated_at: r.get(10)?,
        })
    })?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

/// Une relique qu'on vient de voir portée n'est plus dans le sac.
fn leave_bag(tx: &Transaction, account_id: &str, relic: &Relic) -> Result<()> {
    for b in load_bag(tx, account_id, Some(relic.piece_id))? {
        if same_relic(&b.relic, relic) || grew_into(&b.relic, relic) {
            tx.execute("DELETE FROM relics WHERE id = ?1", params![b.relic.id])?;
        }
    }
    Ok(())
}

/// Équipe une relique vue à l'écran ; faux si elle y était déjà.
fn equip_relic(tx: &Transaction, account_id: &str, c: &OwnedCharacter, relic: &Relic, now: u64) -> Result<bool> {
    let slot = relic.slot.as_str();
    if c.relics.iter().any(|r| r.slot == slot && same_relic(r, relic)) {
        return Ok(false);
    }
    // Celle qu'elle remplace rejoint le sac, sauf si c'est la même, montée depuis.
    for old in c.relics.iter().filter(|r| r.slot == slot) {
        if grew_into(old, relic) {
            tx.execute("DELETE FROM relics WHERE id = ?1", params![old.id])?;
        } else {
            tx.execute("UPDATE relics SET equipped_by = NULL, updated_at = ?2 WHERE id = ?1", params![old.id, now])?;
        }
    }
    leave_bag(tx, account_id, relic)?;
    // La même relique ne peut pas être portée par deux personnages : si elle
    // vient d'un autre, elle le quitte (avec ses valeurs exactes).
    for other in load_characters(tx, account_id, None)? {
        if other.character_id == c.character_id {
            continue;
        }
        if let Some(r) = other.relics.iter().find(|r| r.slot == slot && same_relic(r, relic)) {
            keep_first_build(tx, account_id, other.character_id)?;
            tx.execute(
                "UPDATE characters SET stats = NULL, stats_at = NULL WHERE id = ?1",
                params![other.id],
            )?;
            tx.execute(
                "UPDATE relics SET equipped_by = ?2, updated_at = ?3 WHERE id = ?1",
                params![r.id, c.character_id, now],
            )?;
            record_build(tx, account_id, other.character_id, "ecran", now)?;
            return Ok(true);
        }
    }
    insert_relic(tx, account_id, Some(c.character_id), relic, "ecran", now)?;
    Ok(true)
}

// ---------------------------------------------------------------------------
// Historique des builds
// ---------------------------------------------------------------------------

/// Durée d'une séance : les changements rapprochés forment une seule étape.
const BUILD_SESSION: u64 = 30 * 60;

fn build_of(c: &OwnedCharacter) -> BuildData {
    let mut traces = c.traces.clone();
    traces.sort_unstable();
    BuildData {
        level: c.level,
        eidolon: c.eidolon,
        light_cone: c.light_cone.clone(),
        traces,
        relics: c
            .relics
            .iter()
            .map(|r| BuildRelic {
                piece_id: r.piece_id,
                set_id: r.set_id,
                slot: r.slot.clone(),
                rarity: r.rarity,
                level: r.level,
                main: r.main.clone(),
                subs: r.subs.clone(),
            })
            .collect(),
        stats: c.stats.clone(),
    }
}

/// Vrai si `new` ne fait que compléter `old` : rien de connu n'a changé.
fn completes(old: &BuildData, new: &BuildData) -> bool {
    old.level == new.level
        // E0 est aussi la valeur par défaut d'un personnage ajouté à l'écran.
        && (old.eidolon == new.eidolon || old.eidolon == 0)
        && (old.light_cone.is_none() || old.light_cone == new.light_cone)
        && old.traces.iter().all(|t| new.traces.contains(t))
        && old.relics.iter().all(|r| new.relics.contains(r))
        && old.stats.iter().flatten().all(|(k, v)| new.stats.as_ref().is_some_and(|s| s.get(k) == Some(v)))
}

struct LastBuild {
    id: String,
    updated_at: u64,
    source: String,
    changed: bool,
    data: BuildData,
}

fn last_build(tx: &Transaction, account_id: &str, character_id: u32) -> Result<Option<LastBuild>> {
    let row = tx
        .query_row(
            "SELECT id, updated_at, source, changed, data FROM builds
             WHERE account_id = ?1 AND character_id = ?2 ORDER BY started_at DESC, id DESC LIMIT 1",
            params![account_id, character_id],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get::<_, String>(4)?)),
        )
        .optional()?;
    row.map(|(id, updated_at, source, changed, data)| {
        Ok(LastBuild { id, updated_at, source, changed, data: serde_json::from_str(&data)? })
    })
    .transpose()
}

fn insert_build(
    tx: &Transaction,
    account_id: &str,
    character_id: u32,
    source: &str,
    at: u64,
    changed: bool,
    data: &BuildData,
) -> Result<()> {
    tx.execute(
        "INSERT INTO builds (id, account_id, character_id, started_at, updated_at, source, changed, data)
         VALUES (?1, ?2, ?3, ?4, ?4, ?5, ?6, ?7)",
        params![new_id(), account_id, character_id, at, source, changed, serde_json::to_string(data)?],
    )?;
    Ok(())
}

/// Avant une première modification, garde l'état existant comme point de départ.
fn keep_first_build(tx: &Transaction, account_id: &str, character_id: u32) -> Result<()> {
    if last_build(tx, account_id, character_id)?.is_none() {
        if let Some(c) = load_characters(tx, account_id, Some(character_id))?.pop() {
            insert_build(tx, account_id, character_id, &c.source, c.updated_at, false, &build_of(&c))?;
        }
    }
    Ok(())
}

/// Oublie les stats finales si le build a changé depuis qu'elles ont été vues.
/// Découvrir une relique déjà portée ne compte pas comme un changement.
fn drop_stale_stats(tx: &Transaction, account_id: &str, before: &OwnedCharacter) -> Result<()> {
    if before.stats.is_none() {
        return Ok(());
    }
    if let Some(after) = load_characters(tx, account_id, Some(before.character_id))?.pop() {
        if !completes(&build_of(before), &build_of(&after)) {
            tx.execute(
                "UPDATE characters SET stats = NULL, stats_at = NULL WHERE id = ?1",
                params![before.id],
            )?;
        }
    }
    Ok(())
}

/// Note l'état actuel dans l'historique. Une séance de réglages (six reliques
/// changées à la suite) compte pour une étape, pas pour six.
fn record_build(tx: &Transaction, account_id: &str, character_id: u32, source: &str, now: u64) -> Result<()> {
    let Some(c) = load_characters(tx, account_id, Some(character_id))?.pop() else { return Ok(()) };
    let data = build_of(&c);
    let Some(last) = last_build(tx, account_id, character_id)? else {
        return insert_build(tx, account_id, character_id, source, now, false, &data);
    };
    if last.data == data {
        return Ok(());
    }
    let recent = now.saturating_sub(last.updated_at) < BUILD_SESSION && last.source == source;
    if recent && (last.changed || completes(&last.data, &data)) {
        tx.execute(
            "UPDATE builds SET updated_at = ?2, data = ?3 WHERE id = ?1",
            params![last.id, now, serde_json::to_string(&data)?],
        )?;
        return Ok(());
    }
    insert_build(tx, account_id, character_id, source, now, true, &data)
}
