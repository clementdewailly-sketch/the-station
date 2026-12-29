//! Contrôle interne des conseils : le simulateur rejoue les choix contestés et se
//! mesure aux résultats de vrais joueurs. Rien de tout cela ne s'affiche dans l'app.
//!
//! `classement_fige` tourne à chaque contrôle ; le reste est à lancer à la main, voir tools/fiabilite/LISEZMOI.md :
//! `cargo test --release -p station-core --test fiabilite -- --ignored --nocapture juge`

use std::collections::{BTreeMap, HashMap};
use std::sync::Arc;

use serde::Deserialize;
use serde_json::{json, Value};
use station_core::catalogue::Catalogue;
use station_core::combat::advice::parallel;
use station_core::combat::book::Book;
use station_core::combat::builds::{model, spread};
use station_core::combat::lang::{parse, Library};
use station_core::combat::rotations::{Node, Rotations};
use station_core::combat::setup::{fighter, Build, Data, Fighter};
use station_core::combat::team::Bench;
use station_core::complement::Complement;
use station_core::kits::{CharacterKits, Kits, Tier};
use station_core::sheets::Sheets;

#[derive(Deserialize)]
struct Played {
    node: usize,
    ids: Vec<u32>,
    n: u32,
    n0: u32,
    #[serde(default)]
    mean0: f64,
}

#[derive(Deserialize)]
struct Mode {
    name: String,
    teams: Vec<Played>,
}

#[derive(Deserialize)]
struct References {
    characters: HashMap<u32, Value>,
    teams: HashMap<String, Mode>,
}

/// Reliques d'un joueur moyen, comme celles que l'app suppose pour un personnage absent du compte.
const AVERAGE: f64 = 3.0;

struct World {
    cat: Catalogue,
    sheets: Sheets,
    lib: Library,
    kits: Kits,
    rot: Rotations,
    refs: References,
    /// Jets utiles par relique, voir `model`.
    quality: f64,
}

fn var<T: std::str::FromStr>(k: &str, d: T) -> T {
    std::env::var(k).ok().and_then(|x| x.parse().ok()).unwrap_or(d)
}

impl World {
    /// Les données de l'app et le dernier relevé de joueurs.
    fn load(quality: f64) -> Self {
        let root = concat!(env!("CARGO_MANIFEST_DIR"), "/../..");
        Self::read(&format!("{root}/src-tauri/catalogue"), &format!("{root}/tools/fiabilite/references.json"), quality)
    }

    /// Les données figées des combats témoins et leur relevé : seuls le moteur et les kits changent.
    fn frozen() -> Self {
        let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/temoins/donnees");
        Self::read(dir, &format!("{dir}/joueurs.json"), AVERAGE)
    }

    fn read(dir: &str, refs: &str, quality: f64) -> Self {
        let read = |f: &str| std::fs::read(format!("{dir}/{f}")).unwrap();
        let news = Complement::from_json(&read("complement.json")).unwrap();
        let mut pack = serde_json::from_slice(&read("fr.json")).unwrap();
        news.fill_pack(&mut pack);
        let mut sheets = serde_json::from_slice(&read("fiches.json")).unwrap();
        news.fill_sheets(&mut sheets);
        let mut rot = Rotations::from_json(&read("rotations.json")).unwrap();
        rot.book = Some(Arc::new(Book::from_json(&read("comportements.json")).unwrap()));
        Self {
            cat: Catalogue::new(pack),
            sheets: Sheets::new(sheets),
            // KITS : un autre fichier de kits, pour mesurer un changement sans recompiler.
            lib: match std::env::var("KITS") {
                Ok(f) => parse(&std::fs::read_to_string(f).unwrap()),
                Err(_) => parse(include_str!("../../../src-tauri/catalogue/combat.txt")),
            }
            .unwrap_or_else(|e| panic!("{e}")),
            kits: Kits::from_json(&read("kits.json")).unwrap(),
            rot,
            refs: serde_json::from_slice(&std::fs::read(refs).unwrap()).unwrap(),
            quality,
        }
    }

    fn data(&self) -> Data<'_> {
        Data { catalogue: &self.cat, sheets: &self.sheets, library: &self.lib, skills: &self.rot.skills, elation: &self.rot.elation }
    }

    /// Build de joueur avancé : premier cône du kit, très bonnes reliques, traces montées.
    fn build(&self, kits: &CharacterKits, cone: Option<u32>) -> Option<Build> {
        let kit = kits.kits.iter().find(|k| k.tier == Tier::Expert).or(kits.kits.last())?;
        let mut b = model(&self.data(), kits, Tier::Expert, cone.or(kit.cones.first().copied()), self.quality)?;
        let v = self.sheets.character(kits.id)?.latest();
        b.traces = Some(v.points.iter().map(|p| (p.id, p.max_level.min(if p.max_level > 6 { 10 } else { 6 }))).collect());
        Some(b)
    }

    fn fighter(&self, id: u32) -> Option<Fighter> {
        fighter(&self.data(), &self.build(self.kits.character(id)?, None)?).filter(|f| f.covered)
    }

    /// Temps moyen d'une équipe contre un combat, avec l'effet au choix le plus favorable.
    fn time(&self, node: &Node, team: &[Fighter]) -> f64 {
        let options: Vec<Option<u32>> = if node.choices.is_empty() { vec![None] } else { node.choices.iter().copied().map(Some).collect() };
        options
            .into_iter()
            .filter_map(|c| {
                let fight = self.rot.fight(node, c, &self.lib);
                Bench::new(&fight, &self.lib).play(team).map(|p| p.clear)
            })
            .fold(f64::INFINITY, f64::min)
    }

    /// Équipes relevées en Ombre, combat par combat, avec leur temps simulé ; le meilleur score d'abord.
    fn played(&self, nodes: &[Node]) -> Vec<Vec<(&Played, f64)>> {
        let find = |i: usize, node: &Node| {
            let all = self.refs.teams["as"].teams.iter().filter(|t| t.node == i + 1 && t.n0 >= var("ASSEZ", 15));
            let l: Vec<(&Played, Vec<Fighter>)> = all.filter_map(|t| Some((t, t.ids.iter().map(|x| self.fighter(*x)).collect::<Option<_>>()?))).collect();
            let times = parallel(&l, |(_, f)| self.time(node, f));
            let mut l: Vec<_> = l.into_iter().map(|x| x.0).zip(times).collect();
            l.sort_by(|a, b| b.0.mean0.total_cmp(&a.0.mean0));
            l
        };
        nodes.iter().enumerate().map(|(i, n)| find(i, n)).collect()
    }

    fn name(&self, id: u32) -> &str {
        self.cat.character(id).map_or("?", |c| c.name.as_str())
    }
}

/// Un choix d'équipement à essayer, noté comme dans references.json.
fn choose(kits: &CharacterKits, field: &str, choice: &str) -> Option<CharacterKits> {
    let mut out = kits.clone();
    let i = out.kits.iter().position(|k| k.tier == Tier::Expert).unwrap_or(out.kits.len() - 1);
    let k = &mut out.kits[i];
    let one = vec![choice.to_string()];
    match field {
        "sets" => k.sets = vec![choice.split('+').map(|x| x.parse().ok()).collect::<Option<_>>()?],
        "ornaments" => k.ornaments = vec![choice.parse().ok()?],
        "mains.body" => k.mains.body = one,
        "mains.feet" => k.mains.feet = one,
        "mains.sphere" => k.mains.sphere = one,
        "mains.rope" => k.mains.rope = one,
        _ => {}
    }
    Some(out)
}

/// Rejoue chaque choix d'équipement, du kit ou des joueurs, dans l'équipe la plus
/// jouée du personnage. SORTIE : fichier de résultats ; PERSOS : pour n'en juger que certains.
#[test]
#[ignore]
fn juge() {
    let w = World::load(var("QUALITE", 5.0));
    let d = w.data();
    let only: Vec<u32> = std::env::var("PERSOS").map_or(vec![], |l| l.split(',').filter_map(|x| x.parse().ok()).collect());
    let nodes: Vec<&Node> = w.rot.rotations.iter().filter(|r| r.mode == "moc" || r.id == 3022).flat_map(|r| &r.nodes).collect();
    let mut jobs = Vec::new();
    for (&id, r) in &w.refs.characters {
        if !only.is_empty() && !only.contains(&id) || r["n"].as_u64() < Some(100) {
            continue;
        }
        let kits = w.kits.character(id).unwrap();
        let Some(kit) = kits.kits.iter().find(|k| k.tier == Tier::Expert) else { continue };
        // Son équipe la plus jouée, tous modes réunis, parmi celles qu'on sait simuler.
        let mut count = HashMap::<&[u32], u32>::new();
        for t in w.refs.teams.values().flat_map(|m| &m.teams).filter(|t| t.ids.contains(&id)) {
            *count.entry(&t.ids).or_default() += t.n;
        }
        let mut teams: Vec<_> = count.into_iter().collect();
        teams.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(b.0)));
        let Some(team) = teams.iter().find_map(|(t, _)| t.iter().map(|i| w.fighter(*i)).collect::<Option<Vec<_>>>().map(|f| (t.to_vec(), f))) else { continue };
        let mut fields: BTreeMap<&str, Vec<String>> = BTreeMap::new();
        let mine = [
            ("cones", kit.cones.iter().map(u32::to_string).collect::<Vec<_>>()),
            ("sets", kit.sets.iter().filter(|s| s.len() <= 2).map(|s| s.iter().map(u32::to_string).collect::<Vec<_>>().join("+")).collect()),
            ("ornaments", kit.ornaments.iter().map(u32::to_string).collect()),
            ("mains.body", kit.mains.body.clone()),
            ("mains.feet", kit.mains.feet.clone()),
            ("mains.sphere", kit.mains.sphere.clone()),
            ("mains.rope", kit.mains.rope.clone()),
        ];
        for (f, mut l) in mine {
            l.truncate(4);
            let seen = f.split('.').fold(r, |v, k| &v[k]);
            for x in seen.as_array().into_iter().flatten().filter(|x| x[1].as_f64() >= Some(0.1)) {
                let k = x[0].as_str().map_or_else(|| x[0].to_string(), String::from);
                if !l.contains(&k) && !k.contains('?') {
                    l.push(k);
                }
            }
            fields.insert(f, l);
        }
        jobs.push((id, team, fields));
    }
    jobs.sort_by_key(|j| j.0);
    // Un essai par choix ; les stats en plus passent par six jets ajoutés au build du kit.
    let mut trials = Vec::new();
    for (id, (ids, team), fields) in &jobs {
        let kits = w.kits.character(*id).unwrap();
        for (f, l) in fields {
            for x in l {
                let build = choose(kits, f, x).and_then(|k| w.build(&k, (*f == "cones").then(|| x.parse().ok()).flatten()));
                trials.push((*id, ids, team, f.to_string(), x.clone(), build));
            }
        }
        for p in ["SpeedDelta", "HPAddedRatio", "AttackAddedRatio", "DefenceAddedRatio", "CriticalChanceBase", "CriticalDamageBase", "StatusProbabilityBase", "BreakDamageAddedRatioBase"] {
            let mut b = w.build(kits, None);
            if let Some(b) = &mut b {
                spread(&w.cat, &mut b.relics, p, 6.0);
            }
            trials.push((*id, ids, team, "weights".into(), p.into(), b));
        }
        trials.push((*id, ids, team, "base".into(), "".into(), w.build(kits, None)));
    }
    println!("{} personnages, {} essais", jobs.len(), trials.len());
    // Effet au choix et façons de jouer : ceux du kit actuel, cherchés une fois pour toutes.
    let pairs: Vec<(u32, &Vec<Fighter>, &Node)> = jobs.iter().flat_map(|j| nodes.iter().map(move |n| (j.0, &j.1 .1, *n))).collect();
    let setup = parallel(&pairs, |(_, team, node)| {
        let options: Vec<Option<u32>> = if node.choices.is_empty() { vec![None] } else { node.choices.iter().copied().map(Some).collect() };
        options
            .into_iter()
            .map(|c| {
                let fight = w.rot.fight(node, c, &w.lib);
                let bench = Bench::new(&fight, &w.lib);
                let (clear, styles) = bench.study(team).map_or((f64::MAX, Vec::new()), |(p, styles)| (p.clear, styles));
                (clear, fight, styles)
            })
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .unwrap()
    });
    let setup: HashMap<u32, &[_]> = jobs.iter().map(|j| j.0).zip(setup.chunks(nodes.len())).collect();
    let times = parallel(&trials, |(id, ids, team, _, _, build)| {
        let f = fighter(&d, build.as_ref()?)?;
        let mut t = team.to_vec();
        t[ids.iter().position(|i| i == id)?] = f;
        setup[id].iter().map(|(_, fight, styles)| Some(Bench::new(fight, &w.lib).best(&t, styles)?.clear)).collect::<Option<Vec<f64>>>()
    });
    let mut out = BTreeMap::<u32, Value>::new();
    for ((id, ids, _, f, x, _), t) in trials.iter().zip(times) {
        let e = out.entry(*id).or_insert_with(|| json!({ "name": w.name(*id), "team": ids, "trials": [] }));
        e["trials"].as_array_mut().unwrap().push(json!([f, x, t.map(|t| t.iter().map(|x| x.round()).collect::<Vec<_>>())]));
    }
    std::fs::write(std::env::var("SORTIE").unwrap_or("/tmp/juge.json".into()), serde_json::to_string(&out).unwrap()).unwrap();
}

/// Rang de chaque valeur, moyen en cas d'égalité.
fn ranks(v: &[f64]) -> Vec<f64> {
    v.iter().map(|x| v.iter().filter(|y| *y < x).count() as f64 + (v.iter().filter(|y| *y == x).count() as f64 - 1.0) / 2.0).collect()
}

fn correlation(a: &[f64], b: &[f64]) -> f64 {
    let (a, b) = (ranks(a), ranks(b));
    let m = |v: &[f64]| v.iter().sum::<f64>() / v.len() as f64;
    let (ma, mb) = (m(&a), m(&b));
    let cov: f64 = a.iter().zip(&b).map(|(x, y)| (x - ma) * (y - mb)).sum();
    let var = |v: &[f64], m: f64| v.iter().map(|x| (x - m).powi(2)).sum::<f64>();
    cov / (var(&a, ma) * var(&b, mb)).sqrt().max(1e-9)
}

/// Même combat, mêmes équipes, sans eidolon : le simulateur classe-t-il comme les joueurs ?
/// Ne vaut que pour une rotation relevée ET encore dans rotations.json.
#[test]
#[ignore]
fn classement() {
    let w = World::load(var("QUALITE", AVERAGE));
    let real = &w.refs.teams["as"];
    println!("{} chez les joueurs", real.name);
    let r = w.rot.rotations.iter().find(|r| r.mode == "as").unwrap();
    println!("{} dans l'app", r.name);
    for (node, l) in r.nodes.iter().zip(w.played(&r.nodes)) {
        println!("== {} : {} équipes, corrélation {:.2}, temps médian {:.2} fois celui des joueurs", node.name, l.len(), agreement(&l), pace(&l));
        for (p, t) in l {
            println!("{:5.0} n{:<4} {t:5.0}  {}", p.mean0, p.n0, p.ids.iter().map(|i| w.name(*i)).collect::<Vec<_>>().join(", "));
        }
    }
}

/// Fiction pure : score simulé face à celui des joueurs sans eidolon.
/// DONNEES : dossier produit par `construire.mjs … --aussi` avec la saison du relevé.
#[test]
#[ignore]
fn fictions() {
    let mut w = World::load(var("QUALITE", AVERAGE));
    let dir = std::env::var("DONNEES").expect("DONNEES=dossier");
    let read = |f: &str| std::fs::read(format!("{dir}/{f}")).unwrap();
    w.rot = Rotations::with_scripts(&read("rotations.json"), &read("comportements.json")).unwrap();
    let r = w.rot.rotations.iter().find(|r| r.mode == "pf" && r.id == var("SAISON", 2027)).unwrap();
    for (i, node) in r.nodes.iter().enumerate() {
        let all = w.refs.teams["pf"].teams.iter().filter(|t| t.node == i + 1 && t.n0 >= var("ASSEZ", 15));
        let l: Vec<(&Played, Vec<Fighter>)> = all.filter_map(|t| Some((t, t.ids.iter().map(|x| w.fighter(*x)).collect::<Option<_>>()?))).collect();
        let got = parallel(&l, |(_, team)| {
            let best = node.choices.iter().filter_map(|c| {
                let fight = w.rot.fight(node, Some(*c), &w.lib);
                Bench::new(&fight, &w.lib).play(team).map(|p| p.outcome.score)
            });
            best.fold(0.0, f64::max)
        });
        let real: Vec<f64> = l.iter().map(|x| x.0.mean0).collect();
        let mut gaps: Vec<f64> = got.iter().zip(&real).map(|(a, b)| a / b).collect();
        gaps.sort_by(f64::total_cmp);
        println!("== {} : {} équipes, corrélation {:.2}, score médian {:.2} fois celui des joueurs", node.name, l.len(), correlation(&got, &real), gaps[gaps.len() / 2]);
        let mut l: Vec<_> = l.iter().zip(got).collect();
        l.sort_by(|a, b| b.0 .0.mean0.total_cmp(&a.0 .0.mean0));
        for ((p, _), s) in l {
            println!("{:6.0} n{:<4} {s:6.0}  {}", p.mean0, p.n0, p.ids.iter().map(|i| w.name(*i)).collect::<Vec<_>>().join(", "));
        }
    }
}

/// Un score plus haut, un temps plus court : on oppose les signes.
fn agreement(l: &[(&Played, f64)]) -> f64 {
    correlation(&l.iter().map(|x| -x.0.mean0).collect::<Vec<_>>(), &l.iter().map(|x| x.1).collect::<Vec<_>>())
}

/// Temps simulé rapporté à celui des joueurs, à la médiane. Score de l'Ombre : environ 4000 moins les VA.
fn pace(l: &[(&Played, f64)]) -> f64 {
    let mut v: Vec<f64> = l.iter().map(|(p, t)| t / (4000.0 - p.mean0)).collect();
    v.sort_by(f64::total_cmp);
    v[v.len() / 2]
}

/// Garde-fou, à chaque contrôle : une règle changée ne doit pas éloigner le simulateur des joueurs.
/// Le 28 décembre 2026 : 0,94, 0,85 et 0,82 ; temps médian 0,75, 0,92 et 1,04.
/// Avant les corrections de ce jour : 0,89, 0,52 et 0,74.
/// Le 29 décembre : 0,95, 0,75 et 0,85. Le deuxième combat perd 0,03 par quatre équipes de Robin
/// Estivaria, 3 à 8 % plus rapides depuis que son kit suit le script du jeu (limite baissée de 0,78 à 0,74).
/// Le même soir, l'ultime de Luciole suit son script : 0,95, 0,74 et 0,84. Dans le deuxième combat,
/// une seule équipe bouge (Lingsha, Pérégrine, Luciole, Le Dahlia : 3 % plus rapide), limite à 0,73.
/// Si une correction sûre fait passer sous une limite, en chercher la raison avant de la baisser.
#[test]
fn classement_fige() {
    let w = World::frozen();
    let r = w.rot.rotations.iter().find(|r| r.id == 3022).unwrap();
    let lists = w.played(&r.nodes);
    for (i, (p, t)) in lists.iter().enumerate().flat_map(|(i, l)| l.iter().map(move |x| (i, x))) {
        println!("combat {} {:5.0} {t:5.0}  {}", i + 1, p.mean0, p.ids.iter().map(|x| w.name(*x)).collect::<Vec<_>>().join(", "));
    }
    let got: Vec<(f64, f64)> = lists.iter().map(|l| (agreement(l), pace(l))).collect();
    println!("accord et temps par combat : {got:.2?}");
    for (i, ((c, t), least)) in got.iter().zip([0.90, 0.73, 0.78]).enumerate() {
        assert!(*c >= least, "combat {} : le classement s'éloigne de celui des joueurs ({c:.2}, au moins {least})", i + 1);
        assert!((0.65..1.25).contains(t), "combat {} : temps simulé {t:.2} fois celui des joueurs", i + 1);
    }
}

/// Les équipes proposées pour chaque personnage sont-elles meilleures qu'avant ?
/// AVANT : l'ancien kits.json. Compare la meilleure équipe des deux listes, combat par combat.
#[test]
#[ignore]
fn equipes() {
    let w = World::load(var("QUALITE", 5.0));
    let before = Kits::from_json(&std::fs::read(std::env::var("AVANT").expect("AVANT=kits.json")).unwrap()).unwrap();
    let nodes: Vec<&Node> = w.rot.rotations.iter().filter(|r| r.mode == "moc" || r.id == 3022).flat_map(|r| &r.nodes).collect();
    let list = |k: &Kits, id: u32| -> Vec<Vec<u32>> {
        let teams = k.character(id).map_or(&[][..], |c| &c.teams);
        teams.iter().map(|t| t.iter().map(|m| m.id).collect::<Vec<_>>()).map(|mut t| { t.sort_unstable(); t }).collect()
    };
    let ids: Vec<u32> = w.kits.pack.characters.iter().map(|c| c.id).filter(|id| list(&before, *id) != list(&w.kits, *id)).collect();
    let mut all: Vec<Vec<u32>> = ids.iter().flat_map(|id| [list(&before, *id), list(&w.kits, *id)].concat()).collect();
    all.sort();
    all.dedup();
    let pairs: Vec<(&Vec<u32>, &Node)> = all.iter().flat_map(|t| nodes.iter().map(move |n| (t, *n))).collect();
    let times = parallel(&pairs, |(t, n)| t.iter().map(|i| w.fighter(*i)).collect::<Option<Vec<_>>>().map_or(f64::INFINITY, |f| w.time(n, &f)));
    let of: HashMap<&Vec<u32>, &[f64]> = all.iter().zip(times.chunks(nodes.len())).collect();
    let mut gains = Vec::new();
    for id in ids {
        // Seules comptent les équipes que le simulateur sait jouer.
        let best = |k: &Kits| (0..nodes.len()).map(|n| list(k, id).iter().map(|t| of[t][n]).fold(f64::INFINITY, f64::min)).collect::<Vec<_>>();
        let (a, b) = (best(&before), best(&w.kits));
        if a.iter().chain(&b).any(|x| x.is_infinite()) {
            println!("{:<28} non comparable", w.name(id));
            continue;
        }
        let g = a.iter().zip(&b).map(|(a, b)| (a / b).ln()).sum::<f64>() / a.len() as f64;
        println!("{:<28} {:+5.1} %", w.name(id), 100.0 * g);
        gains.push(g);
    }
    let up = gains.iter().filter(|g| **g > 0.01).count();
    let down = gains.iter().filter(|g| **g < -0.01).count();
    println!("{up} mieux, {down} moins bien sur {}, moyenne {:+.1} %", gains.len(), 100.0 * gains.iter().sum::<f64>() / gains.len() as f64);
}
