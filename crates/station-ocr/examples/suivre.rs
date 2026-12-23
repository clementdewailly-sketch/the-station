//! Essai en ligne de commande : rejoue une suite de captures PNG, comme si
//! elles venaient de la fenêtre du jeu (une toutes les 0,7 s).
//! cargo run --release -p station-ocr --example suivre -- dossier/*.png

#[path = "png_util.rs"]
mod png_util;

use std::path::Path;
use std::sync::Arc;
use std::time::Instant;

use station_core::catalogue::Catalogue;
use station_ocr::{Ocr, Watcher};

fn main() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let data = root.join("../../src-tauri/catalogue");
    let cat = Arc::new(Catalogue::from_json(&std::fs::read(data.join("fr.json")).unwrap()).unwrap());
    let extra = serde_json::from_slice(&std::fs::read(data.join("noms-en.json")).unwrap()).unwrap();
    let ocr = Ocr::load(&root.join("modeles"), 2).expect("modèles");
    let mut watcher = Watcher::new(ocr, cat, &extra);
    for (i, path) in std::env::args().skip(1).enumerate() {
        let img = png_util::load(Path::new(&path));
        let t = Instant::now();
        let events = watcher.step(&img, i as f64 * 0.7).expect("lecture");
        println!("{} {:4} ms {:?}", path.rsplit('/').next().unwrap(), t.elapsed().as_millis(), watcher.page());
        for e in events {
            println!("      → {}", format!("{e:?}").replace("character_id", "perso"));
        }
    }
    println!("\n{}", watcher.diagnostic());
}
