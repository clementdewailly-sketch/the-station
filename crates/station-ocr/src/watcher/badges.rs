//! Pastilles vertes d'une relique, posées contre les valeurs de ses sous-stats.

use super::*;

impl Watcher {
    /// Panneau d'un objet. Les pastilles vertes (nombre d'améliorations) touchent
    /// les valeurs, qui se liraient « 7 2 » ou « 7.3%0 » : elles sont effacées
    /// avant la lecture, puis lues à part.
    pub(super) fn read_item(&self, img: &Image, view: &Viewport) -> Result<Vec<Line>, OcrError> {
        let badges = badges(img, Self::rect(view, BADGES));
        if badges.is_empty() {
            return self.read(img, view, PANEL, 1.0);
        }
        let mut clean = img.clone();
        for b in &badges {
            erase(&mut clean, *b);
        }
        let mut lines = self.read(&clean, view, PANEL, 1.0)?;
        for b in badges {
            // Le chiffre seul, sans le bord du disque.
            let inner = Rect::new(b.x + b.w * 0.15, b.y + b.h * 0.1, b.w * 0.7, b.h * 0.8);
            let l = self.ocr.read_line(img, inner, crate::Charset::Digits)?;
            lines.push(view.line(Anchor::Right, l.text, (b.x, b.y, b.w, b.h), l.confidence));
        }
        Ok(lines)
    }
}

/// Colonne des pastilles, à droite des sous-stats d'une relique.
const BADGES: Zone = Zone { x: 1846.0, y: 325.0, w: 44.0, h: 180.0, anchor: Anchor::Right };

/// Disques verts d'une zone, de haut en bas.
fn badges(img: &Image, zone: Rect) -> Vec<Rect> {
    let (x0, y0) = (zone.x.max(0.0) as usize, zone.y.max(0.0) as usize);
    let (x1, y1) = (((zone.x + zone.w) as usize).min(img.width), ((zone.y + zone.h) as usize).min(img.height));
    let green = |[r, g, b]: [u8; 3]| g > 170 && g > b && g as i32 - r as i32 > 60 && b > r;
    let smallest = zone.w * 0.35;
    let mut out = Vec::new();
    let mut current: Option<(usize, usize, usize, usize)> = None;
    for y in y0..=y1 {
        let mut row = (x0..x1).filter(|_| y < y1).filter(|&x| green(img.pixel(x, y)));
        if let Some(first) = row.next() {
            let last = row.next_back().unwrap_or(first);
            let (l, r, t, _) = current.unwrap_or((first, last, y, y));
            current = Some((l.min(first), r.max(last), t, y));
        } else if let Some((l, r, t, b)) = current.take() {
            let rect = Rect::new(l as f32, t as f32, (r - l + 1) as f32, (b - t + 1) as f32);
            // Un disque, pas un éclat du décor.
            if rect.w >= smallest && rect.h >= smallest && (rect.w / rect.h - 1.0).abs() < 0.35 {
                out.push(rect);
            }
        }
    }
    out
}

/// Recouvre un rectangle par ce qui le borde à gauche.
fn erase(img: &mut Image, r: Rect) {
    let (x0, x1) = ((r.x as usize).saturating_sub(1), ((r.x + r.w) as usize + 2).min(img.width));
    let from = x0.saturating_sub(1);
    for y in (r.y as usize).saturating_sub(1)..((r.y + r.h) as usize + 2).min(img.height) {
        let color = img.pixel(from, y);
        for x in x0..x1 {
            let i = (y * img.width + x) * 3;
            img.rgb[i..i + 3].copy_from_slice(&color);
        }
    }
}
