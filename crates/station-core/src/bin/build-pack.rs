//! Construit les paquets embarqués dans l'app : le catalogue, et les fiches
//! détaillées (`fiches.json`, écrit dans le même dossier).
//!
//! Usage : build-pack <fichier de sortie> [langue] [révision]
//! Sans révision, la plus récente de StarRailRes est utilisée. Un paquet dont les
//! données n'ont pas changé reste tel quel : sa date ne suffit pas à le réécrire.

use std::path::Path;
use std::process::ExitCode;

/// Écrit un paquet, sauf si celui en place a déjà les mêmes données.
fn write(path: &Path, json: &[u8], fingerprint: &str) -> station_core::Result<&'static str> {
    let old = std::fs::read(path).ok().and_then(|b| serde_json::from_slice::<serde_json::Value>(&b).ok());
    if old.is_some_and(|o| o["info"]["fingerprint"] == fingerprint) {
        return Ok("inchangé");
    }
    std::fs::write(path, json)?;
    Ok("écrit")
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let Some(out) = args.first() else {
        eprintln!("usage : build-pack <sortie.json> [langue] [révision]");
        return ExitCode::from(2);
    };
    let lang = args.get(1).map(String::as_str).unwrap_or("fr");
    let result = (|| -> station_core::Result<()> {
        let revision = match args.get(2) {
            Some(r) => r.clone(),
            None => station_core::net::latest_revision_or_branch(),
        };
        eprintln!("source : {} @ {revision} ({lang})", station_core::catalogue::SOURCE_REPO);
        let (pack, sheets) = station_core::net::download_packs(&revision, lang)?;
        let json = serde_json::to_vec(&pack)?;
        let done = write(Path::new(out), &json, &pack.info.fingerprint)?;
        eprintln!(
            "paquet {done} : {out} ({} Ko, {} personnages, {} cônes, {} succès)",
            json.len() / 1024,
            pack.characters.len(),
            pack.light_cones.len(),
            pack.achievements.len()
        );
        let path = Path::new(out).with_file_name("fiches.json");
        let json = serde_json::to_vec(&sheets)?;
        let done = write(&path, &json, &sheets.info.fingerprint)?;
        eprintln!(
            "paquet {done} : {} ({} Ko, {} personnages, {} cônes, jeu {})",
            path.display(),
            json.len() / 1024,
            sheets.characters.len(),
            sheets.cones.len(),
            sheets.info.game_version
        );
        Ok(())
    })();
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("échec : {e}");
            ExitCode::FAILURE
        }
    }
}
