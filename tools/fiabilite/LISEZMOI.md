# Contrôle interne des conseils

L'app donne des conseils ; ce dossier vérifie qu'ils tiennent. Tout se passe à la construction des données : l'app n'affiche ni note, ni écart, ni avertissement.

Règle : **populaire ne veut pas dire meilleur**. Un écart avec une référence ouvre une question. Elle se tranche avec le simulateur (qui lit les règles du jeu), les textes du jeu et les résultats des joueurs à équipe égale, jamais avec la seule popularité.

## Ce qui est contrôlé, et par quoi

| Conseil | Source du conseil | Témoin indépendant | Limite |
| --- | --- | --- | --- |
| Cônes, reliques, stats principales | jeu, Prydwen, Fribbels | joueurs + simulateur | la survie ne se juge pas à la vitesse : joueurs seulement |
| Poids des sous-stats | Fribbels, guides | effet d'un jet sur le résultat des joueurs | seulement les personnages très joués |
| Stats visées | guides | stats des joueurs | un objectif de fin de build dépasse normalement la médiane |
| Équipes | joueurs, puis Fribbels | simulateur (`equipes`) | l'accord `teams.top` ne prouve rien : même source |
| Simulateur | scripts du jeu | classement des équipes par les joueurs (`classement`) | Ombre apocalyptique, même combat des deux côtés |
| Vœux (« Qui tirer ») | simulateur, équipes | aucun | hérite de la fiabilité des équipes et du simulateur |
| Farm | gains relevés | aucun | pas de second relevé public trouvé |

## Fichiers

- `relever.mjs` : lit les tableaux de [MocData](https://huggingface.co/datasets/LvlUrArti/MocData) (LvlUrArti, MIT) et écrit `references.json`. Des totaux seulement, **aucun identifiant de joueur**. Ne refait rien si l'édition est déjà relevée (`--forcer` pour refaire, `--cache dossier` pour garder les tableaux).
- `comparer.mjs` : mesure l'accord et liste les écarts dans `bilan.json`. `--avant ancien.json` échoue si un accord baisse de plus de 5 points ; `--questions fichier` exporte les écarts.
- `trancher.mjs` : propose une décision pour chaque écart d'équipement, d'après la sortie du test `juge`.
- `decisions.json` : décisions appliquées par `tools/kits/construire.mjs`.
- `crates/station-core/tests/fiabilite.rs` : `juge` rejoue chaque choix, `equipes` compare deux paquets de kits, `classement` compare le simulateur aux joueurs avec le dernier relevé, `classement_fige` fait de même à chaque contrôle avec des données figées (`tests/temoins/donnees/joueurs.json`).

## Une décision

`{"id", "tier", "field", "choice", "action", …}`. `tier` absent = Recommandé et Expert ; le kit Accessible n'est jamais touché. `field` : `cones`, `sets` (`102+116` pour deux fois deux pièces), `ornaments`, `mains.body|feet|sphere|rope`, `weights`, `targets`.

- `add` : ajoute ou déplace au rang `rank` (1 = premier).
- `weight` : fixe le poids d'une sous-stat à `value`.
- `keep` : écart voulu, ne plus le signaler.

`evidence` garde les preuves : `share` (part des joueurs), `players` et `se` (résultat à équipe égale, en écarts types, et sa marge), `sim` (temps gagné en % face au premier choix du kit), `guide` (déjà dans le kit Expert). `manual: true` protège une décision écrite à la main, avec sa raison dans `why`.

## À chaque nouvelle édition

Le relevé et la comparaison tournent chaque jour dans `kits.yml` ; si l'accord baisse, les nouveaux kits sont retenus. Pour trancher les nouveaux écarts :

```
SORTIE=/tmp/juge.json cargo test --release -p station-core --test fiabilite juge -- --ignored
node tools/fiabilite/trancher.mjs /tmp/juge.json
node tools/kits/construire.mjs && node tools/fiabilite/comparer.mjs
AVANT=anciens-kits.json cargo test --release -p station-core --test fiabilite equipes -- --ignored --nocapture
cargo test --release -p station-core --test fiabilite classement -- --ignored --nocapture
```

`fictions` compare les scores de Fiction pure à ceux des joueurs d'une saison passée. Relever d'abord cette saison dans un dossier à part, puis le donner au test :

```
node tools/combat/construire.mjs /tmp/passe --aussi 2027
DONNEES=/tmp/passe SAISON=2027 cargo test --release -p station-core --test fiabilite fictions -- --ignored --nocapture
```

`juge` prend environ 6 minutes pour tous ; `PERSOS=1005,1308` limite à quelques personnages. `equipes` prend environ une minute et demie. Relire les changements avant de publier : `trancher.mjs` ne connaît pas les styles de jeu (Himeko en surcharge, par exemple).
