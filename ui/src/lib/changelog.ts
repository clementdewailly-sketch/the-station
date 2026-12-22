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
