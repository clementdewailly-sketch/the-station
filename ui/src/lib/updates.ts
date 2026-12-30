// Mises à jour automatiques : catalogue du jeu (paquets de données) et app.

import { api, inTauri } from "./api";
import { actus } from "./actus.svelte";
import { carte } from "./carte.svelte";
import { modes } from "./modes.svelte";
import { reference } from "./reference.svelte";
import { simulation } from "./simulation.svelte";
import { app, catalogue } from "./store.svelte";

const HOUR = 3600 * 1000;

/**
 * Vérifie les données du jeu : à chaque lancement, puis toutes les heures (le cœur
 * espace lui-même les demandes à la source). `force` : demandé par l'utilisateur.
 */
export async function checkData(force = false) {
  if (app.data.checking) return;
  app.data.checking = true;
  app.data.error = "";
  // Le catalogue d'abord : les kits peuvent citer un personnage tout juste sorti.
  await checkCatalogue(force);
  await checkKits(force);
  await checkCombat(force);
  await checkModes(force);
  await checkCarte(force);
  await checkReference(force);
  await checkSuivi(force);
  await checkActus(force);
  app.data.checking = false;
  if (!app.data.error) app.data.checkedAt = Math.floor(Date.now() / 1000);
}

function failed(what: string, e: unknown, force: boolean) {
  app.data.error = `${what} : ${e instanceof Error ? e.message : e}`;
  if (force) app.toast("error", app.data.error);
}

/** Vérifie le catalogue et les fiches des personnages. */
export async function checkCatalogue(force = false) {
  try {
    const r = await api.catalogueUpdate(force);
    if (r.status === "updated") {
      await app.reloadCatalogue();
      app.toast("ok", "Base du jeu mise à jour : personnages, compétences, cônes et succès.");
    } else if (force) {
      app.toast("info", "Le catalogue du jeu est déjà à jour.");
    }
  } catch (e) {
    failed("Mise à jour du catalogue impossible", e, force);
  }
}

/** Vérifie les kits recommandés, au même rythme que le catalogue. */
export async function checkKits(force = false) {
  try {
    const r = await api.kitsUpdate(force);
    if (r.status === "updated") {
      await app.reloadKits();
      app.toast("ok", "Kits et analyses mis à jour.");
    } else if (force) {
      app.toast("info", "Les kits recommandés sont déjà à jour.");
    }
  } catch (e) {
    failed("Mise à jour des kits impossible", e, force);
  }
}

/** Vérifie les boss et effets de fin de jeu. */
export async function checkCombat(force = false) {
  try {
    const r = await api.combatUpdate(force);
    if (r.status === "updated") {
      await simulation.load();
      app.revision++;
      app.toast("ok", "Boss de fin de jeu mis à jour.");
    } else if (force) {
      app.toast("info", "Les boss de fin de jeu sont déjà à jour.");
    }
  } catch (e) {
    failed("Mise à jour des boss impossible", e, force);
  }
}

/** Vérifie la saison des Guerres des monnaies et de l'Univers parallèle. */
export async function checkModes(force = false) {
  try {
    const r = await api.modesUpdate(force);
    if (r.status === "updated") {
      await modes.refresh();
      app.revision++;
      app.toast("ok", "Guerres des monnaies et Univers parallèle mis à jour.");
    }
  } catch (e) {
    failed("Mise à jour des Guerres des monnaies et de l'Univers parallèle impossible", e, force);
  }
}

/** Vérifie la carte d'exploration. */
export async function checkCarte(force = false) {
  try {
    const r = await api.carteUpdate(force);
    if (r.status === "updated") {
      await carte.refresh();
      app.toast("ok", "Carte d'exploration mise à jour.");
    }
  } catch (e) {
    failed("Mise à jour de la carte impossible", e, force);
  }
}

/** Vérifie les effets des kits et les fiches des ennemis, sans message : les pages les montrent. */
export async function checkReference(force = false) {
  try {
    const [kits, enemies] = [await api.referenceUpdate(force), await api.ennemisUpdate(force)];
    if (kits.status === "updated" || enemies.status === "updated") await reference.refresh();
  } catch (e) {
    failed("Mise à jour des fiches d'ennemis et des effets impossible", e, force);
  }
}

/** Vérifie les bannières et les compléments des succès. */
export async function checkSuivi(force = false) {
  try {
    const r = await api.suiviUpdate(force);
    if (r.status === "updated") {
      await catalogue.refreshSuivi();
      app.revision++;
      app.toast("ok", "Bannières et succès mis à jour.");
    }
  } catch (e) {
    failed("Mise à jour des bannières impossible", e, force);
  }
}

/** Relit les actualités et les équipes de joueurs, sans message : la page les montre. */
export async function checkActus(force = false) {
  try {
    await actus.load(force);
  } catch (e) {
    failed("Actualités indisponibles", e, force);
  }
}

export function scheduleCatalogueChecks() {
  void checkData();
  setInterval(() => void checkData(), HOUR);
}

/** Vérifie s'il existe une nouvelle version de l'app. */
export async function checkApp(manual = false) {
  if (!inTauri) {
    if (manual) app.toast("info", "Vérification indisponible hors de l'app.");
    return;
  }
  const mode = app.prefs.appUpdates;
  if (!manual && mode === "off") return;
  try {
    const { check } = await import("@tauri-apps/plugin-updater");
    const update = await check();
    if (!update) {
      if (manual) app.toast("info", "Tu as déjà la dernière version de The Station.");
      return;
    }
    const install = async () => {
      app.toast("info", `Téléchargement de la version ${update.version}…`, undefined, 0);
      await update.downloadAndInstall();
      const { relaunch } = await import("@tauri-apps/plugin-process");
      await relaunch();
    };
    if (mode === "auto" && !manual) {
      await install();
    } else {
      app.toast("info", `La version ${update.version} est disponible.`, { label: "Installer", run: () => void install() }, 0);
    }
  } catch (e) {
    // Pas encore de version publiée ou pas de réseau : silencieux sauf demande explicite.
    if (manual) app.toast("error", `Vérification impossible pour le moment (${e instanceof Error ? e.message : e}).`);
  }
}
