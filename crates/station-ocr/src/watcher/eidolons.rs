//! Onglet Eidolons : les six nœuds, ou la page de l'Ex-eidolon qui les remplace.

use super::*;

/// Anneaux mesurés, pour le diagnostic.
pub(super) fn rings(img: &Image, view: &Viewport) -> String {
    let rings: Vec<String> =
        eidolon_rings(|x, y| luma(img, view, x, y)).iter().map(|(b, g)| format!("{b:.0}/{g:.0}")).collect();
    format!("\n  anneaux : {}", rings.join(" "))
}

impl Watcher {
    pub(super) fn read_eidolons(&self, img: &Image, view: &Viewport, tab: Option<Tab>) -> Result<Option<Seen>, OcrError> {
        // Sur un écran plus haut, on ne sait pas d'avance où est accroché le dessin.
        let found = shifts(view).find_map(|dy| eidolons(|x, y| luma(img, view, x, y + dy)));
        if let Some(eidolon) = found {
            return Ok(Some(Seen::Reading(Reading::Eidolon { eidolon })));
        }
        if tab.is_none() {
            return Ok(None);
        }
        // Le bouton prouve la page : le détail d'un eidolon dit aussi « Activé ».
        let Some(button) = original_eidolons(&self.read(img, view, ACTION, 1.0)?) else { return Ok(None) };
        let unlocked = ex_eidolon(&self.read(img, view, EX_STATUS, 1.0)?);
        Ok(Some(Seen::Ex(unlocked, button)))
    }

    /// Retient le bouton de la page de l'Ex-eidolon, et n'en garde que la lecture.
    pub(super) fn leave_ex(&mut self, seen: Seen) -> Seen {
        let Seen::Ex(unlocked, button) = seen else { return seen };
        self.view.original = Some(button);
        unlocked.map_or(Seen::Nothing, |unlocked| Seen::Reading(Reading::ExEidolon { unlocked }))
    }
}
