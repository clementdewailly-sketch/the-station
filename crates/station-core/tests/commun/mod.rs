//! Données partagées par les essais de combat.
#![allow(dead_code)]

use station_core::catalogue::Catalogue;
use station_core::combat::lang::{parse, Library};
use station_core::combat::rotations::Rotations;
use station_core::combat::setup::Data;
use station_core::complement::Complement;
use station_core::sheets::Sheets;

pub struct Fixtures {
    pub cat: Catalogue,
    pub sheets: Sheets,
    pub lib: Library,
    pub rot: Rotations,
}

/// Les mêmes données, figées avec les combats témoins : un boss vérifié en vidéo
/// y reste, même quand le jeu l'a remplacé.
pub fn frozen() -> Fixtures {
    let read = |f: &str| std::fs::read(format!("{}/tests/temoins/donnees/{f}", env!("CARGO_MANIFEST_DIR"))).unwrap();
    Fixtures { rot: Rotations::with_scripts(&read("rotations.json"), &read("comportements.json")).unwrap(), ..fixtures() }
}

pub fn fixtures() -> Fixtures {
    // Avec les nouveautés que la source habituelle n'a pas encore, comme l'app.
    let news = Complement::from_json(include_bytes!("../../../../src-tauri/catalogue/complement.json")).unwrap();
    let mut pack = serde_json::from_slice(include_bytes!("../../../../src-tauri/catalogue/fr.json")).unwrap();
    news.fill_pack(&mut pack);
    let mut sheets = serde_json::from_slice(include_bytes!("../../../../src-tauri/catalogue/fiches.json")).unwrap();
    news.fill_sheets(&mut sheets);
    Fixtures {
        cat: Catalogue::new(pack),
        sheets: Sheets::new(sheets),
        lib: parse(include_str!("../../../../src-tauri/catalogue/combat.txt")).unwrap_or_else(|e| panic!("{e}")),
        rot: Rotations::with_scripts(
            include_bytes!("../../../../src-tauri/catalogue/rotations.json"),
            include_bytes!("../../../../src-tauri/catalogue/comportements.json"),
        )
        .unwrap(),
    }
}

impl Fixtures {
    pub fn data(&self) -> Data<'_> {
        Data {
            catalogue: &self.cat,
            sheets: &self.sheets,
            library: &self.lib,
            skills: &self.rot.skills,
            elation: &self.rot.elation,
        }
    }
}
