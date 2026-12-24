// Taille de l'interface : l'app s'agrandit d'elle-même sur les grands écrans.

import { inTauri } from "./api";

export type Scale = "auto" | 90 | 100 | 110 | 125 | 150;
export const scales: readonly Scale[] = ["auto", 90, 100, 110, 125, 150];

/** Agrandissement pour une fenêtre de cette largeur (en pixels logiques), par pas de 5 %. */
export function zoomFor(scale: Scale, width: number): number {
  if (scale === "auto") {
    const grown = 1 + ((width - 1600) / 960) * 0.25;
    return Math.round(Math.min(1.6, Math.max(1, grown)) * 20) / 20;
  }
  // Une petite fenêtre garde toujours la place d'afficher la page.
  return Math.min(scale / 100, Math.max(1, width / 960));
}

let wanted: Scale = "auto";
let applied = 0;
let watching = false;

async function fit() {
  const [{ getCurrentWindow }, { getCurrentWebview }] = await Promise.all([import("@tauri-apps/api/window"), import("@tauri-apps/api/webview")]);
  const win = getCurrentWindow();
  const [size, density] = await Promise.all([win.innerSize(), win.scaleFactor()]);
  // Fenêtre réduite dans la barre des tâches : rien à ajuster.
  if (size.width < 200) return;
  const zoom = zoomFor(wanted, size.width / density);
  if (zoom !== applied) {
    await getCurrentWebview().setZoom(zoom);
    applied = zoom;
  }
  if (watching) return;
  watching = true;
  let timer = 0;
  await win.onResized(() => {
    clearTimeout(timer);
    timer = window.setTimeout(() => void fit().catch(() => {}), 160);
  });
}

/** Applique la taille choisie, puis la garde adaptée à la fenêtre. */
export async function applyScale(scale: Scale) {
  wanted = scale;
  // Un simple confort : l'app reste utilisable si la fenêtre refuse.
  if (inTauri) await fit().catch(() => {});
}
