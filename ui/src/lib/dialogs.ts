// Boîtes de dialogue système (confirmation, choix de fichier), avec repli
// navigateur pour le développement.

import { inTauri, inWeb } from "./api";

export async function ask(message: string, title = "The Station"): Promise<boolean> {
  if (inTauri) {
    const d = await import("@tauri-apps/plugin-dialog");
    return d.ask(message, { title, kind: "warning", okLabel: "Confirmer", cancelLabel: "Annuler" });
  }
  return window.confirm(message);
}

export async function openFile(title: string, extensions: string[], name: string): Promise<string | null> {
  if (inWeb) return (await import("./web/files")).pickFile();
  if (!inTauri) return "(fichier de démonstration)";
  const d = await import("@tauri-apps/plugin-dialog");
  const r = await d.open({ title, multiple: false, directory: false, filters: [{ name, extensions }] });
  return typeof r === "string" ? r : null;
}

export async function saveFile(title: string, defaultPath: string, extensions: string[], name: string): Promise<string | null> {
  // Le navigateur choisit lui-même le dossier : le nom suffit.
  if (inWeb) return defaultPath;
  if (!inTauri) return null;
  const d = await import("@tauri-apps/plugin-dialog");
  return d.save({ title, defaultPath, filters: [{ name, extensions }] });
}
