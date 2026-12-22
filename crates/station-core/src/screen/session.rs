//! Mémoire de lecture : une valeur n'est retenue que si deux images
//! différentes donnent exactement la même chose.

use std::collections::HashMap;

use super::Reading;

#[derive(Default)]
pub struct Session {
    /// Dernière lecture non confirmée, par personnage et par type.
    waiting: HashMap<(u32, u8), Reading>,
    /// Dernière lecture déjà transmise.
    done: HashMap<(u32, u8), Reading>,
}

/// Effet d'une nouvelle lecture.
#[derive(Debug, Clone, PartialEq)]
pub enum Pending {
    /// À confirmer par une seconde image.
    Wait,
    /// Confirmée et nouvelle : à enregistrer.
    Confirmed(Reading),
    /// Déjà connue, rien à faire.
    Known,
}

impl Session {
    pub fn push(&mut self, character_id: u32, reading: Reading) -> Pending {
        let key = (character_id, reading.key());
        if self.done.get(&key) == Some(&reading) {
            self.waiting.remove(&key);
            return Pending::Known;
        }
        if self.waiting.get(&key) == Some(&reading) {
            self.waiting.remove(&key);
            // Un changement d'équipement change les stats finales : elles
            // doivent être relues, même si elles reviennent à l'identique.
            if matches!(reading, Reading::Relic { .. } | Reading::LightCone { .. }) {
                self.done.retain(|k, r| k.0 != character_id || !matches!(r, Reading::Summary { .. } | Reading::Stats { .. }));
            }
            self.done.insert(key, reading.clone());
            return Pending::Confirmed(reading);
        }
        self.waiting.insert(key, reading);
        Pending::Wait
    }

    /// Oublie ce qui a été transmis : changement de compte, ou enregistrement
    /// qui a échoué et doit être retenté.
    pub fn clear(&mut self) {
        self.waiting.clear();
        self.done.clear();
    }

    pub fn forget(&mut self, character_id: u32) {
        self.waiting.retain(|k, _| k.0 != character_id);
        self.done.retain(|k, _| k.0 != character_id);
    }
}
