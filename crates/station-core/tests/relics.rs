//! Optimisation des reliques : probabilités, notes, répartition, lieux.

use std::collections::{HashMap, HashSet};

use station_core::catalogue::{Catalogue, Slot};
use station_core::combat::builds::main_choices;
use station_core::combat::lang::{parse, Library};
use station_core::combat::rotations::Rotations;
use station_core::combat::setup::{Build, Data};
use station_core::enka::Relic;
use station_core::kits::Kits;
use station_core::relics::value::{roll_values, set_stats, Profile, Rank, Rel};
use station_core::relics::{dist, from_input, judge_one, report, Account, Piece, RelicInput, Report, Verdict, SLOTS, SUBS};
use station_core::sheets::Sheets;

struct Fixtures {
    cat: Catalogue,
    sheets: Sheets,
    lib: Library,
    rot: Rotations,
    kits: Kits,
}

fn fixtures() -> Fixtures {
    Fixtures {
        cat: Catalogue::from_json(include_bytes!("../../../src-tauri/catalogue/fr.json")).unwrap(),
        sheets: Sheets::from_json(include_bytes!("../../../src-tauri/catalogue/fiches.json")).unwrap(),
        lib: parse(include_str!("../../../src-tauri/catalogue/combat.txt")).unwrap(),
        rot: Rotations::from_json(include_bytes!("../../../src-tauri/catalogue/rotations.json")).unwrap(),
        kits: Kits::from_json(include_bytes!("../../../src-tauri/catalogue/kits.json")).unwrap(),
    }
}

impl Fixtures {
    fn data(&self) -> Data<'_> {
        Data { catalogue: &self.cat, sheets: &self.sheets, library: &self.lib, skills: &self.rot.skills, elation: &self.rot.elation }
    }
}

struct Rng(u64);

impl Rng {
    fn next(&mut self) -> f64 {
        self.0 = self.0.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        (self.0 >> 33) as f64 / (1u64 << 31) as f64
    }
    fn pick(&mut self, n: usize) -> usize {
        ((self.next() * n as f64) as usize).min(n - 1)
    }
}

/// Relique tirée comme en jeu, montée à `level`.
fn drop(cat: &Catalogue, rng: &mut Rng, set: u32, slot: Slot, main: &str, level: u32) -> Relic {
    let piece = cat.pack.relics.iter().find(|p| p.set_id == set && p.slot == slot && p.rarity == 5).unwrap();
    let group = &cat.pack.sub_affixes.iter().find(|g| g.id == piece.sub_group).unwrap().affixes;
    let mut got: Vec<(usize, u32, u32)> = Vec::new();
    let line = |rng: &mut Rng, got: &mut Vec<(usize, u32, u32)>| loop {
        let mut x = rng.next() * 100.0;
        let i = (0..12).find(|i| { x -= dist::LINE_WEIGHTS[*i]; x < 0.0 }).unwrap_or(11);
        if SUBS[i] != main && !got.iter().any(|g| g.0 == i) {
            got.push((i, 1, rng.pick(3) as u32));
            break;
        }
    };
    for _ in 0..if rng.next() < 0.2 { 4 } else { 3 } {
        line(rng, &mut got);
    }
    for _ in 0..level / 3 {
        if got.len() < 4 {
            line(rng, &mut got);
        } else {
            let i = rng.pick(4);
            got[i].1 += 1;
            got[i].2 += rng.pick(3) as u32;
        }
    }
    let subs = got
        .iter()
        .map(|(i, r, s)| {
            let a = group.iter().find(|a| a.property == SUBS[*i]).unwrap();
            station_core::enka::SubStat { property: a.property.clone(), value: a.base * *r as f64 + a.step * *s as f64, rolls: *r, steps: *s }
        })
        .collect();
    let value = station_core::combat::builds::main_value(cat, slot, 5, level, main).unwrap();
    Relic { piece_id: piece.id, set_id: set, slot, rarity: 5, level, main: station_core::enka::Stat { property: main.into(), value }, subs }
}

/// Compte plausible : reliques des bons ensembles, prises au hasard, avec des
/// restes dans le sac.
fn account(f: &Fixtures, ids: &[u32], bag: usize) -> (Account, Vec<(Option<u32>, Relic)>) {
    let mut rng = Rng(7);
    let mut relics = Vec::new();
    for id in ids {
        let kit = f.kits.character(*id).unwrap().kits.last().unwrap();
        let set = kit.sets.iter().find(|s| s.len() == 1).unwrap_or(&kit.sets[0])[0];
        for slot in SLOTS {
            let main = match slot {
                Slot::Head => "HPDelta".to_string(),
                Slot::Hands => "AttackDelta".to_string(),
                s if rng.next() < 0.75 => kit.mains.of(s)[0].clone(),
                s => { let m = main_choices(&f.cat, s); m[rng.pick(m.len())].clone() }
            };
            let set = if matches!(slot, Slot::Sphere | Slot::Rope) { kit.ornaments[0] } else { set };
            let level = if rng.next() < 0.8 { 15 } else { 12 };
            relics.push((Some(*id), drop(&f.cat, &mut rng, set, slot, &main, level)));
        }
    }
    for _ in 0..bag {
        let farm = &f.kits.pack.farms[rng.pick(f.kits.pack.farms.len())];
        let slot = SLOTS[if farm.planar { 4 + rng.pick(2) } else { rng.pick(4) }];
        let m = main_choices(&f.cat, slot);
        let level = [0, 0, 0, 3, 15][rng.pick(5)];
        let main = m[rng.pick(m.len())].clone();
        let set = farm.sets[rng.pick(2)];
        relics.push((None, drop(&f.cat, &mut rng, set, slot, &main, level)));
    }
    let pieces = relics.iter().enumerate().map(|(i, (o, r))| Piece::of(format!("r{i}"), *o, r)).collect();
    let builds = ids
        .iter()
        .map(|id| Build { character: *id, level: 80, promotion: 6, ..Default::default() })
        .collect();
    (Account { builds, pieces, ranks: HashMap::new(), played: HashSet::new() }, relics)
}

const TEAM: [u32; 12] = [1310, 1407, 1408, 1005, 1225, 1303, 1301, 1101, 1217, 1212, 1006, 1409];

fn check(r: &Report, a: &Account) {
    let mut used = HashSet::new();
    for c in &r.characters {
        assert!((0.0..=100.0).contains(&c.now) && (0.0..=100.0).contains(&c.after), "{c:?}");
        for x in &c.changes {
            assert!(used.insert(x.relic.clone()), "{} donnée deux fois", x.relic);
            let p = a.pieces.iter().find(|p| p.id == x.relic).unwrap();
            assert_eq!(p.slot, x.slot);
            assert_ne!(p.owner, Some(c.id));
        }
    }
    assert_eq!(r.relics.len(), a.pieces.len());
}

#[test]
fn les_probabilites_suivent_le_tirage() {
    let f = fixtures();
    let mut w = [0.0; 12];
    (w[4], w[6], w[7], w[8]) = (0.75, 1.0, 1.0, 1.0);
    let d = dist::fresh(&w, Some(8));
    let rolls = roll_values(&f.cat);
    let mut rng = Rng(3);
    let n = 40_000;
    let got: Vec<f64> = (0..n)
        .map(|_| {
            let r = drop(&f.cat, &mut rng, 104, Slot::Body, "CriticalDamageBase", 15);
            let subs: Vec<_> = r.subs.iter().map(|s| (s.property.clone(), s.value)).collect();
            let x = Rel::new(&f.cat, &rolls, 104, Slot::Body, 5, 15, "CriticalDamageBase", &subs);
            w.iter().zip(x.now).map(|(w, j)| w * j).sum()
        })
        .collect();
    let mean = got.iter().sum::<f64>() / n as f64;
    assert!((mean - d.mean()).abs() < 0.03, "{mean} contre {}", d.mean());
    for x in [1.0, 3.0, 5.0, 6.0] {
        let share = got.iter().filter(|g| **g > x + 0.03).count() as f64 / n as f64;
        assert!((share - d.above(x)).abs() < 0.03, "au-dessus de {x} : {share} contre {}", d.above(x));
    }
    assert!((d.above(-1.0) - 1.0).abs() < 1e-9);
}

/// La moyenne annoncée pour une relique à monter est bien celle du hasard.
#[test]
fn la_moyenne_attendue_est_juste() {
    let f = fixtures();
    let rolls = roll_values(&f.cat);
    let mut w = [0.0; 12];
    (w[1], w[4], w[7], w[8]) = (0.3, 0.75, 1.0, 1.0);
    for subs in [
        vec![("CriticalChanceBase", 0.0291), ("HPDelta", 38.0), ("SpeedDelta", 2.3)],
        vec![("CriticalChanceBase", 0.0291), ("HPDelta", 38.0), ("SpeedDelta", 2.3), ("AttackDelta", 19.0)],
    ] {
        let subs: Vec<_> = subs.into_iter().map(|(p, v)| (p.to_string(), v)).collect();
        let r = Rel::new(&f.cat, &rolls, 104, Slot::Head, 5, 0, "HPDelta", &subs);
        let have: f64 = w.iter().zip(r.now).map(|(w, j)| w * j).sum();
        let full: f64 = w.iter().zip(r.full).map(|(w, j)| w * j).sum();
        let d = dist::onward(&w, Some(0), &r.lines, have, r.left, r.scale);
        assert!((d.mean() - full).abs() < 0.05, "{} contre {full}", d.mean());
    }
}

#[test]
fn la_repartition_ne_fait_jamais_moins_bien() {
    let f = fixtures();
    let d = f.data();
    let (mut a, _) = account(&f, &TEAM, 80);
    let r = report(&d, &f.kits, &a);
    check(&r, &a);
    let total = |r: &Report| (r.characters.iter().map(|c| c.now).sum::<f64>(), r.characters.iter().map(|c| c.after).sum::<f64>());
    let (now, after) = total(&r);
    assert!(after > now + 5.0, "{now} puis {after}");

    // Appliquée, elle n'a presque plus rien à améliorer.
    for c in &r.characters {
        for x in &c.changes {
            if let Some(old) = &x.old {
                a.pieces.iter_mut().find(|p| p.id == *old).unwrap().owner = None;
            }
        }
    }
    for c in &r.characters {
        for x in &c.changes {
            a.pieces.iter_mut().find(|p| p.id == x.relic).unwrap().owner = Some(c.id);
        }
    }
    let again = report(&d, &f.kits, &a);
    check(&again, &a);
    let (now2, after2) = total(&again);
    assert!((now2 - after).abs() < 0.5, "{after} annoncé, {now2} obtenu");
    assert!(after2 - now2 < 6.0, "{now2} puis {after2}");

    // Un personnage verrouillé garde tout ; un prioritaire y gagne.
    a.ranks.insert(1310, Rank::Locked);
    a.ranks.insert(1407, Rank::First);
    let r = report(&d, &f.kits, &a);
    check(&r, &a);
    let locked: HashSet<_> = a.pieces.iter().filter(|p| p.owner == Some(1310)).map(|p| p.id.clone()).collect();
    assert!(r.characters.iter().find(|c| c.id == 1310).unwrap().changes.is_empty());
    assert!(r.characters.iter().flat_map(|c| &c.changes).all(|x| !locked.contains(&x.relic)));
}

#[test]
fn une_seule_relique_ou_aucune() {
    let f = fixtures();
    let d = f.data();
    let empty = Account { builds: vec![], pieces: vec![], ranks: HashMap::new(), played: HashSet::new() };
    let r = report(&d, &f.kits, &empty);
    assert!(r.characters.is_empty() && r.relics.is_empty() && r.crafts.is_empty());
    let (mut a, _) = account(&f, &[1310, 1407], 0);
    a.pieces.truncate(1);
    let r = report(&d, &f.kits, &a);
    assert_eq!(r.unknown, [1407]);
    check(&r, &a);
}

#[test]
fn les_verdicts_sont_coherents() {
    let f = fixtures();
    let d = f.data();
    let (a, _) = account(&f, &TEAM, 150);
    let r = report(&d, &f.kits, &a);
    let given: HashSet<_> = r.characters.iter().flat_map(|c| c.changes.iter().map(|x| x.relic.clone())).collect();
    for j in &r.relics {
        assert_eq!(j.verdict == Verdict::Give, given.contains(&j.id), "{j:?}");
        if j.verdict == Verdict::Salvage {
            assert!(j.to.is_none() && !j.best.iter().any(|b| b.set_ok && b.main_ok && b.full >= 60.0), "{j:?}");
        }
        if j.verdict == Verdict::Level {
            assert!(j.unfinished);
        }
    }
    let n = |v: Verdict| r.relics.iter().filter(|j| j.verdict == v).count();
    assert!(n(Verdict::Salvage) > 40, "{} à recycler", n(Verdict::Salvage));
    assert!(n(Verdict::Level) > 5);
}

#[test]
fn les_lieux_servent_ceux_qui_en_ont_besoin() {
    let f = fixtures();
    let d = f.data();
    assert!(f.kits.pack.farms.len() >= 29);
    let (a, _) = account(&f, &[1407, 1310], 0);
    let r = report(&d, &f.kits, &a);
    assert_eq!(r.places[0].worth, 100.0);
    for p in r.places.iter().filter(|p| p.worth > 0.0) {
        assert!(p.chance > 0.0 && p.chance < 1.0 && !p.who.is_empty(), "{p:?}");
        for w in &p.who {
            let kit = f.kits.character(w.id).unwrap().kits.last().unwrap();
            assert!(p.sets.iter().any(|s| kit.ornaments.contains(s) || kit.sets.iter().flatten().any(|x| x == s)));
        }
    }
    assert!(!r.crafts.is_empty());
}

#[test]
fn la_note_suit_la_qualite() {
    let f = fixtures();
    let d = f.data();
    let rolls = roll_values(&f.cat);
    let bonus = set_stats(&f.lib);
    assert!(bonus[&114].iter().any(|b| (b.1 - 0.06).abs() < 1e-9), "vitesse du Messager");
    let b = Build { character: 1408, level: 80, promotion: 6, ..Default::default() };
    let p = Profile::new(&d, f.kits.character(1408).unwrap(), &b, &bonus, &rolls).unwrap();
    let note = |main: &str, subs: &[(&str, f64)]| {
        let subs: Vec<_> = subs.iter().map(|(p, v)| (p.to_string(), *v)).collect();
        let r = Rel::new(&f.cat, &rolls, 126, Slot::Body, 5, 15, main, &subs);
        p.note(&r, p.useful(&r.now))
    };
    let great = note("CriticalChanceBase", &[("CriticalDamageBase", 0.24), ("SpeedDelta", 4.6), ("AttackAddedRatio", 0.077), ("HPDelta", 38.0)]);
    let poor = note("CriticalChanceBase", &[("DefenceDelta", 60.0), ("HPAddedRatio", 0.077), ("StatusResistanceBase", 0.077), ("HPDelta", 38.0)]);
    let wrong = note("DefenceAddedRatio", &[("CriticalDamageBase", 0.24), ("SpeedDelta", 4.6), ("AttackAddedRatio", 0.077), ("HPDelta", 38.0)]);
    assert!(great > 85.0 && poor < 5.0 && wrong < 5.0, "{great} {poor} {wrong}");
}

#[test]
fn la_saisie_retrouve_les_jets_ou_refuse() {
    let f = fixtures();
    let mut x = RelicInput {
        set_id: 126,
        slot: Slot::Body,
        rarity: 5,
        level: 0,
        main: "CriticalChanceBase".into(),
        subs: vec![("CriticalDamageBase".into(), 0.058), ("SpeedDelta".into(), 2.0), ("HPDelta".into(), 38.0)],
    };
    let r = from_input(&f.cat, &x).unwrap();
    assert_eq!(r.subs.iter().map(|s| s.rolls).collect::<Vec<_>>(), [1, 1, 1]);
    x.subs[0].1 = 0.09;
    assert!(from_input(&f.cat, &x).is_err());
    x.subs[0].1 = 0.058;
    x.level = 15;
    assert!(from_input(&f.cat, &x).is_err(), "trois sous-stats à +15");
    x.main = "SpeedDelta".into();
    assert!(from_input(&f.cat, &x).is_err());

    // Toute relique possible en jeu est acceptée telle que le jeu l'affiche.
    let mut rng = Rng(11);
    for i in 0..400 {
        let level = [0, 3, 6, 12, 15][i % 5];
        let r = drop(&f.cat, &mut rng, 126, Slot::Feet, "SpeedDelta", level);
        let subs = r
            .subs
            .iter()
            .map(|s| {
                let unit = if matches!(s.property.as_str(), "HPDelta" | "AttackDelta" | "DefenceDelta") { 1.0 } else { 1000.0 };
                (s.property.clone(), (s.value * unit + 1e-6).floor() / unit)
            })
            .collect();
        let input = RelicInput { set_id: 126, slot: Slot::Feet, rarity: 5, level, main: "SpeedDelta".into(), subs };
        let back = from_input(&f.cat, &input).unwrap_or_else(|e| panic!("{e} : {input:?}"));
        assert_eq!(back.piece_id, r.piece_id);
    }
}

#[test]
fn une_nouvelle_relique_est_jugee() {
    let f = fixtures();
    let d = f.data();
    let (a, _) = account(&f, &TEAM, 0);
    let mut x = RelicInput {
        set_id: 126,
        slot: Slot::Head,
        rarity: 5,
        level: 15,
        main: "HPDelta".into(),
        subs: vec![
            ("CriticalDamageBase".into(), 0.207),
            ("CriticalChanceBase".into(), 0.087),
            ("SpeedDelta".into(), 2.3),
            ("AttackAddedRatio".into(), 0.038),
        ],
    };
    let judge = |x: &RelicInput| judge_one(&d, &f.kits, &a, &Piece::of("neuve".into(), None, &from_input(&f.cat, x).unwrap()));
    let j = judge(&x);
    assert_eq!((j.verdict, j.to), (Verdict::Give, Some(1408)), "{j:?}");
    x.set_id = 106;
    x.subs = vec![("DefenceDelta".into(), 97.0), ("HPAddedRatio".into(), 0.038), ("StatusResistanceBase".into(), 0.077), ("StatusProbabilityBase".into(), 0.038)];
    let j = judge(&x);
    assert_eq!(j.verdict, Verdict::Salvage, "{j:?}");
}

/// Temps de calcul sur un gros compte, et aperçu lisible.
#[test]
#[ignore]
fn gros_compte() {
    let f = fixtures();
    let d = f.data();
    let ids: Vec<u32> = f.kits.pack.characters.iter().map(|c| c.id).filter(|i| *i < 8000 && i % 4 != 0).collect();
    let (a, _) = account(&f, &ids, 900);
    for _ in 0..2 {
        let t = std::time::Instant::now();
        let r = report(&d, &f.kits, &a);
        println!("{} personnages, {} reliques : {:?}", ids.len(), a.pieces.len(), t.elapsed());
        let n = |v: Verdict| r.relics.iter().filter(|j| j.verdict == v).count();
        for v in [Verdict::Give, Verdict::Keep, Verdict::Level, Verdict::Replace, Verdict::Reserve, Verdict::Salvage] {
            println!("  {v:?} {}", n(v));
        }
        println!("  {:.1} -> {:.1}", r.characters.iter().map(|c| c.now).sum::<f64>(), r.characters.iter().map(|c| c.after).sum::<f64>());
    }
    let (a, _) = account(&f, &TEAM, 120);
    let r = report(&d, &f.kits, &a);
    let name = |id: u32| f.cat.character(id).unwrap().name.clone();
    for c in &r.characters {
        println!("{} {:.0} -> {:.0} ({} changements) {:?} {:?}", name(c.id), c.now, c.after, c.changes.len(), c.sets, c.ornament);
    }
    for p in r.places.iter().take(12) {
        println!("{:?} {:.0} chance {:.3} jours {:.1} {:?}", p.sets, p.worth, p.chance, p.days, p.who.iter().map(|w| format!("{} {:.2} {:.1}j {:?}", name(w.id), w.share, w.days, w.slot)).collect::<Vec<_>>());
    }
    for c in &r.crafts {
        println!("{} {} {:?} {} {:.2} {:.1}j", name(c.id), c.set, c.slot, c.main, c.chance, c.days);
    }
    for j in r.relics.iter().skip(70).take(40) {
        println!("{:?} {:?} {:?}", j.verdict, j.to.map(name), j.best.iter().map(|b| format!("{} {:.0}/{:.0} {:.2}", name(b.id), b.note, b.full, b.chance)).collect::<Vec<_>>());
    }
}

/// Données d'exemple pour travailler l'interface sans l'app (ui/src/lib/mock.ts).
#[test]
#[ignore]
fn exemple_reliques() {
    let f = fixtures();
    let d = f.data();
    let (mut a, relics) = account(&f, &TEAM, 110);
    a.builds.push(Build { character: 1307, level: 80, promotion: 6, ..Default::default() });
    let known: Vec<_> = relics
        .iter()
        .enumerate()
        .map(|(i, (owner, r))| {
            let mut v = serde_json::to_value(r).unwrap();
            v["id"] = format!("r{i}").into();
            v["owner"] = (*owner).into();
            v["source"] = if owner.is_some() { "enka" } else { "manuel" }.into();
            v
        })
        .collect();
    let new = RelicInput {
        set_id: 126,
        slot: Slot::Head,
        rarity: 5,
        level: 15,
        main: "HPDelta".into(),
        subs: vec![("CriticalDamageBase".into(), 0.207), ("CriticalChanceBase".into(), 0.087), ("SpeedDelta".into(), 2.3), ("AttackAddedRatio".into(), 0.038)],
    };
    let judged = judge_one(&d, &f.kits, &a, &Piece::of("saisie".into(), None, &from_input(&f.cat, &new).unwrap()));
    let r = report(&d, &f.kits, &a);
    let all = serde_json::json!({ "overview": { "relics": known, "report": r }, "judged": judged });
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../ui/src/lib/mock-relics.json");
    std::fs::write(path, serde_json::to_string(&all).unwrap()).unwrap();
}
