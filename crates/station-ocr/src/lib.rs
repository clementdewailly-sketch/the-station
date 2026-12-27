//! Lecture de texte à l'image, entièrement sur l'ordinateur : aucune image
//! n'est envoyée où que ce soit.
//!
//! Modèles PP-OCRv6 « small » (PaddleOCR, licence Apache 2.0) exécutés par
//! rten, un moteur écrit en Rust. Deux étapes : trouver les lignes de texte,
//! puis lire chacune. Le texte de l'interface du jeu est toujours horizontal,
//! ce qui permet de se passer des boîtes inclinées.

pub mod faces;
mod image;
pub mod portraits;
pub mod tour;
mod watcher;

use std::path::Path;

use rten::{Model, ModelOptions, RunOptions, ThreadPool};
use rten_tensor::prelude::*;
use rten_tensor::NdTensor;

pub use image::{Image, Rect};
pub use watcher::{Event, Page, Watcher};

#[derive(Debug)]
pub struct OcrError(pub String);

impl std::fmt::Display for OcrError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "lecture de texte : {}", self.0)
    }
}

impl std::error::Error for OcrError {}

type Result<T> = std::result::Result<T, OcrError>;

fn err(e: impl std::fmt::Display) -> OcrError {
    OcrError(e.to_string())
}

/// Ligne de texte lue, en coordonnées de l'image d'origine.
#[derive(Clone, Debug, PartialEq)]
pub struct TextLine {
    pub text: String,
    pub rect: Rect,
    /// Confiance moyenne sur les caractères, de 0 à 1.
    pub confidence: f32,
}

/// Caractères admis : limiter le choix évite l'essentiel des erreurs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Charset {
    /// Alphabet latin accentué, chiffres et ponctuation.
    Latin,
    /// Valeurs de stats : chiffres, `%`, `.`, `,`, `+`, `/`.
    Digits,
}

const LINE_HEIGHT: usize = 48;
const MIN_LINE_WIDTH: usize = 320;
const MAX_LINE_WIDTH: usize = 2048;
/// Seuil sur la carte de texte, puis score moyen minimal d'une ligne.
const MAP_THRESHOLD: f32 = 0.3;
const BOX_THRESHOLD: f32 = 0.5;
/// La carte ne couvre que le cœur des lettres : la boîte est élargie d'autant.
const UNCLIP: f32 = 1.6;

pub struct Ocr {
    detection: Model,
    reading: Model,
    /// Classes admises par jeu de caractères : (classe, caractère).
    latin: Vec<(usize, char)>,
    digits: Vec<(usize, char)>,
    classes: usize,
    threads: std::sync::Arc<ThreadPool>,
}

fn is_latin(c: char) -> bool {
    matches!(c, ' '..='~' | '\u{a0}'..='\u{17f}' | '’' | '‘' | '“' | '”' | '…' | '•' | '–' | '—' | '↑' | '★' | '☆')
}

impl Ocr {
    /// Charge les modèles depuis un dossier. `threads` limite le nombre de
    /// cœurs utilisés, pour ne pas gêner le jeu.
    pub fn load(dir: &Path, threads: usize) -> Result<Self> {
        let model = |name: &str| {
            let path = dir.join(name);
            ModelOptions::with_all_ops()
                .prepack_weights(true)
                .load_file(&path)
                .map_err(|e| OcrError(format!("{} : {e}", path.display())))
        };
        let alphabet = std::fs::read_to_string(dir.join("alphabet.txt")).map_err(err)?;
        // Classe 0 : « rien ». Dernière classe : l'espace, absente du fichier.
        let mut latin: Vec<(usize, char)> = Vec::new();
        let mut classes = 1;
        for line in alphabet.split('\n') {
            // Git peut convertir les fins de ligne sous Windows.
            let mut chars = line.trim_end_matches('\r').chars();
            if let (Some(c), None) = (chars.next(), chars.next()) {
                if is_latin(c) {
                    latin.push((classes, c));
                }
            }
            classes += 1;
        }
        latin.push((classes, ' '));
        classes += 1;
        let digits = latin.iter().copied().filter(|(_, c)| "0123456789%.,+/".contains(*c)).collect();
        Ok(Self {
            detection: model("detection.onnx")?,
            reading: model("lecture.onnx")?,
            latin,
            digits,
            classes,
            threads: std::sync::Arc::new(ThreadPool::with_num_threads(threads.max(1))),
        })
    }

    fn run(&self, model: &Model, input: NdTensor<f32, 4>) -> Result<rten::Value> {
        let opts = RunOptions::default().with_thread_pool(Some(self.threads.clone()));
        model.run_one(input.view().into(), Some(opts)).map_err(err)
    }

    /// Change le nombre de cœurs employés.
    pub fn set_threads(&mut self, threads: usize) {
        self.threads = std::sync::Arc::new(ThreadPool::with_num_threads(threads.max(1)));
    }

    /// Trouve les lignes de texte d'une zone. `scale` agrandit (ou réduit)
    /// la zone avant l'analyse : un texte d'environ 25 pixels de haut convient.
    pub fn detect(&self, img: &Image, zone: Rect, scale: f32) -> Result<Vec<Rect>> {
        let side = |v: f32| (((v * scale) / 32.0).round() as usize).max(1) * 32;
        let (w, h) = (side(zone.w), side(zone.h));
        let crop = img.crop_resized(zone, w, h);
        let out: NdTensor<f32, 4> =
            self.run(&self.detection, to_tensor(&crop, w))?.try_into().map_err(err)?;
        let map = out.to_vec();
        let (sx, sy) = (zone.w / w as f32, zone.h / h as f32);
        let mut boxes: Vec<Rect> = components(&map, w, h)
            .into_iter()
            .map(|b| Rect::new(zone.x + b.x * sx, zone.y + b.y * sy, b.w * sx, b.h * sy))
            .collect();
        boxes.sort_by(|a, b| a.y.total_cmp(&b.y).then(a.x.total_cmp(&b.x)));
        Ok(boxes)
    }

    /// Lit une seule ligne de texte, déjà délimitée.
    pub fn read_line(&self, img: &Image, r: Rect, charset: Charset) -> Result<TextLine> {
        let width = ((r.w / r.h * LINE_HEIGHT as f32).ceil() as usize).clamp(8, MAX_LINE_WIDTH);
        let crop = img.crop_resized(r, width, LINE_HEIGHT);
        // Largeurs arrondies : le moteur réutilise mieux sa mémoire.
        let padded = width.max(MIN_LINE_WIDTH).div_ceil(32) * 32;
        let out: NdTensor<f32, 3> =
            self.run(&self.reading, to_tensor(&crop, padded))?.try_into().map_err(err)?;
        if out.size(2) != self.classes {
            return Err(OcrError("alphabet et modèle de lecture ne correspondent pas".into()));
        }
        let allowed = match charset {
            Charset::Latin => &self.latin,
            Charset::Digits => &self.digits,
        };
        let (text, confidence) = decode(&out.to_vec(), self.classes, allowed);
        Ok(TextLine { text, rect: r, confidence })
    }

    /// Trouve puis lit toutes les lignes d'une zone, de haut en bas.
    pub fn read(&self, img: &Image, zone: Rect, scale: f32) -> Result<Vec<TextLine>> {
        let mut lines = Vec::new();
        for r in self.detect(img, zone, scale)? {
            let line = self.read_line(img, r, Charset::Latin)?;
            if !line.text.is_empty() {
                lines.push(line);
            }
        }
        Ok(lines)
    }
}

/// Image → tenseur 1×3×H×L, canaux BVR, valeurs de -1 à 1, complété à droite par 0.
fn to_tensor(img: &Image, width: usize) -> NdTensor<f32, 4> {
    let (w, h) = (img.width, img.height);
    let mut data = vec![0f32; 3 * h * width];
    for (c, plane) in data.chunks_exact_mut(h * width).enumerate() {
        for (row, src) in plane.chunks_exact_mut(width).zip(img.rgb.chunks_exact(w * 3)) {
            for (o, px) in row.iter_mut().zip(src.chunks_exact(3)) {
                *o = px[2 - c] as f32 / 127.5 - 1.0;
            }
        }
    }
    NdTensor::from_data([1, 3, h, width], data)
}

/// Décodage CTC : meilleur caractère admis à chaque pas, répétitions fusionnées.
fn decode(probs: &[f32], classes: usize, allowed: &[(usize, char)]) -> (String, f32) {
    let mut text = String::new();
    let (mut previous, mut sum, mut n) = (0usize, 0f32, 0u32);
    for step in probs.chunks_exact(classes) {
        let (mut best, mut best_char, mut p) = (0usize, '\0', step[0]);
        for &(class, c) in allowed {
            if step[class] > p {
                (best, best_char, p) = (class, c, step[class]);
            }
        }
        if best != 0 && best != previous {
            text.push(best_char);
            sum += p;
            n += 1;
        }
        previous = best;
    }
    (text.trim().to_string(), if n == 0 { 0.0 } else { sum / n as f32 })
}

/// Zones connexes de la carte de texte, converties en boîtes élargies.
fn components(map: &[f32], w: usize, h: usize) -> Vec<Rect> {
    let mut seen = vec![false; w * h];
    let mut stack = Vec::new();
    let mut out = Vec::new();
    for start in 0..w * h {
        if seen[start] || map[start] <= MAP_THRESHOLD {
            continue;
        }
        seen[start] = true;
        stack.push(start);
        let (mut x0, mut x1, mut y0, mut y1) = (w, 0, h, 0);
        let (mut sum, mut n) = (0f32, 0usize);
        while let Some(i) = stack.pop() {
            let (x, y) = (i % w, i / w);
            (x0, x1, y0, y1) = (x0.min(x), x1.max(x), y0.min(y), y1.max(y));
            sum += map[i];
            n += 1;
            let mut visit = |j: usize| {
                if !seen[j] && map[j] > MAP_THRESHOLD {
                    seen[j] = true;
                    stack.push(j);
                }
            };
            if x > 0 {
                visit(i - 1);
            }
            if x + 1 < w {
                visit(i + 1);
            }
            if y > 0 {
                visit(i - w);
            }
            if y + 1 < h {
                visit(i + w);
            }
        }
        let (bw, bh) = ((x1 - x0 + 1) as f32, (y1 - y0 + 1) as f32);
        if bw < 3.0 || bh < 3.0 || sum / (n as f32) < BOX_THRESHOLD {
            continue;
        }
        let grow = bw * bh * UNCLIP / (2.0 * (bw + bh));
        let (left, top) = ((x0 as f32 - grow).max(0.0), (y0 as f32 - grow).max(0.0));
        let right = (x1 as f32 + 1.0 + grow).min(w as f32);
        let bottom = (y1 as f32 + 1.0 + grow).min(h as f32);
        out.push(Rect::new(left, top, right - left, bottom - top));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decode_merges_repeats_and_ignores_forbidden_classes() {
        // Classes : 0 rien, 1 « a », 2 interdit, 3 « b ».
        let steps = [
            [0.1, 0.8, 0.1, 0.0],
            [0.1, 0.8, 0.1, 0.0],
            [0.9, 0.0, 0.1, 0.0],
            [0.1, 0.5, 0.6, 0.0],
            [0.0, 0.1, 0.0, 0.9],
        ]
        .concat();
        let (text, confidence) = decode(&steps, 4, &[(1, 'a'), (3, 'b')]);
        assert_eq!(text, "aab");
        assert!(confidence > 0.7);
    }

    #[test]
    fn components_split_separate_blobs() {
        let (w, h) = (40, 20);
        let mut map = vec![0f32; w * h];
        for y in 5..12 {
            for x in (3..15).chain(22..36) {
                map[y * w + x] = 0.9;
            }
        }
        assert_eq!(components(&map, w, h).len(), 2);
    }
}
