//! Rangée de portraits, en haut de la fiche : où est chaque personnage, et
//! auquel il ressemble. L'import clique ainsi une seule fois sur chacun, sans
//! repasser sur ceux déjà ouverts, même quand la rangée a défilé.

use station_core::screen::{Anchor, Viewport, Zone};

use crate::{Image, Rect};

/// Bande où sont les portraits, en 16:9 : assez large pour neuf d'entre eux.
const LEFT: f32 = 430.0;
const TOP: f32 = 26.0;
const WIDTH: usize = 1060;
const HEIGHT: usize = 80;
/// Écart entre deux portraits.
const PITCH: usize = 108;
/// Demi-largeur du visage comparé, plus petite que le disque.
const FACE: usize = 26;
/// Côté d'un visage réduit.
const SIDE: usize = 13;
/// Décalages essayés : le portrait choisi n'est pas tout à fait à sa place.
const SHIFTS: [i32; 9] = [-12, -9, -6, -3, 0, 3, 6, 9, 12];
/// Écart moyen en dessous duquel deux visages sont le même. Sur de vraies
/// captures : 1 au plus pour le même, 33 au moins pour deux différents.
const SAME: f32 = 14.0;

type Face = [u8; SIDE * SIDE];

/// Un portrait visible en entier.
#[derive(Debug, Clone, PartialEq)]
pub struct Portrait {
    /// Centre, dans l'interface de référence.
    pub x: f32,
    faces: Vec<Face>,
}

impl Portrait {
    /// Est-ce le même personnage, ailleurs dans la rangée ?
    pub fn same(&self, other: &Portrait) -> bool {
        let difference = |a: &Face, b: &Face| a.iter().zip(b).map(|(a, b)| a.abs_diff(*b) as f32).sum::<f32>() / a.len() as f32;
        let Some(face) = self.faces.get(self.faces.len() / 2) else { return false };
        other.faces.iter().any(|f| difference(face, f) < SAME)
    }

    /// Portrait imaginaire, pour essayer l'import sans image.
    #[cfg(test)]
    pub fn drawn(x: f32, who: u8) -> Self {
        let mut face = [0; SIDE * SIDE];
        for (i, v) in face.iter_mut().enumerate() {
            *v = if (who as usize + 1) >> (i % 7) & 1 == 1 { 220 } else { 20 };
        }
        Self { x, faces: vec![face; SHIFTS.len()] }
    }
}

/// Portraits visibles, de gauche à droite. `top` : décalage de l'en-tête sur un
/// écran qui n'est pas en 16:9.
pub fn portraits(img: &Image, view: &Viewport, top: f32) -> Vec<Portrait> {
    let zone = Zone { x: LEFT, y: TOP + top, w: WIDTH as f32, h: HEIGHT as f32, anchor: Anchor::Center };
    let (x, y, w, h) = view.to_pixels(zone);
    let small = img.crop_resized(Rect::new(x, y, w, h), WIDTH, HEIGHT);
    let gray: Vec<u8> = small.rgb.chunks_exact(3).map(|p| ((p[0] as u16 + 2 * p[1] as u16 + p[2] as u16) / 4) as u8).collect();

    // Un visage est plein de détails, l'espace entre deux portraits ne l'est
    // pas : la grille se cale là où ce contraste est le plus fort.
    let mut detail = vec![0f32; WIDTH + 1];
    for x in 0..WIDTH {
        let column = if x == 0 { 0.0 } else { (10..70).map(|y| gray[y * WIDTH + x].abs_diff(gray[y * WIDTH + x - 1]) as f32).sum::<f32>() / 60.0 };
        detail[x + 1] = detail[x] + column;
    }
    let mean = |from: usize, to: usize| (detail[to] - detail[from]) / (to - from) as f32;
    let contrast = |c: usize| mean(c - 33, c + 33) - (mean(c - 54, c - 40) + mean(c + 40, c + 54)) / 2.0;
    let centres = |offset: usize| (offset..=WIDTH - 54).step_by(PITCH);
    let score = |offset: usize| {
        let all: Vec<f32> = centres(offset).map(contrast).collect();
        all.iter().sum::<f32>() / all.len() as f32
    };
    let Some(offset) = (54..54 + PITCH).max_by(|a, b| score(*a).total_cmp(&score(*b))) else { return Vec::new() };

    centres(offset)
        // Une place vide, en bout de rangée, n'a presque pas de détails.
        .filter(|c| mean(c - 33, c + 33) > 6.0)
        .map(|c| Portrait { x: LEFT + c as f32, faces: SHIFTS.iter().map(|d| face(&gray, (c as i32 + d) as usize)).collect() })
        .collect()
}

/// Visage centré sur cette colonne, réduit à une petite image.
fn face(gray: &[u8], centre: usize) -> Face {
    const STEP: usize = 2 * FACE / SIDE;
    let (left, top) = (centre - FACE, HEIGHT / 2 - FACE);
    std::array::from_fn(|i| {
        let (cx, cy) = (left + i % SIDE * STEP, top + i / SIDE * STEP);
        let sum: u32 = (0..STEP * STEP).map(|k| gray[(cy + k / STEP) * WIDTH + cx + k % STEP] as u32).sum();
        (sum / (STEP * STEP) as u32) as u8
    })
}
