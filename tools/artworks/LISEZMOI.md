# Illustrations des personnages

L'app propose pour chaque personnage des illustrations officielles, sur sa page
(« Personnaliser ») et sur les images à partager (« Changer l'illustration »).

## Sources

- **HoYoLAB, compte officiel Honkai: Star Rail** : publications choisies à la
  main dans `choix.txt`. Le dépôt et l'app ne contiennent que les adresses ;
  chaque image garde un lien vers sa publication.
- **Cônes de lumière du jeu** (StarRailRes) : `cones.json` dit qui apparaît sur
  chacun, d'après le wiki Fandom (texte sous CC BY-SA, aucune image reprise).

Toutes ces images sont © HoYoverse.

## Fan arts : jamais dans le dépôt

Un fan art appartient à son auteur, et ce dépôt est public. L'app n'en propose
donc aucun : le joueur ajoute son propre fichier, qui reste sur son appareil
(réglage `art.own.<personnage>`, jamais envoyé vers l'iPhone). Il indique
l'auteur, cité sur la page et sur l'image partagée. Sans nom, l'image porte
« auteur non précisé ».

## À chaque version du jeu

1. `node tools/artworks/construire.mjs --nouveau` liste les publications récentes.
2. Les regarder, et ajouter les bonnes à `choix.txt`. Écarter annonces, modes
   d'emploi et images couvertes de texte.
3. Ajouter les nouveaux cônes à `cones.json`.
4. Si un personnage reçoit une nouvelle forme, l'ajouter à `FORMS` dans
   `ui/src/lib/art/art.ts`.
5. `node tools/artworks/construire.mjs` refait `ui/src/lib/art/artworks.json`.
6. `node tools/artworks/reglages.test.mjs` et `cargo test -p station-core artwork`.

## Limite du navigateur

HoYoLAB laisse afficher ses images sur un autre site, mais pas les redessiner
dans une autre image. L'app PC les télécharge elle-même et n'a pas ce problème.
La version iPhone ne propose donc, pour un partage, que l'illustration du jeu,
les cônes et l'image du joueur.
