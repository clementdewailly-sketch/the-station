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
