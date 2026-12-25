//! Structure de la base, version par version.

/// Migrations, dans l'ordre. Ne jamais modifier une migration publiée :
/// en ajouter une nouvelle à la fin.
pub(super) const MIGRATIONS: &[&str] = &[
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
    // v4 : équipes enregistrées, composées dans l'app ou relevées dans le jeu.
    r#"
    CREATE TABLE teams (
        id         TEXT PRIMARY KEY,
        account_id TEXT NOT NULL REFERENCES accounts(id) ON DELETE CASCADE,
        name       TEXT NOT NULL,
        game_slot  INTEGER,
        game_name  TEXT NOT NULL,
        characters TEXT NOT NULL,
        note       TEXT NOT NULL,
        favorite   INTEGER NOT NULL,
        source     TEXT NOT NULL,
        created_at INTEGER NOT NULL,
        updated_at INTEGER NOT NULL,
        UNIQUE (account_id, game_slot)
    );
    "#,
    // v5 : Ex-eidolon débloqué et Novaflare actif (vide : inconnu).
    r#"
    ALTER TABLE characters ADD COLUMN ex_eidolon INTEGER;
    ALTER TABLE characters ADD COLUMN novaflare INTEGER;
    "#,
];

pub const SCHEMA_VERSION: u32 = MIGRATIONS.len() as u32;
