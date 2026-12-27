//! Savoir si une zone de l'image a changé, sans la lire.

use crate::{Image, Rect};

/// Image réduite en niveaux de gris, pour savoir si une zone a changé.
#[derive(Default, Clone, PartialEq)]
pub(super) struct Signature(pub(super) Vec<u8>);

impl Signature {
    pub(super) fn of(img: &Image, r: Rect) -> Self {
        let (w, h) = ((r.w / 10.0).ceil().max(1.0) as usize, (r.h / 10.0).ceil().max(1.0) as usize);
        let small = img.crop_resized(r, w, h);
        Self(small.rgb.chunks_exact(3).map(|p| ((p[0] as u16 + 2 * p[1] as u16 + p[2] as u16) / 4) as u8).collect())
    }

    /// Part des cases qui ont nettement changé.
    pub(super) fn difference(&self, other: &Self) -> f32 {
        if self.0.len() != other.0.len() || self.0.is_empty() {
            return 1.0;
        }
        let n = self.0.iter().zip(&other.0).filter(|(a, b)| a.abs_diff(**b) > 14).count();
        n as f32 / self.0.len() as f32
    }
}

/// Agitation habituelle d'une zone : le décor du jeu bouge derrière les textes,
/// et ce mouvement continu ne doit pas passer pour un nouvel écran.
#[derive(Default)]
pub(super) struct Motion {
    recent: Vec<f32>,
}

impl Motion {
    const WINDOW: usize = 5;

    /// Ajoute un écart entre deux images ; renvoie l'agitation de fond, c'est-à-dire
    /// le plus faible des derniers écarts (0 tant qu'il y en a trop peu).
    pub(super) fn floor(&mut self, change: f32) -> f32 {
        let full = self.recent.len() == Self::WINDOW;
        let floor = if full { self.recent.iter().copied().fold(1.0, f32::min) } else { 0.0 };
        if full {
            self.recent.remove(0);
        }
        self.recent.push(change);
        floor
    }
}
