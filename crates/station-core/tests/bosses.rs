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
use station_core::combat::setup::{Style, fighter, ConeRef, Data, Fighter, RelicRef};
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
    // FIN=1 : avec le moment des ultimes affiné, comme le combat montré par l'app.
    let style = if var("FIN", 0) == 1 { duel.polish(style, 0.0) } else { style };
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
                let (style, cost) = d.style();
                // FIN=1 : avec le moment des ultimes affiné, comme le combat montré par l'app.
                let style = if var("FIN", 0) == 1 { d.polish(style, cost) } else { style };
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

/// Règles simples valables tout le combat : le gain de chacune seule, puis réunies.
#[test]
#[ignore]
fn regles() {
    use station_core::combat::advice::parallel;
    use station_core::combat::plan::{Plan, When};
    let b = bench(&var("EQUIPE", "1310,1225,1303,1321".to_string()));
    let n = &b.rot.rotations[var("RANG", 0usize)].nodes[var("COMBAT", 0usize)];
    let fight = b.rot.fight(n, n.choices.get(var("CHOIX", 0usize)).copied(), &b.lib);
    let style = Duel { fight: &fight, lib: &b.lib, team: &b.team }.style().0;
    let run = |p: &Plan, from: u64, k: u64| {
        let seeds: Vec<u64> = (from..from + k).collect();
        let l = parallel(&seeds, |&s| {
            let o = Sim::new(&fight, &b.team, &b.lib.names, style, false).with_plan(p).with_dice(s).run();
            (o.cleared, o.time, if o.cleared { 0.5 * (o.clear_time + o.time) } else { fight.limit * (3.0 - (o.useful / o.total_hp.max(1.0)).min(1.0)) })
        });
        let won: Vec<f64> = l.iter().filter(|x| x.0).map(|x| x.1).collect();
        (l.iter().map(|x| x.2).sum::<f64>() / k as f64, won.len() as f64 / k as f64 * 100.0, won.iter().sum::<f64>() / won.len().max(1) as f64)
    };
    let mut rules: Vec<(String, usize, Plan)> = Vec::new();
    for (i, name) in b.names.iter().enumerate() {
        for w in [When::Broken, When::Whole, When::Above(10), When::Above(20), When::Above(35), When::Own] {
            let mut p = Plan::default();
            p.when[i] = Some(w);
            rules.push((format!("{name} ultime {w:?}"), i, p));
        }
        for s in [1u8, 2, 3, 4, 5, 6] {
            let mut p = Plan::default();
            p.spend[i] = Some(s);
            rules.push((format!("{name} compétence dès {s}"), i + 4, p));
        }
    }
    let show = |t: &str, p: &Plan| {
        let (c, w, t2) = run(p, 5001, 400);
        println!("{t:<44} coût {c:7.1} | {w:5.1} % | {t2:6.1} VA");
    };
    show("sans règle", &Plan::default());
    for (t, _, p) in &rules {
        show(t, p);
    }
    // Ajoute la meilleure règle tant qu'elle gagne quelque chose.
    let (mut p, mut c) = (Plan::default(), run(&Plan::default(), 1, 64).0);
    loop {
        let mut top: Option<(f64, Plan, String)> = None;
        for (t, i, r) in &rules {
            let mut q = p.clone();
            if *i < 4 { q.when[*i] = r.when[*i] } else { q.spend[*i - 4] = r.spend[*i - 4] }
            let d = run(&q, 1, 64).0;
            if d < c - 1.0 && top.as_ref().is_none_or(|x| d < x.0) {
                top = Some((d, q, t.clone()));
            }
        }
        let Some((d, q, t)) = top else { break };
        (c, p) = (d, q);
        show(&format!("+ {t}"), &p);
    }
}

/// Rejoue des plans écrits à la main, séparés par « | » : « T0.9=S2 » (10e tour du
/// premier : compétence sur le 3e ennemi), « U0.0=12 » (son 1er ultime attend 12 occasions).
#[test]
#[ignore]
fn essai() {
    use station_core::combat::advice::parallel;
    use station_core::combat::plan::{Plan, Play};
    let b = bench(&var("EQUIPE", "1310,1225,1303,1321".to_string()));
    let n = &b.rot.rotations[var("RANG", 0usize)].nodes[var("COMBAT", 0usize)];
    let fight = b.rot.fight(n, n.choices.get(var("CHOIX", 0usize)).copied(), &b.lib);
    let style = Duel { fight: &fight, lib: &b.lib, team: &b.team }.style().0;
    for text in var("PLANS", String::new()).split('|') {
        let mut p = Plan::default();
        for word in text.split_whitespace() {
            let (key, what) = word[1..].split_once('=').unwrap();
            let (u, k) = key.split_once('.').unwrap();
            let key = (u.parse().unwrap(), k.parse().unwrap());
            if word.starts_with('U') {
                p.ults.entry(key).or_default().wait = what.parse().unwrap();
            } else {
                let o = p.turns.entry(key).or_default();
                o.play = match &what[..1] { "S" => Play::Skill, "B" => Play::Basic, _ => Play::Free };
                o.aim = what[1..].parse().ok();
            }
        }
        let mut line = String::new();
        for (hp, delay) in [(1.0, 1.0), (0.95, 1.0), (1.05, 1.0), (1.0, 0.9)] {
            let style = Style { foe_hp: hp, foe_delay: delay, ..style };
            let seeds: Vec<u64> = (5001..=5400).collect();
            let l = parallel(&seeds, |&s| {
                let o = Sim::new(&fight, &b.team, &b.lib.names, style, false).with_plan(&p).with_dice(s).run();
                (o.cleared, o.time)
            });
            let won: Vec<f64> = l.iter().filter(|x| x.0).map(|x| x.1).collect();
            line += &format!(" | {:3.0} % {:6.0} VA", won.len() as f64 / 4.0, won.iter().sum::<f64>() / won.len().max(1) as f64);
        }
        println!("{line} : {text}");
        if var("FILM", 0) == 1 {
            show(&b, &Sim::new(&fight, &b.team, &b.lib.names, style, true).with_plan(&p).with_dice(5001).run());
        }
    }
}

/// Cherche un plan de jeu plus rapide : RANG, COMBAT, EQUIPE, ESSAIS, TIRAGES.
#[test]
#[ignore]
fn plan() {
    use station_core::combat::advice::parallel;
    use station_core::combat::plan::{Order, Plan, Play};
    let b = bench(&var("EQUIPE", "1310,1225,1303,1321".to_string()));
    let n = &b.rot.rotations[var("RANG", 0usize)].nodes[var("COMBAT", 0usize)];
    let fight = b.rot.fight(n, n.choices.get(var("CHOIX", 0usize)).copied(), &b.lib);
    let duel = Duel { fight: &fight, lib: &b.lib, team: &b.team };
    let style = duel.style().0;
    let play = |p: &Plan, seed: u64, film: bool| Sim::new(&fight, &b.team, &b.lib.names, style, film).with_plan(p).with_dice(seed).run();
    let price = |o: &Outcome| if o.cleared { 0.5 * (o.clear_time + o.time) } else { fight.limit * (3.0 - (o.useful / o.total_hp.max(1.0)).min(1.0)) };
    let seeds: Vec<u64> = (1..=var("TIRAGES", 24)).collect();
    // Chaque décision doit rapporter au moins PRIX : un plan court se retient et s'explique.
    let fee = |p: &Plan| var("PRIX", 3.0) * (p.turns.len() + p.ults.len()) as f64;
    let cost = |p: &Plan, stop: f64| {
        // Les premiers tirages écartent déjà la plupart des mauvais plans.
        let k = seeds.len() / 4;
        let a: f64 = parallel(&seeds[..k], |&s| price(&play(p, s, false))).iter().sum();
        if a / k as f64 + fee(p) > stop * 1.08 {
            return f64::MAX;
        }
        fee(p) + (a + parallel(&seeds[k..], |&s| price(&play(p, s, false))).iter().sum::<f64>()) / seeds.len() as f64
    };
    let judge = |p: &Plan| {
        let fresh: Vec<u64> = (5001..=5400).collect();
        let l = parallel(&fresh, |&s| {
            let o = play(p, s, false);
            (o.cleared, o.time)
        });
        let mut t: Vec<f64> = l.iter().filter(|x| x.0).map(|x| x.1).collect();
        t.sort_by(f64::total_cmp);
        let q = |p: f64| t.get(((t.len() as f64 - 1.0) * p) as usize).copied().unwrap_or(0.0);
        format!("{}/{} ; {:.0} / {:.0} / {:.0}, moyenne {:.1}", t.len(), l.len(), q(0.1), q(0.5), q(0.9), t.iter().sum::<f64>() / t.len().max(1) as f64)
    };
    let none = Plan::default();
    let base = cost(&none, f64::MAX);
    println!("{style:?}\nsans plan {base:.1} | neufs {}", judge(&none));
    let first = play(&none, 1, false);
    let mut rng = var("GERME", 7u64).wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1;
    let mut roll = |n: u64| {
        rng ^= rng << 13;
        rng ^= rng >> 7;
        rng ^= rng << 17;
        (rng >> 11) % n
    };
    let foes = fight.waves.iter().map(|w| w.foes.len()).max().unwrap_or(1) as u64;
    let (mut now, mut at) = (none.clone(), base);
    let (mut top, mut best) = (none.clone(), base);
    let tries = var("ESSAIS", 1500u64);
    for k in 0..tries {
        let mut p = now.clone();
        for _ in 0..1 + roll(3) {
            let u = roll(4) as u8;
            let a = &first.allies[u as usize];
            if roll(5) == 0 && !(p.turns.is_empty() && p.ults.is_empty()) {
                let i = roll((p.turns.len() + p.ults.len()) as u64) as usize;
                if i < p.turns.len() {
                    let key = *p.turns.keys().nth(i).unwrap();
                    p.turns.remove(&key);
                } else {
                    let key = *p.ults.keys().nth(i - p.turns.len()).unwrap();
                    p.ults.remove(&key);
                }
            } else if roll(5) < 3 {
                let o = p.turns.entry((u, roll(a.turns as u64 + 2) as u16)).or_default();
                if roll(3) > 0 {
                    o.play = [Play::Free, Play::Basic, Play::Skill][roll(3) as usize];
                } else {
                    o.aim = [None, Some(roll(foes + 2) as u8)][roll(2) as usize];
                }
            } else {
                let o = p.ults.entry((u, roll(a.ults as u64 + 2) as u16)).or_default();
                o.wait = roll(14) as u8;
            }
        }
        p.turns.retain(|_, o| *o != Order::default());
        p.ults.retain(|_, o| *o != Order::default());
        let heat = 0.012 * base * (1.0 - k as f64 / tries as f64).powi(2);
        let c = cost(&p, at + heat);
        if c < at + heat * (roll(1000) as f64 / 1000.0) {
            (now, at) = (p, c);
            if at < best {
                (top, best) = (now.clone(), at);
            }
        }
        if k % 500 == 499 {
            (now, at) = (top.clone(), best);
        }
    }
    // Ne garder que les décisions qui comptent, avec ce que coûte leur oubli.
    let mut left = true;
    while left {
        left = false;
        for ult in [false, true] {
            for key in if ult { &top.ults } else { &top.turns }.keys().copied().collect::<Vec<_>>() {
                let mut p = top.clone();
                if ult { p.ults.remove(&key) } else { p.turns.remove(&key) };
                let c = cost(&p, f64::MAX);
                if c <= best {
                    (top, best, left) = (p, c, true);
                }
            }
        }
    }
    println!("plan {best:.1} | neufs {}", judge(&top));
    for ult in [false, true] {
        let list = if ult { &top.ults } else { &top.turns };
        for (key, o) in list {
            let mut p = top.clone();
            if ult { p.ults.remove(key) } else { p.turns.remove(key) };
            println!("  {} {} n° {} : {o:?} ; sans : {:+.1}", b.names[key.0 as usize], if ult { "ultime" } else { "tour" }, key.1 + 1, cost(&p, f64::MAX) - best);
        }
    }
    println!("{}", serde_json::to_string(&(top.turns.iter().collect::<Vec<_>>(), top.ults.iter().collect::<Vec<_>>())).unwrap());
    if var("FILM", 1) == 1 {
        for p in [&none, &top] {
            println!("=====");
            show(&b, &play(p, 5001, true));
        }
    }
}
