//! Simulation de combat : lecture des kits, formules et cohérence d'ensemble.

use station_core::catalogue::Catalogue;
use station_core::combat::engine::Sim;
use station_core::combat::lang::{parse, Kind, Library};
use station_core::combat::rotations::Rotations;
use station_core::complement::Complement;
use station_core::combat::setup::{fighter, Build, Data};
use station_core::sheets::Sheets;

struct Fixtures {
    cat: Catalogue,
    sheets: Sheets,
    lib: Library,
    rot: Rotations,
}

/// Les mêmes données, figées avec les combats témoins : un boss vérifié en vidéo
/// y reste, même quand le jeu l'a remplacé.
fn frozen() -> Fixtures {
    let read = |f: &str| std::fs::read(format!("{}/tests/temoins/donnees/{f}", env!("CARGO_MANIFEST_DIR"))).unwrap();
    Fixtures { rot: Rotations::with_scripts(&read("rotations.json"), &read("comportements.json")).unwrap(), ..fixtures() }
}

fn fixtures() -> Fixtures {
    // Avec les nouveautés que la source habituelle n'a pas encore, comme l'app.
    let news = Complement::from_json(include_bytes!("../../../src-tauri/catalogue/complement.json")).unwrap();
    let mut pack = serde_json::from_slice(include_bytes!("../../../src-tauri/catalogue/fr.json")).unwrap();
    news.fill_pack(&mut pack);
    let mut sheets = serde_json::from_slice(include_bytes!("../../../src-tauri/catalogue/fiches.json")).unwrap();
    news.fill_sheets(&mut sheets);
    Fixtures {
        cat: Catalogue::new(pack),
        sheets: Sheets::new(sheets),
        lib: parse(include_str!("../../../src-tauri/catalogue/combat.txt")).unwrap_or_else(|e| panic!("{e}")),
        rot: Rotations::with_scripts(
            include_bytes!("../../../src-tauri/catalogue/rotations.json"),
            include_bytes!("../../../src-tauri/catalogue/comportements.json"),
        )
        .unwrap(),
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

/// Heure du test : les données publiées contiennent toujours la rotation en cours.
fn now() -> i64 {
    station_core::now_secs() as i64
}

#[test]
fn lit_la_bibliotheque() {
    let f = fixtures();
    assert!(f.lib.scripts.keys().any(|k| k.0 == Kind::Character));
}

/// Une rotation pas encore commencée n'est jamais montrée.
#[test]
fn cache_les_rotations_a_venir() {
    let f = fixtures();
    let r = f.rot.rotations.iter().find(|r| r.begin.is_some()).unwrap();
    let begin = station_core::combat::rotations::server_time(r.begin.as_deref().unwrap(), 3600).unwrap();
    let shown = |t: i64| {
        let v = station_core::combat::view::view(&f.rot, &f.lib, t, 3600);
        v.modes.iter().any(|m| m.mode == r.mode && m.id == r.id)
    };
    assert!(!shown(begin - 60));
    assert!(shown(begin + 60));
}

/// Le Guide de la putréfaction garde sa robustesse tant que ses bras tiennent :
/// ses scripts disent qu'un bras brisé l'entame. On vise donc les bras d'abord ;
/// les statues du Chevalier d'argent n'ont pas cet effet et restent ignorées.
#[test]
fn bras_avant_le_boss() {
    use station_core::combat::builds;
    use station_core::kits::{Kits, Tier};
    let f = frozen();
    let book = f.rot.book.as_ref().unwrap();
    let lever = |id: u32| book.beasts[&id].lever;
    assert!(lever(401207604) && lever(401207704), "bras du Guide");
    assert!(!lever(3021022), "statue de l'Honneur");
    let d = f.data();
    let n = f.rot.rotations.iter().flat_map(|r| &r.nodes).find(|n| n.waves.iter().any(|w| w.foes.iter().any(|x| x.0 == 401403604))).unwrap();
    let kits = Kits::from_json(include_bytes!("../../../src-tauri/catalogue/kits.json")).unwrap();
    let archer = fighter(&d, &builds::model(&d, kits.character(1015).unwrap(), Tier::Expert, None, 5.0).unwrap()).unwrap();
    let fight = f.rot.fight(n, None, &f.lib);
    let o = Sim::new(&fight, &[archer], &f.lib.names, station_core::combat::setup::Style::default(), true).run();
    let shot = o.film.iter().find(|x| x.label == "fleche").unwrap();
    let foe = |u: usize| shot.state.iter().find(|s| s.unit == u).unwrap().foe;
    let target = shot.blows.iter().find(|h| h.from == 0).unwrap().to;
    assert!([401207604, 401207704].contains(&foe(target)), "première flèche sur {}", foe(target));
}

/// La roulette russe du Crâne divin compte cinq chambres et une balle : elle
/// s'arrête au plus tard au cinquième tir. En deuxième phase, vidé une première
/// fois, il refait le plein : seul l'Engouffrement permet ensuite d'en finir.
#[test]
fn crane_divin() {
    use station_core::combat::{builds, team};
    use station_core::kits::{Kits, Tier};
    let f = frozen();
    let d = f.data();
    let n = f.rot.rotations.iter().flat_map(|r| &r.nodes).find(|n| n.waves.iter().any(|w| w.foes.iter().any(|x| x.0 == 503501202))).unwrap();
    let kits = Kits::from_json(include_bytes!("../../../src-tauri/catalogue/kits.json")).unwrap();
    let team: Vec<_> = [1501, 1502, 1506, 1503]
        .iter()
        .map(|i| fighter(&d, &builds::model(&d, kits.character(*i).unwrap(), Tier::Expert, None, 40.0).unwrap()).unwrap())
        .collect();
    let fight = f.rot.fight(n, None, &f.lib);
    // Mesuré en vidéo : la dernière forme a 2,35 fois les PV des deux premières.
    let foe = n.waves[0].foes.iter().find(|x| x.0 == 503501202).unwrap();
    assert!((fight.total_hp() / foe.1 - 4.35).abs() < 1e-6 && (f.rot.life(foe) / foe.1 - 4.35).abs() < 1e-6);
    let style = team::Bench::new(&fight, &f.lib).play(&team).unwrap().style;
    let (mut played, mut called) = (0, 0);
    for seed in 1..=12 {
        let o = Sim::new(&fight, &team, &f.lib.names, style, true).with_dice(seed).run();
        // Vu en vidéo : le combat s'ouvre avec un point de Panache par personnage d'Allégresse.
        assert!(o.film[0].punch >= 4.0, "{} de Panache", o.film[0].punch);
        // Vu en vidéo : « Restes corrompus » retire la moitié des PV à l'entrée, et rien ne les rend.
        let open = o.film.iter().find(|x| x.at > 0.0).unwrap();
        assert!(open.state.iter().filter(|s| s.foe == 0 && s.max_hp > 0.0).all(|s| s.hp < 0.6 * s.max_hp), "équipe entière au départ");
        // Vu en vidéo : une barre de PV vidée ramène aussitôt « Instant d'indulgence ».
        let full = o.film.iter().filter(|x| x.marks.iter().any(|m| m.0 == "soin" && m.2 > 0.3 * o.total_hp / 3.0));
        for x in full {
            called += o.film.iter().any(|y| y.label == "Instant d'indulgence" && y.at == x.at) as usize;
        }
        for x in o.film.iter().filter(|x| x.label == "Roulette du destin") {
            played += 1;
            let shots = x.marks.iter().filter(|m| m.0 == "touche").count();
            assert!(shots <= 5, "{shots} tirs");
        }
        let steps = || o.film.iter().flat_map(|x| &x.marks);
        let refills = steps().filter(|m| m.0 == "soin" && m.2 > 0.3 * o.total_hp / 3.0).count();
        assert!(!o.cleared || refills >= 1, "PV jamais refaits");
    }
    assert!(played > 0 && called > 0, "{played} roulettes, {called} rappels");
}

/// Ascension de l'Allégresse : l'ultime du Pionnier lance sa comicompétence, puis
/// celle d'Aha. La Dette d'Allégresse retire un dixième des PV à chaque nouvelle phase.
#[test]
fn ascension_de_l_allegresse() {
    use station_core::combat::{builds, team};
    use station_core::kits::{Kits, Tier};
    let f = frozen();
    let d = f.data();
    let n = f.rot.rotations.iter().flat_map(|r| &r.nodes).find(|n| n.waves.iter().any(|w| w.foes.iter().any(|x| x.0 == 503501202))).unwrap();
    let kits = Kits::from_json(include_bytes!("../../../src-tauri/catalogue/kits.json")).unwrap();
    let team: Vec<_> = [8009, 1505, 1503, 1511]
        .iter()
        .map(|i| fighter(&d, &builds::model(&d, kits.character(*i).unwrap(), Tier::Expert, None, 40.0).unwrap()).unwrap())
        .collect();
    let fight = f.rot.fight(n, None, &f.lib);
    let style = team::Bench::new(&fight, &f.lib).play(&team).unwrap().style;
    let o = Sim::new(&fight, &team, &f.lib.names, style, true).run();
    let film: Vec<_> = o.film.iter().filter(|x| x.who < 4).collect();
    let ascended = film.windows(3).any(|w| {
        (w[0].kind, w[0].who, w[1].kind, w[1].who, w[2].kind, w[2].who) == ("ult", 0, "ela", 0, "ela", 3)
    });
    assert!(ascended, "l'ultime du Pionnier ne suit pas l'Ascension");
}

/// Chaque valeur citée dans combat.txt (`$1`, `$04.2`…) existe bien dans les
/// données : sinon elle vaudrait zéro sans prévenir.
#[test]
#[cfg(debug_assertions)]
fn les_valeurs_citees_existent() {
    use station_core::combat::builds;
use station_core::combat::setup::{mode_script, ConeRef, MISSING};
    use station_core::kits::{Kits, Tier};
    let f = fixtures();
    let d = f.data();
    let kits = Kits::from_json(include_bytes!("../../../src-tauri/catalogue/kits.json")).unwrap();
    let mut wrong = Vec::new();
    let mut check = |what: String| {
        let m = MISSING.with(|m| std::mem::take(&mut *m.borrow_mut()));
        if !m.is_empty() {
            wrong.push(format!("{what} : {m:?}"));
        }
    };
    for (kind, id) in f.lib.scripts.keys() {
        match kind {
            Kind::Character => {
                let Some(k) = kits.character(*id) else { continue };
                let mut b = builds::model(&d, k, Tier::Expert, None, 3.0).unwrap();
                for eidolon in [0, 6] {
                    b.eidolon = eidolon;
                    fighter(&d, &b).unwrap();
                    check(format!("personnage {id} E{eidolon}"));
                }
            }
            Kind::Cone => {
                let Some(c) = f.cat.light_cone(*id) else { continue };
                let who = f.cat.pack.characters.iter().find(|x| x.path == c.path).unwrap();
                let Some(k) = kits.character(who.id) else { continue };
                let mut b = builds::model(&d, k, Tier::Expert, None, 3.0).unwrap();
                b.cone = Some(ConeRef { id: *id, level: 80, promotion: 6, rank: 1 });
                fighter(&d, &b).unwrap();
                check(format!("cône {id}"));
            }
            Kind::Mode => {
                let Some(e) = f.rot.effects.get(id) else { continue };
                mode_script(&f.lib, *id, &e.params).unwrap();
                check(format!("effet {id}"));
            }
            Kind::Set => {}
        }
    }
    // Sans blocage pour un effet tout nouveau, mais jamais pour ce qui est écrit.
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    // Tous les effets en cours sont décrits, et tous les personnages publiés aussi.
    let missing: Vec<_> = f.rot.effects.keys().filter(|e| !f.lib.scripts.contains_key(&(Kind::Mode, **e))).collect();
    println!("effets sans description : {missing:?}");
}

/// Aucun personnage ne bloque la simulation, même seul et à peine monté.
#[test]
fn chacun_peut_jouer_seul() {
    use station_core::combat::team::Bench;
    let f = fixtures();
    let d = f.data();
    let node = &f.rot.rotations.iter().find(|r| r.mode == "moc").unwrap().nodes[0];
    let fight = f.rot.fight(node, None, &f.lib);
    for c in &f.cat.pack.characters {
        for (level, promotion) in [(1, 0), (80, 6)] {
            let b = Build {
                character: c.id,
                level,
                promotion,
                eidolon: 6,
                cone: None,
                traces: None,
                relics: Vec::new(),
                shown: None,
                assumed: false,
            };
            let Some(who) = fighter(&d, &b) else { panic!("{} sans fiche", c.id) };
            if !who.covered {
                // Personnage tout juste sorti : l'app le dit, la simulation attend sa description.
                println!("{} ({}) absent de combat.txt", c.name, c.id);
                continue;
            }
            let t = Bench::new(&fight, &f.lib).quick(&[who]);
            assert!(t.is_finite() && t > 0.0, "{} : {t}", c.id);
        }
    }
}

/// La lecture à l'écran ne donne que les compétences : les bonus de stats
/// et les capacités ne doivent pas être comptés comme absents.
#[test]
fn traces_lues_a_l_ecran() {
    let f = fixtures();
    let d = f.data();
    let atk = |traces: Option<std::collections::HashMap<u32, u32>>| {
        let b = Build {
            character: 1102,
            level: 80,
            promotion: 6,
            eidolon: 0,
            cone: None,
            traces,
            relics: Vec::new(),
            shown: None,
            assumed: false,
        };
        format!("{:?}", fighter(&d, &b).unwrap().statics)
    };
    let screen = atk(Some([(1102001, 6), (1102002, 10), (1102003, 10), (1102004, 10)].into()));
    let empty = atk(Some([(1102001, 6), (1102101, 0)].into()));
    assert_eq!(screen, atk(None));
    assert_ne!(screen, empty);
}

/// Repères chiffrés vérifiables à la main : dégâts d'une attaque isolée.
#[test]
fn formule_des_degats() {
use station_core::combat::setup::{Attack, Fight, Foe, Shape, Style, Wave};
    let f = fixtures();
    let d = f.data();
    // Seele niveau 80, sans équipement ni trace : compétence de niveau 1.
    let b = Build {
        character: 1102,
        level: 80,
        promotion: 6,
        eidolon: 0,
        cone: None,
        traces: Some(Default::default()),
        relics: Vec::new(),
        shown: None,
        assumed: false,
    };
    let mut who = fighter(&d, &b).unwrap();
    // Sans sa technique, qui renforce le premier coup.
    std::sync::Arc::make_mut(&mut who.kit).techs.clear();
    let foe = Foe {
        id: 1,
        hp: 1e9,
        atk: 0.0,
        speed: 1.0,
        level: 80.0,
        weak: 0,
        res: [0.2; 7],
        toughness: 300.0,
        phases: 1,
        elite: true,
        boss: true,
        effect_res: 0.3,
        delay: None,
        attacks: vec![Attack { mult: 0.0, side: 0.0, shape: Shape::Single, energy: 0.0 }].into(),
        quirk: Default::default(),
    };
    let fight = Fight { waves: vec![Wave { chip: 0.0, horde: false, foes: vec![foe] }], modes: Vec::new(), limit: 101.0, first: 150.0, renew: false, minions: Vec::new(), guest_atk: 1.0, guest_spd: 1.0, book: None };
    let style = Style { carry: 0, reserve: 9.0, hold: false, cue: [None; 4], foe_delay: 1.0, foe_hp: 1.0, finish: false };
    let atk = who.statics.base_atk;
    let o = Sim::new(&fight, &[who], &f.lib.names, style, true).run();
    let hits: Vec<_> = o.log.iter().map(|l| l.2.clone()).collect();
    // ATQ × 180 % × critique moyen × DÉF (même niveau) × RÉS 20 % × non brisé.
    let expected = atk * 1.8 * (1.0 + 0.05 * 0.5) * 0.5 * 0.8 * 0.9;
    let dealt = hits.iter().find_map(|h| h.strip_prefix("skill ")?.parse::<f64>().ok());
    println!("{hits:?}, attendu {expected:.1}");
    assert!(dealt.is_some_and(|b| (b - expected).abs() <= 1.0), "{dealt:?} au lieu de {expected:.1}");
}

/// Joue un petit kit écrit pour l'essai (Seele niveau 80 sans équipement) et rend
/// l'ATQ de base et les dégâts de chaque attaque normale. `n` : nombre de porteurs du kit.
fn essai(kit: &str, n: usize) -> (f64, Vec<f64>) {
    use station_core::combat::setup::{Attack, Fight, Foe, Shape, Style, Wave};
    let mut f = fixtures();
    f.lib = parse(kit).unwrap_or_else(|e| panic!("{e}"));
    let b = Build {
        character: 1102,
        level: 80,
        promotion: 6,
        eidolon: 0,
        cone: None,
        traces: Some(Default::default()),
        relics: Vec::new(),
        shown: None,
        assumed: false,
    };
    let team: Vec<_> = (0..n).map(|_| fighter(&f.data(), &b).unwrap()).collect();
    let foe = Foe {
        id: 1,
        hp: 1e9,
        atk: 0.0,
        speed: 1.0,
        level: 80.0,
        weak: 0,
        res: [0.2; 7],
        toughness: 300.0,
        phases: 1,
        elite: true,
        boss: true,
        effect_res: 0.0,
        delay: None,
        attacks: vec![Attack { mult: 0.0, side: 0.0, shape: Shape::Single, energy: 0.0 }].into(),
        quirk: Default::default(),
    };
    let fight = Fight { waves: vec![Wave { chip: 0.0, horde: false, foes: vec![foe] }], modes: Vec::new(), limit: 101.0, first: 150.0, renew: false, minions: Vec::new(), guest_atk: 1.0, guest_spd: 1.0, book: None };
    let style = Style { carry: 0, reserve: 9.0, hold: false, cue: [None; 4], foe_delay: 1.0, foe_hp: 1.0, finish: false };
    let atk = team[0].statics.base_atk;
    let o = Sim::new(&fight, &team, &f.lib.names, style, true).run();
    (atk, o.log.iter().filter_map(|l| l.2.strip_prefix("basic ")?.parse().ok()).collect())
}

/// Deux porteurs du même cône : l'effet marqué `own` se cumule, l'autre se remplace.
#[test]
fn deux_exemplaires_du_meme_effet() {
    for (own, expected) in [("own", 1.2), ("", 1.1)] {
        let kit = format!("char 1102 {{ role dps\n use basic\n basic {{ debuff foes vuln 0.1 dur 5 id marque {own}; hit one 1 atk }} }}");
        let (atk, hits) = essai(&kit, 2);
        let plain = atk * (1.0 + 0.05 * 0.5) * 0.5 * 0.8 * 0.9;
        println!("{hits:?}, sans effet {plain:.1}");
        assert!((hits[0] / plain - 1.1).abs() < 0.003, "premier porteur : {hits:?}");
        assert!((hits[1] / plain - expected).abs() < 0.003, "second porteur : {hits:?}");
    }
}

/// `crbare` lit le taux critique sans la part qui le complète elle-même : ce qui
/// dépasse 100 % est ce qui reste après l'avoir comblé (Score caché, vérifié sur vidéo).
#[test]
fn surplus_de_taux_critique() {
    let kit = "char 1102 { role dps\n use basic\n basic { hit one 1 atk }\n pass cr min(1.2, max(0, 1 - self.cr))\n pass cd max(0, 1.2 - max(0, 1 - self.crbare)) }";
    let (atk, hits) = essai(kit, 1);
    // Taux de base 5 % : 0,95 comble le taux, il reste 0,25 de DGT critiques.
    let expected = atk * (1.0 + 0.5 + 0.25) * 0.5 * 0.8 * 0.9;
    assert!((hits[0] - expected).abs() <= 1.0, "{hits:?} au lieu de {expected:.1}");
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
        let r = f.rot.current(&mode, now(), 3600).unwrap();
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
    let r = f.rot.current(&mode, now(), 3600).unwrap();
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
    // Combat figé : le résultat attendu ne dépend pas de la rotation du jour.
    let mut f = fixtures();
    f.rot = Rotations::from_json(include_bytes!("fixtures/rotations.json")).unwrap();
    let d = f.data();
    let kits = Kits::from_json(include_bytes!("../../../src-tauri/catalogue/kits.json")).unwrap();
    let ctx = Context { data: &d, kits: &kits, rotations: &f.rot };
    let r = &f.rot.rotations[0];
    for ids in [[1308, 1218, 1303, 1203], [1407, 1306, 1413, 1409]] {
        let (team, roster) = faulty(&f, &kits, ids);
        let t0 = std::time::Instant::now();
        let rep = ctx.analyse(&r.nodes[0], &team, &roster, &[]).unwrap();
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

/// Écrit les données d'exemple de l'interface hors de l'app (ui/src/lib/mock-combat.json).
#[test]
#[ignore]
fn exemple_interface() {
    use station_core::combat::{advice::Context, builds, view::view};
    use station_core::kits::{Kits, Tier};
    let f = fixtures();
    let d = f.data();
    let kits = Kits::from_json(include_bytes!("../../../src-tauri/catalogue/kits.json")).unwrap();
    let ctx = Context { data: &d, kits: &kits, rotations: &f.rot };
    let now = now();
    let v = view(&f.rot, &f.lib, now, 3600);
    let (team, _) = faulty(&f, &kits, [1015, 1306, 1508, 1217]);
    let ids = [
        1015, 1306, 1508, 1217, 1501, 1511, 1502, 1503, 1504, 1513, 1409, 1408, 1313, 1101, 1414, 1308, 1218, 1303,
        1203, 1005, 1304, 1208, 1222, 1225,
    ];
    let roster: Vec<Build> = ids
        .iter()
        .map(|id| {
            team.iter().find(|b| b.character == *id).cloned().unwrap_or_else(|| {
                builds::model(&d, kits.character(*id).unwrap(), Tier::Recommended, None, 3.0).unwrap()
            })
        })
        .map(|b| Build { assumed: false, ..b })
        .collect();
    let mut plans = serde_json::Map::new();
    for mode in ["moc", "pf", "as", "aa"] {
        let r = f.rot.current(mode, now, 3600).unwrap();
        let p = ctx.assign(&r.nodes, &roster, &[], r.nodes.len().min(3), None);
        plans.insert(mode.into(), serde_json::to_value(p).unwrap());
    }
    let node = &f.rot.current("moc", now, 3600).unwrap().nodes[0];
    let report = ctx.analyse(node, &team, &roster, &[]).unwrap();
    let all = serde_json::json!({ "at": now, "now": v, "plans": plans, "report": report });
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../ui/src/lib/mock-combat.json");
    std::fs::write(path, serde_json::to_string(&all).unwrap()).unwrap();
    // Le combat à regarder, joué par une équipe bien réglée.
    let ids = [1501, 1511, 1502, 1503];
    let fighters: Vec<_> = ids
        .iter()
        .map(|i| fighter(&d, &builds::model(&d, kits.character(*i).unwrap(), Tier::Expert, None, 4.0).unwrap()).unwrap())
        .collect();
    let live = station_core::combat::live::live(&f.rot, &f.lib, node, &ids, &fighters);
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../ui/src/lib/mock-live.json");
    std::fs::write(path, serde_json::to_string(&live).unwrap()).unwrap();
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
        let Some(r) = f.rot.current(mode, now(), 3600) else { continue };
        let t0 = std::time::Instant::now();
        let plans = ctx.assign(&r.nodes, &roster, &[], r.nodes.len().min(3), None);
        println!("{mode} : {} équipes, {:?}", ctx.candidates(&roster, &[]).len(), t0.elapsed());
        for (n, p) in r.nodes.iter().zip(&plans) {
            let t = p.pick.map(|i| &p.ranked[i]);
            let names: Vec<_> = t
                .map(|t| t.team.iter().map(|i| f.cat.character(*i).unwrap().name.clone()).collect())
                .unwrap_or_default();
            println!("  {} : {:?} {:?}", n.name, names, t.map(|t| (t.clear.round(), t.wins)));
        }
    }
}

/// Combat filmé avec de vrais tirages, pour la maquette de l'environnement.
#[test]
#[ignore]
fn film() {
use station_core::combat::setup::Quirk;
    use station_core::combat::{builds, team};
    use station_core::kits::{Kits, Tier};
    let f = fixtures();
    let d = f.data();
    let kits = Kits::from_json(include_bytes!("../../../src-tauri/catalogue/kits.json")).unwrap();
    let ids: Vec<u32> = std::env::var("EQUIPE")
        .unwrap_or("1015,1306,1508,1217".into())
        .split(',')
        .map(|x| x.parse().unwrap())
        .collect();
    let quality = std::env::var("QUALITE").ok().and_then(|q| q.parse().ok()).unwrap_or(3.0);
    let builds: Vec<Build> = ids
        .iter()
        .map(|i| builds::model(&d, kits.character(*i).unwrap(), Tier::Expert, None, quality).unwrap())
        .collect();
    let team: Vec<_> = builds.iter().map(|b| fighter(&d, b).unwrap()).collect();
    let r = f.rot.current("aa", now(), 3600).unwrap();
    let n = &r.nodes[0];
    let mut fight = f.rot.fight(n, None, &f.lib);
    // Ce que faisait le moteur jusqu'ici, pour comparer.
    let old = team::Bench::new(&fight, &f.lib).play(&team).unwrap();
    for w in &mut fight.waves {
        for foe in &mut w.foes {
            foe.delay = Some(1.0);
            foe.quirk = match foe.id {
                2013010 => Quirk::Warden,
                3013010 => Quirk::Shell,
                3024020 => Quirk::Sam,
                x => panic!("{x}"),
            };
        }
    }
    println!("avant : {:.0}", old.clear);
    let style = team::Bench::new(&fight, &f.lib).play(&team).unwrap().style;
    let mean = Sim::new(&fight, &team, &f.lib.names, style, false).run();
    let mut runs: Vec<(f64, u64, usize)> = (1..=500)
        .map(|s| {
            let o = Sim::new(&fight, &team, &f.lib.names, style, false).with_dice(s).run();
            let down = o.allies.iter().filter(|a| a.lowest_hp <= 0.0).count();
            (if o.cleared { o.time } else { 9999.0 }, s, down)
        })
        .collect();
    runs.sort_by(|a, b| a.0.total_cmp(&b.0));
    println!("moyenne {:.0} ; {:?}", mean.time, [0, 50, 125, 250, 375, 450, 499].map(|i| runs[i]));
    println!("tombés {} ; finis {}", runs.iter().filter(|r| r.2 > 0).count(), runs.iter().filter(|r| r.0 < 9000.0).count());
    println!("sans perte {:?}", runs.iter().filter(|r| r.2 == 0).map(|r| (r.0 as i32, r.1)).step_by(15).collect::<Vec<_>>());
    let seed = std::env::var("GRAINE").ok().and_then(|g| g.parse().ok()).unwrap_or(runs[250].1);
    let o = Sim::new(&fight, &team, &f.lib.names, style, true).with_dice(seed).run();
    let film: Vec<_> = o
        .film
        .iter()
        .map(|x| {
            serde_json::json!({
                "t": x.at, "k": x.kind, "w": x.who, "l": x.label, "a": x.attack, "sp": x.sp, "p": x.punch, "m": x.marks,
                "b": x.blows.iter().map(|b| (b.from, b.to, b.dmg, b.el, b.crit, b.scale, b.parts)).collect::<Vec<_>>(),
                "s": x.state.iter().map(|s| serde_json::json!({
                    "u": s.unit, "o": s.owner, "f": s.foe, "hp": s.hp, "mh": s.max_hp, "sh": s.shield, "en": s.energy, "cap": s.cap,
                    "to": s.tough, "li": s.lit, "ga": s.gauge, "gu": s.guard, "op": s.open, "mt": s.max_tough, "br": s.broken, "v": s.speed, "av": s.wait, "z": s.paused, "fx": s.effects, "st": s.stats,
                })).collect::<Vec<_>>(),
            })
        })
        .collect();
    let all = serde_json::json!({
        "team": ids, "seed": seed, "time": o.time, "cleared": o.cleared, "mean": mean.time,
        "damage": o.allies.iter().map(|a| a.total).collect::<Vec<_>>(),
        "runs": runs.iter().map(|r| (r.0, r.2)).collect::<Vec<_>>(), "film": film,
    });
    std::fs::write(std::env::var("SORTIE").unwrap_or("/tmp/film.json".into()), serde_json::to_string(&all).unwrap()).unwrap();
}

#[test]
#[ignore]
fn gaps() {
    let b = station_core::combat::book::Book::from_json(&std::fs::read(std::env::var("LIVRE").unwrap_or(concat!(env!("CARGO_MANIFEST_DIR"), "/../../src-tauri/catalogue/comportements.json").into())).unwrap()).unwrap();
    let mut all = std::collections::BTreeMap::<String, usize>::new();
    let mut l: Vec<_> = b.beasts.values().collect();
    l.sort_by_key(|b| b.id);
    for x in l {
        println!("{} {} {:.1}% {:?}", x.id, x.name, x.fidelity() * 100.0, x.gaps);
        for g in &x.gaps {
            *all.entry(g.clone()).or_default() += 1;
        }
    }
    println!("{all:#?}");
}

/// Chances de victoire et conseils pour gagner, combat par combat :
/// EQUIPES="1501,1511,1502,1503", à lancer avec --nocapture.
#[test]
#[ignore]
fn secours() {
    use station_core::combat::advice::Context;
    use station_core::kits::Kits;
    let f = fixtures();
    let d = f.data();
    let kits = Kits::from_json(include_bytes!("../../../src-tauri/catalogue/kits.json")).unwrap();
    let ctx = Context { data: &d, kits: &kits, rotations: &f.rot };
    let teams = std::env::var("EQUIPES").unwrap_or("1015,1306,1508,1217".into());
    for ids in teams.split(' ') {
        let ids: Vec<u32> = ids.split(',').map(|i| i.parse().unwrap()).collect();
        let (team, roster) = faulty(&f, &kits, [ids[0], ids[1], ids[2], ids[3]]);
        for r in &f.rot.rotations {
            for n in &r.nodes {
                let t0 = std::time::Instant::now();
                let rep = ctx.analyse(n, &team, &roster, &[]).unwrap();
                println!(
                    "\n{} {} : {:.0} % ({:.0} % des PV), {} combats en {:?}",
                    r.mode, n.name, rep.odds.wins * 100.0, rep.odds.done * 100.0, rep.tests, t0.elapsed()
                );
                for a in &rep.odds.rescues {
                    println!("   {:3.0} % {} {:?}", a.wins * 100.0, a.character, a.change);
                }
                for a in &rep.advices {
                    println!("   -{:.1} % {} {:?}", a.gain * 100.0, a.character, a.change);
                }
            }
        }
    }
}
