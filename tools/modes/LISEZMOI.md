# Univers parallèle et Guerres des monnaies

`node tools/modes/construire.mjs [sortie]` écrit `src-tauri/catalogue/modes.json`
à partir des tables publiques du jeu (DimbreathBot/TurnBasedGameData) et de
StarRailRes. Avec `--local dossier`, il lit une copie sur le disque.
`node --test tools/modes/essai.mjs` vérifie les calculs de l'interface
(`ui/src/lib/modes.ts`) sur ce paquet.

Le workflow `modes.yml` le relance chaque jour ; l'app télécharge le résultat au
lancement. Rien à faire tant qu'il réussit.

## À chaque version ou saison

- **Champs masqués** : certaines tables ont des noms de champs qui changent à
  chaque version. Ils sont reconnus à leur contenu (`champ()`). Si la
  construction s'arrête sur « champ … : 0 candidats », adapter le test.
- **Balises de texte** : un « balise oubliée » signale une balise nouvelle, à
  traiter dans `dire()`.
- **Personnages** : ceux que StarRailRes ne connaît pas ne sont pas sortis et
  sont ignorés. Les invités propres au mode sont dans `INVITES`.
- **Défi de la semaine** : les tables numérotent les défis sans les dater.
  `REPERE` fixe un numéro et son lundi (le n° 105 est celui du 7 septembre
  2026, d'après les pages du wiki, une semaine par numéro). Si le nom
  affiché en jeu diffère de celui de l'app, corriger `REPERE`.
- **Conseils de joueurs** : `ui/src/lib/modes-tips.ts`, une phrase résumée avec
  sa source et sa version. À relire, et à retirer quand ils datent.

## Aide en direct

La petite fenêtre au-dessus du jeu (PC) suit la phase de préparation d'une partie :

- `crates/station-core/src/screen/currency.rs` : zones de l'écran et sens des textes ;
- `crates/station-ocr/src/faces.rs` : personnages posés, sans nom à l'écran. Le
  trait de couleur sous chaque portrait donne la place et le coût, puis le visage
  est comparé aux icônes ;
- `crates/station-ocr/src/watcher/currency.rs` : ne relit que ce qui a changé ;
- `src-tauri/src/live.rs` : la fenêtre, exclue des captures d'écran pour que
  l'app lise le jeu à travers elle ;
- `ui/src/lib/live.ts` : les conseils, vérifiés par `node --test tools/modes/direct.mjs`.

Pour rejouer de vraies captures (à ne jamais ajouter au dépôt, qui est public) :
`cargo run --release -p station-ocr --example monnaies -- dossier-d-icones *.png`.

À revoir à chaque saison : `POOL`, `KEEP` et les plans de `isLast` dans `live.ts`.
L'expérience à atteindre est lue à l'écran, car elle diffère des tables.

## Limites

- L'aide en direct ne lit ni l'équipement, ni les emblèmes, ni les stratégies. Elle
  a été réglée sur trois captures en 16:9, jeu en anglais.

- Ces deux modes ne sont pas simulés. La recherche d'équipe compte les paliers
  de synergie actifs ; elle ne dit pas quelle équipe est la plus forte.
- Les boss du premier plan sont tirés au hasard : la source ne donne que des
  listes, affichées si elles ont quatre noms ou moins.
- Les thèmes des équations viennent des mots de leur texte anglais.
