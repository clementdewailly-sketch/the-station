# Vœux et succès

`src-tauri/catalogue/suivi.json` nourrit les pages Vœux et Succès : bannières (vedettes, dates), revenus de la version, liste des succès en français et en anglais. Il est construit par `node tools/suivi/construire.mjs`. Chaque jour, le workflow « Vœux et succès » le refait et le publie ; l'app le télécharge d'elle-même et refuse un fichier incomplet.

Une partie vient des tables publiques du jeu (vedettes de chaque bannière, succès). L'autre, `calendrier.json`, est tenue à la main, car les dates ne sont publiées que dans les annonces officielles.

## À chaque nouvelle version du jeu

1. Relever dans l'annonce officielle (HoYoLAB, « Special Program » et annonce de la version) les dates des phases, les 4★ vedettes, les jades et sauts offerts. **Jamais de fuite** : une bannière non annoncée n'entre pas dans ce fichier.
2. Remplacer dans `calendrier.json` : `version`, `releve`, `sources`, `phases`, `offerts`, `revenus`, `annonces`.
   - `sauts` : identifiants des bannières dans les tables du jeu ; le script signale ceux qu'il ne trouve pas.
   - Une date avec son fuseau (`+08:00`) est la même pour tous. Une date sans fuseau est à l'heure du serveur : citer alors le champ dans `serveur`.
3. Lancer `node tools/suivi/construire.mjs`, puis `cargo test --release -p station-core --test suivi`.
4. Pour contrôler les conseils de recrutement : `cargo test --release -p station-core --test recruit -- --ignored --nocapture classement`. Avec `TOUS=1`, garder la sortie avant et après une modification du calcul pour comparer les gains.

Sans dates à jour, l'app n'invente rien : les bannières terminées disparaissent et le plan demande une date à la main.

## Modèle des chances

`crates/station-core/src/odds.rs`. Le jeu affiche une chance de base et une moyenne garantie ; la montée après la pitié douce est celle que les joueurs ont mesurée, elle retombe sur ces moyennes.

| Bannière | Base | Montée | Garanti | Vedette au « 50/50 » |
|---|---|---|---|---|
| Personnage | 0,6 % | +6 % par saut dès le 74e | 90 | 56,25 % |
| Cône | 0,8 % | +7 % par saut dès le 66e | 80 | 78,125 % |

Les tests vérifient ces moyennes. Les bannières de collaboration Fate ont leurs propres compteurs, comme le précise le jeu.
