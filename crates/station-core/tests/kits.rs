//! Tests des kits recommandés avec les paquets embarqués.

use std::collections::BTreeMap;

use station_core::complement::Complement;
use station_core::catalogue::{Catalogue, Slot};
use station_core::kits::{compare, useful_rolls, Build, BuildRelic, Effort, Improvement, Kit, Kits, Step, Tier};

fn catalogue() -> Catalogue {
    let mut pack = Catalogue::from_json(include_bytes!("../../../src-tauri/catalogue/fr.json")).unwrap().pack;
    Complement::from_json(include_bytes!("../../../src-tauri/catalogue/complement.json")).unwrap().fill_pack(&mut pack);
    Catalogue::new(pack)
}

fn kits() -> Kits {
    Kits::from_json(include_bytes!("../../../src-tauri/catalogue/kits.json")).unwrap()
}

const CASTORICE: u32 = 1407;

fn kit(kits: &Kits, id: u32, tier: Tier) -> &Kit {
    kits.character(id).unwrap().kits.iter().find(|k| k.tier == tier).unwrap()
}

/// Build qui remplit exactement un kit.
fn perfect(id: u32, kit: &Kit) -> Build {
    let set = kit.sets.iter().find(|s| s.len() == 1).unwrap()[0];
    let subs: Vec<(String, f64)> = kit
        .weights
        .iter()
        .filter(|(_, w)| **w >= 1.0)
        .map(|(p, _)| (p.clone(), if p.starts_with("Critical") { 0.3 } else { 0.4 }))
        .collect();
    let relic = |slot, set_id, main: &str| BuildRelic {
        set_id,
        slot,
        rarity: 5,
        level: 15,
        main: main.into(),
        subs: subs.clone(),
    };
    Build {
        character_id: id,
        level: 80,
        cone: Some((kit.cones[0], 80)),
        relics: vec![
            relic(Slot::Head, set, "HPDelta"),
            relic(Slot::Hands, set, "AttackDelta"),
            relic(Slot::Body, set, &kit.mains.body[0]),
            relic(Slot::Feet, set, &kit.mains.feet[0]),
            relic(Slot::Sphere, kit.ornaments[0], &kit.mains.sphere[0]),
            relic(Slot::Rope, kit.ornaments[0], &kit.mains.rope[0]),
        ],
        traces: (1..=4).map(|i| (id * 1000 + i, if i == 1 { 6 } else { 10 })).collect(),
    }
}

#[test]
fn every_character_has_a_review() {
    let kits = kits();
    for c in &kits.pack.characters {
        let Some(r) = &c.review else { continue }; // sortie récente : analyse pas encore écrite
        assert!(!r.role.is_empty() && !r.summary.is_empty() && !r.team.is_empty(), "{}", c.id);
        assert!(!r.pros.is_empty() && !r.cons.is_empty() && !r.play.is_empty(), "{}", c.id);
        assert!(r.rotation.len() >= 2 && r.synergies.len() >= 2 && !r.eidolons.is_empty(), "{} : guide incomplet", c.id);
        assert!(r.eidolons.iter().all(|e| (1..=6).contains(&e.rank)), "{}", c.id);
        for s in &r.synergies {
            assert!(!s.why.is_empty() && !s.ids.is_empty() && !s.ids.contains(&c.id), "{}", c.id);
        }
        for t in &r.teams {
            assert!(t.ids.len() == 4 && matches!(t.kind.as_str(), "accessible" | "proposed"), "{}", c.id);
        }
    }
    assert!(kits.pack.characters.iter().filter(|c| c.review.is_some()).count() >= 99);
}

#[test]
fn every_character_has_valid_kits() {
    let (cat, kits) = (catalogue(), kits());
    for c in &kits.pack.characters {
        // Un personnage plus récent que le catalogue embarqué est toléré.
        let Some(info) = cat.character(c.id) else { continue };
        for k in &c.kits {
            assert!(!k.cones.is_empty() && !k.sets.is_empty() && !k.ornaments.is_empty(), "{}", c.id);
            for cone in k.cones.iter().filter_map(|&id| cat.light_cone(id)) {
                assert_eq!(cone.path, info.path, "cône {} pour {}", cone.id, c.id);
            }
            for id in k.sets.iter().flatten() {
                assert!(cat.relic_set(*id).is_none_or(|s| !s.planar));
            }
            for id in &k.ornaments {
                assert!(cat.relic_set(*id).is_none_or(|s| s.planar));
            }
        }
    }
    // Un personnage tout juste sorti peut précéder ses kits de quelques jours.
    let covered = cat.pack.characters.iter().filter(|c| kits.character(c.id).is_some()).count();
    assert!(covered * 10 >= cat.pack.characters.len() * 9);
}

#[test]
fn perfect_build_is_complete() {
    let (cat, kits) = (catalogue(), kits());
    for tier in [Tier::Casual, Tier::Recommended, Tier::Expert] {
        let k = kit(&kits, CASTORICE, tier);
        let c = compare(&cat, k, &perfect(CASTORICE, k));
        assert_eq!(c.improvements, vec![], "{tier:?}");
        assert!((c.progress - 100.0).abs() < 1e-9);
    }
}

#[test]
fn points_explain_the_missing_progress() {
    let (cat, kits) = (catalogue(), kits());
    let k = kit(&kits, CASTORICE, Tier::Recommended);
    let mut b = perfect(CASTORICE, k);
    b.level = 60;
    b.cone = Some((20000, 80)); // cône d'une autre voie
    b.relics[2].main = "DefenceAddedRatio".into();
    b.relics[3].level = 9;
    b.relics.remove(5);
    let c = compare(&cat, k, &b);
    let sum: f64 = c.improvements.iter().map(|i| i.points).sum();
    assert!((c.progress + sum - 100.0).abs() < 1e-9);
    // Le niveau (matériaux garantis) passe avant le reste.
    assert_eq!(c.improvements[0].step, Step::Level { from: 60, to: 80 });
    let has = |f: fn(&Step) -> bool| c.improvements.iter().any(|i| f(&i.step));
    assert!(has(|s| matches!(s, Step::Cone { from: Some(20000), .. })));
    assert!(has(|s| matches!(s, Step::MainStat { slot: Slot::Body, .. })));
    assert!(has(|s| matches!(s, Step::RelicLevel { slot: Slot::Feet, from: 9, to: 15 })));
    assert!(has(|s| matches!(s, Step::MissingRelic { slot: Slot::Rope })));
    assert!(has(|s| matches!(s, Step::Set { planar: true, have: 1, need: 2, .. })));
}

/// Les kits Expert suivent les repères relevés dans les guides d'experts.
#[test]
fn expert_kits_follow_the_guides() {
    let (cat, kits) = (catalogue(), kits());
    let guided = kits.pack.characters.iter().filter(|c| c.kits.iter().any(|k| k.guide.is_some())).count();
    assert!(guided * 10 >= cat.pack.characters.len() * 9, "{guided} personnages avec guide");
    for c in &kits.pack.characters {
        for k in c.kits.iter().filter(|k| k.guide.is_some()) {
            assert_eq!(k.tier, Tier::Expert);
            assert!(k.guide.as_ref().unwrap().url.starts_with("https://www.prydwen.gg/star-rail/characters/"));
            assert!(!k.targets.is_empty() && !k.traces.is_empty(), "{}", c.id);
            for t in &k.targets {
                assert!(t.min.or(t.max).is_some_and(|v| v > 0.0), "{} {}", c.id, t.property);
            }
        }
    }
    let castorice = kit(&kits, CASTORICE, Tier::Expert);
    let speed = castorice.targets.iter().find(|t| t.property == "SpeedDelta").unwrap();
    assert_eq!((speed.min, speed.max), (None, Some(95.0)));
}

#[test]
fn trace_priorities_order_the_improvements() {
    let (cat, kits) = (catalogue(), kits());
    // Achéron : ultime d'abord, attaque normale en dernier.
    let k = kit(&kits, 1308, Tier::Expert);
    let mut b = perfect(1308, k);
    b.traces = (1..=4).map(|i| (1_308_000 + i, 1)).collect();
    let c = compare(&cat, k, &b);
    let order: Vec<u32> = c
        .improvements
        .iter()
        .filter_map(|i| if let Step::Trace { index, .. } = i.step { Some(index) } else { None })
        .collect();
    assert_eq!((order[0], order[3]), (3, 1));
}

#[test]
fn unknown_relics_and_traces_are_not_counted_as_missing() {
    let (cat, kits) = (catalogue(), kits());
    let k = kit(&kits, CASTORICE, Tier::Recommended);
    let b = Build { character_id: CASTORICE, level: 80, cone: Some((k.cones[0], 80)), ..Default::default() };
    let c = compare(&cat, k, &b);
    assert!(!c.relics_known && !c.traces_known);
    assert!(c.improvements.is_empty());
}

#[test]
fn two_plus_two_sets_are_recognised() {
    let (cat, kits) = (catalogue(), kits());
    let (id, k) = kits
        .pack
        .characters
        .iter()
        .flat_map(|c| c.kits.iter().map(move |k| (c.id, k)))
        .find(|(_, k)| k.sets.iter().any(|s| s.len() >= 2) && k.sets.iter().any(|s| s.len() == 1))
        .expect("au moins un kit 2 + 2");
    let pair = k.sets.iter().find(|s| s.len() >= 2).unwrap();
    let mut b = perfect(id, k);
    for (i, r) in b.relics.iter_mut().take(4).enumerate() {
        r.set_id = pair[i / 2];
    }
    let c = compare(&cat, k, &b);
    assert!(!c.improvements.iter().any(|i| matches!(i.step, Step::Set { planar: false, .. })));
    // Quatre pièces du même ensemble ne font pas une double paire.
    for r in b.relics.iter_mut().take(4) {
        r.set_id = pair[0];
    }
    if !k.sets.contains(&vec![pair[0]]) {
        let c = compare(&cat, k, &b);
        assert!(c.improvements.iter().any(|i| matches!(i.step, Step::Set { planar: false, have: 2, .. })));
    }
}

#[test]
fn useful_rolls_follow_weights() {
    let w = BTreeMap::from([("SpeedDelta".to_string(), 1.0), ("HPDelta".to_string(), 0.4)]);
    let subs = vec![("SpeedDelta".to_string(), 4.0), ("HPDelta".to_string(), 33.87), ("CriticalChanceBase".to_string(), 0.1)];
    assert!((useful_rolls(&w, &subs) - 2.4).abs() < 1e-9);
}

#[test]
fn bad_packs_are_refused() {
    let mut pack = kits().pack;
    pack.info.format = 99;
    assert!(Kits::from_json(&serde_json::to_vec(&pack).unwrap()).is_err());
    let mut pack = kits().pack;
    pack.characters.truncate(10);
    assert!(Kits::from_json(&serde_json::to_vec(&pack).unwrap()).is_err());
}

/// Forme attendue par l'interface (ui/src/lib/types.ts).
#[test]
fn improvements_serialize_as_the_ui_expects() {
    let i = Improvement { step: Step::MissingRelic { slot: Slot::Head }, effort: Effort::Farm, points: 3.0 };
    assert_eq!(
        serde_json::to_value(i).unwrap(),
        serde_json::json!({ "kind": "missing_relic", "slot": "head", "effort": "farm", "points": 3.0 })
    );
}
