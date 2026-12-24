// Noms anglais du jeu, pour lire l'écran d'un jeu réglé en anglais alors que
// l'app est en français : src-tauri/catalogue/noms-en.json.
//
// Source : StarRailRes, comme le catalogue. L'app télécharge le résultat à
// chaque vérification de ses données.
//
// Usage : node tools/noms/construire.mjs

import { readFileSync, writeFileSync } from "node:fs";
import { fileURLToPath } from "node:url";

const SOURCE = "https://raw.githubusercontent.com/Mar-7th/StarRailRes/master/index_new/en";
const SORTIE = fileURLToPath(new URL("../../src-tauri/catalogue/noms-en.json", import.meta.url));

/** Fichier de la source → champ du nom, et nombre minimal attendu. */
const FICHIERS = {
  characters: ["name", 80],
  light_cones: ["name", 140],
  relics: ["name", 400],
  relic_sets: ["name", 45],
  paths: ["name", 8],
  achievements: ["title", 1500],
};

async function lire(nom) {
  const reponse = await fetch(`${SOURCE}/${nom}.json`);
  if (!reponse.ok) throw new Error(`${nom}.json : code ${reponse.status}`);
  return reponse.json();
}

const sortie = {};
for (const [fichier, [champ, minimum]] of Object.entries(FICHIERS)) {
  const noms = Object.entries(await lire(fichier))
    // Le Pionnier porte le pseudo du joueur : « {NICKNAME} » n'est pas un nom.
    .filter(([, x]) => x[champ] && !x[champ].includes("{"))
    .map(([id, x]) => [id, x[champ].replace(/<[^>]+>/g, "").trim()])
    .sort(([a], [b]) => Number(a) - Number(b) || a.localeCompare(b));
  if (noms.length < minimum) throw new Error(`${fichier} : ${noms.length} noms seulement, la source a changé`);
  sortie[fichier] = Object.fromEntries(noms);
}

// Un nom déjà connu ne disparaît pas parce que la source a un trou.
const avant = JSON.parse(readFileSync(SORTIE, "utf8"));
for (const [liste, noms] of Object.entries(avant)) sortie[liste] = { ...noms, ...sortie[liste] };

writeFileSync(SORTIE, JSON.stringify(sortie));
console.log(Object.entries(sortie).map(([l, n]) => `${l} : ${Object.keys(n).length}`).join(", "));
