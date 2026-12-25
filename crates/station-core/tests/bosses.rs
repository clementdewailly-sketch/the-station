//! Les boss joués d'après leurs scripts : outils de contrôle, à lancer à la main.
//!
//! DONNEES : dossier contenant rotations.json et comportements.json.

use std::sync::Arc;

use station_core::catalogue::Catalogue;
use station_core::combat::book::Book;
use station_core::combat::live::Duel;
use station_core::combat::engine::{Outcome, Sim};
use station_core::combat::lang::{parse, Library, Stat};
use station_core::combat::rotations::Rotations;
use station_core::combat::setup::{fighter, ConeRef, Data, Fighter, RelicRef};
use station_core::combat::{builds, team};
use station_core::kits::{Kits, Tier};
use station_core::complement::Complement;
use station_core::sheets::Sheets;

/// Stat de la fiche, sans les effets de combat.
fn stat(f: &Fighter, key: &str) -> f64 {
    let (b, a) = (&f.statics, |s: Stat| f.statics.add[s as usize]);
    match key {
        "HPDelta" => b.base_hp * (1.0 + a(Stat::HpP)) + a(Stat::Hp),
        "AttackDelta" => b.base_atk * (1.0 + a(Stat::AtkP)) + a(Stat::Atk),
        "DefenceDelta" => b.base_def * (1.0 + a(Stat::DefP)) + a(Stat::Def),
        "SpeedDelta" => b.base_spd * (1.0 + a(Stat::SpdP)) + a(Stat::Spd),
        "CriticalChanceBase" => a(Stat::Cr),
        "CriticalDamageBase" => a(Stat::Cd),
        _ => panic!("{key}"),
    }
}

struct Bench {
    lib: Library,
    rot: Rotations,
    team: Vec<Fighter>,
    names: Vec<String>,
}

fn var<T: std::str::FromStr>(k: &str, d: T) -> T {
    std::env::var(k).ok().and_then(|x| x.parse().ok()).unwrap_or(d)
}

fn bench(ids: &str) -> Bench {
    let dir = var("DONNEES", concat!(env!("CARGO_MANIFEST_DIR"), "/../../src-tauri/catalogue").to_string());
    let news = Complement::from_json(include_bytes!("../../../src-tauri/catalogue/complement.json")).unwrap();
    let mut pack = serde_json::from_slice(include_bytes!("../../../src-tauri/catalogue/fr.json")).unwrap();
    news.fill_pack(&mut pack);
    let mut sheets = serde_json::from_slice(include_bytes!("../../../src-tauri/catalogue/fiches.json")).unwrap();
    news.fill_sheets(&mut sheets);
    let (cat, sheets) = (Catalogue::new(pack), Sheets::new(sheets));
    let kits = Kits::from_json(include_bytes!("../../../src-tauri/catalogue/kits.json")).unwrap();
    let lib = parse(include_str!("../../../src-tauri/catalogue/combat.txt")).unwrap_or_else(|e| panic!("{e}"));
    let mut rot = Rotations::from_json(&std::fs::read(format!("{dir}/rotations.json")).unwrap()).unwrap();
    rot.book = Some(Arc::new(Book::from_json(&std::fs::read(format!("{dir}/comportements.json")).unwrap()).unwrap()));
    let d = Data { catalogue: &cat, sheets: &sheets, library: &lib, skills: &rot.skills, elation: &rot.elation };
    let ids: Vec<u32> = ids.split(',').map(|x| x.parse().unwrap()).collect();
    let q = var("QUALITE", 4.0);
    let real: serde_json::Value = std::env::var("BUILDS").map_or(serde_json::json!({}), |f| serde_json::from_slice(&std::fs::read(f).unwrap()).unwrap());
    let team = ids
        .iter()
        .map(|i| {
            let k = kits.character(*i).unwrap();
            // CONES=5 : le premier cône conseillé, souvent la signature, comme les joueurs relevés.
            let cone = k.kits.iter().find(|k| k.tier == Tier::Expert).or(k.kits.last()).and_then(|k| k.cones.first());
            let cone = cone.copied().filter(|_| var("CONES", 4) == 5);
            let mut m = builds::model(&d, k, Tier::Expert, cone, q).unwrap();
            if var("CONES", 4) == 5 {
                let v = sheets.character(*i).unwrap().latest();
                m.traces = Some(v.points.iter().map(|p| (p.id, p.max_level.min(if p.max_level > 6 { 10 } else { 6 }))).collect());
            }
            // BUILDS=fichier : équipement relevé dans un vrai combat, par personnage.
            if let Some(r) = real.get(&i.to_string()) {
                m.eidolon = r["eidolon"].as_u64().unwrap_or(0) as u32;
                m.ex = r["ex"].as_bool().unwrap_or(false);
                if let Ok(c) = serde_json::from_value::<ConeRef>(r["cone"].clone()) {
                    m.cone = Some(c);
                }
                if let Ok(x) = serde_json::from_value::<Vec<RelicRef>>(r["relics"].clone()) {
                    m.relics = x;
                }
                if let Ok(x) = serde_json::from_value::<Vec<(u32, u32)>>(r["traces"].clone()) {
                    m.traces = Some(x.into_iter().collect());
                }
                if let Some(set) = r["planar"].as_u64() {
                    m.relics.iter_mut().filter(|x| x.slot == "sphere" || x.slot == "rope").for_each(|x| x.set_id = set as u32);
                }
                // Stats finales connues : l'écart passe par un bonus fixe.
                let want: std::collections::HashMap<String, f64> = serde_json::from_value(r["final"].clone()).unwrap_or_default();
                for (key, goal) in want {
                    let now = stat(&fighter(&d, &m).unwrap(), &key);
                    m.relics[0].subs.push((key, goal - now));
                }
            }
            let f = fighter(&d, &m).unwrap();
            if var("STATS", 0) == 1 {
                let l: Vec<_> = ["SpeedDelta", "HPDelta", "AttackDelta", "DefenceDelta", "CriticalChanceBase", "CriticalDamageBase"].iter().map(|k| format!("{k} {:.3}", stat(&f, k))).collect();
                println!("{i} E{} cône {:?} {}", m.eidolon, m.cone.as_ref().map(|c| (c.id, c.rank)), l.join(" "));
            }
            f
        })
        .collect();
    let names = ids.iter().map(|i| cat.character(*i).unwrap().name.clone()).collect();
    Bench { lib, rot, team, names }
}

fn show(b: &Bench, o: &Outcome) {
    let name = |f: &station_core::combat::engine::Frame, u: usize| {
        f.state.iter().find(|s| s.unit == u).map_or(format!("#{u}"), |s| {
            if s.foe > 0 {
                match b.rot.monsters.get(&s.foe) {
                    Some(m) => format!("{}#{u}", m.name),
                    None => format!("<{}>#{u}", s.foe),
                }
            } else {
                b.names.get(u).cloned().unwrap_or(format!("allié#{u}"))
            }
        })
    };
    let mut before = std::collections::HashMap::<usize, (String, std::collections::BTreeSet<String>)>::new();
    let mut last_wait = std::collections::HashMap::<usize, f64>::new();
    for f in &o.film {
        let mut hits = std::collections::BTreeMap::<usize, (f64, usize)>::new();
        for h in &f.blows {
            let e = hits.entry(h.to).or_default();
            e.0 += h.dmg;
            e.1 += 1;
        }
        let hits: Vec<_> = hits.iter().map(|(u, (d, n))| format!("{} {:.0}k×{n}", name(f, *u), d / 1000.0)).collect();
        let marks: Vec<_> = f.marks.iter().map(|(k, u, v)| format!("{k} {} {v:.0}", name(f, *u))).collect();
        let life: Vec<_> = f.state.iter().filter(|s| s.foe == 0).map(|s| format!("{:.0}", 100.0 * s.hp / s.max_hp)).collect();
        let power: Vec<_> = f.state.iter().filter(|s| s.foe == 0).map(|s| format!("{:.0}", s.energy)).collect();
        println!("{:6.1} {:<6} {} « {} » SP{:.1} P{:.0} [{}] E[{}] {} | {}", f.at, f.kind, name(f, f.who), f.label, f.sp, f.punch, life.join(" "), power.join(" "), hits.join(", "), marks.join(", "));
        // COUPS=1 : base, multiplicateur, bonus, critique, défense, résistance, fragilité, robustesse, divers.
        if var("COUPS", 0) == 1 {
            for h in &f.blows {
                let p: Vec<_> = h.parts.iter().map(|p| format!("{p:.4}")).collect();
                println!("      » {} sur {} {:.0} {} [{}]", name(f, h.from), name(f, h.to), h.dmg, h.scale, p.join(" "));
            }
        }
        for s in &f.state {
            let fx: std::collections::BTreeSet<String> = s.effects.iter().map(|e| format!("{}:{}", e.0, e.1)).collect();
            let line = format!(
                "{:.0}% rob {:.0}/{:.0}{} v{:.0}", 100.0 * s.hp / s.max_hp, s.tough, s.max_tough,
                if s.broken { " BRISÉ" } else { "" }, s.speed
            );
            let old = before.insert(s.unit, (line.clone(), fx.clone())).unwrap_or_default();
            let plus: Vec<_> = fx.difference(&old.1).cloned().collect();
            let less: Vec<_> = old.1.difference(&fx).cloned().collect();
            let w = last_wait.insert(s.unit, s.wait).unwrap_or(0.0);
            if s.foe > 0 && (line != old.0 || !plus.is_empty() || !less.is_empty()) {
                println!("           {} {line} av {w:.0}→{:.0} +{plus:?} -{less:?}", name(f, s.unit), s.wait);
            } else if s.foe == 0 {
                let p: Vec<_> = plus.iter().filter(|x| x.starts_with('M') || x.contains("Monster")).collect();
                if !p.is_empty() {
                    println!("           {} +{p:?}", name(f, s.unit));
                }
            }
        }
    }
}

/// Tous les combats en cours, avec quelques équipes : bilan ligne par ligne.
#[test]
#[ignore]
fn tour() {
    let teams = var("EQUIPES", "1015,1306,1508,1217;1407,1306,1413,1409;1308,1218,1303,1203".to_string());
    for t in teams.split(';') {
        let b = bench(t);
        println!("== {}", b.names.join(", "));
        for r in &b.rot.rotations {
            for n in &r.nodes {
                let mut fight = b.rot.fight(n, n.choices.get(var("CHOIX", 0usize)).copied(), &b.lib);
                let book = fight.book.take();
                let old = team::Bench::new(&fight, &b.lib).play(&b.team).unwrap();
                fight.book = book;
                let t0 = std::time::Instant::now();
                let mean = Sim::new(&fight, &b.team, &b.lib.names, old.style, false).run();
                let one = t0.elapsed();
                let k = var("COMBATS", 40);
                let l: Vec<Outcome> = (1..=k)
                    .map(|s| Sim::new(&fight, &b.team, &b.lib.names, old.style, false).with_dice(s).run())
                    .collect();
                let won = l.iter().filter(|o| o.cleared).count();
                let mut snags: Vec<_> = l.iter().chain([&mean]).flat_map(|o| o.snags.clone()).collect();
                snags.sort();
                snags.dedup();
                let time = |o: &Outcome| if o.cleared { o.time } else { -100.0 * o.useful / o.total_hp };
                println!(
                    "{} {} {:<28} avant {:5.0} | {:5.0} gagnés {won}/{k} tombés {:.1} {one:.1?} {snags:?} {:?}",
                    r.mode, r.id, n.name, old.clear, time(&mean),
                    l.iter().flat_map(|o| &o.allies).filter(|a| a.lowest_hp <= 0.0).count() as f64 / k as f64,
                    n.waves.iter().map(|w| w.foes.iter().map(|f| b.rot.monsters[&f.0].name.as_str()).collect::<Vec<_>>()).collect::<Vec<_>>()
                );
            }
        }
    }
}

/// Un combat raconté : RANG (de la rotation), COMBAT, GRAINE (0 : moyenne), EQUIPE.
#[test]
#[ignore]
fn recit() {
    let b = bench(&var("EQUIPE", "1015,1306,1508,1217".to_string()));
    let r = &b.rot.rotations[var("RANG", 0usize)];
    let n = &r.nodes[var("COMBAT", 0usize)];
    let fight = b.rot.fight(n, n.choices.get(var("CHOIX", 0usize)).copied(), &b.lib);
    // Par défaut la façon de jouer de l'app ; RAPIDE=1 : celle des combats moyens.
    let duel = Duel { fight: &fight, lib: &b.lib, team: &b.team };
    let style = if var("RAPIDE", 0) == 1 { team::Bench::new(&fight, &b.lib).play(&b.team).unwrap().style } else { duel.style().0 };
    // COMBATS=n : seulement le bilan de n combats.
    if var("COMBATS", 0u64) > 0 {
        let l = duel.many(style, 1000..=999 + var("COMBATS", 0u64));
        let mut t: Vec<f64> = l.iter().filter(|b| b.won).map(|b| b.time).collect();
        t.sort_by(f64::total_cmp);
        let q = |p: f64| t.get(((t.len() as f64 - 1.0) * p) as usize).copied().unwrap_or(0.0);
        println!("gagnés {}/{} ; {:.0} / {:.0} / {:.0} / {:.0} (min, 10 %, médiane, 90 %) ; {style:?}", t.len(), l.len(), q(0.0), q(0.1), q(0.5), q(0.9));
        return;
    }
    let mut sim = Sim::new(&fight, &b.team, &b.lib.names, style, true);
    if var("GRAINE", 0) > 0 {
        sim = sim.with_dice(var("GRAINE", 0));
    }
    let o = sim.run();
    show(&b, &o);
    println!("{} {:.0} {:.0}/{:.0} {:?}", o.cleared, o.time, o.useful, o.total_hp, o.snags);
}

/// Comme `tour`, avec la façon de jouer cherchée sur de vrais tirages.
#[test]
#[ignore]
fn joute() {
    let teams = var("EQUIPES", "1501,1511,1502,1503".to_string());
    for t in teams.split(';') {
        let b = bench(t);
        println!("== {}", b.names.join(", "));
        for r in &b.rot.rotations {
            for n in &r.nodes {
                let fight = b.rot.fight(n, n.choices.get(var("CHOIX", 0usize)).copied(), &b.lib);
                let d = Duel { fight: &fight, lib: &b.lib, team: &b.team };
                let t0 = std::time::Instant::now();
                let style = d.style().0;
                let search = t0.elapsed();
                let k = var("COMBATS", 40);
                let l = d.many(style, 1000..=999 + k);
                let won: Vec<_> = l.iter().filter(|b| b.won).map(|b| b.time).collect();
                println!(
                    "{} {} {:<28} {:5.0} | {:5.0} gagnés {}/{k} tombés {:.1} {search:.1?} carry {} reserve {} hold {} finish {}",
                    r.mode, r.id, n.name, 0.0,
                    if won.is_empty() { -100.0 * l.iter().map(|b| b.done).sum::<f64>() / k as f64 } else { won.iter().sum::<f64>() / won.len() as f64 },
                    won.len(),
                    l.iter().map(|b| b.falls.len()).sum::<usize>() as f64 / k as f64,
                    style.carry, style.reserve, style.hold, style.finish
                );
            }
        }
    }
}

/// Le compte rendu complet, tel que l'app l'affiche.
#[test]
#[ignore]
fn direct() {
    let ids = var("EQUIPE", "1501,1511,1502,1503".to_string());
    let b = bench(&ids);
    let ids: Vec<u32> = ids.split(',').map(|x| x.parse().unwrap()).collect();
    let r = &b.rot.rotations[var("RANG", 0usize)];
    let t = std::time::Instant::now();
    let l = station_core::combat::live::live(&b.rot, &b.lib, &r.nodes[var("COMBAT", 0usize)], &ids, &b.team);
    println!("{:?} ; {}/{} {:?} {:?} propre {} pertes {:?}", t.elapsed(), l.wins, l.fights, l.times, l.bars, l.clean, l.done);
    for s in &l.team {
        println!("{} tombe {:.0} % : {:?}", s.id, 100.0 * s.falls, s.killers);
    }
    for f in l.foes.values() {
        println!("{} {} {:?}", f.name, f.icon, f.gaps);
    }
    let json = serde_json::to_string(&l).unwrap();
    println!("film de {} étapes, {} Ko", l.film.len(), json.len() / 1024);
    if let Ok(p) = std::env::var("SORTIE") {
        std::fs::write(p, json).unwrap();
    }
}

/// Stats hors combat des builds types : EQUIPE, QUALITE, CONES.
#[test]
#[ignore]
fn fiche() {
    let b = bench(&var("EQUIPE", "1407,1409,1413,1415".to_string()));
    for (f, n) in b.team.iter().zip(&b.names) {
        let s = &f.statics;
        let a = |x: station_core::combat::lang::Stat| s.add[x as usize];
        use station_core::combat::lang::Stat::*;
        println!(
            "{n} : PV {:.0} ATQ {:.0} DÉF {:.0} VIT {:.0} CRIT {:.0}/{:.0} RUPT {:.0} dégâts {:.0}",
            s.base_hp * (1.0 + a(HpP)) + a(Hp), s.base_atk * (1.0 + a(AtkP)) + a(Atk), s.base_def * (1.0 + a(DefP)) + a(Def),
            s.base_spd * (1.0 + a(SpdP)) + a(Spd), 100.0 * a(Cr), 100.0 * a(Cd), 100.0 * a(Be), 100.0 * a(Dmg)
        );
    }
}
