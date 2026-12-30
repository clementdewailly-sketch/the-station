//! Combats témoins : des combats figés, rejoués à chaque changement.
//!
//! Tout vient de `temoins/donnees` (personnages, kits, ennemis d'une date
//! donnée), sauf `combat.txt`, toujours celui de l'app. Un résultat ne bouge
//! donc que si le simulateur ou la description d'un kit change.
//!
//! Un écart voulu s'enregistre, après l'avoir relu dans le diff :
//! `ECRIRE=1 cargo test --release -p station-core --test temoins`.

use std::path::PathBuf;

use station_core::catalogue::Catalogue;
use station_core::combat::advice::{parallel, Context};
use station_core::combat::builds;
use station_core::combat::engine::{Outcome, Sim};
use station_core::combat::lang::{parse, Library};
use station_core::combat::live::live;
use station_core::combat::rotations::{Node, Rotations};
use station_core::combat::setup::{fighter, Build, Data, Fighter, Style};
use station_core::complement::Complement;
use station_core::kits::{Kits, Tier};
use station_core::sheets::Sheets;

/// Écart toléré entre deux machines, dont les calculs diffèrent au dernier chiffre.
const EPSILON: f64 = 2e-5;
/// Tirages de chaque combat, en plus du combat moyen.
const SEEDS: [u64; 2] = [1, 2];

struct World {
    cat: Catalogue,
    sheets: Sheets,
    lib: Library,
    kits: Kits,
    rot: Rotations,
}

fn folder() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/temoins")
}

fn world() -> World {
    let read = |f: &str| std::fs::read(folder().join("donnees").join(f)).unwrap();
    let news = Complement::from_json(&read("complement.json")).unwrap();
    let mut pack = serde_json::from_slice(&read("fr.json")).unwrap();
    news.fill_pack(&mut pack);
    let mut sheets = serde_json::from_slice(&read("fiches.json")).unwrap();
    news.fill_sheets(&mut sheets);
    World {
        cat: Catalogue::new(pack),
        sheets: Sheets::new(sheets),
        lib: parse(include_str!("../../../src-tauri/catalogue/combat.txt")).unwrap_or_else(|e| panic!("{e}")),
        kits: Kits::from_json(&read("kits.json")).unwrap(),
        rot: Rotations::with_scripts(&read("rotations.json"), &read("comportements.json")).unwrap(),
    }
}

impl World {
    fn data(&self) -> Data<'_> {
        Data { catalogue: &self.cat, sheets: &self.sheets, library: &self.lib, skills: &self.rot.skills, elation: &self.rot.elation }
    }

    fn build(&self, id: u32, cone: Option<u32>) -> Build {
        builds::model(&self.data(), self.kits.character(id).unwrap(), Tier::Expert, cone, 5.0).unwrap()
    }

    /// Première équipe conseillée de chaque personnage, sans doublon.
    fn teams(&self) -> Vec<Vec<(u32, Option<u32>)>> {
        let mut seen = std::collections::BTreeSet::new();
        let teams = self.kits.pack.characters.iter().filter_map(|c| c.teams.first());
        teams
            .map(|t| t.iter().map(|m| (m.id, Some(m.cone))).collect::<Vec<_>>())
            .filter(|t| t.len() == 4 && seen.insert(t.clone()))
            .collect()
    }

    /// Chaque combat, avec un nom stable.
    fn nodes(&self) -> Vec<(String, &Node)> {
        let all = self.rot.rotations.iter().flat_map(|r| r.nodes.iter().enumerate().map(move |(i, n)| (format!("{}-{}-{}", r.mode, r.id, i + 1), n)));
        all.collect()
    }
}

/// Six chiffres significatifs.
fn num(x: f64) -> String {
    let y: f64 = format!("{x:.5e}").parse().unwrap();
    format!("{y}")
}

fn line(o: &Outcome) -> String {
    let allies: Vec<String> = o.allies.iter().map(|a| format!("{}/{}/{}", num(a.total), a.turns, a.ults)).collect();
    format!("{} {} {} {} {} {}", if o.cleared { "gagné" } else { "perdu" }, num(o.time), num(o.useful), o.breaks, o.falls.len(), allies.join(" "))
}

/// Même texte, aux derniers chiffres près.
fn same(a: &str, b: &str) -> bool {
    let cut = |s: &str| s.split([' ', '/', ',', ':', '[', ']', '{', '}']).map(str::to_string).collect::<Vec<_>>();
    let (a, b) = (cut(a), cut(b));
    a.len() == b.len()
        && a.iter().zip(&b).all(|(x, y)| {
            x == y || matches!((x.parse::<f64>(), y.parse::<f64>()), (Ok(x), Ok(y)) if (x - y).abs() <= EPSILON * x.abs().max(y.abs()).max(1.0))
        })
}

/// Compare aux résultats enregistrés, ou les enregistre avec ECRIRE=1.
fn check(file: &str, now: Vec<String>) {
    let path = folder().join(file);
    if std::env::var("ECRIRE").is_ok() {
        std::fs::write(&path, now.join("\n") + "\n").unwrap();
        return;
    }
    let old = std::fs::read_to_string(&path).unwrap();
    let old: Vec<&str> = old.lines().collect();
    assert_eq!(old.len(), now.len(), "{file} : le nombre de témoins a changé");
    let moved: Vec<_> = old.iter().zip(&now).filter(|(a, b)| !same(a, b)).collect();
    let shown: Vec<String> = moved.iter().take(12).map(|(a, b)| format!("  avant {a}\n  après {b}")).collect();
    assert!(
        moved.is_empty(),
        "{file} : {} témoins sur {} ont changé.\n{}\nSi c'est voulu : ECRIRE=1 cargo test --release -p station-core --test temoins",
        moved.len(),
        old.len(),
        shown.join("\n")
    );
}

/// Une équipe par personnage contre tous les combats figés : le combat moyen,
/// puis de vrais tirages.
#[test]
fn chaque_equipe() {
    let w = world();
    let teams: Vec<(String, Vec<Fighter>)> = w
        .teams()
        .iter()
        .map(|t| {
            let name = t.iter().map(|m| m.0.to_string()).collect::<Vec<_>>().join(",");
            (name, t.iter().map(|(id, cone)| fighter(&w.data(), &w.build(*id, *cone)).unwrap()).collect())
        })
        .collect();
    let mut now = Vec::new();
    for (node, n) in w.nodes() {
        let fight = w.rot.fight(n, n.choices.first().copied(), &w.lib);
        now.extend(
            parallel(&teams, |(name, team)| {
                let sim = || Sim::new(&fight, team, &w.lib.names, Style::default(), false);
                let mut l = vec![format!("{node} {name} moyen {}", line(&sim().run()))];
                l.extend(SEEDS.iter().map(|s| format!("{node} {name} tirage{s} {}", line(&sim().with_dice(*s).run()))));
                l
            })
            .into_iter()
            .flatten(),
        );
    }
    check("equipes.txt", now);
}

/// Les nombres d'un compte rendu, arrondis, sur une ligne.
fn tidy(v: &mut serde_json::Value) {
    use serde_json::Value;
    match v {
        Value::Number(n) if n.is_f64() => *v = Value::from(num(n.as_f64().unwrap()).parse::<f64>().unwrap()),
        Value::Array(l) => l.iter_mut().for_each(tidy),
        Value::Object(m) => m.values_mut().for_each(tidy),
        _ => {}
    }
}

/// Ce que l'app affiche vraiment : chances de victoire, combat à regarder et
/// conseils, façon de jouer comprise.
#[test]
fn comptes_rendus() {
    let w = world();
    let d = w.data();
    let ctx = Context { data: &d, kits: &w.kits, rotations: &w.rot };
    let nodes = w.nodes();
    let mut now = Vec::new();
    for (node, ids) in [("moc-1037-1", [1308, 1218, 1303, 1203]), ("pf-2028-2", [1407, 1306, 1413, 1409]), ("aa-12-4", [1501, 1511, 1502, 1503])] {
        let n = nodes.iter().find(|n| n.0 == node).unwrap().1;
        let builds: Vec<Build> = ids.iter().map(|id| w.build(*id, None)).collect();
        let l = live(&w.rot, &w.lib, n, &ids, &ctx.team(&builds).unwrap());
        // Le déroulé entier, étape par étape, sans ses calculs détaillés.
        let mut film: Vec<String> = Vec::new();
        for f in &l.film {
            let hp: f64 = f.state.iter().map(|s| s.hp).sum();
            let dmg: f64 = f.blows.iter().map(|b| b.dmg).sum();
            film.push(format!("{node} film {} {} {} {} {} {}", num(f.at), f.kind, f.who, f.label, num(dmg), num(hp)));
        }
        now.push(format!("{node} combats {}/{} propres {} temps {:?} choix {:?} carry {}", l.wins, l.fights, l.clean, l.times.map(|t| t.map(num)), l.choice, l.carry));
        now.extend(film);
        let mut r = serde_json::to_value(ctx.analyse(n, &builds, &builds, &[]).unwrap()).unwrap();
        tidy(&mut r);
        now.extend(r.as_object().unwrap().iter().map(|(k, v)| format!("{node} analyse {k} {v}")));
    }
    check("comptes-rendus.txt", now);
}

/// Chaos 1036, équipe 1 : la mort d'un ennemi y relançait sa propre mort, sans
/// fin. Les fichiers de ce combat sont figés à part, ses règles ayant disparu.
#[test]
fn mort_en_boucle() {
    let mut w = world();
    let read = |f: &str| std::fs::read(folder().join("chaos-1036").join(f)).unwrap();
    w.rot = Rotations::with_scripts(&read("rotations.json"), &read("comportements.json")).unwrap();
    let team: Vec<Fighter> = [1222, 1225, 1310, 1321].iter().map(|id| fighter(&w.data(), &w.build(*id, None)).unwrap()).collect();
    let nodes = w.nodes();
    assert!(!nodes.is_empty());
    for (name, n) in nodes {
        let fight = w.rot.fight(n, n.choices.first().copied(), &w.lib);
        let o = Sim::new(&fight, &team, &w.lib.names, Style::default(), false).run();
        assert!(o.time > 0.0, "{name}");
    }
}
