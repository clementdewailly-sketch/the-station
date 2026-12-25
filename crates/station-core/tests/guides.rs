//! Guides des succès : le fichier de l'app doit rester lisible par l'interface.

use serde_json::Value;

#[test]
fn guides_bien_formes() {
    let guides: Value = serde_json::from_str(include_str!("../../../src-tauri/catalogue/guides-succes.json")).unwrap();
    let guides = guides.as_object().unwrap();
    assert!(guides.len() >= 2024, "{} guides seulement", guides.len());
    for (id, g) in guides {
        assert!(id.parse::<u32>().is_ok(), "numéro {id}");
        let steps = g["s"].as_array().unwrap();
        assert!(!steps.is_empty(), "{id} : aucune étape");
        for s in steps {
            let s = s.as_str().unwrap();
            // Chaque nom du jeu est entre crochets, français puis anglais, sans rien d'imbriqué.
            let mut inside = false;
            for c in s.chars() {
                match c {
                    '[' => assert!(!std::mem::replace(&mut inside, true), "{id} : {s}"),
                    ']' => assert!(std::mem::replace(&mut inside, false), "{id} : {s}"),
                    '|' => assert!(inside, "{id} : {s}"),
                    '{' | '}' => panic!("{id} : {s}"),
                    _ => {}
                }
            }
            assert!(!inside, "{id} : {s}");
        }
        if let Some(v) = g.get("v") {
            let v = v.as_array().unwrap();
            assert_eq!(v[0].as_str().unwrap().len(), 11, "{id} : vidéo");
            assert!(!v[1].as_str().unwrap().is_empty(), "{id} : titre de la vidéo");
        }
    }
}
