// Mises à jour automatiques : catalogue du jeu (paquets de données) et app.

import { api, inTauri } from "./api";
import { app } from "./store.svelte";

const HOUR = 3600 * 1000;

/** Vérifie le catalogue (le cœur ne contacte la source qu'une fois par 24 h). */
export async function checkCatalogue(force = false) {
  try {
    const r = await api.catalogueUpdate(force);
    if (r.status === "updated") {
      await app.reloadCatalogue();
      app.toast("ok", "Catalogue du jeu mis à jour : nouveaux personnages, cônes et succès disponibles.");
    } else if (force) {
      app.toast("info", "Le catalogue du jeu est déjà à jour.");
    }
  } catch (e) {
    if (force) app.toast("error", `Mise à jour du catalogue impossible : ${e instanceof Error ? e.message : e}`);
  }
}

/** Vérifie les kits recommandés, au même rythme que le catalogue. */
export async function checkKits(force = false) {
  try {
    const r = await api.kitsUpdate(force);
    if (r.status === "updated") {
      await app.reloadKits();
      app.toast("ok", "Kits recommandés mis à jour.");
    } else if (force) {
      app.toast("info", "Les kits recommandés sont déjà à jour.");
    }
  } catch (e) {
    if (force) app.toast("error", `Mise à jour des kits impossible : ${e instanceof Error ? e.message : e}`);
  }
}

export function scheduleCatalogueChecks() {
  // Le catalogue d'abord : les kits peuvent citer un personnage tout juste sorti.
  const run = () => void checkCatalogue().then(() => checkKits());
  run();
  setInterval(run, HOUR);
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
