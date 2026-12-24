// Relève les lieux où dépenser son énergie, avec leur nom français et anglais.
// À relancer quand une version du jeu ajoute un lieu :
//   node tools/farm/lieux.mjs [dossier local de TurnBasedGameData]
// Sans ce nom, l'app retombe sur celui de la fiche de l'objet.
// Seuls les objets déjà présents dans nos fiches sont gardés : rien d'inédit.

import { readFileSync, writeFileSync } from "node:fs";
import path from "node:path";

const local = process.argv[2];
const SOURCE = "https://raw.githubusercontent.com/DimbreathBot/TurnBasedGameData/main";

async function read(file) {
  let text;
  if (local) text = readFileSync(path.join(local, `${file}.json`), "utf8");
  else {
    const r = await fetch(`${SOURCE}/${file}.json`);
    if (!r.ok) throw new Error(`${file} : code ${r.status}`);
    text = await r.text();
  }
  // Les empreintes de texte sont trop longues pour un nombre.
  return JSON.parse(text.replace(/"Hash":\s*(\d+)/g, '"Hash":"$1"'));
}

const known = new Set(JSON.parse(readFileSync("src-tauri/catalogue/fiches.json")).items.map((i) => i.id));
const [entries, fr, en] = await Promise.all([read("ExcelOutput/MappingInfo"), read("TextMap/TextMapFR"), read("TextMap/TextMapEN")]);
const say = (map, h) => String(map[h?.Hash] ?? "").replace(/<[^>]+>/g, "").trim();

const places = {};
for (const x of entries) {
  // Au-delà de 1900 : défis d'événement.
  if (x.Type !== "FARM_ENTRANCE" || x.FarmType === "RELIC" || x.ID >= 1900) continue;
  for (const { ItemID: id } of x.DisplayItemList ?? []) {
    // Traces (une famille de trois raretés), boss d'ascension et boss de la semaine.
    if (id < 110100 || id >= 110600 || !known.has(id)) continue;
    const key = id < 110400 ? Math.floor(id / 10) : id;
    places[key] ??= [say(fr, x.Name), say(en, x.Name)];
  }
}
const missing = [...known].filter((id) => id > 110400 && id < 110600 && !places[id]);
if (Object.keys(places).length < 40) throw new Error("Trop peu de lieux : la source a changé de forme.");
writeFileSync("ui/src/lib/farm-places.json", `${JSON.stringify(places, null, 1)}\n`);
console.log(`${Object.keys(places).length} lieux`, missing.length ? `; sans lieu : ${missing.join(", ")}` : "");
