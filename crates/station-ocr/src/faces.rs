//! Portraits des Guerres des monnaies : où sont les personnages posés, combien
//! d'étoiles ils portent, et qui ils sont.
//!
//! Sous chaque portrait court un trait de la couleur du prix : il donne la place
//! et le prix. Le visage est ensuite comparé aux icônes des personnages de ce
//! prix, à plusieurs tailles et positions.

use station_core::screen::currency::Row;
use station_core::screen::{Anchor, Viewport, Zone};

use crate::{Image, Rect};

/// Terrain et banc, dans l'interface de référence.
const FIELD: Zone = Zone { x: 380.0, y: 330.0, w: 1240.0, h: 650.0, anchor: Anchor::Center };
/// Couleur du trait par prix, mesurée sur de vraies captures ; l'or (5) est
/// celui de la légende de la boutique.
const COLOURS: [(u32, [i32; 3]); 5] =
    [(1, [128, 131, 148]), (2, [44, 130, 120]), (3, [89, 112, 226]), (4, [143, 109, 249]), (5, [240, 196, 92])];
/// Fond du portrait par prix.
const BEHIND: [[u32; 3]; 5] = [[62, 62, 64], [16, 62, 58], [38, 52, 130], [58, 24, 104], [96, 66, 34]];
/// Un reflet passe parfois sur le trait : il peut être plus clair, pas plus sombre.
const DARKER: i32 = 18;
const LIGHTER: i32 = 40;
const WIDTHS: std::ops::RangeInclusive<usize> = 78..=125;
const BENCH_Y: f32 = 900.0;
const BACK_Y: f32 = 600.0;

/// Côté d'un portrait réduit pour la comparaison.
const TILE: usize = 40;
/// Tailles du visage de l'icône essayées dans ce portrait.
const SIZES: [usize; 6] = [17, 20, 23, 25, 28, 31];
/// Ressemblance minimale, et avance minimale sur le suivant.
const SURE: f32 = 0.60;
const AHEAD: f32 = 0.04;

/// Portrait trouvé, avant d'être reconnu.
#[derive(Debug, Clone)]
pub struct Tile {
    pub row: Row,
    pub cost: u32,
    pub stars: u32,
    /// Position du trait, pour l'essai.
    pub x: f32,
    pub y: f32,
    pub(crate) face: Image,
}

impl Tile {
    /// Même portrait, à un petit écart de couleur moyen près.
    pub fn looks_like(&self, other: &Tile, gap: u32) -> bool {
        self.cost == other.cost
            && self.face.rgb.iter().zip(&other.face.rgb).map(|(a, b)| a.abs_diff(*b) as u32).sum::<u32>() < gap * self.face.rgb.len() as u32
    }
}

/// Personnages posés et en réserve, de haut en bas puis de gauche à droite.
pub fn tiles(img: &Image, view: &Viewport) -> Vec<Tile> {
    let (x, y, w, h) = view.to_pixels(FIELD);
    let field = img.crop_resized(Rect::new(x, y, w, h), FIELD.w as usize, FIELD.h as usize);
    let mut found: Vec<(u32, usize, usize, usize)> = Vec::new();
    // Le trait fait cinq pixels de haut : une ligne sur deux suffit.
    for y in (0..field.height).step_by(2) {
        for (cost, colour) in COLOURS {
            for (from, to) in runs(&field, y, colour) {
                match found.iter_mut().find(|f| f.0 == cost && f.1.abs_diff(from) < 12 && y - f.3 <= 4) {
                    Some(f) => f.3 = y,
                    None => found.push((cost, from, to, y)),
                }
            }
        }
    }
    let mut tiles: Vec<Tile> = found
        .into_iter()
        .filter(|(_, from, to, y)| {
            // Sous le trait, le bord du cadre est presque noir.
            let below = (y + 3..(y + 9).min(field.height)).any(|y| {
                (0..5).all(|i| field.pixel(from + (to - from) * (i + 1) / 6, y).iter().all(|v| *v < 60))
            });
            below && *y > to - from
        })
        .map(|(cost, from, to, bottom)| {
            let side = to - from;
            let at = bottom as f32 + FIELD.y;
            let row = if at > BENCH_Y { Row::Bench } else if at > BACK_Y { Row::Back } else { Row::Front };
            let top = bottom.saturating_sub(side + 3);
            let area = Rect::new(from as f32, top as f32, side as f32, side as f32 - 4.0);
            Tile {
                row,
                cost,
                stars: stars(&field, from, side, bottom),
                x: from as f32 + FIELD.x,
                y: at,
                face: field.crop_resized(area, TILE, TILE),
            }
        })
        .collect();
    tiles.sort_by(|a, b| (a.row as u8, a.x as i32).cmp(&(b.row as u8, b.x as i32)));
    tiles
}

/// Suites de points de cette couleur, à un petit trou près.
fn runs(field: &Image, y: usize, colour: [i32; 3]) -> Vec<(usize, usize)> {
    let row = &field.rgb[y * field.width * 3..(y + 1) * field.width * 3];
    let mut out = Vec::new();
    let mut run: Option<(usize, usize)> = None;
    for (x, p) in row.chunks_exact(3).enumerate() {
        if p.iter().zip(colour).all(|(v, c)| (c - DARKER..=c + LIGHTER).contains(&(*v as i32))) {
            run = Some((run.map_or(x, |r| r.0), x + 1));
        } else if run.is_some_and(|r| x - r.1 >= 4) {
            out.extend(run.take());
        }
    }
    out.extend(run);
    out.retain(|(a, b)| WIDTHS.contains(&(b - a)));
    out
}

/// Étoiles alignées et centrées au bas du portrait, dorées ou bleutées. Un
/// vêtement clair passe souvent derrière : on cherche leur forme, pas leur couleur.
fn stars(field: &Image, left: usize, side: usize, bottom: usize) -> u32 {
    let (l, s) = (left as f32, side as f32);
    let strip = field.crop_resized(Rect::new(l, bottom as f32 - s * 0.26, s, s * 0.24), 100, 24);
    let light: Vec<f32> = strip.rgb.chunks_exact(3).map(|p| p.iter().map(|v| *v as f32).sum()).collect();
    let shape = star();
    let at = |cx: usize, cy: usize| {
        let mut w: Vec<f32> = (cy - STAR / 2..cy + STAR / 2).flat_map(|y| light[y * 100 + cx - STAR / 2..][..STAR].iter().copied()).collect();
        let mean = w.iter().sum::<f32>() / w.len() as f32;
        w.iter_mut().for_each(|v| *v -= mean);
        dot(&w, &shape) / dot(&w, &w).sqrt().max(60.0)
    };
    let mut best = [0f32; 3];
    for y in 8..=16 {
        for x in 46..=54 {
            let of = [at(x, y), at(x - 8, y).min(at(x + 8, y)), at(x - 16, y).min(at(x, y)).min(at(x + 16, y))];
            for (b, v) in best.iter_mut().zip(of) {
                *b = b.max(v);
            }
        }
    }
    // Trois étoiles en contiennent une au centre : on les cherche en premier.
    if best[2] > 0.55 {
        3
    } else if best[1] > 0.55 {
        2
    } else {
        1
    }
}

/// Étoile à quatre branches, centrée et normée, pour un portrait de 100 de côté.
const STAR: usize = 16;

fn star() -> Vec<f32> {
    let half = STAR as f32 / 2.0;
    let away = |i: usize| ((i as f32 + 0.5 - half) / half).abs().powf(0.6);
    normed((0..STAR * STAR).map(|i| (1.0 - (away(i % STAR) + away(i / STAR)) / 1.05).max(0.0).powf(0.7)).collect())
}

/// Visage d'une icône, réduit à une taille, centré et normé.
struct Pattern {
    who: usize,
    size: usize,
    values: Vec<f32>,
}

/// Icônes des personnages de la saison.
#[derive(Default)]
pub struct Faces {
    /// (personnage du mode, prix)
    who: Vec<(u32, u32)>,
    patterns: Vec<Pattern>,
}

impl Faces {
    /// Un personnage peut avoir plusieurs icônes : le Pionnier en a deux.
    /// `rgba` : le fond transparent prend la couleur que le jeu met derrière ce prix.
    pub fn add(&mut self, unit: u32, cost: u32, width: usize, height: usize, rgba: &[u8]) {
        let back = BEHIND[(cost.clamp(1, 5) - 1) as usize];
        let rgb = rgba
            .chunks_exact(4)
            .flat_map(|p| [0, 1, 2].map(|i| ((p[i] as u32 * p[3] as u32 + back[i] * (255 - p[3] as u32)) / 255) as u8))
            .collect();
        let icon = Image::new(width, height, rgb);
        let (w, h) = (icon.width as f32, icon.height as f32);
        let centre = Rect::new(w * 0.227, h * 0.227, w * 0.547, h * 0.547);
        self.who.push((unit, cost));
        for size in SIZES {
            let small = icon.crop_resized(centre, size, size);
            let values = small.rgb.iter().map(|v| *v as f32).collect();
            self.patterns.push(Pattern { who: self.who.len() - 1, size, values: normed(values) });
        }
    }

    /// Meilleures ressemblances parmi les personnages de ce prix.
    fn rank(&self, tile: &Tile) -> Vec<(u32, f32)> {
        let mut best: Vec<(u32, f32)> = Vec::new();
        for size in SIZES {
            let patterns: Vec<&Pattern> = self.patterns.iter().filter(|p| p.size == size && self.who[p.who].1 == tile.cost).collect();
            for y in 0..=TILE - size {
                for x in 0..=TILE - size {
                    let mut window = Vec::with_capacity(size * size * 3);
                    for row in y..y + size {
                        let at = (row * TILE + x) * 3;
                        window.extend(tile.face.rgb[at..at + size * 3].iter().map(|v| *v as f32));
                    }
                    let window = normed(window);
                    for p in &patterns {
                        let s: f32 = dot(&window, &p.values);
                        let unit = self.who[p.who].0;
                        match best.iter_mut().find(|b| b.0 == unit) {
                            Some(b) => b.1 = b.1.max(s),
                            None => best.push((unit, s)),
                        }
                    }
                }
            }
        }
        best.sort_by(|a, b| b.1.total_cmp(&a.1));
        best
    }

    /// Le personnage du portrait, s'il ne fait pas de doute.
    pub fn who(&self, tile: &Tile) -> Option<u32> {
        let ranked = self.rank(tile);
        let (unit, score) = *ranked.first()?;
        let next = ranked.get(1).map_or(0.0, |r| r.1);
        (score >= SURE && score - next >= AHEAD).then_some(unit)
    }
}

fn dot(a: &[f32], b: &[f32]) -> f32 {
    let (ca, cb) = (a.chunks_exact(8), b.chunks_exact(8));
    let rest: f32 = ca.remainder().iter().zip(cb.remainder()).map(|(x, y)| x * y).sum();
    let mut sums = [0f32; 8];
    for (x, y) in ca.zip(cb) {
        for i in 0..8 {
            sums[i] += x[i] * y[i];
        }
    }
    sums.iter().sum::<f32>() + rest
}

fn normed(mut v: Vec<f32>) -> Vec<f32> {
    let mean = v.iter().sum::<f32>() / v.len() as f32;
    v.iter_mut().for_each(|x| *x -= mean);
    let norm = dot(&v, &v).sqrt().max(1e-3);
    v.iter_mut().for_each(|x| *x /= norm);
    v
}

#[cfg(test)]
mod tests {
    use super::*;

    const SIDE: usize = 110;

    /// Dessin sans rapport d'un numéro à l'autre, en taches larges.
    fn icon(seed: u32) -> Vec<u8> {
        let spot = |x: usize, y: usize, i: u32| {
            let n = (x / 44) as u32 * 7919 + (y / 44) as u32 * 104_729 + i * 1_299_709 + seed * 15_485_863;
            (n.wrapping_mul(2_654_435_761) >> 24) as u8
        };
        (0..256 * 256).flat_map(|p| [spot(p % 256, p / 256, 0), spot(p % 256, p / 256, 1), spot(p % 256, p / 256, 2), 255]).collect()
    }

    /// Écran dessiné : un portrait, son trait, son cadre noir et ses étoiles.
    fn screen(seed: u32, colour: [u8; 3], left: usize, bottom: usize, stars: usize) -> Image {
        let mut img = Image::new(1920, 1080, vec![90; 1920 * 1080 * 3]);
        let mut put = |x: usize, y: usize, c: [u8; 3]| img.rgb[(y * 1920 + x) * 3..][..3].copy_from_slice(&c);
        let art = icon(seed);
        for y in 0..SIDE {
            for x in 0..SIDE {
                // Le jeu cadre l'icône un peu plus serré.
                let at = ((y * 220 / SIDE + 18) * 256 + x * 220 / SIDE + 18) * 4;
                put(left + x, bottom - SIDE - 6 + y, [art[at], art[at + 1], art[at + 2]]);
            }
        }
        for x in 0..SIDE {
            (bottom - 5..=bottom).for_each(|y| put(left + x, y, colour));
            (bottom + 1..bottom + 9).for_each(|y| put(left + x, y, [12, 12, 14]));
        }
        for i in 0..stars {
            let cx = left as f32 + SIDE as f32 * (0.5 + 0.16 * (i as f32 - (stars as f32 - 1.0) / 2.0));
            for dy in -9i32..=9 {
                for dx in -9i32..=9 {
                    if (dx as f32 / 9.0).abs().powf(0.6) + (dy as f32 / 9.0).abs().powf(0.6) < 1.0 {
                        put((cx as i32 + dx) as usize, (bottom as i32 - 14 + dy) as usize, [255, 246, 205]);
                    }
                }
            }
        }
        img
    }

    #[test]
    fn a_portrait_gives_its_place_cost_stars_and_name() {
        let mut faces = Faces::default();
        for seed in 1..=4 {
            faces.add(seed, 3, 256, 256, &icon(seed));
        }
        // Même visage, autre prix : jamais confondu.
        faces.add(9, 4, 256, 256, &icon(2));
        for (stars, bottom, row) in [(1, 460, Row::Front), (2, 722, Row::Back), (3, 970, Row::Bench)] {
            let img = screen(2, [89, 112, 226], 600, bottom, stars);
            let found = tiles(&img, &Viewport::new(1920, 1080));
            assert_eq!(found.len(), 1, "{stars} étoiles");
            assert_eq!((found[0].row, found[0].cost, found[0].stars), (row, 3, stars as u32));
            assert_eq!(faces.who(&found[0]), Some(2));
        }
        // Un visage absent des icônes reste sans nom.
        let img = screen(77, [89, 112, 226], 600, 460, 1);
        assert_eq!(faces.who(&tiles(&img, &Viewport::new(1920, 1080))[0]), None);
    }
}
