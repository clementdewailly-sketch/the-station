//! Image RVB en mémoire et découpes redimensionnées.

/// Image RVB, 3 octets par pixel, lignes contiguës de haut en bas.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Image {
    pub width: usize,
    pub height: usize,
    pub rgb: Vec<u8>,
}

/// Rectangle en pixels : coin haut gauche, largeur, hauteur.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl Rect {
    pub const fn new(x: f32, y: f32, w: f32, h: f32) -> Self {
        Self { x, y, w, h }
    }
}

impl Image {
    pub fn new(width: usize, height: usize, rgb: Vec<u8>) -> Self {
        assert_eq!(rgb.len(), width * height * 3, "taille d'image incohérente");
        Self { width, height, rgb }
    }

    /// Convertit une image BGRA (format des captures Windows).
    pub fn from_bgra(width: usize, height: usize, bgra: &[u8]) -> Self {
        let mut rgb = Vec::with_capacity(width * height * 3);
        for px in bgra.chunks_exact(4).take(width * height) {
            rgb.extend_from_slice(&[px[2], px[1], px[0]]);
        }
        Self::new(width, height, rgb)
    }

    pub fn pixel(&self, x: usize, y: usize) -> [u8; 3] {
        let i = (y * self.width + x) * 3;
        [self.rgb[i], self.rgb[i + 1], self.rgb[i + 2]]
    }

    /// Découpe une zone et la ramène à la taille demandée. Moyenne de surface
    /// en réduction, interpolation bilinéaire en agrandissement. Ce qui dépasse
    /// de l'image prend la couleur du bord.
    pub fn crop_resized(&self, r: Rect, width: usize, height: usize) -> Image {
        let xs = axis_weights(r.x, r.w, width, self.width);
        let ys = axis_weights(r.y, r.h, height, self.height);
        // Passe horizontale sur les seules lignes utiles, puis passe verticale.
        let top = ys.iter().map(|w| w.start).min().unwrap_or(0);
        let bottom = ys.iter().map(|w| w.start + w.weights.len()).max().unwrap_or(0);
        let mut tmp = vec![0f32; (bottom - top) * width * 3];
        for (row, y) in tmp.chunks_exact_mut(width * 3).zip(top..bottom) {
            let src = &self.rgb[y * self.width * 3..(y + 1) * self.width * 3];
            for (out, w) in row.chunks_exact_mut(3).zip(&xs) {
                for (px, k) in src[w.start * 3..].chunks_exact(3).zip(&w.weights) {
                    out[0] += px[0] as f32 * k;
                    out[1] += px[1] as f32 * k;
                    out[2] += px[2] as f32 * k;
                }
            }
        }
        let mut rgb = vec![0u8; width * height * 3];
        let mut acc = vec![0f32; width * 3];
        for (row, w) in rgb.chunks_exact_mut(width * 3).zip(&ys) {
            acc.fill(0.0);
            for (i, k) in w.weights.iter().enumerate() {
                let at = (w.start + i - top) * width * 3;
                for (a, v) in acc.iter_mut().zip(&tmp[at..at + width * 3]) {
                    *a += v * k;
                }
            }
            for (o, a) in row.iter_mut().zip(&acc) {
                *o = (a + 0.5) as u8;
            }
        }
        Image::new(width, height, rgb)
    }
}

struct Weights {
    start: usize,
    weights: Vec<f32>,
}

fn axis_weights(from: f32, len: f32, out: usize, limit: usize) -> Vec<Weights> {
    let scale = len / out as f32;
    let radius = scale.max(1.0);
    (0..out)
        .map(|i| {
            let center = from + (i as f32 + 0.5) * scale - 0.5;
            let lo = (center - radius).ceil() as i64;
            let hi = (center + radius).floor() as i64;
            let last = limit as i64 - 1;
            let (start, end) = (lo.clamp(0, last), hi.clamp(0, last));
            let mut weights = vec![0f32; (end - start + 1) as usize];
            let mut sum = 0.0;
            for p in lo..=hi {
                let k = (1.0 - (p as f32 - center).abs() / radius).max(0.0);
                weights[(p.clamp(start, end) - start) as usize] += k;
                sum += k;
            }
            if sum > 0.0 {
                weights.iter_mut().for_each(|w| *w /= sum);
            } else {
                weights[0] = 1.0;
            }
            Weights { start: start as usize, weights }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resize_keeps_flat_color_even_out_of_bounds() {
        let img = Image::new(8, 6, [10u8, 120, 250].repeat(48));
        for (w, h) in [(3, 2), (8, 6), (20, 17)] {
            let out = img.crop_resized(Rect::new(-4.0, -3.0, 16.0, 12.0), w, h);
            assert!(out.rgb.chunks(3).all(|p| p == [10, 120, 250]));
        }
    }

    #[test]
    fn bgra_is_reordered() {
        let img = Image::from_bgra(1, 1, &[1, 2, 3, 255]);
        assert_eq!(img.pixel(0, 0), [3, 2, 1]);
    }
}
