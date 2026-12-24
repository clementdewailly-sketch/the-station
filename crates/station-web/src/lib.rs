//! Le cœur de l'app dans une page web. Les commandes sont celles de
//! station-core::commands, comme sur PC, appelées par leur nom avec des
//! arguments en JSON.
//!
//! La base SQLite vit en mémoire ; la page l'enregistre dans le navigateur
//! après chaque changement (voir ui/src/lib/web). Ce qui touche à l'écran, aux
//! fichiers ou au réseau n'existe pas ici : la page s'en charge, ou le dit.

use std::sync::{Arc, Mutex, MutexGuard};

use serde_json::json;
use station_core::catalogue::Catalogue;
use station_core::commands::{self, Fights, Game};
use station_core::complement::Complement;
use station_core::db::Db;
use station_core::kits::Kits;
use station_core::sheets::Sheets;
use station_core::suivi::Suivi;

type Res<T> = Result<T, String>;

fn text(e: impl std::fmt::Display) -> String {
    e.to_string()
}

/// Données du jeu, dans l'état où la page les a reçues.
pub struct Packs<'a> {
    pub catalogue: &'a [u8],
    pub kits: &'a [u8],
    pub sheets: &'a [u8],
    pub rotations: &'a [u8],
    /// Comportement des ennemis.
    pub scripts: &'a [u8],
    pub library: &'a str,
    /// Nouveautés du jeu que le catalogue n'a pas encore.
    pub complement: &'a [u8],
    /// Bannières et succès.
    pub suivi: &'a [u8],
}

pub struct Core {
    db: Mutex<Db>,
    game: Game,
}

impl Core {
    /// `base` vide : première visite.
    pub fn new(base: &[u8], packs: Packs) -> Res<Self> {
        let extra = Complement::from_json(packs.complement).map_err(text)?;
        let mut catalogue = Catalogue::from_json(packs.catalogue).map_err(text)?.pack;
        let mut sheets = Sheets::from_json(packs.sheets).map_err(text)?.pack;
        extra.fill_pack(&mut catalogue);
        extra.fill_sheets(&mut sheets);
        let db = if base.is_empty() { Db::open_in_memory() } else { Db::from_bytes(base) };
        Ok(Self {
            db: Mutex::new(db.map_err(text)?),
            game: Game {
                catalogue: Arc::new(Catalogue::new(catalogue)),
                kits: Arc::new(Kits::from_json(packs.kits).map_err(text)?),
                sheets: Arc::new(Sheets::new(sheets)),
                fights: Arc::new(Fights::load(packs.rotations, packs.scripts, packs.library).map_err(text)?),
                suivi: Arc::new(Suivi::from_json(packs.suivi).map_err(text)?),
            },
        })
    }

    fn db(&self) -> MutexGuard<'_, Db> {
        self.db.lock().unwrap_or_else(|p| p.into_inner())
    }

    /// Remplace la base. En cas de refus, l'ancienne reste en place.
    pub fn restore(&mut self, base: &[u8]) -> Res<()> {
        self.db = Mutex::new(Db::from_bytes(base).map_err(text)?);
        Ok(())
    }

    /// Remplace la base par un envoi reçu du PC. Refusé : rien ne change.
    pub fn receive(&mut self, text_sent: &str) -> Res<()> {
        let fresh = self.db().from_transfer(text_sent).map_err(text)?;
        self.db = Mutex::new(fresh);
        Ok(())
    }

    pub fn export(&mut self) -> Res<Vec<u8>> {
        self.db().to_bytes().map_err(text)
    }

    pub fn changes(&self) -> u64 {
        self.db().changes()
    }

    /// Fichier d'historique de vœux (SRGF ou UIGF).
    pub fn import_warps(&mut self, bytes: &[u8]) -> Res<String> {
        let done = commands::import_warps(&self.db, &self.game, bytes).map_err(text)?;
        serde_json::to_string(&done).map_err(text)
    }

    pub fn call(&mut self, command: &str, args: &str) -> Res<String> {
        match command {
            "app_info" => Ok(json!({
                "version": env!("CARGO_PKG_VERSION"),
                "data_dir": "",
                "schema_version": self.db().schema_version().map_err(text)?,
                "catalogue": self.game.catalogue.info(),
                "catalogue_from_disk": false,
            })
            .to_string()),
            "catalogue_pack" => serde_json::to_string(&self.game.catalogue.pack).map_err(text),
            "sheets_pack" => serde_json::to_string(&self.game.sheets.pack).map_err(text),
            _ => commands::call(&self.db, &self.game, command, serde_json::from_str(args).map_err(text)?, &|_| {})
                .map_err(text)?
                .ok_or_else(|| "Cette fonction n'est disponible que dans l'app pour Windows.".into()),
        }
    }
}

#[cfg(target_family = "wasm")]
mod page {
    use sqlite_wasm_rs as _;
    use wasm_bindgen::prelude::*;

    /// Ce que voit la page.
    #[wasm_bindgen]
    pub struct Station(super::Core);

    fn js(e: String) -> JsValue {
        JsValue::from_str(&e)
    }

    #[wasm_bindgen]
    impl Station {
        #[allow(clippy::too_many_arguments)]
        #[wasm_bindgen(constructor)]
        pub fn new(base: &[u8], catalogue: &[u8], kits: &[u8], sheets: &[u8], rotations: &[u8], scripts: &[u8], library: &str, complement: &[u8], suivi: &[u8]) -> Result<Station, JsValue> {
            console_error_panic_hook::set_once();
            super::Core::new(base, super::Packs { catalogue, kits, sheets, rotations, scripts, library, complement, suivi }).map(Station).map_err(js)
        }
        pub fn call(&mut self, command: &str, args: &str) -> Result<String, JsValue> {
            self.0.call(command, args).map_err(js)
        }
        pub fn import_warps(&mut self, bytes: &[u8]) -> Result<String, JsValue> {
            self.0.import_warps(bytes).map_err(js)
        }
        pub fn restore(&mut self, base: &[u8]) -> Result<(), JsValue> {
            self.0.restore(base).map_err(js)
        }
        pub fn receive(&mut self, sent: &str) -> Result<(), JsValue> {
            self.0.receive(sent).map_err(js)
        }
        pub fn export(&mut self) -> Result<Vec<u8>, JsValue> {
            self.0.export().map_err(js)
        }
        pub fn changes(&self) -> f64 {
            self.0.changes() as f64
        }
    }
}
