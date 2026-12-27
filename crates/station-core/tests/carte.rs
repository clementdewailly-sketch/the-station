use station_core::carte::{check, image_url};

fn pack() -> Vec<u8> {
    std::fs::read(concat!(env!("CARGO_MANIFEST_DIR"), "/../../src-tauri/catalogue/carte.json")).unwrap()
}

#[test]
fn the_published_map_is_sound() {
    let info = check(&pack()).unwrap();
    assert!(info.built_at > 1_700_000_000);
    assert!(info.revision.len() == 32 && info.chests.len() > 60, "de quoi lire les coffres du joueur");
}

#[test]
fn a_damaged_map_is_refused() {
    let good: serde_json::Value = serde_json::from_slice(&pack()).unwrap();
    let refused = |change: &dyn Fn(&mut serde_json::Value)| {
        let mut p = good.clone();
        change(&mut p);
        assert!(check(&serde_json::to_vec(&p).unwrap()).is_err());
    };
    refused(&|p| p["info"]["format"] = 99.into());
    refused(&|p| p["hosts"][0] = "https://exemple.fr/x/".into());
    refused(&|p| p["labels"] = serde_json::json!([]));
    refused(&|p| p["worlds"][1]["zones"][0]["parent"] = 999_999.into());
    refused(&|p| p["worlds"][1]["zones"][0]["floors"][0]["img"] = "99:x.png".into());
}

#[test]
fn only_map_images_are_asked_to_hoyoverse() {
    assert_eq!(
        image_url("carte/capture/act-upload.hoyoverse.com/sr-map-op/2023/a_1.png").unwrap(),
        "https://act-upload.hoyoverse.com/sr-map-op/2023/a_1.png?x-oss-process=image/resize,w_960/format,webp"
    );
    assert!(image_url("carte/plan/act.hoyoverse.com/a.PNG").is_some());
    for bad in [
        "carte/plan/exemple.fr/a.png", "carte/enorme/act.hoyoverse.com/a.png", "carte/plan/act.hoyoverse.com/../a.png",
        "carte/plan/act.hoyoverse.com/a.png?x=1", "carte/plan/act.hoyoverse.com/a.exe", "icon/a.png",
    ] {
        assert!(image_url(bad).is_none(), "{bad}");
    }
}
