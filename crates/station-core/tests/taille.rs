//! Un fichier de code reste lisible d'une traite : au-delà de 800 lignes, il se
//! découpe par sujet.

use std::path::Path;

const LIMIT: usize = 800;

fn visit(dir: &Path, long: &mut Vec<String>) {
    for entry in std::fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        let name = path.file_name().unwrap().to_string_lossy().to_string();
        if path.is_dir() {
            if !["target", "node_modules", "gen"].contains(&name.as_str()) {
                visit(&path, long);
            }
        } else if [".rs", ".ts", ".svelte", ".mjs"].iter().any(|e| name.ends_with(e)) {
            let lines = std::fs::read_to_string(&path).unwrap().lines().count();
            if lines > LIMIT {
                long.push(format!("{} : {lines} lignes", path.display()));
            }
        }
    }
}

#[test]
fn no_file_is_too_long() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let mut long = Vec::new();
    for dir in ["crates", "src-tauri", "ui", "tools"] {
        visit(&root.join(dir), &mut long);
    }
    assert!(long.is_empty(), "à découper par sujet (limite : {LIMIT} lignes)\n{}", long.join("\n"));
}
