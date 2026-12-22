# The Station

App de bureau pour suivre son compte **Honkai: Star Rail** : personnages, reliques, vœux, succès, et bientôt les modes de fin de jeu.

Projet de fan privé et non officiel, sans lien avec HoYoverse.

## Installer

1. Ouvre l'onglet **Actions** du dépôt, puis le dernier passage vert de « Windows ».
2. En bas, dans **Artifacts**, télécharge `The-Station-Windows`, décompresse-le et lance le fichier `.exe`.
3. Windows peut afficher « Windows a protégé votre ordinateur » (éditeur inconnu) : clique sur *Informations complémentaires* puis *Exécuter quand même*.

Une fois les versions publiées (onglet **Releases**), l'app se met à jour toute seule.

## Ce que fait l'app (étape 1 : fondations)

- **Compte** : ajout par UID, lecture de la vitrine publique via Enka (personnages, cônes, reliques avec leurs jets), saisie manuelle des autres personnages.
- **Vœux** : import de fichiers SRGF ou UIGF v4, pitié, garantie, moyenne, historique filtrable.
- **Succès** : les 1 993 succès du jeu par série, recherche, cases à cocher.
- **Kits recommandés** : pour chaque personnage, trois kits (casu, recommandé, expert) avec cônes, reliques, stats visées et équipes ; comparaison avec ton build et liste de ce qu'il faut améliorer en premier.
- **Thème** : 7 ambiances, accent libre, taille du texte, densité, coins, fond, animations ; export et import de thèmes ; contraste lisible garanti (WCAG AA).
- **Mises à jour** : catalogue du jeu et kits vérifiés toutes les 24 h, app mise à jour automatiquement.

## Sécurité du compte

The Station ne lit jamais la mémoire du jeu, n'intercepte aucun échange réseau et ne pilote pas le jeu. Elle utilise uniquement des sources publiques (StarRailRes, Enka), les fichiers que tu importes et ce que tu saisis. Tes données restent sur ton ordinateur.

## Organisation du code

| Dossier | Rôle |
| --- | --- |
| `crates/station-core` | Cœur en Rust : catalogue, base SQLite, vitrine Enka, vœux, calculs à venir. Testé seul (`cargo test -p station-core`). |
| `src-tauri` | Coquille de bureau Tauri 2 : expose le cœur à l'interface. Contient le paquet de catalogue embarqué (`catalogue/fr.json`). |
| `ui` | Interface Svelte 5 + TypeScript. `npm run dev` l'ouvre dans un navigateur avec un faux cœur. |
| `tools/kits` | Construit le paquet des kits (`catalogue/kits.json`) depuis les sources publiques, sans exécuter leur code. |
| `design` | Logo original (SVG). |
| `.github/workflows` | Construction Windows et publication des versions ; mise à jour hebdomadaire des kits. |

Développement : `npm ci` puis `npx tauri dev`. Régénérer le catalogue : `cargo run -p station-core --bin build-pack -- src-tauri/catalogue/fr.json fr`. Régénérer les kits : `node tools/kits/construire.mjs`.

## Crédits

- Données du jeu : [StarRailRes](https://github.com/Mar-7th/StarRailRes) (Mar-7th, AGPL-3.0). Images et noms : © HoYoverse.
- Kits expert (reliques, stats visées, priorités) : repères factuels relevés à la main dans les guides de [Prydwen](https://www.prydwen.gg/star-rail/) (© Prydwen.gg), sans reprise de texte ; chaque fiche renvoie vers son guide. Fichier `tools/kits/expert.json`.
- Poids des sous-stats et équipes : [Fribbels hsr-optimizer](https://github.com/fribbels/hsr-optimizer) (MIT, © 2024 Fribbels).
- Conseils affichés en jeu (reliques, cônes) : [TurnBasedGameData](https://github.com/DimbreathBot/TurnBasedGameData).
- Vitrine des joueurs : [Enka.Network](https://enka.network).
- Polices : Barlow et Barlow Condensed (SIL Open Font License).
