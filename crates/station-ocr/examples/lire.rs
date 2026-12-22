//! Essai en ligne de commande : lit le texte d'une image PNG.
//! cargo run --release -p station-ocr --example lire -- image.png [x y l h] [échelle]

#[path = "png_util.rs"]
mod png_util;

use std::path::Path;
use std::time::Instant;

use station_ocr::{Ocr, Rect};

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let img = png_util::load(Path::new(&args[0]));
    let n: Vec<f32> = args[1..].iter().filter_map(|a| a.parse().ok()).collect();
    let zone = if n.len() >= 4 {
        Rect::new(n[0], n[1], n[2], n[3])
    } else {
        Rect::new(0.0, 0.0, img.width as f32, img.height as f32)
    };
    let scale = if n.len() % 4 == 1 { n[n.len() - 1] } else { 1.0 };
    let t = Instant::now();
    let ocr = Ocr::load(&Path::new(env!("CARGO_MANIFEST_DIR")).join("modeles"), 2).expect("modèles");
    eprintln!("chargement : {:?}", t.elapsed());
    for _ in 0..2 {
        let t = Instant::now();
        let boxes = ocr.detect(&img, zone, scale).expect("détection");
        eprintln!("détection : {:?} ({} lignes)", t.elapsed(), boxes.len());
    }
    let t = Instant::now();
    for l in ocr.read(&img, zone, scale).expect("lecture") {
        println!("{:.2} [{:.0} {:.0} {:.0} {:.0}] {}", l.confidence, l.rect.x, l.rect.y, l.rect.w, l.rect.h, l.text);
    }
    eprintln!("total : {:?}", t.elapsed());
}
