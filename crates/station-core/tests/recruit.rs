//! Gain d'un personnage à obtenir, sur les combats en cours.

use station_core::catalogue::Catalogue;
use station_core::combat::advice::Context;
use station_core::combat::builds::model;
use station_core::combat::lang::parse;
use station_core::combat::recruit::Recruit;
use station_core::combat::rotations::Rotations;
use station_core::combat::setup::{Build, Data};
use station_core::combat::view::distinct;
use station_core::kits::{Kits, Tier};
use station_core::sheets::Sheets;
use station_core::suivi::Suivi;

fn with(f: impl FnOnce(&Context, &Suivi)) {
    let cat = Catalogue::from_json(include_bytes!("../../../src-tauri/catalogue/fr.json")).unwrap();
    let sheets = Sheets::from_json(include_bytes!("../../../src-tauri/catalogue/fiches.json")).unwrap();
    let lib = parse(include_str!("../../../src-tauri/catalogue/combat.txt")).unwrap_or_else(|e| panic!("{e}"));
    let rot = Rotations::from_json(include_bytes!("../../../src-tauri/catalogue/rotations.json")).unwrap();
    let kits = Kits::from_json(include_bytes!("../../../src-tauri/catalogue/kits.json")).unwrap();
    let suivi = Suivi::from_json(include_bytes!("../../../src-tauri/catalogue/suivi.json")).unwrap();
    let data = Data { catalogue: &cat, sheets: &sheets, library: &lib, skills: &rot.skills, elation: &rot.elation };
    f(&Context { data: &data, kits: &kits, rotations: &rot }, &suivi);
}

fn roster(ctx: &Context, ids: &[u32]) -> Vec<Build> {
    ids.iter()
        .map(|id| {
            let b = model(ctx.data, ctx.kits.character(*id).unwrap(), Tier::Recommended, None, 3.0).unwrap();
            Build { assumed: false, ..b }
        })
        .collect()
}

#[test]
fn a_recruit_never_hurts() {
    with(|ctx, suivi| {
        let now = station_core::now_secs() as i64;
        let r = ctx.rotations.current("moc", now, 3600).unwrap();
        let mine = roster(ctx, &[1308, 1303, 1208, 1006, 1217, 1005, 1106, 1203]);
        let d = distinct("moc", r.nodes.len());
        let base = ctx.baseline(&r.nodes, &mine, &[], d);
        // Nouveau personnage, puis cône pour un personnage déjà là.
        for r2 in [
            Recruit { character: 1512, cone: None },
            Recruit { character: 1308, cone: suivi.signatures.get(&1308).copied() },
        ] {
            let g = ctx.gain(&base, &mine, &[], r2).unwrap();
            assert!((0.0..1.0).contains(&g.gain), "{g:?}");
            // Chaque personnage ne sert qu'une fois parmi les combats liés.
            let mut used: Vec<u32> = g.nodes[..d].iter().flat_map(|n| n.team.clone()).collect();
            let n = used.len();
            used.sort_unstable();
            used.dedup();
            assert_eq!(used.len(), n);
        }
        // Personnage absent des fiches : pas de chiffre inventé.
        assert!(ctx.gain(&base, &mine, &[], Recruit { character: 9999, cone: None }).is_none());
    });
}

/// Classement de tous les personnages limités pour un compte moyen :
/// `cargo test --release -p station-core --test recruit -- --ignored --nocapture`.
/// `NU=1` : ni cônes ni reliques, comme un compte saisi à la main (combats plus longs).
/// `ESSAI=1` : les personnages du compte fictif de l'essai Windows.
/// `TOUS=1` : affiche tous les candidats, pour comparer deux versions du calcul.
#[test]
#[ignore]
fn classement() {
    with(|ctx, suivi| {
        let now = station_core::now_secs() as i64;
        let mut ids = vec![1308, 1303, 1208, 1006, 1217, 1005, 1106, 1203, 1304, 1220, 1112, 1218, 1101, 1225, 1310, 1301];
        if std::env::var("ESSAI").is_ok() {
            ids = vec![1308, 1208, 1106, 1218, 1303, 1005, 1307, 1217, 1309, 1220, 1304, 1112];
        }
        let mut mine = roster(ctx, &ids);
        if std::env::var("NU").is_ok() {
            mine.iter_mut().for_each(|b| (b.relics, b.cone) = (Vec::new(), None));
        }
        let show = if std::env::var("TOUS").is_ok() { 99 } else { 12 };
        let name = |i: u32| ctx.data.catalogue.character(i).map_or(String::new(), |c| c.name.clone());
        for mode in ["moc", "pf", "as", "aa"] {
            let r = ctx.rotations.current(mode, now, 3600).unwrap();
            let t0 = std::time::Instant::now();
            let base = ctx.baseline(&r.nodes, &mine, &[], distinct(mode, r.nodes.len()));
            println!("{mode} : sans renfort {:?}", t0.elapsed());
            let t0 = std::time::Instant::now();
            let list: Vec<Recruit> = suivi
                .signatures
                .keys()
                .filter(|c| !ids.contains(c))
                .map(|&character| Recruit { character, cone: None })
                .collect();
            let mut all: Vec<_> = ctx.gains(&base, &mine, &[], &list, |_| {}).into_iter().filter_map(|f| f.gain).collect();
            println!("  {} candidats en {:?}", all.len(), t0.elapsed());
            all.sort_by(|a, b| b.opened.cmp(&a.opened).then(b.gain.total_cmp(&a.gain)));
            for g in all.iter().take(show) {
                println!(
                    "  {:<28} {:>5.1} %  ouvre {}  {:?}",
                    name(g.character),
                    g.gain * 100.0,
                    g.opened,
                    g.nodes.iter().map(|n| (n.before.map(|x| x as i32), n.after.map(|x| x as i32))).collect::<Vec<_>>()
                );
            }
        }
    });
}
