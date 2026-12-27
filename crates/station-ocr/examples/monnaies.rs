//! Essai des Guerres des monnaies : suit des captures de la phase de préparation,
//! comme si elles venaient de la fenêtre du jeu. PSEUDO : nom du Pionnier.
//! cargo run --release -p station-ocr --example monnaies -- dossier-d-icones image.png…
//! Les icônes sont nommées par personnage (1407.png).

#[path = "png_util.rs"]
mod png_util;

use std::path::Path;
use std::sync::Arc;
use std::time::Instant;

use station_core::catalogue::Catalogue;
use station_core::screen::currency::Roster;
use station_ocr::faces::Faces;
use station_ocr::{Ocr, Watcher};

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let bytes = std::fs::read(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../src-tauri/catalogue/modes.json")).expect("modes.json");
    let pack: serde_json::Value = serde_json::from_slice(&bytes).expect("paquet");
    let mut faces = Faces::default();
    for u in pack["currency"]["units"].as_array().expect("personnages") {
        let Some(c) = u["character"].as_u64() else { continue };
        for c in if c >= 8000 { vec![c, c + 1] } else { vec![c] } {
            let path = Path::new(&args[0]).join(format!("{c}.png"));
            if path.exists() {
                let (w, h, rgba) = png_util::load_rgba(&path);
                faces.add(u["id"].as_u64().unwrap() as u32, u["cost"].as_u64().unwrap() as u32, w, h, &rgba);
            } else {
                eprintln!("pas d'icône : {c}");
            }
        }
    }
    let data = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../src-tauri/catalogue");
    let cat = Arc::new(Catalogue::from_json(&std::fs::read(data.join("fr.json")).unwrap()).unwrap());
    let extra = serde_json::from_slice(&std::fs::read(data.join("noms-en.json")).unwrap()).unwrap();
    let mut roster = Roster::new(&bytes, &cat, &extra).expect("personnages");
    roster.player(&std::env::var("PSEUDO").into_iter().collect::<Vec<_>>());
    let ocr = Ocr::load(&Path::new(env!("CARGO_MANIFEST_DIR")).join("modeles"), 2).expect("modèles");
    let mut watcher = Watcher::new(ocr, cat, &extra);
    watcher.follow_currency(Some((roster, faces)));
    let mut now = 0.0;
    for file in &args[1..] {
        let img = png_util::load(Path::new(file));
        println!("{file}");
        for _ in 0..6 {
            let t = Instant::now();
            watcher.step(&img, now).expect("lecture");
            println!("  {:4} ms", t.elapsed().as_millis());
            now += 0.45;
        }
        println!("{}", serde_json::to_string(&watcher.currency()).unwrap());
    }
}
