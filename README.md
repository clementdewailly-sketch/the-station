# The Station

App de bureau pour suivre son compte **Honkai: Star Rail** : personnages, reliques, vœux, succès et modes de fin de jeu.

Projet de fan privé et non officiel, sans lien avec HoYoverse.

## Installer

1. Ouvre l'onglet **Actions** du dépôt, puis le dernier passage vert de « Windows ».
2. En bas, dans **Artifacts**, télécharge `The-Station-Windows`, décompresse-le et lance le fichier `.exe`.
3. Windows peut afficher « Windows a protégé votre ordinateur » (éditeur inconnu) : clique sur *Informations complémentaires* puis *Exécuter quand même*.

Une fois les versions publiées (onglet **Releases**), l'app se met à jour toute seule.

### Sur iPhone

La version web s'ouvre dans Safari et s'installe avec « Sur l'écran d'accueil » : <https://clementdewailly-sketch.github.io/the-station/>.
Même base et mêmes calculs que sur PC, y compris hors connexion. Les données restent dans le téléphone ; on y reprend celles du PC avec un fichier de sauvegarde. La vitrine et la lecture à l'écran n'existent que sur PC.

La page est construite et mise en ligne par `.github/workflows/web.yml`, une fois GitHub Pages activé (Settings > Pages > Source > « GitHub Actions »).

## Ce que fait l'app

- **Compte** : ajout par UID, lecture de la vitrine publique via Enka (personnages, cônes, reliques avec leurs jets), saisie manuelle des autres personnages.
- **Compte HoYoLAB** (à activer, Windows seulement) : tu te connectes toi-même sur la vraie page ; l'app lit tes personnages et leur équipement, tes résultats de fin de jeu avec les équipes jouées, tes succès (cochés tout seuls), tes 5★ et ta pitié, tes coffres ouverts dans chaque zone de la carte, et ton énergie.
- **Vœux** : import de fichiers SRGF ou UIGF v4, pitié, garantie, moyenne, historique filtrable.
- **Succès** : les 1 993 succès du jeu par série, recherche, cases à cocher.
- **Page de chaque personnage** : analyse écrite pour l'app (rôle, points forts et faibles, comment le jouer, avec qui), compétences avec leurs valeurs à chaque niveau, eidolons, traces, stats par niveau, matériaux restants, kits, équipes et ton build. Tout est lisible sans connexion.
- **Kits recommandés** : pour chaque personnage, trois kits (casu, recommandé, expert) avec cônes, reliques, stats visées et équipes ; comparaison avec ton build et liste de ce qu'il faut améliorer en premier.
- **Planning de farm** : les personnages à monter, par priorité ; l'app compte les matériaux, l'EXP et les crédits, dit chaque jour où dépenser son énergie et estime la date où chacun sera prêt. Le stock saisi est déduit. Les coûts sont exacts ; les gains des calices pourpres et des boss de la semaine sont des moyennes relevées par des joueurs.
- **Univers parallèle** : le défi de la semaine et ses boss, les équations à viser avec les bénédictions à réunir, toutes les bénédictions, bizarreries et masques, les objectifs et le journal des parties.
- **Guerres des monnaies** : un composeur d'équipe avec les synergies en direct, une recherche d'équipes pour une synergie visée, les équipes publiées par des joueurs sur HoYoLAB (avec auteur et lien), l'équipement et ses recettes, les stratégies, les chances de la boutique, les objectifs et le journal des parties.
- **Carte** : les plans officiels de chaque zone, étage par étage, avec les coffres, énigmes, objets à collecter, ancres, ennemis et textes, une capture de l'endroit pour la plupart, une recherche, et la progression de ce que tu as trouvé.
- **Actualités** : les publications officielles du jeu, en français, avec le lien vers chaque article.
- **Reliques** : note sur 100 de chaque relique pour chaque personnage, meilleure répartition entre tes personnages, quoi garder, monter ou recycler, et classement des cavernes et ornements à farmer. Les conseils viennent des kits et de probabilités exactes, pas d'un combat simulé.
- **Boss et simulation** : les ennemis en cours dans les quatre modes de fin de jeu (faiblesses, PV, effets du moment), tes meilleures équipes contre eux, et les chances de victoire sur 400 combats joués contre le vrai comportement des ennemis, un combat à regarder action par action, et une analyse qui rejoue le combat des milliers de fois en changeant un réglage à la fois (traces, cône, statistiques, reliques, équipiers) pour classer ce qui fait vraiment gagner du temps. Tout est calculé sur l'ordinateur, sans service payant.
- **Lecture à l'écran** (à activer) : quand tu regardes la fiche d'un personnage dans le jeu, l'app lit ses stats, son cône, ses reliques et ses traces et met à jour son build, avec un historique daté. Les équipes affichées pendant l'exploration et les écrans de résultat de fin de jeu sont notés aussi.
- **Apparence** : 6 styles tout prêts, 9 ambiances, accent libre, polices, coins, surfaces, position du menu, fond, animations ; accueil en blocs à déplacer ; thèmes à enregistrer, exporter et importer ; contraste lisible garanti (WCAG AA).
- **Partage** : une image à poster ou un lien pour un build, une équipe, un résultat, une simulation ou la liste des personnages. Le lien contient tout, sans serveur ni UID (`ui/src/lib/share`).
- **Mises à jour** : catalogue du jeu, fiches, kits, analyses et boss vérifiés à chaque lancement (puis toutes les 3 h), app mise à jour automatiquement.

## Sécurité du compte

The Station ne lit jamais la mémoire du jeu et n'intercepte aucun échange réseau. Elle utilise uniquement des sources publiques (StarRailRes, Enka), les fichiers que tu importes, ce que tu saisis et, si tu les actives, la lecture à l'écran et ton compte HoYoLAB.

La lecture à l'écran copie l'image affichée par Windows à l'endroit de la fenêtre du jeu, comme une capture d'écran, et seulement quand cette fenêtre est visible. Le texte est reconnu sur ton ordinateur. Aucune image n'est gardée ni envoyée, sauf les captures de test que tu demandes, qui restent dans un dossier local. Tes données restent sur ton ordinateur.

**Compte HoYoLAB (facultatif).** Cet accès n'est pas officiel : le risque pour le compte n'est pas nul, et l'app le dit avant la connexion. Tu te connectes dans une fenêtre qui ouvre le vrai site ; l'app ne lit pas ton mot de passe. Elle garde seulement les cookies utiles à la lecture, chiffrés par Windows dans un fichier à part (`hoyolab.session`), hors des sauvegardes et de la synchro, et ne les envoie qu'à HoYoLAB. Elle ne fait que lire, peu souvent, et s'arrête au premier contrôle demandé par HoYoLAB : c'est à toi de le passer. Les succès et les vœux demandent un jeton à part, valable environ deux jours, obtenu au moment de la connexion ; pour le renouveler sans te reconnecter, il faut garder aussi le témoin de connexion `cookie_token`, plus puissant : l'app ne le fait que si tu coches la case prévue, expliquée avant la connexion. « Se déconnecter » efface tout de suite cette connexion.

**Import automatique (facultatif).** Si tu le lances, l'app déplace la souris et clique dans le jeu pour ouvrir les fiches de tes personnages. HoYoverse interdit les outils externes qui nuisent à l'équité du jeu : cet import ne donne aucun avantage, mais le risque pour le compte n'est pas nul. L'app te le rappelle avant de commencer, ne masque pas ses clics, ne vise jamais un bouton qui modifie quelque chose, et s'arrête dès que tu bouges la souris ou que le jeu ne réagit pas.

## Organisation du code

| Dossier | Rôle |
| --- | --- |
| `crates/station-core` | Cœur en Rust : catalogue, base SQLite, vitrine Enka, vœux, simulation. Testé seul (`cargo test -p station-core`). Les actions de l'interface sont dans `src/commands`, écrites une fois pour le PC et l'iPhone. |
| `crates/station-capture` | Copie de l'image de la fenêtre du jeu (Windows). |
| `crates/station-ocr` | Lecture du texte (modèles PP-OCRv6 dans `modeles`) et suivi des écrans. `cargo run --release -p station-ocr --example suivre -- dossier/*.png` rejoue des captures. |
| `crates/station-web` | Le même cœur en WebAssembly, pour la version web. Son test vérifie que chaque action demandée par l'interface existe des deux côtés. |
| `src-tauri` | Coquille de bureau Tauri 2 : ce qui dépend du PC (fenêtre, fichiers, réseau, lecture à l'écran). Contient le paquet de catalogue embarqué (`catalogue/fr.json`) et les fiches détaillées (`catalogue/fiches.json`) ; garde les images du jeu sur l'ordinateur. |
| `ui` | Interface Svelte 5 + TypeScript. `npm run dev` l'ouvre dans un navigateur avec un faux cœur. |
| `tools/complement` | Construit `catalogue/complement.json` depuis TurnBasedGameData : les personnages, cônes, reliques et succès sortis que StarRailRes n'a pas encore. Fusionné au chargement, sans jamais remplacer StarRailRes. `--verifier 1512,1513` compare le script à des fiches connues. |
| `tools/kits` | Construit le paquet des kits (`catalogue/kits.json`) depuis les sources publiques, sans exécuter leur code. `analyses.json` contient les textes de présentation : ils sont écrits pour l'app, un personnage à la fois, à compléter à chaque nouveauté. |
| `tools/modes` | Relève la saison des Guerres des monnaies et de l'Univers parallèle (`catalogue/modes.json`), avec les essais des calculs. Entretien : son `LISEZMOI.md`. |
| `tools/carte` | Relève la carte interactive officielle de HoYoLAB (`catalogue/carte.json`), deux fois par semaine : positions et adresses d'images, jamais les images elles-mêmes. Entretien : son `LISEZMOI.md`. |
| `tools/reference` | Lit les scripts du jeu et en tire les effets de chaque kit (`catalogue/reference.json`) et la fiche de chaque ennemi (`catalogue/ennemis.json`), chaque jour. Format et entretien : son `LISEZMOI.md`. |
| `tools/actus` | Relève les actualités officielles et les équipes de joueurs des Guerres des monnaies (`catalogue/actus.json`) sur les pages publiques de HoYoLAB, toutes les quatre heures. Titres, faits et liens seulement : jamais le texte d'un auteur. |
| `tools/combat` | Relève les boss et effets en cours (`catalogue/rotations.json`) et traduit les règles de leurs ennemis (`catalogue/comportements.json`). Son `LISEZMOI.md` explique `catalogue/combat.txt`, qui décrit pour la simulation chaque personnage, cône, relique et effet : à compléter à chaque nouveauté. |
| `tools/fiabilite` | Contrôle interne des conseils : les compare aux joueurs relevés en fin de jeu et au simulateur, garde les désaccords tranchés. Rien n'apparaît dans l'app. Entretien : son `LISEZMOI.md`. |
| `tools/web` | Version web : `construire.mjs` la construit dans `dist-web`, `essai.mjs` la parcourt au format iPhone dans un vrai navigateur. |
| `tools/suivi` | Construit `catalogue/suivi.json` : bannières et succès. Les dates, prises dans les annonces officielles, se tiennent à la main dans `calendrier.json` ; voir son `LISEZMOI.md`. |
| `tools/succes` | Les guides des succès : étapes, difficulté et vidéo (`catalogue/guides-succes.json`). Écrits à la main, à compléter à chaque version du jeu ; voir son `LISEZMOI.md`. |
| `tools/farm` | Relève les noms des lieux où dépenser son énergie (`lieux.mjs`, à relancer quand le jeu ajoute un lieu) et contrôle le planning. |
| `design` | Logo original (SVG). |
| `.github/workflows` | Construction Windows et publication des versions ; version web ; mise à jour quotidienne des kits, des boss, des bannières et des succès. |

Développement : `npm ci` puis `npx tauri dev`. Régénérer le catalogue et les fiches : `cargo run -p station-core --bin build-pack -- src-tauri/catalogue/fr.json fr`. Régénérer les nouveautés puis les kits : `node tools/complement/construire.mjs`, `node tools/kits/construire.mjs`. Régénérer les boss : `node tools/combat/construire.mjs`. Régénérer les bannières et les succès : `node tools/suivi/construire.mjs`. Régénérer les deux modes : `node tools/modes/construire.mjs`. Régénérer la carte : `node tools/carte/construire.mjs`. Régénérer la base de référence : `node tools/reference/construire.mjs`, `node tools/reference/ennemis.mjs`.

## Crédits

- Données du jeu : [StarRailRes](https://github.com/Mar-7th/StarRailRes) (Mar-7th, AGPL-3.0), et TurnBasedGameData (DimbreathBot) pour les nouveautés. Images et noms : © HoYoverse.
- Kits expert (reliques, stats visées, priorités) : repères factuels relevés à la main dans les guides de [Prydwen](https://www.prydwen.gg/star-rail/) (© Prydwen.gg), sans reprise de texte ; chaque fiche renvoie vers son guide. Fichier `tools/kits/expert.json`.
- Équipes les plus jouées et contrôle des conseils : [MocData](https://huggingface.co/datasets/LvlUrArti/MocData) de LvlUrArti (MIT) ; seuls des totaux sont gardés, aucun joueur.
- Poids des sous-stats, équipes, probabilités des reliques et formules de dégâts (relues puis réécrites) : [Fribbels hsr-optimizer](https://github.com/fribbels/hsr-optimizer) (MIT, © 2024 Fribbels).
- Boss, effets et conseils affichés en jeu (reliques, cônes) : [TurnBasedGameData](https://github.com/DimbreathBot/TurnBasedGameData).
- Images des ennemis : [StarRailTextures](https://github.com/umaichanuwu/StarRailTextures). © HoYoverse.
- Gains moyens par lieu (planning de farm) : relevés du [wiki chinois du jeu](https://wiki.biligame.com/sr).
- Guides des succès : difficultés et une partie des vidéos de [StarDB](https://stardb.gg), étapes écrites d'après StarDB et [Honkai: Star Rail Wiki](https://honkai-star-rail.fandom.com) (CC BY-SA). Les vidéos appartiennent à leurs auteurs : l'app affiche leur titre et leur chaîne, et ouvre leur page YouTube.
- Vitrine des joueurs : [Enka.Network](https://enka.network).
- Reconnaissance de texte : [PaddleOCR](https://github.com/PaddlePaddle/PaddleOCR) (modèles PP-OCRv6, Apache 2.0), exécutés par [rten](https://github.com/robertknight/rten).
- Polices : Barlow et Barlow Condensed (SIL Open Font License).
