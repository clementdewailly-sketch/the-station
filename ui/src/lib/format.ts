// Mise en forme lisible : stats avec unité, noms du jeu, dates, glossaire.

import { app, catalogue } from "./store.svelte";
import { route, type Page } from "./routes";
import type { Character } from "./types";

const nf1 = new Intl.NumberFormat("fr-FR", { maximumFractionDigits: 1, minimumFractionDigits: 1 });
const nf0 = new Intl.NumberFormat("fr-FR", { maximumFractionDigits: 0 });
export const int = (n: number) => nf0.format(n);
/** « 1 membre », « 3 membres » */
export const plural = (n: number, word: string) => `${int(n)} ${word}${n > 1 ? "s" : ""}`;

/** Le jeu affiche certaines stats en pourcentage même quand la source ne le marque pas. */
function isPercent(property: string): boolean {
  const p = catalogue.properties.get(property);
  if (p?.percent) return true;
  return /Ratio|Base$|Probability|Resistance|Chance|Damage/.test(property) && !/Delta$/.test(property);
}

/** Noms courts utilisés en jeu sur les reliques. */
const shortStat: Record<string, string> = {
  CriticalChanceBase: "Taux CRIT",
  CriticalChance: "Taux CRIT",
  CriticalDamageBase: "DGT CRIT",
  CriticalDamage: "DGT CRIT",
  StatusProbabilityBase: "Chances d'app. effets",
  StatusResistanceBase: "RÉS effets",
  SPRatioBase: "Régén. d'énergie",
  HealRatioBase: "Soins prodigués",
  BreakDamageAddedRatioBase: "Effet de Rupture",
};

export function statName(property: string): string {
  if (shortStat[property]) return shortStat[property];
  const p = catalogue.properties.get(property);
  const name = p?.name || property;
  // Les PV/ATQ/DÉF existent en valeur fixe et en pourcentage : on précise.
  if (/AddedRatio$/.test(property) && /^(HP|Attack|Defence|Speed)/.test(property)) return `${name} %`;
  return name;
}

export function statValue(property: string, value: number): string {
  if (isPercent(property)) return `${nf1.format(value * 100)} %`;
  if (property === "SpeedDelta") return nf1.format(value);
  return nf0.format(value);
}

/** Résout les marques de genre du jeu : {M#Pionnier}{F#Pionnière}. */
export function gendered(text: string): string {
  const g = app.prefs.trailblazer;
  return text
    .replace(/\{M#([^}]*)\}\{F#([^}]*)\}/g, (_, m, f) => (g === "F" ? f : m))
    .replace(/\{F#([^}]*)\}\{M#([^}]*)\}/g, (_, f, m) => (g === "F" ? f : m))
    .replace(/\{(M|F)#([^}]*)\}/g, (_, k, v) => (k === g ? v : ""))
    .replace(/\{NICKNAME\}/g, g === "F" ? "Pionnière" : "Pionnier")
    .replace(/<\/?[^>]+>/g, "")
    .replace(/\\n/g, " ");
}

export function characterName(c: Character | undefined | null): string {
  if (!c) return "Personnage inconnu";
  if (c.name === "{NICKNAME}" || c.id >= 8000) {
    const el = catalogue.elements.get(c.element)?.name ?? c.element;
    return `${app.prefs.trailblazer === "F" ? "Pionnière" : "Pionnier"} (${el})`;
  }
  return gendered(c.name);
}

const dateFmt = new Intl.DateTimeFormat("fr-FR", { day: "numeric", month: "short", year: "numeric" });
const dateTimeFmt = new Intl.DateTimeFormat("fr-FR", { day: "numeric", month: "short", year: "numeric", hour: "2-digit", minute: "2-digit" });

export const date = (secs: number) => dateFmt.format(new Date(secs * 1000));
export const dateTime = (secs: number) => dateTimeFmt.format(new Date(secs * 1000));

/** Date au format du jeu « AAAA-MM-JJ hh:mm:ss » → affichage court. */
export function gameDate(s: string): string {
  const d = new Date(s.replace(" ", "T"));
  return isNaN(d.getTime()) ? s : dateTimeFmt.format(d);
}

export function ago(secs: number): string {
  const d = Math.max(0, Math.floor(Date.now() / 1000) - secs);
  if (d < 60) return "à l'instant";
  if (d < 3600) return `il y a ${Math.floor(d / 60)} min`;
  if (d < 86400) return `il y a ${Math.floor(d / 3600)} h`;
  return `il y a ${Math.floor(d / 86400)} j`;
}

export const slotNames: Record<string, string> = {
  head: "Tête",
  hands: "Mains",
  body: "Torse",
  feet: "Pieds",
  sphere: "Sphère planaire",
  rope: "Corde de liaison",
};

/** D'où viennent les données d'un personnage. */
export const sourceNames: Record<string, { short: string; long: string }> = {
  enka: { short: "Vitrine", long: "Lu depuis la vitrine" },
  ecran: { short: "Écran", long: "Lu à l'écran" },
  hoyolab: { short: "HoYoLAB", long: "Lu depuis HoYoLAB" },
  partage: { short: "Partage", long: "Reçu par un lien" },
  manuel: { short: "Manuel", long: "Saisi à la main" },
};
export const sourceName = (s: string) => sourceNames[s] ?? sourceNames.manuel;

/** Traces améliorables, par fin d'identifiant. */
export const traceNames: Record<number, string> = {
  1: "Attaque normale",
  2: "Compétence",
  3: "Ultime",
  4: "Talent",
  301: "Compétence du mnémesprit",
  302: "Talent du mnémesprit",
  420: "Comicompétence",
};

/** Stats finales, dans l'ordre du jeu. */
export const finalStats: [string, string, boolean][] = [
  ["MaxHP", "PV", false],
  ["Attack", "ATQ", false],
  ["Defence", "DÉF", false],
  ["Speed", "VIT", false],
  ["CriticalChance", "Taux CRIT", true],
  ["CriticalDamage", "DGT CRIT", true],
  ["BreakDamageAddedRatio", "Effet de Rupture", true],
  ["HealRatio", "Bonus de soins", true],
  ["SPRatio", "Récup. d'énergie", true],
  ["StatusProbability", "Application d'effets", true],
  ["StatusResistance", "RÉS aux effets", true],
];

/** Stat finale correspondant à une propriété du catalogue (« SpeedDelta » → « Speed »). */
export function finalStatKey(property: string): string {
  return property === "HPDelta" ? "MaxHP" : property.replace(/(Delta|Base)$/, "");
}

export function finalStat(value: number, percent: boolean): string {
  if (percent) return `${nf1.format(value * 100)} %`;
  return Number.isInteger(value) ? nf0.format(value) : nf1.format(value);
}

export const endgameNames: Record<string, string> = {
  memory_of_chaos: "Mémoire du chaos",
  pure_fiction: "Pure fiction",
  apocalyptic_shadow: "Fantômes de l'apocalypse",
  anomaly_arbitration: "Arbitre de l'instable",
};

/** Résultat d'un défi : score ou nombre de cycles, selon le mode. */
export function runOutcome(r: { score: number | null; cycles: number | null }): string {
  if (r.score !== null) return `${int(r.score)} points`;
  if (r.cycles !== null) return `${r.cycles} cycle${r.cycles > 1 ? "s" : ""}`;
  return "–";
}

export const poolNames: Record<string, string> = {
  character: "Personnage",
  light_cone: "Cône de lumière",
  collab_character: "Collaboration Fate, personnage",
  collab_light_cone: "Collaboration Fate, cône",
  standard: "Permanente",
  departure: "Départ",
  other: "Autre",
};

/** « E1 », ou « E1 + Ex » avec l'Ex-eidolon. */
export const eidolonShort = (o: { eidolon: number; ex_eidolon?: boolean }) => `E${o.eidolon}${o.ex_eidolon ? " + Ex" : ""}`;

/** Définitions affichées en info-bulle sur les termes du jeu. */
export const glossary: Record<string, string> = {
  UID: "Numéro unique de ton compte, affiché en bas à gauche de l'écran en jeu.",
  Vitrine: "Les personnages que tu choisis d'afficher dans ton profil en jeu (jusqu'à 8). Ce sont les seuls lisibles par UID.",
  Eidolon: "Copie supplémentaire d'un personnage : de E0 (aucune) à E6 (toutes).",
  "Ex-eidolon": "Eidolon d'affinité, ajouté par le jeu à quelques personnages. Il est à part des six autres : on peut l'avoir à E0 comme à E6.",
  Novaflare: "« Flamme nova » en français : la version renforcée que le jeu a donnée à certains personnages. Elle est active d'office, et tu peux la désactiver en jeu.",
  Superposition: "Copie supplémentaire d'un cône de lumière : de S1 à S5.",
  "Cône de lumière": "L'équipement principal d'un personnage, l'équivalent d'une arme.",
  Pitié: "Nombre de sauts depuis le dernier objet de cette rareté. Le jeu garantit un 5★ au plus tard à 90 sauts (80 pour les cônes).",
  "50/50": "Sur une bannière d'événement, le premier 5★ a un peu plus d'une chance sur deux (plus de trois sur quatre pour les cônes) d'être l'objet mis en avant. S'il ne l'est pas, le suivant l'est forcément : c'est la garantie.",
  Chance: "Part des joueurs qui auraient dépensé plus de sauts que toi pour autant de 5★. 50 % : dans la moyenne. Plus c'est haut, plus tu as eu de chance.",
  Jades: "Jades stellaires. 160 jades valent un saut. Un éclat onirique s'échange contre un jade : tu peux donc les ajouter au total.",
  "Pass spéciaux": "Pass spéciaux du Star Rail, pour les bannières d'événement. Un pass vaut un saut.",
  Garantie: "Ton prochain 5★ sur cette bannière sera l'objet mis en avant, car tu as perdu le dernier 50/50.",
  Jet: "Chaque amélioration d'une relique (+3, +6, +9, +12, +15) ajoute un jet à l'une des sous-stats.",
  "Jet utile": "Un jet tombé sur une sous-stat qui sert au personnage. Il compte entièrement pour une stat essentielle, en partie pour une stat secondaire.",
  "Note de relique": "Sur 100, pour un personnage donné. 100 : aussi bonne que la meilleure relique sur cent, avec la bonne stat principale. Autour de 50, elle est déjà très correcte.",
  "4 pièces": "Quatre reliques du même ensemble (tête, mains, torse, pieds) pour activer ses deux effets.",
  "2 + 2 pièces": "Deux pièces d'un ensemble et deux d'un autre : on active seulement le premier effet de chacun.",
  Traces: "Les niveaux des compétences du personnage. The Station note le niveau de base, sans les bonus des eidolons.",
  Cycles: "Nombre de tours de 100 points d'action utilisés pour finir un étage de Mémoire du chaos. Moins il y en a, mieux c'est.",
  Ornement: "Sphère planaire et corde de liaison : les deux emplacements d'ornements, avec leurs propres ensembles.",
  Équation: "Bonus de l'Univers parallèle qui s'active quand tu as assez de bénédictions des Voies demandées. Une même bénédiction compte pour toutes tes équations.",
  "Équation critique": "Équation qui demande 16 bénédictions d'une seule Voie et donne une capacité à lancer toi-même.",
  Emblème: "Équipement des Guerres des monnaies qui donne une synergie à un personnage qui ne l'a pas.",
  "Armure en scénarium": "Bonus choisi pour un seul personnage pendant une partie des Guerres des monnaies.",
  SRGF: "Format d'échange de l'historique de vœux, produit par les outils d'export communautaires. UIGF v4 est sa version plus récente.",
};

/** Nom d'une page : version simple ou version « gare », au choix. */
export function pageTitle(p: Page): string {
  return app.prefs.plainNames ? route(p).plain : route(p).station;
}
