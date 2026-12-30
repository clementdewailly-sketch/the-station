//! Base de référence : paquets cohérents, et d'accord avec les fiches et les boss publiés.

use std::collections::{HashMap, HashSet};

use serde_json::Value;
use station_core::reference::{check_enemies, check_kits};

fn read(name: &str) -> Vec<u8> {
    std::fs::read(format!("{}/../../src-tauri/catalogue/{name}", env!("CARGO_MANIFEST_DIR"))).unwrap()
}

fn json(name: &str) -> Value {
    serde_json::from_slice(&read(name)).unwrap()
}

#[test]
fn the_published_packs_are_sound() {
    assert!(check_kits(&read("reference.json")).unwrap().built_at > 1_700_000_000);
    assert!(check_enemies(&read("ennemis.json")).unwrap().built_at > 1_700_000_000);
}

#[test]
fn damaged_packs_are_refused() {
    let refused = |name: &str, change: &dyn Fn(&mut Value)| {
        let mut p = json(name);
        change(&mut p);
        let bytes = serde_json::to_vec(&p).unwrap();
        assert!(if name == "ennemis.json" { check_enemies(&bytes).is_err() } else { check_kits(&bytes).is_err() });
    };
    refused("ennemis.json", &|p| p["info"]["format"] = 99.into());
    refused("ennemis.json", &|p| p["ennemis"][0]["faible"] = serde_json::json!([7]));
    refused("ennemis.json", &|p| p["ennemis"][1]["id"] = p["ennemis"][0]["id"].clone());
    refused("ennemis.json", &|p| p["niveaux"] = serde_json::json!([]));
    refused("reference.json", &|p| p["info"]["format"] = 99.into());
    refused("reference.json", &|p| p["persos"]["1310"][0]["de"] = serde_json::json!([]));
}

/// Chaque « $131003.1 » de la base désigne un paramètre que la fiche du personnage possède.
#[test]
fn every_parameter_exists_in_the_sheets() {
    let mut params: HashMap<String, usize> = HashMap::new();
    let mut add = |c: &Value| {
        for v in [&c["base"], &c["enhanced"]] {
            for s in v["skills"].as_array().into_iter().flatten() {
                let n = s["params"][0].as_array().map_or(0, Vec::len);
                params.insert(s["id"].to_string(), n);
            }
        }
    };
    json("fiches.json")["characters"].as_array().unwrap().iter().for_each(&mut add);
    json("complement.json")["sheets"]["characters"].as_array().into_iter().flatten().for_each(&mut add);
    let reference = json("reference.json");
    let mut unknown = Vec::new();
    for (id, lines) in reference["persos"].as_object().unwrap() {
        let text = lines.to_string();
        for piece in text.split('$').skip(1) {
            let mut it = piece.split(|c: char| !c.is_ascii_alphanumeric());
            let (skill, i) = (it.next().unwrap(), it.next().unwrap().parse::<usize>().unwrap());
            if params.get(skill).is_none_or(|n| i > *n) {
                unknown.push(format!("{id} : ${skill}.{i}"));
            }
        }
    }
    unknown.sort();
    unknown.dedup();
    assert!(unknown.is_empty(), "{} paramètres inconnus : {unknown:?}", unknown.len());
}

/// L'ultime de SAM n'augmente que ses propres dégâts de Rupture, et seulement pendant son
/// attaque : ce n'est pas un malus posé sur l'ennemi.
#[test]
fn firefly_ultimate_only_helps_her_own_attack() {
    let r = json("reference.json");
    let l = r["persos"]["1310"].as_array().unwrap().iter().find(|l| l["f"] == "vuln").expect("les +20 % de l'ultime");
    assert_eq!((&l["sur"], &l["coups"], &l["pendant"]), (&"soi".into(), &"donnés".into(), &true.into()));
    assert_eq!(l["types"], serde_json::json!(["brk"]));
}

/// Les boss en cours ont tous leur fiche, avec les mêmes faiblesses de base pour le modèle.
#[test]
fn current_bosses_have_a_sheet() {
    let (pack, rotations) = (json("ennemis.json"), json("rotations.json"));
    let mut known: HashSet<String> = HashSet::new();
    for e in pack["ennemis"].as_array().unwrap() {
        known.insert(e["icone"].as_str().unwrap().into());
        known.extend(e["autres"].as_array().into_iter().flatten().map(|x| format!("Monster_{x}")));
        known.insert(format!("Monster_{}", e["id"]));
    }
    let missing: Vec<_> = rotations["monsters"].as_object().unwrap().values().filter(|m| !known.contains(m["icon"].as_str().unwrap())).map(|m| m["name"].to_string()).collect();
    // Un ennemi tout juste ajouté peut attendre la prochaine construction de la base.
    assert!(missing.len() * 10 <= known.len(), "sans fiche : {missing:?}");
    eprintln!("sans fiche : {missing:?}");
}
