# Boss et simulation

Trois fichiers nourrissent la simulation, tous dans `src-tauri/catalogue/` :

- `rotations.json` : les combats en cours, relevés par `node tools/combat/construire.mjs`. Chaque jour, le workflow « Boss de fin de jeu » le refait et le publie. Les rotations à venir y sont (au plus 14 jours avant), mais le cœur ne les montre qu'à leur date.
- `comportements.json` : les règles de chaque ennemi en place, traduites des scripts du jeu par le même programme (`scripts.mjs`). Il porte la même empreinte que `rotations.json` : le cœur refuse deux fichiers qui ne vont pas ensemble.
- `combat.txt` : ce que fait en combat chaque personnage, cône, ensemble de reliques et effet de mode. Écrit à la main, à compléter à chaque nouveauté.

L'app télécharge les trois ensemble. Un fichier qu'elle ne sait pas lire est refusé : elle garde alors le sien.

## À chaque nouvelle version du jeu

1. Lancer `node tools/combat/construire.mjs`, puis `cargo test -p station-core --test combat -- --nocapture`. Le test « les effets en cours sont décrits » liste les effets sans description, « les valeurs citées existent » les paramètres devenus faux (sans `--release`, ou avec `--profile essai`) ; « chacun peut jouer seul » liste les personnages absents.
2. Écrire ce qui manque dans `combat.txt`, puis relancer l'étape 1.
3. Comparer les équipes conseillées entre elles : `MODE=moc cargo test --release -p station-core --test combat -- --ignored --nocapture panorama` (`moc`, `pf`, `as`, `aa`). Un personnage loin de sa réputation signale souvent un kit mal décrit.
4. Regarder un combat pas à pas : `EQUIPES="1015,1306,1508,1217" NOEUD=0 TRACE=1 cargo test --release -p station-core --test combat -- --ignored --nocapture etalon`.
5. Rafraîchir l'exemple de l'interface hors de l'app : même commande avec `exemple_interface`.

## Écrire un kit

```
char 1015 { role dps
  var charge max $04.3              # compteur, avec un maximum
  use skill if sp >= 2              # première action possible, dans l'ordre
  use basic
  basic { hit one $1 atk }          # 1er paramètre de la compétence en cours
  skill { hit one $1 atk; charge += 1 }
  ult { hit foes $1 atk; buff self dmg $2 dur $3 id rage }
  on allyattack if charge > 0 { charge -= 1; do riposte }
  ab riposte fua { hit one $04.1 atk }
  pass cr 0.12 to allies if charge > 0
  t1 { … } e2 { … }                 # traces majeures 1 à 3, eidolons 1 à 6
  ex { … }                          # Ex-eidolon (Eidolon d'affinité), s'il est débloqué
  note "Ce que la description ne reproduit pas : montré dans l'app."
}
```

- `$1` : paramètre de la compétence en cours, au bon niveau. `$04.2` : 2e paramètre de la compétence dont l'identifiant finit par 04. Pour un cône ou un mode : paramètres de l'effet.
- Ex-eidolon : bloc `ex { … }`, condition `ex()` ailleurs dans le kit, `$900.n` pour ses paramètres. Son texte vient de `complement.json`. À écrire pour chaque nouvel Ex-eidolon ; dans un fichier `BUILDS`, `"ex": true` l'active.
- Cibles : `one`, `adj`, `foes`, `rest`, `rnd`, `self`, `allies`, `chars`, `mates`, `memos`, `pair`, `low`, `fast`, `slow`, `carry` (l'attaquant mis en avant), `src`, `tgt`.
- Instructions : `hit`, `break`, `shatter`, `dot`, `buff`, `debuff`, `heal`, `shield`, `lose`, `energy`, `sp`, `adv`, `punch`, `banger`, `aha` (Moment d'Aha entier), `ahaadv x` (avance seulement l'action d'Aha), `summon`, `dismiss`, `do`, `if … else …`.
- `buff … id x own` : un exemplaire par lanceur, donc deux porteurs du même cône ou du même ensemble se cumulent. À mettre quand le script du jeu dit `ReplaceByCaster` ; sans `own`, le dernier posé remplace l'autre (`Replace`).
- Survie : `absorb X` (protège X PV du coup en cours), `suffer sel X` (une autre cible subit X à la place), `cleanse sel n` (retire n malus), `ward sel n` (bloque les n prochains contrôles), `shield … dur d cap X` (boucliers qui s'additionnent jusqu'à X), stat `steady` (chances de résister à un contrôle).
- Retrait : `retire sel` met des alliés hors du terrain (ni actions ni coups reçus), `rejoin sel` les fait revenir ; `pause` et `resume` arrêtent seulement leurs tours. `foeturnend` suit le tour d'un ennemi, `nready` compte ceux qui vont agir aussitôt.
- Événements de survie : `hurting` juste avant un coup (`n` = dégâts, `src` = la cible) et `fatal` quand une unité va tomber : la soigner la sauve.
- Ascension de l'Allégresse : `has(self, faces)` ; ses valeurs sont celles de la compétence 29 (`$29.x`), et `$929.x` donne les mêmes renforcées par l'eidolon 2 d'Aha (marque `faces2`).
- `pass debt x to foes` (Dette d'Allégresse) : l'ennemi commence chaque nouvelle phase avec une part `x` de ses PV en moins.
- `stage NOM [on cible]` : pose la marque que le script d'un boss cherche, pour qu'il applique lui-même l'effet de mode (`3110018`, `3110019`, `3033096`). Le nom se lit dans `BattleEventAbility` ou `StrongChallengeEX_Environment_Ability`.
- `on recover` : un ennemi (`tgt`) va sortir de l'état de Rupture ; `linger tgt x` l'y laisse, lui fait perdre ce tour et le fait rejouer après `x` d'action (Floraison incomplète de Ruan Mei).
- `on phase` : un ennemi (`tgt`) change de phase.
- `on arrive` : un ennemi (`tgt`) entre en renfort, sa vague déjà commencée, ou invoqué. « Lorsqu'une cible ennemie entre en combat » s'écrit donc `on start`, `on wave` et `on arrive`.
- `former <id> { … }`, après le bloc `char` : le kit d'avant Novaflare, joué quand le joueur l'a désactivé. Ses paramètres viennent des fiches d'origine.
- `pass shown … to foes if …` : aura que le jeu montre comme un affaiblissement (`StatusType` = `Debuff` dans `AvatarStatusConfig.json`). Elle compte dans `ndebuff`, et son déploiement donne un point à Achéron. La condition doit dire quand l'aura est là, pas la valeur. `pass shown to foes if …` : une marque sans autre effet.
- Une Faiblesse posée (`implant`) n'est pas un affaiblissement par elle-même : ajouter `debuff … mark` quand la table la montre ainsi (Luciole, Boothill, Phaïnon). `unplant sel` retire celles que le porteur a posées.
- Une marque dont le nom commence par `compte_` est un compteur du kit : elle ne compte pas comme affaiblissement.
- `adj` vu d'un allié : ses voisins dans l'ordre de l'équipe.
- Dans un combat « moyen », une marque posée avec `chance` l'est ou non, aussi souvent que dans le jeu ; un effet chiffré est posé en proportion.
- `on kill` : `src` est l'auteur du coup fatal et `is(…)` lit son attaque.
- L'énergie d'une attaque qui rebondit est donnée à chaque rebond (`SPBase` de chaque coup) : la compter dans `en`. Un `hit rnd` placé après `hit one` ne retire pas de robustesse sans `t`.
- `OnAfterHit` se produit à chaque coup, fraction comprise : écrire le nombre de coups, ou `on harm`.
- Effets laissés par une rupture : `faille_saignement`, `faille_brulure`, `faille_gel`, `faille_choc`, `faille_erosion`, `faille_enchevetrement`, `faille_emprisonnement`. Posés par le moteur, ils comptent comme des affaiblissements ; un kit peut les lire avec `stk(tgt, faille_gel)`.
- Une attaque qui se relance elle-même doit fermer sa porte avant de partir (`busy = 1; do …; busy = 0`, voir Mydei). Une chaîne de plus de 16 réactions est coupée et signalée dans les accrocs du combat (« réactions en chaîne trop longues »).
- Durées : un effet vieillit au début du tour de son porteur sans compter le tour de pose. `now` après `dur` : le tour de pose compte ; `early` : retiré au début du tour, avant d'agir (`LifeStepMoment` du script). `adv 9` = « agit immédiatement ».
- Formules (`engine/damage.rs`) : `as add` ne prend que les bonus à tous les dégâts et d'élément, jamais ceux du type d'attaque. Les effets laissés par une rupture suivent l'effet de rupture, sans bonus de dégâts de rupture ; gel et enchevêtrement ne sont pas des dégâts sur la durée. L'affaiblissement épargne rupture et comidégâts. Vulnérabilité limitée à +250 %. Neuf coups lus en jeu servent de test (`les_vrais_coups…`, `les_vraies_ruptures…`).
- `dotof(tgt, Fire+Physical)`, `tgt.slowed`, `tgt.defcut`, `tgt.tough` : brûlé ou saignant, ralenti, DÉF réduite, robustesse restante. À préférer à `ndot` et `ndebuff` quand le texte nomme le malus.
- `shatter sel k upto n` : dégâts de rupture donnés par un kit, `k` fois ceux d'une rupture normale, avec au plus `n` points de robustesse max comptés. La rupture normale, elle, n'a aucun multiplicateur.
- Étiquette `assist` : compétence de soutien (Himeko Nova) ; elle compte aussi comme compétence.
- `OnBeforeHitAll` agit du côté de l'attaquant : le porteur seul en profite (`if same(src, self)`), même si le facteur est celui des DGT subis (Luciole, cône 23025). `OnBeforeBeingHitAll` est un vrai malus, utile à toute l'équipe. Un effet ajouté puis retiré par la même capacité ne vaut que pendant elle : une variable mise à 1 puis à 0 autour des coups.
- `on turn` est le `OnPhase1` des scripts : il ne se produit pas dans un tour supplémentaire.
- Avant d'écrire un facteur, lire sa condition dans le script (`ModifyDamageData`, `ByAttackType`) : `Attacker_AllDamageTypeAddedRatio` = `dmg`, `Defender_AllDamageTypeTakenRatio` = `vuln` (même posé par l'attaquant), `Attacker_BaseDamageMultiRatio` et `IndependentDamageAddedRatio` = `mult`, `BreakDamageExtraAddedRatio` = `brkdmg`. Le tableau facteur par type de dégâts est dans `tests/facteurs.rs`.
- `self.givers` : nombre d’alliés dont au moins un bonus agit sur l’unité (première trace d’Ellen).
- `nbroken` : ennemis en état de Rupture. `u.baseatk` : ATQ de base, que les bonus en pourcentage multiplient. `on dottick if is(Fire)` : l'élément du dégât sur la durée se lit comme une étiquette.
- `bounce n { … }` : comme `repeat`, mais chaque passage vise un ennemi debout tiré au hasard ; `one`, `adj` et `tgt` suivent alors cette cible. À prendre plutôt que `hit rnd … x n` dès qu'un coup touche aussi les voisins ou pose un effet. La robustesse de chaque coup se donne avec `t`. `maxstk(nom)` : plus grand nombre de cumuls parmi les ennemis. `hit … among` : seulement les ennemis que l'attaque vient de toucher. `bounce n sel { … }` tire parmi d’autres cibles (`adj` : un voisin au hasard).
- `each sel { … }` joue le bloc une fois par cible, `tgt` étant chacune à son tour : une probabilité ou un compte propre à chaque ennemi s’écrit ainsi.
- Un nombre négatif après `add` retire des cumuls ; à zéro, l’effet s’en va. `strip sel n` dissipe n bonus d’un ennemi, `u.nbuff` les compte (type 3 de `MonsterStatusConfig`).
- Rupture extrême : `sbreak` tombe une fois par attaque, à la fin ; `sbhit` coup par coup (Rappa, suivi du Dahlia). `endattack` la fait tomber avant que le kit retire ses bonus passagers (Luciole).
- `extra self free` : tour supplémentaire pendant lequel l’unité peut lancer son ultime ; sans `free`, il attend la fin (`OnPhase1` absent). `passtour sel` : l’unité a déjà pris son action de ce tour (compétence de soutien de Himeko • Nova).
- `timer nom now spd …` : ce compte à rebours agit tout de suite, puis suit sa VIT, relue à chaque tour (Phaïnon).
- `debuff … mark id provoc_nom` : l’ennemi ne vise plus que le lanceur. `hardy` : chances de résister à un dégât sur la durée, comme `steady` pour les contrôles. `id roti_nom` compte comme une brûlure et suit sa résistance.
- `on afflict` : un affaiblissement vient d’être posé (`src` le pose, `tgt` le reçoit), à chaque pose ; `u.mydebuff` : nombre de ceux du porteur. `ticked(nom)` dans `on dottick` : ce dégât-là vient d’agir.
- Les variables ne descendent jamais sous zéro : ne pas compter à rebours au-delà.
- `rand` : tirage entre 0 et 1, neuf à chaque lecture (tuiles de Qingque, cadeaux de Sparxie). Dans un combat « moyen », c'est une suite régulière, pour que deux réglages restent comparables.
- Contrôles : `debuff … mark id gele_nom dur 1 chance p` fait perdre son tour à l'ennemi ; un nom qui commence par `prison` suit la résistance à l'emprisonnement. `chance` tient compte des résistances propres de l'ennemi, aussi pour `dot`.
- La liste complète des événements, stats et fonctions est dans `crates/station-core/src/combat/lang/tree.rs`.

## Le comportement des ennemis

Rien n'est écrit à la main : `scripts.mjs` lit l'IA (`Config/ConfigAI`), les attaques et les effets (`Config/ConfigAbility`) de chaque ennemi en place, et de ceux qu'il peut invoquer, puis `combat/engine/foes` les exécute. Un nouvel ennemi marche donc sans travail, tant qu'il n'emploie que des instructions connues.

- Une instruction inconnue est notée dans `gaps` : l'app affiche, ennemi par ennemi, combien de détails manquent. `cargo test --release -p station-core --test combat -- --ignored --nocapture gaps` donne le détail.
- Les formules du jeu sont des suites d'octets : 0 constante, 1 variable, 2 à 5 opérations, 6 modulo, 14 négation, 16 appel de fonction (suivi du nombre d'arguments), 17 fin. Tout autre octet est signalé.
- Cible principale (`main_foe`, `engine/values.rs`) : l'ennemi qui a le plus de PV. Exception : si la robustesse du boss est verrouillée, on vise d'abord ceux dont les scripts l'entament (`Beast::lever`, lu dans `DamageStance`), à condition d'avoir l'élément qui les brise.
- Dans un effet, une variable sans cible appartient au porteur de l'effet, puis à celui qui l'a posé.
- La technique d'avant-combat d'un personnage s'écrit `tech { … }` dans `combat.txt`, comme une compétence. Sans elle, l'app joue le combat sans technique. Un seul n'en a pas, exprès : le Pionnier (Destruction), dont le soin a lieu avant le combat.

`live.rs` joue 400 combats avec de vrais tirages, choisit la façon de jouer qui gagne le plus, puis rend une victoire typique (ou une défaite typique) image par image pour l'écran « Regarder le combat ».

## Comment les conseils sont trouvés

`combat/advice` change une seule chose à la fois dans l'équipe, rejoue le combat avec les trois meilleures façons de jouer et neuf variantes (arrivée des ennemis, PV à plus ou moins 10 %), et mesure le temps gagné. Un conseil est gardé si le gain atteint 1,5 % et se retrouve dans au moins trois variantes sur quatre. Le classement divise le gain par l'effort : ce que le joueur possède déjà passe avant les matériaux, puis les reliques, puis les cônes à obtenir.

Quand l'équipe gagne moins de 95 % des combats, `odds()` cherche aussi de quoi gagner plus souvent : chaque changement est rejoué avec les mêmes tirages que l'équipe actuelle, 16 combats pour trier puis 96 pour confirmer. Tout voir pour une équipe : `EQUIPES="1015,1306,1508,1217" cargo test --release -p station-core --test combat -- --ignored --nocapture secours`.

## Où est quoi

Dans `crates/station-core/src/combat`, un dossier par sujet et moins de 800 lignes par fichier.

| Dossier | Rôle |
| --- | --- |
| `lang` | Lit `combat.txt` : `tree` décrit un kit, `parse` le lit. |
| `book` | Traduit les scripts des ennemis en instructions (`types`), sujet par sujet (`reader`). |
| `engine` | Joue le combat : `values` (statistiques), `damage`, `stmts` et `effects` (kits), `actions`, `turns`, `defence`, `waves`, `flow` (déroulé). |
| `engine/foes` | Joue les ennemis : `conditions`, `aim`, `states`, `life`, `field`, `turns`… |
| `advice` | Conseils : `search` (un changement à la fois), `odds` (gagner plus souvent), `teams` (répartition). |

Une nouvelle instruction de kit s'ajoute dans `lang/tree`, `lang/parse/stmts` et `engine/stmts` ; une instruction d'ennemi, dans `book/types`, `book/reader/ops` et le fichier de `engine/foes` qui traite son sujet.

## Combats témoins

`crates/station-core/tests/temoins.rs` rejoue une équipe par personnage contre tous les combats d'une date figée (`tests/temoins/donnees`), plus trois comptes rendus complets, et compare aux résultats enregistrés. Il tourne à chaque contrôle.

- Un rangement du code ne doit rien changer. Une règle corrigée change des lignes : les relire dans le diff, puis les enregistrer avec `ECRIRE=1 cargo test --release -p station-core --test temoins`.
- `combat.txt` est toujours celui de l'app. Les autres données restent figées, sinon chaque mise à jour du jeu masquerait un vrai écart. Pour les renouveler : recopier les six fichiers de `src-tauri/catalogue`, puis `ECRIRE=1`, dans une demande de fusion à part.
- Ces résultats disent ce que le simulateur donne, pas ce que le jeu donne. Les faits vus en vidéo sont vérifiés dans `tests/combat.rs` (Crâne divin, Ascension de l'Allégresse).

## Règles de calcul

`crates/station-core/tests/regles.rs` vérifie une règle à la fois, avec un kit de quelques lignes écrit pour l'essai : effets de rupture, dégâts de rupture par niveau, réductions de dégâts qui se multiplient, bonus de dégâts sans effet sur la rupture et les comidégâts. Ajouter un essai ici pour toute règle générale corrigée.

- Mémoire du chaos : à chaque vague, personnages et mnémesprits repartent pour un tour complet, comme au début d'un combat ; énergie, PV et points de compétence restent. Fiction pure : l'ordre d'action continue. Confirmé par l'utilisateur et par un guide HoYoLAB (article 32195936). Non établi : les comptes à rebours et Aha, laissés tels quels.

- Coup par coup : `coups.mjs` lit dans les scripts du jeu (`HitSplitRatio`) la part de chaque coup d'une compétence, et `construire.mjs` la range dans `hits`. Chaque coup porte sa part des dégâts et de la robustesse et a son propre critique : la rupture peut donc venir au milieu d'une attaque. Rien à écrire dans `combat.txt`.
- DÉF des ennemis : 200 + 10 × niveau, arrêtée au niveau 100 (1200), multipliée par `DefenceRatio` de l'étage.
- Fiction pure : l'ATQ et les PV de chaque vague sont multipliés par les paramètres de sa `Ability` (`FantasticStory_Wave_Ability_*`) : ce ne sont pas des parts retirées à l'élite, qui valent 3 % par petit ennemi vaincu. Un ennemi vaincu rend 5 d'énergie au lieu de 10. Score sur 40 000 par équipe (`Outcome::score`) : la première vague vaut 8 000, les PV de l'élite des deux suivantes 16 000 chacune. Trois étoiles : 30 000 par équipe en moyenne.
- Ferveur combative : jauge de 100, +5 par petit ennemi vaincu (pas ceux qu'emporte la chute de l'élite), 100 VA de durée ; ce qui est gagné pendant la Ferveur revient à la jauge suivante, 30 au plus.
- Ombre apocalyptique : 2000 VA par combat.

## Garde-fous automatiques

- Effet de mode sans ligne `mode` dans `combat.txt` : `les_effets_en_cours_sont_decrits` échoue sur chaque demande de fusion. Le relevé quotidien et la publication d'une version, eux, avertissent et continuent (`EFFETS_INCONNUS=avertir`) ; l'app le dit alors à côté du résultat. Un effet impossible à simuler s'écrit avec une `note`.
- `classement_fige` (`tests/fiabilite.rs`) : 72 équipes de joueurs contre l'Ombre 3022, données figées et reliques moyennes. Il échoue si le classement ou les temps s'éloignent trop des joueurs.

## Limites connues

- Résistances propres à un type : le jeu n'en donne aux ennemis que pour les contrôles (gel, emprisonnement, enchevêtrement), la brûlure, l'érosion et le choc. Les autres affaiblissements ne regardent que la RÉS aux effets ; ce n'est pas une simplification.
- Les conseils comparent des combats « moyens » (critiques à leur moyenne, personne ne tombe) ; les chances de victoire viennent des combats à vrais tirages.
- L'équipe est jouée par des règles simples, pas par un joueur. Seuls ses quatre premiers ultimes par personnage ont chacun leur moment (`Duel::polish`), cherché pour ce combat et cet équipement.
- Barres multiples : vider une barre qui n'est pas la dernière donne ses dégâts de rupture, sans retard ni malus.
- Le temps exact est indicatif. Les écarts entre deux réglages d'une même équipe sont nettement plus sûrs.

## Comparer aux résultats publics

- Moyennes par équipe : https://astravoy.net/hsr/team-rankings (cycles et scores) et les statistiques de Prydwen. Faits cités seulement, rien n'est copié. Ces moyennes mélangent des joueurs avec et sans eidolons.
- `CONES=5 QUALITE=5 EQUIPES=id,id,id,id COMBATS=16 cargo test --release -p station-core --test bosses -- --ignored --nocapture joute` joue des builds de joueurs avancés : cône signature, très bonnes reliques, traces au niveau 10.
- Un joueur place son équipe sur le niveau qui lui convient : comparer le **meilleur** des trois niveaux, jamais leur moyenne. En Mémoire du chaos, la moyenne publique additionne trois équipes différentes : elle ne dit presque rien d'une seule.
- Un personnage dont toutes les équipes sont lentes a sans doute un kit incomplet. C'est ainsi qu'on a vu que Robin Estivaria ne lançait pas son ultime pendant la Liesse (`ultpaused`).
- Les effets de mode ont aussi un script : `_CreateBattleEvent` dans `StageConfig`, puis `BattleEventData`, puis `Config/ConfigAbility/BattleEventAbility_2.json`. La Turbulence mémorielle (3030150) en vient : `quake n x fois` frappe au hasard sans appartenir à personne.
- Relevé du 24 décembre 2026, Arbitrage, sans eidolon : 18 équipes sur 22 à moins de 40 % d'écart (en échelle logarithmique, moyenne 0,27). Restent trop lentes : Luciole sans soigneur (×1,9), Himeko Nova avec Welt (×1,5 et ×1,6).
- Relevé du 28 décembre 2026, Ombre 3022, test `classement` : avec des reliques moyennes (`QUALITE=3`, par défaut, comme l'app pour un personnage absent du compte), corrélation 0,94 / 0,84 / 0,83 et temps médian 0,89 fois celui des joueurs. Avec d'excellentes reliques (`QUALITE=5`), 0,93 / 0,60 / 0,86 et 0,76 fois : les joueurs relevés n'ont pas tous un équipement parfait.
- Avant de chercher une erreur dans une équipe trop lente, la rejouer avec des eidolons : `BUILDS=fichier.json` contenant `{"1310":{"eidolon":2}}`. Avec l'eidolon 2 des attaquants, Luciole passe à ×1,3 et les équipes de Himeko Nova avec Welt tombent entre ×1,0 et ×1,1 ; avec l'eidolon 1 pour tous, 18 équipes sur 22 deviennent plus rapides que la moyenne publique. L'écart restant tient donc en bonne partie à la composition des joueurs relevés.
- Aiôn ★ Aha, relevé du 1er janvier 2027, Ombre 3022 : ses équipes font 0,71 fois le temps des joueurs au premier combat, comme les équipes d'Allégresse sans elle (0,69), et 1,03 fois au troisième. L'écart ne vient donc pas de son kit. Face aux combats filmés : 142 à 169 contre 183 (avant le dernier lot), et 247 à 339 selon l’effet choisi contre moins de 300.
- Ombre 3022, deuxième combat, 1er janvier 2027 : la corrélation passe de 0,79 à 0,73 à cause de deux équipes de Huohuo (Saber 23 % plus rapide, Archer 8 %). Son talent rend un point d'énergie par soin et ne s'arrête plus au sixième : c'est le script.

- Relevé du 29 décembre 2026, Fiction pure 2027 (`fictions`, voir `tools/fiabilite/LISEZMOI.md`) : score simulé 0,83 / 1,00 / 0,90 fois celui des joueurs sans eidolon, corrélation 0,46 / 0,81 / 0,89, sans aucun réglage. Le premier combat classe donc moins bien les équipes que les deux autres.

## Comparer à un vrai combat

- Rejouer une équipe avec son vrai équipement : `BUILDS=equipe.json` (hors du dépôt : ce sont des données de joueur), `CHOIX=n` pour l'effet de mode choisi, `STATS=1` pour afficher les stats à comparer à la fiche en jeu, `TRACE=1` pour le déroulé (`P` : Panache, `E[…]` : énergies) avec le test `joute`.
- `recit` cherche la façon de jouer sur de vrais tirages, comme l'app. `COMBATS=300` ne donne que le bilan (victoires, temps minimal, médian, lent) ; `RAPIDE=1` reprend la façon de jouer des combats moyens, moins bonne : ne pas s'en servir pour juger la vitesse d'une équipe.
- Le moment des ultimes compte autant que l'équipement : `Duel::style` essaie, pour chacun, d'attendre le tour d'un équipier (`Style.cue`). Attendre aussi la fin de ce tour a été essayé : même gain, moitié plus de calcul. Le premier ultime d'Aiôn ★ Aha en dépend : 7 Souhaissences sur 8 à 32 VA si Louve d'argent Niv. 999 lance le sien juste après celui de Yao Guang.
- `Duel::polish` affine ensuite ce moment pour le combat montré par l'app et ses chances de victoire : attendre l'ultime d'un équipier (`cue` à partir de 4), ou laisser passer quelques occasions avant chacun des quatre premiers (`Style.wait`). Plusieurs décisions changent à la fois, car une seule n'aide souvent pas ; six finalistes sont départagés sur des tirages neufs. `FIN=1` l'active dans `recit` et `joute`. `EFFORT` borne le calcul des combats longs, quatre fois plus tôt dans la page iPhone, qui calcule sur un seul fil. Mesuré le 2 janvier 2027 : Achéron E6 filmée contre le Crâne divin passe de 219, 241 et 202 VA (médianes des trois effets) à 184, 237 et 192, contre 162 en vidéo. Le résultat dépend un peu de la suite de tirages de la recherche (181 à 205). Sur 85 combats de cinq équipes, les victoires sont 3 % plus rapides en moyenne, et plus nombreuses (3 095 au lieu de 2 918 sur 17 000) ; les reculs restent dans le hasard. Les conseils d'équipement restent comparés sans cet affinage, trop propre à un équipement.
- Relever dans la vidéo, action par action : valeur d'action, énergies, Panache, puis les dégâts. Tant que l'ordre et les ressources diffèrent, les dégâts ne veulent rien dire.
- Ce qu'une vidéo du 24 décembre 2026 a tranché : +1 Panache par personnage d'Allégresse au début du combat et après chaque Liesse ; aucun Panache pour un point de compétence dépensé ; comicompétences jouées dans l'ordre croissant de leur priorité ; le premier tir de la roulette du Crâne divin est sans risque ; `ahastart` se déclenche avant que le Panache de la Liesse soit compté.
- La deuxième phase de la même vidéo a tranché : `FinalFormulaType: ByBaseDamage` livre les dégâts de base tels quels (un tir de roulette retire exactement 2,5 %, puis 5 %, puis 10 % des PV max du boss, sans défense, vulnérabilité ni résistance) ; une perte de PV avec `ConsumeShield` passe par les blocages et les boucliers (la Répulsion de Perle en prend 60 %) et ne dépasse jamais 100 % des PV max ; un vol d'énergie n'atteint pas les jauges propres à un personnage (`special`). Le joueur filmé tire encore à 62 % et 78 % de risque ; le simulateur, lui, s'arrête quand l'éclatement viderait un allié.
- Les PV des deux tentatives, relevés coup par coup, ont tranché : une perte de PV à l'entrée (« Restes corrompus ») reste perdue ; les comptes à rebours du boss prennent le multiplicateur de VIT de l'étage (`pace`, ×1,32 au niveau 100, soit 76 VA et non 100) et obéissent aux avances d'action (« Instant d'indulgence » revient dès qu'une barre de PV est vidée). Coups reçus et soins tombent alors au point près. Les deux tentatives filmées ont pourtant fini en défaite, là où le simulateur gagne encore presque toujours, mais de justesse : le joueur a laissé éclater la roulette, ce que le simulateur évite.
- Une vidéo publique du Crâne divin en Désespérance (24 décembre 2026) a tranché : une phase peut avoir ses propres PV et sa propre robustesse (`PhaseMaxHPRatio` et `PhaseStanceRatio` dans `ConfigCharacter/Monster`, repris dans `bulk` de comportements.json). Sa dernière forme en a 2,35 fois plus. Combat vidéo : 183 VA ; simulateur, selon l'effet choisi : 169 à 210, contre 125 à 152 sans cette règle.
- Dans l'Arbitrage, le compteur à l'écran descend de 300 : un titre « 117 AV » donne ce qui reste, donc 183 VA jouées.
- `on debuffed` se déclenche quand l'action elle-même a posé un affaiblissement ; `on tainted`, à la fin de toute action, ennemis compris, si un affaiblissement a été posé entre-temps par n'importe qui, réactions à l'attaque comprises (« Rêve flétri » d'Achéron).
- Le moment d'un effet compte : un bonus écrit « lorsque le porteur utilise… » s'applique presque toujours avant l'action (`on before`), rarement après (`on cast`). Les scripts du jeu tranchent : `Config/ConfigAbility/Equip` pour les cônes et les reliques, `Config/ConfigAbility/Avatar` pour les personnages ; `OnBeforeSkillUse` et `OnBeforeAttack` valent `on before`, `OnAfterSkillUse` et `OnAfterAttack` valent `on cast` ou `on attack`. Dans une compétence, regarder si `AddModifier` précède `DamageByAttackProperty`.
- `on touch` se déclenche la première fois qu'une attaque alliée touche un ennemi (`tgt`), avant ses dégâts ; `on dottick` à chaque dégât sur la durée reçu, y compris ceux que `proc` provoque (`n` vaut 1 au début du tour de l'ennemi, 0 sinon).
- `on implant` se déclenche quand quelqu'un pose une faiblesse (`src` la pose, `tgt` la reçoit) ; `tough … n fixed` retire `n` points de robustesse sans bonus d'efficacité ni rupture extrême. « Subit plus de dégâts de la part de X » s'écrit `pass vuln … to foes if … && same(src, self)`, sinon toute l'équipe en profite.
- Une conversion de stats (« gagne X % de son Allégresse ») lit la stat complète, conversions des autres comprises : `stat()` écarte seulement celle qui est déjà en cours de calcul. Exception : ce que les scripts versent dans `…Convert` ne se convertit pas à son tour. Pour l'Allégresse, l'écrire `elaconv`, et lire `elabase` pour convertir (zone de Yao Guang, soins de Perle).
- Deuxième relecture des kits (30 décembre 2026), chacun face à son texte français et à son script. Ce qu'elle a ajouté à la syntaxe :
  - `on harm` : un allié inflige des dégâts à un ennemi. `n` est la perte de PV sans le débordement, `nhit` le dégât affiché, tous deux sans les DGT réels ; `w` vaut 0 si ce sont des DGT réels. `dealt` exclut aussi les DGT réels : 24 % de (2 202 + 8 578) font bien les 2 587 affichés dans un combat filmé de Tribbie.
  - `implant … el new` pose une faiblesse au hasard, d'abord parmi celles qui manquent ; `tgt.nweak` les compte, `maxweak` donne le maximum sur le terrain.
  - `hit … among` ne vise que les ennemis déjà touchés par l'attaque ; `hit … elation x` impose l'Allégresse la plus haute ; `do X by mem` fait agir le mnémesprit ; `mend` rend des PV sans que ce soit un soin ; `spent n` compte des points comme dépensés.
  - `nallies`, `nshield`, `teamhp`, `maxbanger`, `self.matebanger`, `self.lone`, `self.aids`, `u.hasmemo`, `u.shieldhp` ; `n` vaut 1 dans `on touch` au premier ennemi touché de l'attaque.
  - `vise skill un|soi|tous ult …` dit qui une capacité prend pour cible ; `over` peut changer pendant le combat.
  - À égalité de VA, le dernier avancé joue d'abord ; entre alliés, de gauche à droite.
- Une durée « diminue au début du tour » (`ModifierPhase1End`) se compte avec `on turn { x -= 1 }` en partant exactement du nombre du texte, sans ajouter 1.
- Les ennemis ont leurs propres chances d'appliquer un effet (`StatusProbability` du niveau : 36 % au niveau 95), gardées dans `proba` de `rotations.json`. Elles compensent la RÉS aux effets.

## Chercher une stratégie

`crates/station-core/src/combat/plan.rs` décrit ce qu'un joueur décide à la place des règles simples de l'équipe : attaque ou compétence à un tour donné, ennemi visé, ultime gardé un certain nombre d'occasions. Sans plan, le moteur joue comme avant. Trois essais de `tests/bosses.rs` s'en servent, avec RANG, COMBAT, EQUIPE, BUILDS, CONES et QUALITE :

- `plan` cherche un plan court et plus rapide (ESSAIS, TIRAGES, GERME, PRIX : gain minimal exigé de chaque décision), puis le vérifie sur 400 combats neufs ;
- `regles` mesure des règles valables tout le combat ;
- `essai` rejoue des plans écrits à la main (PLANS), aussi avec 5 % de PV ennemis en plus ou en moins. Un gain qui disparaît à ces PV-là ne vaut que pour cet équipement.
