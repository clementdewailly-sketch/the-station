//! Simulation de combat : lecture des kits, formules et cohérence d'ensemble.

use station_core::catalogue::Catalogue;
use station_core::combat::engine::Sim;
use station_core::combat::lang::{parse, Kind, Library};
use station_core::combat::rotations::Rotations;
use station_core::combat::setup::{fighter, Build, Data};
use station_core::sheets::Sheets;

struct Fixtures {
    cat: Catalogue,
    sheets: Sheets,
    lib: Library,
    rot: Rotations,
}

fn fixtures() -> Fixtures {
    Fixtures {
        cat: Catalogue::from_json(include_bytes!("../../../src-tauri/catalogue/fr.json")).unwrap(),
        sheets: Sheets::from_json(include_bytes!("../../../src-tauri/catalogue/fiches.json")).unwrap(),
        lib: parse(include_str!("../../../src-tauri/catalogue/combat.txt")).unwrap_or_else(|e| panic!("{e}")),
        rot: Rotations::from_json(include_bytes!("../../../src-tauri/catalogue/rotations.json")).unwrap(),
    }
}

impl Fixtures {
    fn data(&self) -> Data<'_> {
        Data {
            catalogue: &self.cat,
            sheets: &self.sheets,
            library: &self.lib,
            skills: &self.rot.skills,
            elation: &self.rot.elation,
        }
    }
}

#[test]
fn lit_la_bibliotheque() {
    let f = fixtures();
    assert!(f.lib.scripts.keys().any(|k| k.0 == Kind::Character));
}

/// Équipes de référence contre les boss en cours : `cargo test --release -- --ignored --nocapture etalon`.
#[test]
#[ignore]
fn etalon() {
    use station_core::combat::{builds, team};
    use station_core::kits::{Kits, Tier};
    let f = fixtures();
    let d = f.data();
    let kits = Kits::from_json(include_bytes!("../../../src-tauri/catalogue/kits.json")).unwrap();
    let t0 = std::time::Instant::now();
    let args = std::env::var("EQUIPES").unwrap_or_else(|_| {
        "1506/23057,1511/23065,1502/23054,1503/23055 1506/23057,8010/24006,1502/23054,1503/23055 1308/23024,1218/23029,1006/23007,1303/23019".into()
    });
    let mode = std::env::var("MODE").unwrap_or("moc".into());
    let node = std::env::var("NOEUD").ok().and_then(|x| x.parse::<usize>().ok());
    for t in args.split_whitespace() {
        let builds: Vec<Build> = t
            .split(',')
            .map(|m| {
                let mut it = m.split('/');
                let id: u32 = it.next().unwrap().parse().unwrap();
                let cone = it.next().and_then(|c| c.parse().ok());
                builds::model(&d, kits.character(id).unwrap(), Tier::Expert, cone, 5.0).unwrap()
            })
            .collect();
        let team: Vec<_> = builds.iter().map(|b| fighter(&d, b).unwrap()).collect();
        let names: Vec<_> = builds.iter().map(|b| f.cat.character(b.character).unwrap().name.clone()).collect();
        let r = f.rot.current(&mode, 1_798_000_000, 3600).unwrap();
        for (i, n) in r.nodes.iter().enumerate() {
            if node.is_some_and(|k| k != i) {
                continue;
            }
            for c in std::iter::once(None).chain(n.choices.iter().map(|c| Some(*c))) {
                if n.choices.is_empty() == c.is_some() {
                    continue;
                }
                let fight = f.rot.fight(n, c, &f.lib);
                let p = team::Bench::new(&fight, &f.lib).play(&team).unwrap();
                let o = &p.outcome;
                println!(
                    "{:<50} {i} {c:?} av {:>6.0} ±{:>4.0} porte {} res {} hold {} | rupt {} sp {:.0}/{:.0} | {}",
                    names.join(", "), p.clear, p.spread(), p.style.carry, p.style.reserve, p.style.hold, o.breaks, o.sp_used, o.sp_wasted,
                    o.allies.iter().map(|a| format!("{:.0}% t{} u{} pv{:.1}", 100.0 * a.total / o.damage.max(1.0), a.turns, a.ults, a.lowest_hp)).collect::<Vec<_>>().join(" | ")
                );
                if std::env::var("TRACE").is_ok() {
                    let o = Sim::new(&fight, &team, &f.lib.names, p.style, true).run();
                    for (t, u, s) in o.log.iter().take(120) {
                        println!("  {t:>6.1} {:<16} {s}", names.get(*u).map_or("·", |s| s));
                    }
                    for (a, n) in o.allies.iter().zip(&names) {
                        println!("  {n:<20} {:?}", a.by_kind.map(|x| (x / 1000.0).round()));
                    }
                }
            }
        }
    }
    println!("{:?}", t0.elapsed());
}

/// Toutes les équipes conseillées, contre un mode : repère les kits mal décrits.
#[test]
#[ignore]
fn panorama() {
    use station_core::combat::{builds, team};
    use station_core::kits::{Kits, Tier};
    let f = fixtures();
    let d = f.data();
    let kits = Kits::from_json(include_bytes!("../../../src-tauri/catalogue/kits.json")).unwrap();
    let mode = std::env::var("MODE").unwrap_or("moc".into());
    let r = f.rot.current(&mode, 1_798_000_000, 3600).unwrap();
    let mut seen = std::collections::HashSet::new();
    let mut teams = Vec::new();
    for c in &kits.pack.characters {
        for t in c.teams.iter().take(2) {
            let mut key: Vec<u32> = t.iter().map(|m| m.id).collect();
            key.sort();
            if t.len() == 4 && seen.insert(key) {
                teams.push((c.id, t));
            }
        }
    }
    let quality = std::env::var("QUALITE").ok().and_then(|q| q.parse().ok()).unwrap_or(5.0);
    let mut rows = station_core::combat::advice::parallel(&teams, |(id, t)| {
        let t0 = std::time::Instant::now();
        let team: Vec<_> = t
            .iter()
            .map(|m| {
                let k = kits.character(m.id).unwrap();
                fighter(&d, &builds::model(&d, k, Tier::Expert, Some(m.cone), quality).unwrap()).unwrap()
            })
            .collect();
        let mut av = Vec::new();
        let mut info = String::new();
        for n in &r.nodes {
            let fight = f.rot.fight(n, n.choices.first().copied(), &f.lib);
            let p = team::Bench::new(&fight, &f.lib).play(&team).unwrap();
            av.push(p.clear);
            let o = &p.outcome;
            info = o
                .allies
                .iter()
                .map(|a| format!("{:.0}%/t{}/u{}", 100.0 * a.total / o.damage.max(1.0), a.turns, a.ults))
                .collect::<Vec<_>>()
                .join(" ");
        }
        let names: Vec<_> =
            t.iter().map(|m| f.cat.character(m.id).unwrap().name.chars().take(13).collect::<String>()).collect();
        let info = format!("{info} {:.0?}", t0.elapsed());
        (av.iter().sum::<f64>() / av.len() as f64, *id, names.join(", "), av, info)
    });
    rows.sort_by(|a, b| a.0.total_cmp(&b.0));
    for (m, id, n, av, info) in rows {
        println!("{m:>6.0} {id} {n:<58} {:?} {info}", av.iter().map(|x| x.round()).collect::<Vec<_>>());
    }
}

/// Équipe volontairement mal réglée : l'analyse doit retrouver les erreurs.
fn faulty(f: &Fixtures, kits: &station_core::kits::Kits, ids: [u32; 4]) -> (Vec<Build>, Vec<Build>) {
    use station_core::combat::builds;
    use station_core::kits::Tier;
    let d = f.data();
    let make = |id: u32| builds::model(&d, kits.character(id).unwrap(), Tier::Expert, None, 4.0).unwrap();
    let mut team: Vec<Build> = ids.into_iter().map(make).collect();
    // Première personne : ultime niveau 4, sphère de PV, cône niveau 50.
    let sheet = f.sheets.character(ids[0]).unwrap();
    let ult = sheet.latest().skills.iter().find(|s| s.kind == "Ultra").unwrap().point;
    let mut traces: std::collections::HashMap<u32, u32> =
        sheet.latest().points.iter().map(|p| (p.id, p.max_level.min(10))).collect();
    traces.insert(ult, 4);
    team[0].traces = Some(traces);
    for r in &mut team[0].relics {
        if r.slot == "sphere" {
            r.main = ("HPAddedRatio".into(), 0.432);
        }
    }
    if let Some(c) = &mut team[0].cone {
        c.level = 50;
        c.promotion = 3;
    }
    let mut roster = team.clone();
    roster.extend([1217, 1014, 1306, 1222, 1511, 1304].into_iter().map(make));
    for b in team.iter_mut().chain(&mut roster) {
        b.assumed = false;
    }
    (team, roster)
}

#[test]
fn retrouve_les_erreurs() {
    use station_core::combat::advice::{Change, Context};
    use station_core::kits::Kits;
    let f = fixtures();
    let d = f.data();
    let kits = Kits::from_json(include_bytes!("../../../src-tauri/catalogue/kits.json")).unwrap();
    let ctx = Context { data: &d, kits: &kits, rotations: &f.rot };
    let r = f.rot.current("moc", 1_798_000_000, 3600).unwrap();
    for ids in [[1308, 1218, 1303, 1203], [1407, 1306, 1413, 1409]] {
        let (team, roster) = faulty(&f, &kits, ids);
        let t0 = std::time::Instant::now();
        let rep = ctx.analyse(&r.nodes[0], &team, &roster).unwrap();
        println!("{} combats en {:?}", rep.tests, t0.elapsed());
        println!("{:.0} AV ({:.0}–{:.0}), but {}", rep.clear, rep.best, rep.worst, rep.goal);
        for a in &rep.advices {
            println!("{:5.1} % {:.2} {:?} {} {:?}", a.gain * 100.0, a.agree, a.effort, a.character, a.change);
        }
        println!("{:?}\n{:?}", rep.plan, rep.findings);
        for a in &rep.allies {
            println!("{} {:.0} % {:?} {:?}", a.id, a.share * 100.0, a.wants, a.gaps);
        }
        let has = |t: fn(&Change) -> bool| rep.advices.iter().any(|a| a.character == ids[0] && t(&a.change));
        assert!(has(|c| matches!(c, Change::Trace { skill, .. } if skill == "ult")), "ultime non signalé");
        assert!(has(|c| matches!(c, Change::ConeLevel { .. })), "niveau du cône non signalé");
        if ids[0] == 1308 {
            assert!(has(|c| matches!(c, Change::MainStat { slot, .. } if slot == "sphere")), "sphère non signalée");
        }
    }
}

/// Répartition d'un compte sur une rotation : temps et cohérence.
#[test]
#[ignore]
fn repartition() {
    use station_core::combat::{advice::Context, builds};
    use station_core::kits::{Kits, Tier};
    let f = fixtures();
    let d = f.data();
    let kits = Kits::from_json(include_bytes!("../../../src-tauri/catalogue/kits.json")).unwrap();
    let ctx = Context { data: &d, kits: &kits, rotations: &f.rot };
    let roster: Vec<Build> = kits
        .pack
        .characters
        .iter()
        .filter(|c| c.id % 3 != 0)
        .filter_map(|c| builds::model(&d, c, Tier::Recommended, None, 3.0))
        .collect();
    for mode in ["moc", "pf", "as", "aa"] {
        let Some(r) = f.rot.current(mode, 1_798_000_000, 3600) else { continue };
        let t0 = std::time::Instant::now();
        let plans = ctx.assign(&r.nodes, &roster, &[], r.nodes.len().min(3));
        println!("{mode} : {} équipes, {:?}", ctx.candidates(&roster, &[]).len(), t0.elapsed());
        for (n, p) in r.nodes.iter().zip(&plans) {
            let t = p.pick.map(|i| &p.ranked[i]);
            let names: Vec<_> = t
                .map(|t| t.team.iter().map(|i| f.cat.character(*i).unwrap().name.clone()).collect())
                .unwrap_or_default();
            println!("  {} : {:?} {:.0}", n.name, names, t.map_or(0.0, |t| t.clear));
        }
    }
}
