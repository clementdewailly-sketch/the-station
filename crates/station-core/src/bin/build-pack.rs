//! Construit le paquet de catalogue embarqué dans l'app.
//!
//! Usage : build-pack <fichier de sortie> [langue] [révision]
//! Sans révision, la plus récente de StarRailRes est utilisée.

use std::process::ExitCode;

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
        let pack = station_core::net::download_pack(&revision, lang)?;
        let json = serde_json::to_vec(&pack)?;
        std::fs::write(out, &json)?;
        eprintln!(
            "paquet écrit : {out} ({} Ko, {} personnages, {} cônes, {} succès)",
            json.len() / 1024,
            pack.characters.len(),
            pack.light_cones.len(),
            pack.achievements.len()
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
