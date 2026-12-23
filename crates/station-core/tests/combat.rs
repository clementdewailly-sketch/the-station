//! Simulation de combat : lecture des kits, formules et cohérence d'ensemble.

use station_core::catalogue::Catalogue;
use station_core::combat::engine::Sim;
use station_core::combat::lang::{parse, Kind, Library};
use station_core::combat::rotations::Rotations;
use station_core::combat::setup::{fighter, Build, ConeRef, Data, RelicRef, Style};
use station_core::sheets::Sheets;

struct Fixtures {
    cat: Catalogue,
    sheets: Sheets,
    lib: Library,
    rot: Rotations,
}

fn fixtures() -> Fixtures {
    Fixtures {
        cat: Catalogue::from_json(include_bytes!("../../../src-tauri/catalogue/fr.json")).unwrap(),
        sheets: Sheets::from_json(include_bytes!("../../../src-tauri/catalogue/fiches.json")).unwrap(),
        lib: parse(include_str!("../../../src-tauri/catalogue/combat.txt")).unwrap_or_else(|e| panic!("{e}")),
        rot: Rotations::from_json(include_bytes!("../../../src-tauri/catalogue/rotations.json")).unwrap(),
    }
}

impl Fixtures {
    fn data(&self) -> Data<'_> {
        Data {
            catalogue: &self.cat,
            sheets: &self.sheets,
            library: &self.lib,
            skills: &self.rot.skills,
            elation: &self.rot.elation,
        }
    }
}

#[test]
fn lit_la_bibliotheque() {
    let f = fixtures();
    assert!(f.lib.scripts.keys().any(|k| k.0 == Kind::Character));
}
