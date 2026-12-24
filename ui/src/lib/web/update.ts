// Page web installée : fonctionne hors connexion, et se met à jour toute seule.
// Le programme de service (sw.js, écrit par tools/web/construire.mjs) garde les
// fichiers de l'app ; une nouvelle version prend la place de l'ancienne d'un bloc.

import { app } from "../store.svelte";
import { onLost } from "./core";

export const installed = () => matchMedia("(display-mode: standalone)").matches || (navigator as { standalone?: boolean }).standalone === true;
export const isIos = () => /iPhone|iPad/.test(navigator.userAgent) || (navigator.userAgent.includes("Macintosh") && navigator.maxTouchPoints > 1);

const started = Date.now();

export async function keepUpToDate() {
  onLost((why) => app.toast("error", `Tes dernières modifications n'ont pas pu être enregistrées dans le navigateur (${why}).`, undefined, 0));
  // Demande au navigateur de ne pas effacer les données pour faire de la place.
  void navigator.storage?.persist?.().catch(() => {});
  if (!("serviceWorker" in navigator)) return;
  try {
    const had = !!navigator.serviceWorker.controller;
    const reg = await navigator.serviceWorker.register(`${import.meta.env.BASE_URL}sw.js`, { updateViaCache: "none" });
    let reloading = false;
    navigator.serviceWorker.addEventListener("controllerchange", () => {
      if (had && !reloading) {
        reloading = true;
        location.reload();
      }
    });
    const swap = () => reg.waiting?.postMessage("remplacer");
    const offer = () => {
      if (!reg.waiting || !had) return;
      // À l'ouverture, on recharge sans demander ; en cours d'usage, on propose.
      if (Date.now() - started < 4000) swap();
      else app.toast("info", "Une nouvelle version de The Station est prête.", { label: "Recharger", run: swap }, 0);
    };
    offer();
    reg.addEventListener("updatefound", () => {
      const w = reg.installing;
      w?.addEventListener("statechange", () => w.state === "installed" && offer());
    });
    // Une app d'écran d'accueil reste ouverte des jours : on revérifie au retour.
    let last = Date.now();
    document.addEventListener("visibilitychange", () => {
      if (document.hidden || Date.now() - last < 3600_000) return;
      last = Date.now();
      void reg.update().catch(() => {});
    });
  } catch {
    // Navigation privée ou navigateur ancien : l'app marche, mais seulement en ligne.
  }
}
