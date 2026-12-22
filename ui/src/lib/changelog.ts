// Notes de version affichées après une mise à jour de l'app.

export interface Release {
  version: string;
  date: string;
  notes: string[];
}

export const releases: Release[] = [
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
