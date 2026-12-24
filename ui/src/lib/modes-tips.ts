// Conseils de joueurs, résumés en une phrase, avec leur source et la version du
// jeu qu'ils visent. À relire à chaque version ; ne jamais recopier un guide.

export interface Tip {
  text: string;
  source: keyof typeof tipSources;
}

export const tipSources = {
  hoyolabCurrency: { name: "Guide HoYoLAB", about: "version 4.7", url: "https://www.hoyolab.com/article/47503176" },
  hoyolabUniverse: { name: "Guide HoYoLAB", about: "printemps 2026, version non précisée", url: "https://www.hoyolab.com/article/44721803" },
} as const;

export const currencyTips: Tip[] = [
  { text: "Garde au moins 50 pièces d'or dès que possible : c'est le plafond des intérêts.", source: "hoyolabCurrency" },
  { text: "Évite de réinitialiser la boutique avant d'être au niveau 10.", source: "hoyolabCurrency" },
  { text: "Allégresse et Jeux Fabulunaires vont bien ensemble pour jouer Aiôn ★ Aha ou Jade.", source: "hoyolabCurrency" },
  { text: "Préfère une Armure en scénarium qui rapporte des ressources.", source: "hoyolabCurrency" },
];

export const universeTips: Tip[] = [
  { text: "Choisis ton DPS principal selon la faiblesse du boss final.", source: "hoyolabUniverse" },
  { text: "Évite les Zones Élite et Aberration.", source: "hoyolabUniverse" },
  { text: "Le masque de mécanoïde (Mechatron) est recommandé.", source: "hoyolabUniverse" },
  { text: "Priorité aux équations de rupture, de dégâts et de vulnérabilité.", source: "hoyolabUniverse" },
];
