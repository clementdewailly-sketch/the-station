// Lecture des tables et des scripts du jeu, publiés par DimbreathBot/TurnBasedGameData,
// ou pris dans un dossier déjà téléchargé.

import { createHash } from "node:crypto";
import { existsSync, readFileSync, writeFileSync } from "node:fs";
import path from "node:path";

const RAW = "https://raw.githubusercontent.com/DimbreathBot/TurnBasedGameData/main";

export function source(local) {
  const vus = new Map();
  async function lire(chemin, facultatif) {
    let s;
    if (local) {
      const f = path.join(local, chemin);
      if (!existsSync(f)) {
        if (facultatif) return null;
        throw new Error(`introuvable : ${chemin}`);
      }
      s = readFileSync(f, "utf8");
    } else {
      for (let essai = 1; ; essai++) {
        const r = await fetch(`${RAW}/${chemin}`);
        if (r.ok) {
          s = await r.text();
          break;
        }
        if (r.status === 404 && facultatif) return null;
        if (essai === 4 || r.status === 404) throw new Error(`${chemin} : code ${r.status}`);
        await new Promise((f) => setTimeout(f, essai * 1500));
      }
    }
    // Les empreintes de texte dépassent la précision des nombres : lues comme du texte.
    return JSON.parse(s.replace(/"Hash":\s*(\d{16,})/g, '"Hash":"$1"'));
  }
  const json = (chemin, facultatif = false) => {
    if (!vus.has(chemin)) vus.set(chemin, lire(chemin, facultatif));
    return vus.get(chemin);
  };
  return { json, excel: (n) => json(`ExcelOutput/${n}.json`), textes: (l) => json(`TextMap/TextMap${l}.json`) };
}

export const v = (x) => (x && typeof x === "object" ? (x.Value ?? 0) : (x ?? 0));
export const net = (x, n = 7) => Number(Number(x).toPrecision(n));

/** Texte du jeu, sans balises, avec ses valeurs. */
export function dire(textes, h, params = []) {
  return ((h && textes[String(h.Hash)]) || "")
    .replace(/#(\d+)\[(\w*)\](%?)/g, (tout, i, forme, pct) => {
      const x = params[i - 1];
      if (x === undefined) return tout;
      const n = pct ? x * 100 : x;
      return String(Number(n.toFixed(forme === "f2" ? 2 : 1))).replace(".", ",") + (pct ? " %" : "");
    })
    .replace(/<[^>]+>/g, "")
    .replace(/\{[^}]*\}/g, "")
    .replace(/\\n/g, "\n")
    .trim();
}

const GLOBAUX = ["", "_Avatar", "_Common_Property", "_Common_Specific", "_Reference", "_System", "_Avatar_AssistantTrigger"];

/** États et suites communs à tout le jeu, pour lire.mjs. */
export async function communs(json, noms = GLOBAUX) {
  const global = { etats: new Map(), suites: new Map() };
  for (const n of noms) {
    const g = await json(`Config/ConfigGlobalModifier/GlobalModifier${n}.json`, true);
    for (const [c, m] of Object.entries(g?.ModifierMap ?? {})) global.etats.set(c, m);
  }
  const suites = await json("Config/ConfigGlobalTaskListTemplate/GlobalTaskListTemplate.json");
  for (const s of suites.TaskListTemplate ?? []) global.suites.set(s.Name, s);
  return global;
}

/** Écrit un paquet pour l'app, sauf si son contenu n'a pas changé. */
export function publier(sortie, contenu) {
  const fingerprint = createHash("sha256").update(JSON.stringify(contenu)).digest("hex").slice(0, 16);
  if (existsSync(sortie) && JSON.parse(readFileSync(sortie, "utf8")).info?.fingerprint === fingerprint) return console.log(`${sortie} : inchangé`);
  const info = { format: 1, source: "DimbreathBot/TurnBasedGameData", built_at: Math.floor(Date.now() / 1000), fingerprint };
  const s = JSON.stringify({ info, ...contenu }) + "\n";
  writeFileSync(sortie, s);
  console.log(`${sortie} : ${(s.length / 1024).toFixed(0)} Ko`);
}
