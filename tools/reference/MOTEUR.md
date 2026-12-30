# Faire lire la base au moteur : étude

Étude du 30 décembre 2026. Rien n'est commencé : le moteur joue toujours `combat.txt`.

## Ce que la base contient aujourd'hui

3 371 lignes pour les personnages, les cônes et les ensembles.

| Sorte de ligne | Lignes | Le moteur pourrait-il la lire ? |
| --- | --- | --- |
| Bonus permanent (statistiques, traces, cônes, ensembles) | 337 | Oui, telle quelle. |
| Bonus sans condition, avec une durée ou une cible à traduire | 123 | Oui, après traduction de la durée et de la cible. |
| Action sans condition (dégâts, soin, énergie…) | 757 | Les montants, oui. L'ordre des coups dans la compétence manque. |
| Bonus ou action avec une condition | 1 660 | Non : la condition est une phrase en français. |
| Détail (seuil, cumul, charge) | 494 | Non : la valeur est là, son effet n'est pas écrit. |

## Ce qui manque

1. **Des conditions lisibles par le programme.** 1 766 conditions, 928 phrases différentes, dont 657 ne
   servent qu'une fois. Il faut les écrire dans la langue de `combat.txt` (`self.hpp <= 0.5`,
   `is(ult)`, `has(tgt, marque)`), à côté de la phrase, qui reste pour l'affichage.
2. **Le moment et l'ordre.** La base dit « quand il attaque » ; le moteur doit savoir si l'effet vient avant
   le premier coup, entre deux coups ou après l'attaque. Le jeu le dit par le nom de l'événement
   (`OnBeforeHitAll`, `OnAfterAttack`…) : `lire.mjs` le voit, `alleger.mjs` l'efface. Il suffit de le garder.
3. **L'enchaînement d'une compétence.** Quels coups, sur qui, dans quel ordre, et quels effets entre eux.
4. **Les compteurs et les états.** `combat.txt` déclare 423 variables (charges, cumuls, états). La base
   en donne les seuils et les maximums, pas les règles de gain et de dépense.
5. **Les décisions.** 211 lignes `use` disent quelle action choisir. Elles ne sont pas dans les fichiers du jeu,
   qui ne décrivent que le mode automatique. Elles resteront écrites à la main.

## Ordre conseillé

1. **Les bonus permanents** (337 lignes). Le moteur les prend dans la base, on les retire de `combat.txt`.
   Le moins risqué : `accord.rs` prouve déjà que les deux disent la même chose, et les combats témoins
   doivent rester identiques au chiffre près.
2. **Les montants des actions.** `combat.txt` garde l'enchaînement mais désigne la ligne de la base au lieu de
   recopier le facteur, le type et les conditions d'eidolon.
3. **Le moment des effets** gardé par le lecteur, puis les conditions les plus fréquentes traduites
   (une cinquantaine de phrases reviennent souvent), personnage par personnage.
4. **Ce qui reste à la main** : décisions, enchaînements particuliers, états propres à un seul kit.

Une même ligne lue par le moteur et par l'essai ne se contrôle plus elle-même. Avant de retirer un effet de
`combat.txt`, il faut donc un autre contrôle : les textes du jeu (`every_number_of_the_texts_is_in_the_base`),
et un coup réel quand on en a un.

Autre limite : une app déjà installée refuse un `combat.txt` qu'elle ne sait pas lire. Chaque étape demande donc
une version de l'app publiée avant le nouveau fichier.

Conclusion : les étapes 1 et 2 suppriment les recopies, là où l'erreur se glisse, sans toucher aux règles du combat.
Aller jusqu'au bout reviendrait à réécrire `combat.txt` sous une autre forme : l'essai d'accord rend
déjà ce service, l'étape 3 n'a d'intérêt que pour les kits simples.
