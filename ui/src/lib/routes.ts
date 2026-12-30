// Toutes les pages de l'app, au même endroit. Pour ajouter une page : une ligne
// ici, et un fichier dans pages/. Chaque page n'est chargée qu'à l'ouverture.
// On navigue avec app.go("page", { clé: "valeur" }) ; la page lit app.params.

import type { Component } from "svelte";
import type { IconName } from "./icons";

export interface Route {
  /** Nom simple, et nom « gare » (au choix dans les réglages). */
  plain: string;
  station: string;
  icon: IconName;
  /** Groupe du menu, dans l'ordre ; sans groupe, la page n'est pas dans le menu. */
  group?: "account" | "endgame" | "collection" | "system";
  /** Page du menu à garder allumée quand celle-ci est ouverte. */
  parent?: string;
  load: () => Promise<{ default: Component }>;
}

const define = <K extends string>(r: Record<K, Route>) => r;

export const routes = define({
  home: { plain: "Accueil", station: "Tableau des départs", icon: "home", group: "account", load: () => import("../pages/Home.svelte") },
  news: { plain: "Actualités", station: "Annonces en gare", icon: "news", parent: "home", load: () => import("../pages/News.svelte") },
  roster: { plain: "Personnages", station: "Quai des voyageurs", icon: "characters", group: "account", load: () => import("../pages/Roster.svelte") },
  character: { plain: "Personnage", station: "Personnage", icon: "characters", parent: "roster", load: () => import("../pages/Character.svelte") },
  teams: { plain: "Équipes", station: "Compartiments", icon: "teams", group: "account", load: () => import("../pages/Teams.svelte") },
  relics: { plain: "Reliques", station: "Atelier des reliques", icon: "relics", group: "account", load: () => import("../pages/Relics.svelte") },
  farm: { plain: "Planning de farm", station: "Horaires", icon: "calendar", group: "account", load: () => import("../pages/Farm.svelte") },
  map: { plain: "Carte", station: "Plan des lignes", icon: "map", group: "account", load: () => import("../pages/Map.svelte") },
  account: { plain: "Compte et import", station: "Guichet", icon: "account", group: "account", load: () => import("../pages/Account.svelte") },
  simulation: { plain: "Boss et simulation", station: "Salle d'entraînement", icon: "simulation", group: "endgame", load: () => import("../pages/Simulation.svelte") },
  enemies: { plain: "Ennemis", station: "Avis de recherche", icon: "boss", group: "endgame", load: () => import("../pages/Enemies.svelte") },
  endgame: { plain: "Fin de jeu", station: "Quai Fin de jeu", icon: "endgame", group: "endgame", load: () => import("../pages/Endgame.svelte") },
  universe: { plain: "Univers parallèle", station: "Voie des mondes", icon: "universe", group: "endgame", load: () => import("../pages/Universe.svelte") },
  currency: { plain: "Guerres des monnaies", station: "Salle des marchés", icon: "currency", group: "endgame", load: () => import("../pages/Currency.svelte") },
  warps: { plain: "Vœux", station: "Registre des vœux", icon: "warps", group: "collection", load: () => import("../pages/Warps.svelte") },
  achievements: { plain: "Succès", station: "Archives des succès", icon: "achievements", group: "collection", load: () => import("../pages/Achievements.svelte") },
  shared: { plain: "Partage reçu", station: "Correspondance", icon: "link", parent: "account", load: () => import("../pages/Shared.svelte") },
  settings: { plain: "Réglages", station: "Salle des machines", icon: "settings", group: "system", load: () => import("../pages/Settings.svelte") },
});

export type Page = keyof typeof routes;
export const route = (p: Page): Route => routes[p];
export const pages = Object.keys(routes) as Page[];
export const menu = (group: Route["group"]) => pages.filter((p) => route(p).group === group);
