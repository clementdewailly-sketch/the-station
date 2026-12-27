//! Coffres ouverts par le joueur, zone par zone, d'après la carte interactive de
//! HoYoLAB. Elle donne un nombre, jamais lesquels.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::Problem;

/// Nom de cette lecture dans le bilan.
pub const PAGE: &str = "chests";
/// Attente entre deux lectures : une demande par zone, c'est la plus longue.
pub const WAIT: u64 = 3 * 3600;
/// Zones refusées de suite avant d'abandonner.
const REFUSALS: u32 = 2;

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Chests {
    pub at: u64,
    /// Zone : coffres ouverts, puis total.
    pub zones: BTreeMap<u32, (u32, u32)>,
}

impl Chests {
    /// Une zone finie n'est plus redemandée, sauf si HoYoLAB y ajoute des coffres.
    fn done(&self, zone: u32, total: u32) -> bool {
        self.zones.get(&zone).is_some_and(|&(open, all)| open >= all && all >= total)
    }
}

/// Coffres ouverts et total d'une réponse.
fn count(v: &Value, total: u32) -> Option<(u32, u32)> {
    let n = |k: &str| v.get(k).and_then(|v| v.as_u64().or_else(|| v.as_str()?.parse().ok())).and_then(|n| u32::try_from(n).ok());
    let open = n("user_obtained_count")?;
    Some((open, n("map_all_treasure_count").filter(|&t| t > 0).unwrap_or(total)))
}

/// Lit les zones pas encore finies, les jamais lues d'abord, et complète ce qui
/// est connu. Une zone refusée garde sa valeur ; s'arrête dès que HoYoLAB le demande.
pub fn collect(
    zones: &[(u32, u32)],
    known: &Chests,
    now: u64,
    mut get: impl FnMut(u32) -> Result<Value, Problem>,
) -> (Chests, Option<Problem>) {
    let mut all = known.clone();
    let mut left: Vec<_> = zones.iter().filter(|(z, total)| !known.done(*z, *total)).collect();
    left.sort_by_key(|(z, _)| known.zones.contains_key(z));
    let (mut problem, mut row) = (None, 0);
    for &&(zone, total) in &left {
        match get(zone).and_then(|v| count(&v, total).ok_or(Problem::Refused(0))) {
            Ok(n) => {
                all.zones.insert(zone, n);
                row = 0;
            }
            Err(p) => {
                row += 1;
                let stop = p.stops() || row >= REFUSALS;
                problem = Some(p);
                if stop {
                    break;
                }
            }
        }
    }
    // Aucun coffre nulle part : HoYoLAB n'a sans doute pas reconnu le compte.
    if all.zones.values().all(|n| n.0 == 0) {
        return (known.clone(), problem.or(Some(Problem::Hidden)));
    }
    if all.zones != known.zones || problem.is_none() {
        all.at = now;
    }
    (all, problem)
}
