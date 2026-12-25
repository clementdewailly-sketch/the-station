# Guides des succès

Pour chaque succès : quoi faire, étape par étape, et une vidéo YouTube. L'app les affiche dans la page Succès (bouton « Guide »).

| Fichier | Contenu |
| --- | --- |
| `etapes.txt` | Les étapes, une ligne par succès : `4043014=Première étape.;;Deuxième étape.` |
| `videos.json` | La vidéo : numéro, titre, chaîne et, si besoin, la seconde de départ |
| `faits.json` | Difficulté (`d` : 1 facile, 2 moyenne, 3 difficile) et `t` si le succès demande plusieurs jours |
| `construire.mjs` | Réunit le tout dans `src-tauri/catalogue/guides-succes.json` ; `--verifier` contrôle sans écrire |

## Écrire une étape

- Phrases courtes, tutoiement, une action par étape.
- Un nom du jeu s'écrit `[Quartier de Colombeaux|Dovebrook District]` : le nom officiel français, puis l'anglais. `[Penacony]` suffit s'ils sont identiques.
- Un `~` après le numéro (`4043014~=…`) dit que les étapes sont déduites de l'objectif affiché par le jeu ; l'app le signale. L'enlever une fois les étapes confirmées par un guide de joueurs.
- Jamais d'information tirée d'une fuite ou d'une bêta.

## À chaque version du jeu

1. Lancer `node tools/succes/construire.mjs --verifier` : il donne la liste des succès sans guide.
2. Ajouter leurs lignes dans `etapes.txt`. Les noms officiels viennent des tables TextMapEN et TextMapFR de TurnBasedGameData.
3. Ajouter les vidéos dans `videos.json`. Les listes de lecture publiques des chaînes de guides suffisent ; ne pas parcourir la recherche YouTube avec un script (`/results` est interdit par leur robots.txt). Le titre et la chaîne se lisent avec `https://www.youtube.com/oembed?url=…`.
4. Lancer `node tools/succes/construire.mjs`.

Un succès sans vidéo garde un bouton qui ouvre la recherche YouTube, déjà remplie. Un succès sans guide aussi.

## Sources

Difficultés et une partie des vidéos : [StarDB](https://stardb.gg). Étapes écrites pour l'app d'après [Honkai: Star Rail Wiki](https://honkai-star-rail.fandom.com) (CC BY-SA) et StarDB. Noms officiels : TurnBasedGameData, © HoYoverse. Les vidéos appartiennent à leurs auteurs ; l'app ne fait qu'un lien.
