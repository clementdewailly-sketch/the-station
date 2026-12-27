//! Illustrations officielles publiées sur HoYoLAB, choisies par le joueur pour
//! la page d'un personnage ou une image à partager.
//!
//! La liste est dans l'interface (`ui/src/lib/art/artworks.json`, construite par
//! `tools/artworks/construire.mjs`) ; ici, seulement la règle qui dit quelles
//! images l'app a le droit de demander.

/// Hébergeur des images de HoYoLAB.
const HOST: &str = "https://upload-os-bbs.hoyolab.com/upload/";

/// Adresse d'une image demandée sous la forme `artwork/<taille>/<fichier>`,
/// allégée par l'hébergeur. `None` : ce n'est pas une illustration de HoYoLAB.
pub fn image_url(path: &str) -> Option<String> {
    let (size, file) = path.strip_prefix("artwork/")?.split_once('/')?;
    let width = match size {
        "vignette" => 480,
        "grande" => 2048,
        _ => return None,
    };
    let extension = file.rsplit_once('.')?.1.to_ascii_lowercase();
    let safe = file.split('/').all(|part| !part.is_empty())
        && file.matches('.').count() == 1
        && ["png", "jpg", "jpeg", "webp"].contains(&extension.as_str())
        && file.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'/' | b'_' | b'.'));
    safe.then(|| format!("{HOST}{file}?x-oss-process=image/resize,w_{width},limit_1/format,webp"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_hoyolab_uploads_are_asked_for() {
        assert_eq!(
            image_url("artwork/vignette/community/2026/12/22/3a1f_89.jpg").as_deref(),
            Some("https://upload-os-bbs.hoyolab.com/upload/community/2026/12/22/3a1f_89.jpg?x-oss-process=image/resize,w_480,limit_1/format,webp")
        );
        for bad in ["artwork/enorme/a/b.jpg", "artwork/grande/../x.jpg", "artwork/grande//x.jpg", "artwork/grande/a.exe", "artwork/grande/a.jpg?x=1", "artwork/grande/a@b.jpg", "icon/a.png"] {
            assert_eq!(image_url(bad), None, "{bad}");
        }
    }

    /// Chaque illustration proposée par l'interface doit pouvoir s'afficher.
    #[test]
    fn every_listed_artwork_is_allowed() {
        let list: serde_json::Value = serde_json::from_str(include_str!("../../../ui/src/lib/art/artworks.json")).unwrap();
        let files: Vec<&str> =
            list["posts"].as_array().unwrap().iter().flat_map(|p| p["images"].as_array().unwrap()).map(|i| i["file"].as_str().unwrap()).collect();
        assert!(files.len() > 200);
        for f in files {
            assert!(image_url(&format!("artwork/grande/{f}")).is_some(), "{f}");
        }
    }
}
