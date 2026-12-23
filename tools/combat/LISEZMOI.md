# Boss et simulation

Deux fichiers nourrissent la simulation, tous deux dans `src-tauri/catalogue/` :

- `rotations.json` : les combats en cours, relevés par `node tools/combat/construire.mjs`. Chaque jour, le workflow « Boss de fin de jeu » le refait et le publie. Les rotations à venir y sont (au plus 14 jours avant), mais le cœur ne les montre qu'à leur date.
- `combat.txt` : ce que fait en combat chaque personnage, cône, ensemble de reliques et effet de mode. Écrit à la main, à compléter à chaque nouveauté.

L'app télécharge les deux ensemble. Un fichier qu'elle ne sait pas lire est refusé : elle garde alors le sien.

## À chaque nouvelle version du jeu

1. Lancer `node tools/combat/construire.mjs`, puis `cargo test -p station-core --test combat -- --nocapture`. Le test « les valeurs citées existent » liste les effets sans description et les paramètres devenus faux ; « chacun peut jouer seul » liste les personnages absents.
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
  note "Ce que la description ne reproduit pas : montré dans l'app."
}
```

- `$1` : paramètre de la compétence en cours, au bon niveau. `$04.2` : 2e paramètre de la compétence dont l'identifiant finit par 04. Pour un cône ou un mode : paramètres de l'effet.
- Cibles : `one`, `adj`, `foes`, `rest`, `rnd`, `self`, `allies`, `chars`, `mates`, `memos`, `pair`, `low`, `fast`, `slow`, `carry` (l'attaquant mis en avant), `src`, `tgt`.
- Instructions : `hit`, `break`, `shatter`, `dot`, `buff`, `debuff`, `heal`, `shield`, `lose`, `energy`, `sp`, `adv`, `punch`, `banger`, `summon`, `dismiss`, `do`, `if … else …`.
- La liste complète des événements, stats et fonctions est dans `crates/station-core/src/combat/lang.rs`.

## Comment les conseils sont trouvés

`advice.rs` change une seule chose à la fois dans l'équipe, rejoue le combat avec les trois meilleures façons de jouer et neuf variantes (arrivée des ennemis, PV à plus ou moins 10 %), et mesure le temps gagné. Un conseil est gardé si le gain atteint 1,5 % et se retrouve dans au moins trois variantes sur quatre. Le classement divise le gain par l'effort : ce que le joueur possède déjà passe avant les matériaux, puis les reliques, puis les cônes à obtenir.

## Limites connues

- Les critiques et les effets au hasard comptent pour leur moyenne ; l'équipe joue sans erreur.
- La survie est estimée : un personnage à terre continue de jouer, et l'app prévient.
- Les barres de robustesse spéciales (certains boss) ne se vident pas.
- Le temps exact est indicatif. Les écarts entre deux réglages d'une même équipe sont nettement plus sûrs.
