use std::collections::HashMap;

use station_core::catalogue::Catalogue;
use station_core::gacha::{self, Pool, Pull};
use station_core::odds::{self, Counters, Goal, Start};
use station_core::suivi::Suivi;

fn suivi() -> Suivi {
    Suivi::from_json(include_bytes!("../../../src-tauri/catalogue/suivi.json")).unwrap()
}

fn close(a: f64, b: f64, tolerance: f64) {
    assert!((a - b).abs() < tolerance, "{a} au lieu de {b}");
}

/// Le modèle doit redonner les taux moyens affichés en jeu.
#[test]
fn rates_match_the_game() {
    let mean = |pmf: &[f64]| pmf.iter().enumerate().map(|(n, p)| n as f64 * p).sum::<f64>();
    for (pool, five, featured) in [(Pool::Character, 0.016, 0.01113), (Pool::LightCone, 0.0187, 0.01534)] {
        close(1.0 / mean(&odds::next_five(pool, 0)), five, 0.0001);
        close(1.0 / mean(&odds::cost(pool, Start::default(), 1)), featured, 0.0001);
    }
}

#[test]
fn exact_costs() {
    let c = |pity, guaranteed, copies| odds::cost(Pool::Character, Start { pity, guaranteed }, copies);
    for pmf in [c(0, false, 1), c(80, true, 1), c(30, false, 7)] {
        close(pmf.iter().sum(), 1.0, 1e-9);
    }
    // Pire cas : 180 sauts, 90 avec la garantie, 1 juste avant le 90e.
    assert_eq!(c(0, false, 1).iter().rposition(|p| *p > 0.0), Some(180));
    assert_eq!(c(0, true, 1).len() - 1, 90);
    assert_eq!(c(89, true, 1), vec![0.0, 1.0]);
    // Un compteur hors limites ne fait rien planter.
    close(c(500, false, 1).iter().sum(), 1.0, 1e-9);
}

/// La simulation du plan et le calcul exact doivent se rejoindre.
#[test]
fn plan_agrees_with_exact_odds() {
    let start = Counters { character: Start { pity: 40, guaranteed: false }, ..Default::default() };
    for (budget, copies) in [(50, 1), (90, 1), (140, 1), (300, 3)] {
        let p = odds::plan(start, &[Goal { pool: Pool::Character, copies, budget }]);
        close(p.goals[0].chance, p.goals[0].alone, 0.01);
    }
    // Personnage puis cône avec le même budget : la somme des deux coûts.
    let goals = [
        Goal { pool: Pool::Character, copies: 1, budget: 200 },
        Goal { pool: Pool::LightCone, copies: 1, budget: 200 },
    ];
    let p = odds::plan(start, &goals);
    let a = odds::cost(Pool::Character, start.character, 1);
    let b = odds::cost(Pool::LightCone, Start::default(), 1);
    let both: f64 = a
        .iter()
        .enumerate()
        .flat_map(|(i, x)| b.iter().enumerate().filter(move |(j, _)| i + j <= 200).map(move |(_, y)| x * y))
        .sum();
    close(p.goals[1].chance, both, 0.01);
    close(p.all, both, 0.01);
    assert!(p.goals[1].alone > p.goals[1].chance);
    // Même plan, mêmes chiffres.
    assert_eq!(p, odds::plan(start, &goals));
}

/// Un échec sur une bannière laisse la pitié et la garantie pour la suivante.
#[test]
fn counters_carry_over() {
    let start = Counters { character: Start { pity: 0, guaranteed: true }, ..Default::default() };
    let g = |budget| Goal { pool: Pool::Character, copies: 1, budget };
    let p = odds::plan(start, &[g(60), g(150)]);
    // 150 sauts en tout avec la garantie : le premier 5 étoiles arrive forcément.
    assert!(p.goals[1].chance > 0.75, "{p:?}");
    let empty = odds::plan(start, &[]);
    assert_eq!((empty.all, empty.left), (1.0, 0));
    // Un objectif dont le budget est déjà dépensé ne plante pas.
    odds::plan(start, &[g(180), g(10)]);
}

#[test]
fn luck_is_a_share() {
    close(odds::luck(Pool::Character, 1, 1).unwrap(), 0.997, 0.001);
    assert!(odds::luck(Pool::Character, 1, 90).unwrap() < 0.01);
    // Les deux méthodes se rejoignent autour de 25 cinq étoiles.
    let (a, b) = (odds::luck(Pool::Character, 25, 1500).unwrap(), odds::luck(Pool::Character, 26, 1560).unwrap());
    close(a, b, 0.03);
    assert_eq!(odds::luck(Pool::Character, 0, 0), None);
}

fn pull(id: u32, gacha_type: u32, gacha_id: &str, item_id: u32, rank: u8) -> Pull {
    Pull {
        id: format!("17{id:017}"),
        gacha_type,
        gacha_id: gacha_id.into(),
        item_id,
        name: String::new(),
        item_type: String::new(),
        rank,
        time: "2026-12-01 12:00:00".into(),
    }
}

#[test]
fn fifty_fifty_uses_the_banner() {
    let featured = suivi().featured;
    assert_eq!(featured[&2149], 1514);
    // Seele perdue sur la bannière d'Achéron (choix possible depuis la 3.2),
    // puis Achéron garantie, puis Achéron au 50/50.
    let pulls = [
        pull(1, 11, "2146", 1102, 5),
        pull(2, 11, "2146", 1308, 5),
        pull(3, 11, "2146", 1308, 5),
        // La collaboration Fate a son propre compteur.
        pull(4, 21, "5001", 23, 3),
        pull(5, 11, "2146", 23, 3),
    ];
    let s = gacha::stats(&pulls, &featured);
    let c = s.iter().find(|s| s.pool == Pool::Character).unwrap();
    assert_eq!(c.five_stars.iter().map(|f| f.lost_fifty_fifty).collect::<Vec<_>>(), [true, false, false]);
    assert_eq!(c.five_stars.iter().map(|f| f.was_guaranteed).collect::<Vec<_>>(), [false, true, false]);
    assert_eq!((c.fifty_played, c.fifty_won, c.pity5, c.guaranteed), (2, 1, 1, false));
    let fate = s.iter().find(|s| s.pool == Pool::CollabCharacter).unwrap();
    assert_eq!((fate.total, fate.pity5), (1, 1));
}

#[test]
fn uigf_round_trip_and_missing_fields() {
    let cat = Catalogue::from_json(include_bytes!("../../../src-tauri/catalogue/fr.json")).unwrap();
    let mut pulls = vec![pull(1, 11, "2146", 1308, 5)];
    gacha::complete(&mut pulls, &cat).unwrap();
    assert_eq!(pulls[0].name, "Achéron");
    let json = gacha::to_uigf("700000001", &pulls, 1).to_string();
    let back = gacha::parse_file(json.as_bytes()).unwrap().remove(0);
    assert_eq!((back.uid.as_str(), &back.pulls), ("700000001", &pulls));

    // UIGF v4 n'oblige pas à donner le nom et la rareté.
    let bare = br#"{"info":{},"hkrpg":[{"uid":700000001,"timezone":1,"list":[
        {"id":"1","gacha_id":"2146","gacha_type":"11","item_id":"1308","time":"2026-12-01 12:00:00"}]}]}"#;
    let mut p = gacha::parse_file(bare).unwrap().remove(0).pulls;
    gacha::complete(&mut p, &cat).unwrap();
    assert_eq!((p[0].rank, p[0].name.as_str()), (5, "Achéron"));
    p[0].rank = 0;
    p[0].item_id = 9;
    assert!(gacha::complete(&mut p, &cat).is_err());
}

#[test]
fn banners_follow_the_server() {
    let s = suivi();
    let europe = s.banners(1_798_100_000, 3600);
    let first: HashMap<u32, i64> = europe.iter().map(|b| (b.id, b.end)).collect();
    // Robin • Estivaria : 13 janvier 2027 à 11 h 59, heure du serveur.
    assert_eq!(first[&2151], 1_799_841_540 - 3600);
    let asia: HashMap<u32, i64> = s.banners(1_798_100_000, 8 * 3600).iter().map(|b| (b.id, b.end)).collect();
    assert_eq!(first[&2151] - asia[&2151], 7 * 3600);
    // Ellen finit partout au même moment.
    assert_eq!(first[&2149], asia[&2149]);
    assert!(s.banners(1_900_000_000, 0).is_empty());
}

/// Tout ce que le paquet cite doit pouvoir s'afficher.
#[test]
fn pack_is_consistent() {
    let s = suivi();
    let cat = Catalogue::from_json(include_bytes!("../../../src-tauri/catalogue/fr.json")).unwrap();
    let named = |id: u32| s.items.iter().any(|i| i.id == id) || cat.character(id).is_some() || cat.light_cone(id).is_some();
    for b in &s.banners {
        assert!(named(b.item) && b.begin.0 < b.end.0, "bannière {}", b.id);
        assert!(b.fours.iter().all(|f| named(*f)));
    }
    let mut ids: Vec<u32> = s.achievements.iter().map(|a| a.id).collect();
    for a in &s.achievements {
        assert!(a.fr.is_some() || cat.achievement(a.id).is_some(), "succès {}", a.id);
        assert!([5, 10, 20].contains(&a.jades));
    }
    for a in &cat.pack.achievements {
        assert!(ids.contains(&a.id), "succès {} sans jades", a.id);
    }
    ids.sort_unstable();
    ids.dedup();
    assert_eq!(ids.len(), s.achievements.len());
}
