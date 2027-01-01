# Base de référence

Ce que le jeu fait vraiment, lu dans ses scripts : les effets de chaque kit et la fiche de
chaque ennemi. `combat.txt` reste ce que le simulateur joue ; cette base sert à le contrôler
et à montrer les faits dans l'app. Elle ne se corrige pas à la main : on corrige le lecteur.

| Fichier | Rôle |
| --- | --- |
| `source.mjs` | Lit les tables et les scripts (dépôt public DimbreathBot/TurnBasedGameData, ou `--local dossier`). |
| `lire.mjs` | Suit un script et relève ses états, effets, conditions et actions. |
| `alleger.mjs` | Réduit un kit à une ligne par effet. |
| `construire.mjs` | Personnages, cônes, ensembles : `src-tauri/catalogue/reference.json`. |
| `kits-formules.json` | Ce que le script ne dit pas, écrit à la main d'après le texte du jeu (voir plus bas). |
| `ennemis.mjs` | Ennemis : `src-tauri/catalogue/ennemis.json`. |

`--brut fichier` garde en plus la lecture complète (états internes, conditions du script), utile
pour comprendre une ligne. `--seul 1310,cones` limite `construire.mjs` à ces kits, sans rien publier.
Le relevé tourne chaque jour (`reference.yml`) ; les tests sont dans `crates/station-core/tests/reference.rs`.

## `reference.json`

`persos` (numéro ; la version renforcée porte son numéro devant : `11005`), `cones`, `ensembles`
(puis « 2 » ou « 4 » pièces) : une liste de lignes. Exemple, l'ultime de Luciole :

```json
{"de":["131008","131009"],"f":"vuln","v":"$131003.1","sur":"soi","coups":"donnés","champ":"ennemi","types":["brk"],"pendant":true}
```

Pendant ses attaques renforcées seulement (`pendant`), les dégâts de Rupture (`types`) qu'elle
donne elle-même (`sur`, `coups`) comptent +20 % dans le facteur « DGT subis » (`f`). L'ennemi ne
porte rien : un équipier n'en profite pas.

| Champ | Sens |
| --- | --- |
| `de` | Compétences (`131003`), traces `t1` à `t3`, eidolons `e1` à `e6`, `ex`, `c` (cône), `s2`, `s4`. |
| `f` ou `a` | Facteur du calcul (`factorNames` dans `ui/src/lib/reference.ts`), ou action : dégâts, soin, bouclier, action, énergie, pc, purge, perte. |
| `v` | Nombre, ou formule : `$131003.1` = 1er paramètre de cette compétence à son niveau (fiches.json), `$c.1` = du cône, `n` = cumuls. Une liste = une valeur par cas. |
| `v` objet | Montant tiré d'une statistique : `{stat, de, taux, seuil, pas, gain, plus, max}` (`de` = à qui est la statistique, rien = le porteur ; `gain` par tranche de `pas` au-delà de `seuil`), ou nombre avec son unité : `{n, par, note}`. |
| `a:"altération"` | État posé : `nom` (brûlure, gel, faille du vent…), `v` = part de l'ATQ par tour (PV max pour le saignement, avec `plafond`), `chance`, `duree`. |
| `plus`, `part`, `fixe`, `n` | Montant fixe ajouté ; énergie en part du maximum ; énergie sans le taux de régénération ; nombre de fois, chacune au montant ENTIER. |
| `parts` | Montant réparti entre plusieurs coups : la part de chacun, somme 1 (compétence de Kafka : 160 % en trois coups, `[0.2, 0.3, 0.5]`). Ne pas confondre avec `n`. |
| `a:"détail"` | Nombre du texte qui n'entre pas dans une formule (seuil, cumuls max, charges) : `nom`, `v`, `unite`. |
| `a:"tour"` ; `mode:"fixe"` | Tour supplémentaire ; `action` à 0 en mode fixe = agit immédiatement. |
| `f:"controle"` | RÉS aux contrôles ; `1` = résiste entièrement, ou bloque un malus si `si` le dit. |
| `var` | Le montant dépend du combat (statistique convertie, coups précédents…). |
| `sur` | Qui le reçoit : soi, équipe, coéquipiers, allié, esprit (mnémesprit), maître, ennemi, ennemis, voisins. « ? » : le script choisit parmi eux. |
| `coups` | Effet lu pendant un coup : ceux que le porteur donne, ou ceux qu'il reçoit. |
| `champ` | « ennemi » : modifie les valeurs de l'ennemi, mais pour les seuls coups du porteur. |
| `types`, `type` | Types de dégâts touchés, ou infligés : basic, skill, ult, fua, dot, brk, sup, memo, ela, reel, tech, assist. |
| `duree`, `baisse` | Tours, comptés à la fin du tour, ou au « début ». |
| `chance`, `max`, `parPorteur` | Chance de base, cumuls max, se cumule entre deux porteurs. |
| `si`, `reste` | Conditions en clair, et nombre de conditions non traduites (le texte de la compétence les dit). |

### `kits-formules.json`

Par personnage, cône ou ensemble (`303.2`) : des paires [sélecteur, changements], appliquées dans l'ordre.

- Sélecteur : des champs (`"f=dc.conv de=130602 si=E6 var"`, `_` pour une espace). `reste` = il reste une condition
  non traduite ; `nu` = aucune condition en dehors des traces et eidolons.
- Changements : les champs à remplacer, `null` pour en effacer un, `quand` pour ajouter une condition à `si`.
  `null` à la place des changements retire la ligne ; `"+"` à la place du sélecteur en ajoute une.

Les valeurs restent des paramètres du jeu (`$130602.1`) : elles suivent les mises à jour. `construire.mjs` signale un
sélecteur qui ne correspond plus à rien.

## `ennemis.json`

`niveaux` donne pour chaque niveau (1 à 100) les multiplicateurs de PV, ATQ, DÉF, VIT, puis les
chances d'effet et la RÉS aux effets à ajouter. `base` × `niveaux[niveau - 1]` = statistiques hors
multiplicateurs du mode de jeu. `robustesse` est celle des fiches (les scripts comptent le triple).
Éléments : 0 physique, 1 feu, 2 glace, 3 foudre, 4 vent, 5 quantique, 6 imaginaire.
`coups[].pct` est une part de l'ATQ de l'ennemi (ou de `base`) pour l'attaque entière, `n` son nombre
de coups, `si` dit que le coup dépend d'une condition,
`variable` que son montant dépend du combat. `guide` vient des explications du jeu pour les modes
de fin de jeu : ses chiffres valent pour ce mode, pas pour l'ennemi partout. `versions` donne, pour
un boss en cours, les coups qui diffèrent de la fiche du bestiaire. `sans_image` : la source des images
n'a pas encore cet ennemi, l'app montre une silhouette sans la demander.

`ennemis-montants.json` désigne le paramètre d'une attaque quand le script le passe par une variable
que le lecteur ne suit pas : retenu seulement si le wiki Fandom donne le même montant.

## Contrôles du 30 décembre 2026

Fiches du bestiaire comparées au wiki Fandom (faits seulement) : PV, VIT, robustesse, faiblesses et RÉS
identiques, sauf quelques pages qui décrivent une autre version de l'ennemi ou donnent la robustesse brute.
Multiplicateurs identiques pour plus de 300 attaques ; les écarts restants viennent des DGT sur la durée,
que le wiki range avec l'attaque, et de versions différentes. Huit ennemis ont 0 de RÉS aux effets de base
dans les tables et 10 à 20 % sur le wiki : les tables font foi ici, à vérifier en jeu.

Personnages, cônes et ensembles :

- **Textes du jeu** : l'essai `every_number_of_the_texts_is_in_the_base` cherche dans la base chaque pourcentage et
  chaque nombre des textes (3 786) ; 13 exceptions, chacune expliquée dans l'essai.
- **Prydwen** (bénéficiaire, moment, durée, valeur) : les 101 kits actuels.
- **Wiki Fandom** (valeurs) : tous les personnages, environ 6 000 nombres, aucun désaccord. Il recopie les
  textes du jeu : il confirme une valeur, pas la façon de la comprendre. Pour les dix versions d'avant Novaflare,
  que Prydwen ne montre plus, il est la seule deuxième source ; leurs textes anglais ont été relus ligne à ligne.
- **Cônes et ensembles** au wiki Fandom : 1 835 et 230 nombres. Deux désaccords, au rang 4 de Mushy Shroomy's
  Adventures (20 au lieu de 18) et de Flickering Stars (106 au lieu de 108) : fautes du wiki, la progression des rangs le montre.

## Pièges

- `EquipmemtAbility.json` et `RelicAbility.json` à la racine de `Config/ConfigAbility` sont de
  vieilles copies ; les bonnes sont dans `Equip/`.
- `OnBeforeHitAll` agit du côté de l'attaquant, `OnBeforeBeingHitAll` du côté de celui qui subit :
  le nom du champ (« DGT subis ») ne suffit pas à dire qui en profite.
- Sans `AttackType`, des dégâts prennent le type de la compétence ; `Normal` n'est pas le défaut.

## Accord avec le simulateur

`crates/station-core/tests/accord.rs` compare chaque bonus et chaque malus de `combat.txt` à la base, dans les deux sens : facteur, montant, types de dégâts, bénéficiaire, durée. Il lit les personnages aux eidolons 0, 1, 2, 4 et 6 avec toutes leurs traces, les cônes au rang 1 (bonus fixes compris) et les ensembles. Un écart qui n'est pas dans `accord-ecarts.txt` fait échouer l'essai ; une explication devenue inutile aussi.

Voir les écarts : `LISTE=1 cargo test -p station-core --test accord -- --nocapture`.

Il compare aussi les dégâts, soins, boucliers, l'énergie, les points de compétence, les avances d'action et les
tours supplémentaires. Chaque ligne de `accord-ecarts.txt` porte sa raison : `pareil` (deux façons d'écrire la même
chose), `moyenne` (le simulateur compte une moyenne), `simulateur` (il lui manque vraiment quelque chose).

Ce qu'il ne voit pas : la robustesse ; une condition (« si les PV sont sous 50 % ») ; un montant faux quand une autre
ligne du même facteur a justement ce montant ; un malus sur l'ennemi écrit comme bonus de toute l'équipe, puisque les
dégâts sont les mêmes.

Ce qu'il faudrait pour que le moteur lise la base lui-même : [MOTEUR.md](MOTEUR.md).

`comme` sur une ligne de dégâts : ces dégâts comptent AUSSI comme ce type (`{"ult": "E6"}` : à partir de l'E6 ; `1` : toujours). Le script le fait par `AddRegardAsAttackType`, qui ajoute un type sans retirer le premier.
