//! Lire plus vite pendant un import automatique.

use super::*;

impl Watcher {
    /// Image fine de ce qui se lit sur la page : un chiffre différent s'y voit.
    pub(super) fn exact(&self, img: &Image, view: &Viewport) -> Vec<u8> {
        let tab = self.header.as_ref().filter(|_| self.tabs).and_then(|h| h.tab);
        let zones = match tab {
            Some(Tab::Traces) => vec![view.grown(TRACE_TREE)],
            Some(Tab::Eidolons) => vec![FULL],
            _ => vec![PANEL, ACTION],
        };
        let step = if tab == Some(Tab::Eidolons) { 6.0 } else { 2.0 };
        let thumb = |z: Zone| img.crop_resized(Self::rect(view, z), (z.w / step) as usize, (z.h / step) as usize).rgb;
        zones.into_iter().flat_map(thumb).collect()
    }

    /// Lit au plus vite, le temps d'un import automatique.
    pub fn hurry(&mut self, on: bool) {
        if self.hurry != on {
            self.hurry = on;
            let cores = std::thread::available_parallelism().map_or(2, |n| n.get());
            self.ocr.set_threads(if on { (cores / 2).clamp(2, 6) } else { 2 });
        }
    }
}
