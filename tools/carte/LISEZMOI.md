# Carte d'exploration

`node tools/carte/construire.mjs [sortie] [--tout]` écrit
`src-tauri/catalogue/carte.json` à partir de la carte interactive officielle de
HoYoLAB, publique et sans compte. `node --test tools/carte/essai.mjs` contrôle le
paquet et les calculs de l'interface (`ui/src/lib/carte.ts`).

Le workflow `carte.yml` le relance le mardi et le vendredi ; l'app télécharge le
résultat au lancement. Rien à faire tant qu'il réussit.

Le paquet ne contient que des positions, des noms et des adresses. Les images
restent chez HoYoverse : le PC garde celles qu'on a ouvertes, l'iPhone les
redemande.

## À savoir

- **Numéro de version** : la source refuse toute demande sans l'`app_version`
  inscrit dans le script de sa page. Le script va le chercher à chaque fois.
- **Noms** : la liste des points donne les noms en chinois ; les noms français
  viennent de `label/tree`. Un nom non traduit est pris en anglais.
- **Objets à collecter** : la source les mélange aux lieux. `COLLECTIONS` liste
  ceux qui se trouvent un par un (oiseaux en origami, Réminides…). À compléter
  quand un nouveau monde apporte les siens : chercher dans « place » une sorte
  qui revient des dizaines de fois.
- **Sites d'images** : une image d'un autre site est écartée et signalée. S'il en
  apparaît un officiel, l'ajouter à `SITES`, à `HOSTS` (station-core/src/carte.rs)
  et à la règle `img-src` de `vite.config.ts`.
- **Coffres comptés** : `chests` est le total officiel d'une zone. C'est celui
  des coffres visibles, salles comprises, sans les énigmes ni les coffres cachés :
  vrai au coffre près dans 60 zones sur 80 (27 déc. 2026), et de peu ailleurs. L'app
  coche donc les coffres visibles des zones finies. Elle lit ceux du joueur, un nombre par
  zone, avec son compte HoYoLAB (station-core/src/hoyolab/chests.rs) ; elle a besoin
  de `info.revision`, d'où un nouveau paquet à chaque version de la page.
- **Premier relevé** : une vingtaine de minutes avec `--tout`, quelques-unes sinon.

## Limites

- HoYoLAB complète un nouveau monde peu à peu : les totaux peuvent monter.
- Les points trouvés se cochent à la main : la source donne le nombre de coffres
  ouverts par le joueur, jamais lesquels.
