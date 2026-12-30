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

/// Nombres écrits dans un effet de la base, tels quels.
fn numbers(v: &Value, out: &mut Vec<f64>) {
    match v {
        Value::Number(x) => out.extend(x.as_f64().map(f64::abs)),
        Value::String(s) => out.extend(s.split(|c: char| !c.is_ascii_digit() && c != '.').filter_map(|w| w.trim_end_matches('.').parse::<f64>().ok())),
        Value::Array(l) => l.iter().for_each(|x| numbers(x, out)),
        Value::Object(o) => o.iter().filter(|(k, _)| *k != "de").for_each(|(_, x)| numbers(x, out)),
        _ => {}
    }
}

/// Pourcentages d'un texte : (numéro du paramètre, ou nombre écrit en clair).
fn percents(text: &str) -> Vec<Result<usize, f64>> {
    let mut out = Vec::new();
    for (i, _) in text.match_indices('%') {
        let before = text[..i].trim_end();
        if let Some(open) = before.strip_suffix(']').and_then(|b| b.rfind('[')) {
            let digits = before[..open].rsplit('#').next().unwrap_or("");
            out.extend(digits.parse().ok().map(Ok));
        } else {
            let start = before.rfind(|c: char| !c.is_ascii_digit() && c != '.' && c != ',').map_or(0, |j| j + before[j..].chars().next().unwrap().len_utf8());
            out.extend(before[start..].replace(',', ".").parse().ok().map(Err));
        }
    }
    out
}

/// Paramètres d'un texte qui comptent des points, des tours ou des coups, sans signe %.
/// Les secondes ne valent que pour l'exploration.
fn counts(text: &str) -> Vec<Result<usize, f64>> {
    let mut out = Vec::new();
    for part in text.split('#').skip(1) {
        let Some((number, after)) = part.split_once(']') else { continue };
        let after = after.trim_start_matches(|c: char| c.is_whitespace());
        if !after.starts_with('%') && !after.starts_with("seconde") {
            out.extend(number.split('[').next().unwrap_or("").parse().ok().map(Ok));
        }
    }
    out
}

/// Chaque pourcentage et chaque compte d'un texte du jeu (compétences, traces, eidolons, cônes, ensembles) a sa ligne
/// dans la base : un effet oublié, ou une version du jeu mal relue, se voit ici.
#[test]
fn every_number_of_the_texts_is_in_the_base() {
    // Déjà dits autrement dans la base.
    const KNOWN: [&str; 13] = [
        "1225 trace 1225103 #5",    // additionné : 6 % + 12 % = 18 %
        "1306 trace 1306103 #1",    // additionné : 15 % pour tous, puis 5, 15 ou 30 %
        "1407 1140712 #1",          // la même explosion que 1140706
        "1407 1140712 #3",          // le même soin que 1140706
        "1511 trace 1511601 #1",    // la même Dette d'Allégresse que 151131
        "1511 trace 1511601 #3",    // le même plafond que 151131
        "1512 e1 0.1 %",            // dans la note de la ligne
        "1407 1140712 #4",          // le même soin que 1140706
        "1112 111207 #2",           // exploration : crédits par jour
        "1303 130307 #4",           // Univers simulé : bénédictions comptées
        "1401 140107 #3",           // exploration : coffres
        "1406 140607 #4",           // exploration : objets par jour
        "1502 150207 #1",           // exploration : faveurs par semaine
    ];
    let base = json("reference.json");
    let sheets = json("fiches.json");
    let (mut missing, mut seen) = (Vec::new(), 0);
    let mut look = |who: String, text: &str, lines: &[&Value], prefix: &str, params: &[f64]| {
        let written: String = lines.iter().map(|l| l.to_string()).collect();
        let mut values = Vec::new();
        lines.iter().for_each(|l| numbers(l, &mut values));
        let has = |x: f64| values.iter().any(|v| [x, x * 100.0, 1.0 + x, 1.0 - x].iter().any(|y| (v - y).abs() < 1e-6));
        for p in percents(text).into_iter().chain(counts(text)) {
            seen += 1;
            let (ok, name) = match p {
                Ok(n) => {
                    let near = written.match_indices(&format!("${prefix}.{n}")).any(|(i, s)| !written[i + s.len()..].starts_with(|c: char| c.is_ascii_digit()));
                    (near || params.get(n - 1).is_none_or(|&x| has(x)), format!("#{n}"))
                }
                Err(x) => (has(x / 100.0) || x == 100.0, format!("{x} %")),
            };
            let key = format!("{who} {name}");
            if !ok && !KNOWN.contains(&key.as_str()) {
                missing.push(key);
            }
        }
    };
    let floats = |v: &Value| v.as_array().map(|l| l.iter().filter_map(Value::as_f64).collect::<Vec<_>>()).unwrap_or_default();
    let list = |v: &Value| v.as_array().cloned().unwrap_or_default();
    for c in list(&sheets["characters"]) {
        for (version, id) in [("base", c["id"].to_string()), ("enhanced", format!("1{}", c["id"]))] {
            let Some(lines) = base["persos"][&id].as_array() else { continue };
            let all: Vec<&Value> = lines.iter().collect();
            let from = |test: &dyn Fn(&str) -> bool| lines.iter().filter(|l| l["de"].as_array().unwrap().iter().any(|d| test(d.as_str().unwrap()))).collect::<Vec<_>>();
            for s in list(&c[version]["skills"]) {
                let params = list(&s["params"]);
                let row = params.get(params.len().min(10).max(1) - 1).map(&floats).unwrap_or_default();
                look(format!("{id} {}", s["id"]), s["desc"].as_str().unwrap_or(""), &all, &s["id"].to_string(), &row);
            }
            for p in list(&c[version]["points"]) {
                look(format!("{id} trace {}", p["id"]), p["desc"].as_str().unwrap_or(""), &from(&|d| d.starts_with('t')), "-", &floats(&p["params"]));
            }
            for e in list(&c[version]["eidolons"]) {
                let name = format!("e{}", e["rank"]);
                look(format!("{id} {name}"), e["desc"].as_str().unwrap_or(""), &from(&|d| d == name), "-", &[]);
            }
        }
    }
    for c in list(&sheets["cones"]) {
        if let Some(lines) = base["cones"][c["id"].to_string()].as_array() {
            look(format!("cône {}", c["id"]), c["desc"].as_str().unwrap_or(""), &lines.iter().collect::<Vec<_>>(), "c", &floats(&c["params"][0]));
        }
    }
    let pack = json("fr.json");
    for s in list(&pack["relic_sets"]) {
        let base = &base["ensembles"][s["id"].to_string()];
        for (i, text) in list(&s["desc"]).iter().enumerate() {
            let pieces = if i == 0 { "2" } else { "4" };
            let Some(lines) = base[pieces].as_array().filter(|l| !l.is_empty()) else { continue };
            look(format!("ensemble {} ({pieces})", s["id"]), text.as_str().unwrap_or(""), &lines.iter().collect::<Vec<_>>(), "-", &[]);
        }
    }
    assert!(seen > 3500, "{seen} nombres lus");
    assert!(missing.is_empty(), "{} nombres sur {seen} sans ligne dans la base :\n{}", missing.len(), missing.join("\n"));
}

/// Des dégâts sur un ennemi tiré au sort disent combien de fois ils tombent, ou ce qui les compte.
#[test]
fn random_hits_say_how_many() {
    let base = json("reference.json");
    let mut silent = Vec::new();
    for (id, lines) in base["persos"].as_object().unwrap() {
        for l in lines.as_array().unwrap().iter().filter(|l| l["a"] == "dégâts" && l["sur"].to_string().contains("ennemi?")) {
            let said = l["si"].as_array().into_iter().flatten().any(|c| c.as_str().unwrap().contains("par ") || c == "E6");
            if l["n"].is_null() && !said {
                silent.push(format!("{id} : {l}"));
            }
        }
    }
    assert!(silent.is_empty(), "{}", silent.join("\n"));
}
