// Notes de version affichées après une mise à jour de l'app.

export interface Release {
  version: string;
  date: string;
  notes: string[];
}

/** Versions parues depuis la dernière ouverte ; à la première ouverture, la version en cours. */
export function newSince(seen: string | null, current: string): Release[] {
  const at = releases.findIndex((r) => r.version === seen);
  return at > 0 ? releases.slice(0, at) : releases.filter((r) => current.startsWith(r.version));
}

export const releases: Release[] = [
  {
    version: "0.17.1",
    date: "2 janvier 2027",
    notes: [
      "Simulateur : l'équipe garde ses ultimes pour le bon moment, comme un joueur qui connaît le combat. Les victoires sont plus rapides et plus fréquentes, et le calcul prend quelques secondes de plus.",
    ],
  },
  {
    version: "0.17.0",
    date: "1er janvier 2027",
    notes: [
      "Simulateur : les règles de combat relues une à une face au jeu, et corrigées. La rupture extrême compte une fois par attaque, les provocations et les bonus des ennemis se dissipent, et Achéron gagne ses points quand un allié pose un malus.",
      "Une trentaine de personnages jouent mieux leur vrai kit, dont Ruan Mei, Phaénon, Yunli, Pela, Jiaoqiu, Cygne noir, Huohuo, Welt et Sampo, et plusieurs cônes aussi.",
      "Les attaques qui rebondissent donnent la bonne énergie, et les effets posés à l'arrivée d'un ennemi touchent aussi les renforts.",
      "Novaflare désactivée dans ton jeu : la fiche s'ouvre sur la version d'origine du personnage, et la simulation la joue.",
      "Arbitre de l'instable : les carapaces du boss s'usent à chaque attaque, et ce combat avance environ deux fois plus vite qu'avant.",
      "Fiches de personnages : « Dans le calcul des dégâts » relu pour tout le monde. Chaque effet dit à qui il profite, les doublons ont disparu et les dégâts additionnels portent leur vrai nom.",
      "Pionnière du Souvenir : les compétences de Mem sont maintenant sur sa fiche.",
      "Ennemis : les boss récents, comme le Crâne divin de l'indulgence, ont leur image à la place d'une silhouette.",
      "iPhone : la semaine de l'Univers parallèle se lit mieux sur un petit écran.",
    ],
  },
  {
    version: "0.16.0",
    date: "30 décembre 2026",
    notes: [
      "Simulateur : le résultat donne maintenant les dégâts pour 100 de valeur d'action.",
      "Les attaques qui frappent au hasard sont jouées sur leur vraie cible, comme celles de Jing Yuan, Welt, Sampo et Micha.",
    ],
  },
  {
    version: "0.15.1",
    date: "30 décembre 2026",
    notes: [
      "Simulateur : environ trente-cinq personnages de plus corrigés d'après les fichiers du jeu, dont Tingyun, Himeko, Xueyi, Lame, Seele, Topaze et Dr Ratio.",
      "Himeko remplit sa jauge d'un coup quand un élite ou un boss est brisé, et les attaques de suivi de Yanqing et de Dr Ratio sont tirées au sort comme en jeu.",
      "Fiches des personnages : environ 210 seuils, cumuls et durées ajoutés, et nombre de coups juste pour chaque attaque.",
    ],
  },
  {
    version: "0.15.0",
    date: "30 décembre 2026",
    notes: [
      "Simulateur : cinquante personnages relus mot à mot face aux fichiers du jeu. Durées, cibles et eidolons corrigés, et Cyrene réécrite avec ses odes.",
      "Simulateur : les ennemis peuvent rater leurs effets, comme en jeu, et les dégâts réels partent de la bonne base. Un combat de la Mémoire du chaos ne fait plus planter la simulation.",
      "Fiches des personnages : les montants tirés d'une statistique sont écrits en clair, avec leur plafond. Eidolons, boucliers, altérations et mnémesprits complétés.",
    ],
  },
  {
    version: "0.14.0",
    date: "30 décembre 2026",
    notes: [
      "Nouvelle page Ennemis : 192 fiches avec faiblesses, résistances, statistiques au niveau de ton choix et attaques. La recherche marche en français et en anglais, et « En ce moment » montre ceux des modes de fin de jeu en cours.",
      "Boss et simulation : « Voir sa fiche » ouvre la fiche complète d'un boss.",
      "Fiches des personnages : « Dans le calcul des dégâts » détaille chaque effet, avec sa valeur, sa cible et sa durée, tels que le jeu les applique.",
    ],
  },
  {
    version: "0.13.0",
    date: "30 décembre 2026",
    notes: [
      "Simulateur : les formules de dégâts ont été revues facteur par facteur, et une quarantaine d'effets de personnages, de cônes et de reliques corrigés.",
      "L'ultime de Luciole n'aide plus qu'elle, pendant ses attaques renforcées. Ellen, Robin Estivaria, Himeko Nova, Qingque, Sparxie et Cyrene suivent mieux leur vrai kit.",
      "Les tours supplémentaires n'usent plus la durée des effets, et les ennemis à plusieurs barres de robustesse les perdent une à une.",
      "Pure fiction : chaque bonus au choix remplit maintenant la Ferveur combative à sa façon.",
      "Fantômes de l'apocalypse : le score est affiché. Arbitre de l'instable : le combat s'arrête à 900 VA, 500 en Désespérance.",
    ],
  },
  {
    version: "0.12.0",
    date: "29 décembre 2026",
    notes: [
      "Pure fiction : le simulateur donne maintenant un score sur 40 000 au lieu d'une durée. Les ennemis ont leurs vrais PV, donc les résultats sont plus bas mais plus proches du jeu.",
      "Simulateur : la Ferveur combative suit sa vraie jauge, et chaque attaque est jouée coup par coup. Un ennemi peut donc être brisé au milieu d'une attaque.",
      "Fantômes de l'apocalypse : le combat dure 2 000 valeurs d'action, comme en jeu.",
      "La Pure fiction du 11 janvier est simulée avec ses effets. Si un effet du jeu n'est pas encore pris en compte, l'app le dit à côté du résultat.",
    ],
  },
  {
    version: "0.11.1",
    date: "28 décembre 2026",
    notes: [
      "Simulateur : l'effet de la nouvelle saison de Fantômes de l'apocalypse, commencée aujourd'hui, est pris en compte.",
      "Simulateur : briser un ennemi laisse maintenant sa brûlure, son gel, son choc ou l'effet de son élément. Mydei et Achéron sont corrigés.",
      "Mémoire du chaos : à chaque nouvelle vague, l'ordre des tours repart de zéro, comme en jeu. L'énergie, les PV et les points de compétence sont gardés.",
      "Équipes et conseils peuvent changer : le classement suit mieux les vrais résultats de joueurs. Les durées restent optimistes avec un équipement parfait.",
      "Import depuis le jeu : les traces d'un personnage ne sont plus oubliées quand l'app lit la page trop vite.",
    ],
  },
  {
    version: "0.11.0",
    date: "28 décembre 2026",
    notes: [
      "Guerres des monnaies : « En direct » ouvre une petite fenêtre au-dessus du jeu. Elle conseille quelles cartes prendre, quand monter de niveau ou garder ton or, et quelle synergie viser. Première version, sur PC seulement.",
      "L'aide en direct regarde l'écran sans jamais cliquer. Elle n'apparaît pas dans tes captures ni tes vidéos, pour que l'app lise le jeu à travers elle.",
    ],
  },
  {
    version: "0.10.1",
    date: "28 décembre 2026",
    notes: [
      "Carte : dans une zone que HoYoLAB dit finie, les coffres se cochent tout seuls. Tes coches restent, et une coche retirée ne revient pas.",
      "Carte : dans les autres zones, « Voir ceux à vérifier » ne montre que les coffres pas encore cochés.",
    ],
  },
  {
    version: "0.10.0",
    date: "27 décembre 2026",
    notes: [
      "Personnages : « Personnaliser » règle la page de chacun, avec une illustration officielle ou la tienne, son cadrage, une couleur, une phrase et les onglets affichés.",
      "Partage : choisis l'illustration de tes images, ou ajoute la tienne en citant son auteur.",
      "Carte : combien de coffres tu as ouverts dans chaque zone, d'après HoYoLAB, et « Coffres manquants » pour voir où il en reste. HoYoLAB donne un nombre, pas lesquels.",
      "Compte HoYoLAB : la lecture des coffres se fait en dernier et dure deux ou trois minutes la première fois. Si HoYoLAB l'exige, elle se sert du même accès que celle des succès et des vœux.",
      "Ellen, Astra Yao, leurs cônes et 31 succès, disparus de l'iPhone le 27 décembre, sont de retour.",
    ],
  },
  {
    version: "0.9.0",
    date: "27 décembre 2026",
    notes: [
      "Carte : une nouvelle page avec les plans de chaque zone, les coffres, énigmes, objets à collecter et ancres, et une capture de l'endroit pour la plupart.",
      "Carte : coche ce que tu as trouvé, ou une zone entière d'un coup. Ta progression s'affiche par zone et par monde, et « Seulement ce qui reste » cache le reste.",
    ],
  },
  {
    version: "0.8.2",
    date: "25 décembre 2026",
    notes: [
      "Succès : un bouton « Guide » pour chacun, avec les étapes à suivre et une vidéo YouTube, ou une recherche déjà remplie quand aucune vidéo n'est choisie.",
      "Succès : un filtre par difficulté, et une mention quand il faut plusieurs jours.",
      "Partage : l'image n'attend plus aussi longtemps quand les illustrations tardent à arriver.",
    ],
  },
  {
    version: "0.8.1",
    date: "25 décembre 2026",
    notes: [
      "Compte HoYoLAB : succès et vœux lus en premier, et redemandés tout seuls si HoYoLAB ne les donne pas du premier coup. L'app dit ce qu'elle est en train de lire.",
      "Ex-eidolons : l'app les lit par HoYoLAB et la vitrine, les affiche (« E1 + Ex ») et les compte dans la simulation, pour Achéron, Jing Yuan et Dan Heng • Imbibitor Lunae.",
      "Novaflare : l'app te prévient quand la version renforcée d'un personnage est désactivée dans ton jeu. Les deux se corrigent aussi avec « Modifier ».",
      "« Lire dans le jeu » : l'app lit la page d'un Ex-eidolon, puis passe à celle des six eidolons. Achéron affiche enfin les deux.",
      "« Lire dans le jeu » : attentes mieux réglées sur un ordinateur lent, pour ne plus manquer de parties.",
    ],
  },
  {
    version: "0.8.0",
    date: "25 décembre 2026",
    notes: [
      "Équipes : une nouvelle page pour garder tes équipes, avec un nom et une note, voir où en est leur équipement et les simuler d'un clic. Celles de tes résultats de fin de jeu et de l'exploration y sont rassemblées.",
      "« Lire dans le jeu » : choisis tes personnages, tes équipes ou les deux. L'app part de l'exploration ou du téléphone, et range les équipes enregistrées dans le jeu avec leur numéro et leur nom.",
      "Import des personnages plus direct : l'app repère les portraits et clique une seule fois sur chacun. Environ 40 % de temps en moins par personnage dans nos essais.",
      "Compte HoYoLAB : tes succès se cochent tout seuls, et tes 5★ et ta pitié sont lus sans fichier. Reconnecte-toi une fois dans « Compte et import » pour l'activer.",
      "Mets ton iPhone à jour en quelques secondes : sur l'accueil du PC, « Envoyer vers l'iPhone » ; sur l'iPhone, « Recevoir du PC », puis filme le code. Tout passe par l'image, rien par Internet. Sur l'iPhone, tu peux revenir aux données d'avant.",
      "Simulation : Achéron se recharge comme en jeu avec les affaiblissements posés par ses alliés. Ses équipes sont nettement plus rapides.",
    ],
  },
  {
    version: "0.7.2",
    date: "24 décembre 2026",
    notes: [
      "Sur PC, une sauvegarde peut enfin être rechargée : « Réglages », puis « Mes données ». L'app demande confirmation et garde une copie de tes données actuelles, au cas où.",
    ],
  },
  {
    version: "0.7.1",
    date: "24 décembre 2026",
    notes: [
      "Simulations plus rapides, avec les mêmes résultats : un combat déjà joué n'est plus rejoué. Sur iPhone, le calcul est aussi partagé, et ce que tu regardes passe en premier.",
      "Simulation : contre un boss protégé par ses bras, comme le Guide de la putréfaction, l'équipe brise d'abord les bras, comme en jeu.",
      "Guerres des monnaies, sur iPhone : les longs titres d'équipes ne dépassent plus de l'écran.",
    ],
  },
  {
    version: "0.7.0",
    date: "24 décembre 2026",
    notes: [
      "Actualités : les publications officielles du jeu, en français, sur l'accueil et dans leur page.",
      "Guerres des monnaies : un onglet « Équipes de joueurs » avec les équipes suivies sur HoYoLAB, étape par étape, l'auteur et le lien. Un bouton les place dans le composeur.",
      "Équipes conseillées : les plus jouées en fin de jeu passent d'abord. Cônes, reliques et stats conseillés sont revus avec les résultats de vrais joueurs et le simulateur.",
      "Compte HoYoLAB : le nombre de succès accomplis est lu aussi.",
      "Le code de l'app a été rangé : rien ne change à l'écran, mais les prochains ajouts seront plus sûrs.",
    ],
  },
  {
    version: "0.6.0",
    date: "24 décembre 2026",
    notes: [
      "Compte HoYoLAB (facultatif, app Windows) : connecte-toi toi-même sur la vraie page, depuis « Compte et import ». L'app lit tes personnages avec leur équipement, tes résultats de fin de jeu avec les équipes jouées, et ton énergie.",
      "Cet accès n'est pas officiel : l'avertissement s'affiche avant la connexion. L'app ne voit pas ton mot de passe, et la connexion reste chiffrée sur ton PC.",
      "Cette lecture n'a pas encore été essayée avec un vrai compte. Si quelque chose manque, « Copier le diagnostic » donne de quoi corriger, sans donnée personnelle.",
      "Page iPhone : une image refusée un moment par sa source est redemandée.",
    ],
  },
  {
    version: "0.5.7",
    date: "24 décembre 2026",
    notes: [
      "La dernière forme du Crâne divin a ses vrais PV (2,35 fois plus), et la deuxième phase du Conducteur martyr aussi. Leurs combats durent donc plus longtemps qu'annoncé avant, et les PV affichés sont corrigés.",
      "Simulation : deux équipiers qui portent le même cône d'arc ou le même ensemble de reliques voient leurs effets se cumuler, comme en jeu.",
      "Simulation : dégâts de Louve d'argent Niv. 999 corrigés (critiques, et bonus du Score caché sur toute son attaque renforcée).",
    ],
  },
  {
    version: "0.5.6",
    date: "24 décembre 2026",
    notes: [
      "Simulation : les ultimes sont lancés au bon moment. Quand c'est meilleur, un personnage attend son tour, ou celui d'un équipier, au lieu de lancer le sien dès que l'énergie est pleine.",
      "Beaucoup d'équipes gagnent ainsi plus vite ou plus souvent. En échange, chaque simulation demande une à deux secondes de calcul de plus.",
    ],
  },
  {
    version: "0.5.5",
    date: "24 décembre 2026",
    notes: [
      "Crâne divin de l'indulgence : la survie suit deux combats filmés. L'équipe démarre à la moitié de ses PV, et « Instant d'indulgence » revient au bon rythme.",
      "Tous les boss : leurs comptes à rebours ont la bonne vitesse et peuvent être avancés.",
      "Yao Guang et Perle : l'Allégresse prêtée par la zone n'augmente plus les soins de Perle, comme en jeu.",
      "À savoir : contre le Crâne divin, le simulateur reste optimiste, car il évite les tirs de roulette les plus risqués.",
    ],
  },
  {
    version: "0.5.4",
    date: "24 décembre 2026",
    notes: [
      "Crâne divin de l'indulgence : la roulette retire exactement les dégâts vus en jeu (2,5 %, 5 % puis 10 % des PV max du boss), et Perle bloque sa part quand le canon éclate.",
      "Équipes de dégâts sur la durée : la zone de Hysilens se déclenche pour chaque ennemi, jusqu'à huit fois par attaque. Kafka, Cygne noir et Hysilens étaient trop lentes ensemble.",
      "Le Dahlia : sa troisième trace et son premier eidolon sont pris en compte, ce qui aide surtout Luciole.",
      "Fossoyeur, Rappa, Louve d'argent Niv. 999 et Tribbie : effets remis à leur vraie portée ou à leur vraie valeur.",
      "À savoir : comparer des variantes d'une même équipe reste plus sûr que comparer des équipes différentes.",
    ],
  },
  {
    version: "0.5.3",
    date: "24 décembre 2026",
    notes: [
      "Simulation : moteur comparé pour la première fois à un vrai combat filmé. L'ordre d'action, l'énergie et le Panache correspondent sur toute l'ouverture.",
      "Simulation : les bonus de traces des personnages lus à l'écran sont comptés. Ils valaient zéro, ce qui sous-estimait ces personnages.",
      "Équipes d'Allégresse : le Panache, l'ordre des comicompétences, l'Ascension et l'ultime d'Aiôn ★ Aha suivent mieux le jeu. Les équipes avec Aha restent un peu trop rapides.",
      "Une vingtaine de cônes et d'ensembles de reliques, et neuf personnages, appliquent leur bonus avant l'attaque et non après.",
      "Crâne divin de l'indulgence : le premier tir de la roulette est sans risque, comme en jeu.",
    ],
  },
  {
    version: "0.5.2",
    date: "24 décembre 2026",
    notes: [
      "Simulation : Robin Estivaria lance son ultime pendant la Liesse. Ses équipes sont nettement plus rapides, et plus proches du jeu.",
      "Simulation : la Turbulence de la Mémoire du chaos inflige ses dégâts au début de chaque cycle, et l'attaque conjointe de Saber et Gilgamesh compte les deux attaquants.",
      "Arbitre de l'instable : le Crâne divin de l'indulgence suit ses vraies règles, des équipes peuvent enfin le battre.",
      "Simulation : Himeko Nova et les odes de Cyrène suivent les règles lues dans les données du jeu. Certaines équipes restent trop lentes, comme Luciole sans soigneur.",
      "Une image qui ne se charge pas est redemandée, au lieu de rester vide.",
    ],
  },
  {
    version: "0.5.1",
    date: "24 décembre 2026",
    notes: [
      "« Qui tirer » : le classement est nettement plus rapide et se remplit au fur et à mesure.",
      "L'analyse d'une équipe contre un boss est environ un quart plus rapide, avec les mêmes conseils.",
    ],
  },
  {
    version: "0.5.0",
    date: "24 décembre 2026",
    notes: [
      "Nouvelle page « Planning de farm » : choisis les personnages à monter, l'app dit chaque jour où dépenser ton énergie et quand ils seront prêts. Les calices pourpres et les boss de la semaine sont des moyennes : la date peut bouger de quelques jours.",
      "« À faire aujourd'hui » sur l'accueil, à cocher au fur et à mesure.",
      "Univers parallèle : le défi de la semaine et ses boss, les équations à viser, les bénédictions, les objectifs et le journal de tes parties. Le défi est déduit du calendrier, à confirmer en jeu.",
      "Guerres des monnaies : un composeur d'équipe avec les synergies en direct, l'équipement, les stratégies et les chances de la boutique. Ces deux modes ne sont pas simulés.",
      "Simulation : « Pour gagner plus souvent » essaie des changements quand ton équipe perd, et montre les chances de victoire obtenues avec chacun.",
      "Ellen, Astra Yao et leurs cônes peuvent être simulés.",
      "Phaénon, Castorice, Nocterna et Luciole se comportent davantage comme en jeu, et les soins et protections d'une vingtaine de personnages sont mieux comptés. Ces résultats restent à confirmer avec de vrais combats.",
      "Le menu tient en entier dans une petite fenêtre.",
    ],
  },
  {
    version: "0.4.0",
    date: "24 décembre 2026",
    notes: [
      "Simulateur : les ennemis suivent leur vrai comportement en jeu (ordre des attaques, invocations, phases, contrôles). L'app donne tes chances de victoire sur 400 combats et ce qui fait tomber l'équipe. Les règles pas encore reproduites sont indiquées sous chaque ennemi.",
      "« Regarder le combat » : un combat rejoué action par action, avec le calcul de chaque coup. L'équipe est jouée par l'app, un bon joueur peut faire mieux.",
      "Nouvelle page « Reliques » : une note pour chaque relique, les meilleurs échanges entre tes personnages, quoi garder, monter ou recycler, et où farmer en premier. Importe tes personnages pour que ces conseils soient justes.",
      "Vœux : un plan de tirage qui calcule tes chances d'obtenir chaque objectif, et « Qui tirer », qui estime ce que chaque personnage ferait gagner à tes équipes.",
      "Un guide complet pour chaque personnage : le jouer tour par tour, avec qui, où investir en premier, et des remplaçants pris parmi les tiens.",
      "Version 4.8 du jeu : Ellen et Astra Yao ont leur page complète, avec leurs cônes et 31 succès. La simulation ne les gère pas encore.",
      "Bouton « Partager » : une image à poster ou un lien pour un build, une équipe, un résultat ou une simulation. Pour ouvrir un lien reçu, colle-le dans l'app avec Ctrl + V.",
      "Import automatique : il reprend là où il s'est arrêté, retente une lecture ratée et finit par la liste de ce qui manque.",
      "Lecture à l'écran, à confirmer dans ton jeu : une relique libre du Sac s'ajoute quand tu cliques dessus, et tes succès se cochent quand tu fais défiler leur liste.",
      "Succès : recherche en français ou en anglais, épingles, jades restants et import d'une liste.",
      "L'interface grandit avec la fenêtre et reste lisible en 4K. Sa taille se règle aussi à la main, de 90 à 150 %.",
      "Recherche rapide avec Ctrl + K : personnages en français ou en anglais, pages, modes et réglages.",
      "Fin de jeu et accueil : pour chaque mode, le dernier résultat, le record, les progrès et ce qui reste à faire avant la fin de la rotation.",
      "Compte : tes personnages par élément et par voie, et la liste des fiches à compléter.",
      "Nouveau fond avec l'illustration d'un personnage au choix, et la fenêtre se rouvre à la même place.",
    ],
  },
  {
    version: "0.3.2",
    date: "23 décembre 2026",
    notes: [
      "Lecture à l'écran : les reliques sont lues avec leurs améliorations, même quand la pastille verte touche la valeur.",
      "Import automatique : il ne clique plus dans la liste des reliques, et ne peut pas atteindre les boutons qui retirent, changent ou améliorent un objet.",
      "Import automatique : il revient au premier personnage, puis passe tous les autres en revue.",
      "Si Windows bloque les clics, l'app explique pourquoi et propose de se relancer en administrateur.",
      "Le décor animé du jeu ne gêne plus la lecture.",
      "Nouveau bouton « Copier le diagnostic » : le texte lu sur les dernières fiches, pour corriger vite une erreur de lecture.",
    ],
  },
  {
    version: "0.3.1",
    date: "23 décembre 2026",
    notes: [
      "Les bulles d'aide des mots soulignés ne sont plus coupées au bord de la fenêtre.",
      "Le menu s'élargit avec la très grande taille de texte.",
    ],
  },
  {
    version: "0.3.0",
    date: "23 décembre 2026",
    notes: [
      "Boss du moment : ennemis, faiblesses et effets en cours de la Mémoire du chaos, de Pure fiction, des Fantômes de l'apocalypse et de l'Arbitre de l'instable, à jour de la version 4.8.",
      "Simulation : l'app cherche tes meilleures équipes contre ces boss, et tu peux tester celle que tu veux.",
      "Analyse de chaque simulation : le combat est rejoué des milliers de fois pour classer ce qui te ferait vraiment gagner du temps.",
      "À savoir : les temps simulés sont plutôt optimistes. Fie-toi surtout au classement des équipes et des conseils.",
      "L'Univers divergent et la Guerre des devises ne sont pas simulés.",
      "Nouveau bloc « Boss du moment » sur l'accueil.",
    ],
  },
  {
    version: "0.2.0",
    date: "23 décembre 2026",
    notes: [
      "Tout nouveau design, plus épuré : grandes illustrations, menu en ligne de train, animations entre les pages.",
      "Réglages de l'apparence : 6 styles tout prêts, 9 ambiances, polices, formes, position du menu, et tes propres thèmes à enregistrer.",
      "Accueil modulable : déplace, élargis ou masque chaque bloc avec « Personnaliser ».",
      "Une page complète pour chaque personnage : analyse, comment le jouer, équipes, compétences niveau par niveau, eidolons, traces et matériaux restants.",
      "Tes personnages et les kits conseillés sont réunis dans une seule page « Personnages ».",
      "Données du jeu, kits et analyses vérifiés à chaque lancement.",
      "Images gardées sur l'ordinateur : l'app reste utilisable sans connexion.",
    ],
  },
  {
    version: "0.1.0",
    date: "décembre 2026",
    notes: [
      "Atelier des builds : pour chaque personnage, trois kits (casu, recommandé, expert) avec cônes, reliques, stats et équipes.",
      "Kits Expert calés sur les guides de Prydwen : stats visées en fin de jeu, ordre des traces, lien vers chaque guide.",
      "Comparaison de ton build avec chaque kit, et liste de ce qu'il faut améliorer en premier.",
      "Lecture à l'écran : ouvre la fiche d'un personnage dans le jeu, The Station lit ses stats, son cône, ses reliques et ses traces, et met à jour son build. À activer dans « Compte et personnages ».",
      "Import automatique (facultatif) : l'app ouvre elle-même les fiches de tes personnages et lit leur équipement. Bouge la souris pour l'arrêter.",
      "Historique des builds : chaque changement est daté, avec ce qui a bougé.",
      "Équipes : l'app reconnaît l'équipe affichée pendant l'exploration, garde la liste de tes équipes et les relie à tes résultats de fin de jeu.",
      "Fin de jeu : les résultats affichés par le jeu sont notés, à relire et compléter, ou à saisir à la main.",
      "Première version de The Station : les fondations.",
      "Ajout de comptes par UID et lecture de la vitrine publique (via Enka) : personnages, cônes, reliques.",
      "Saisie manuelle des personnages qui ne sont pas dans ta vitrine.",
      "Import de l'historique de vœux (fichiers SRGF ou UIGF), avec pitié, garantie et moyenne par bannière.",
      "Suivi des 1 993 succès, rangés par série, avec recherche.",
      "Thème réglable : 7 ambiances, couleur d'accent, taille du texte, densité, coins, fond, animations.",
      "Mises à jour automatiques du catalogue du jeu (toutes les 24 h) et de l'app.",
    ],
  },
];
