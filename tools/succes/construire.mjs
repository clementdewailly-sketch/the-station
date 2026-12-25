// Construit src-tauri/catalogue/guides-succes.json : comment obtenir chaque succès, et sa vidéo.
// Marche à suivre : LISEZMOI.md, à côté. `--verifier` contrôle sans rien écrire.

import { readFileSync, writeFileSync } from "node:fs";

const here = (path) => new URL(path, import.meta.url);
const json = (path) => JSON.parse(readFileSync(here(path), "utf8"));
const OUT = "../../src-tauri/catalogue/guides-succes.json";

const facts = json("faits.json");
const videos = json("videos.json");
const errors = [];
const guides = {};

for (const line of readFileSync(here("etapes.txt"), "utf8").split("\n")) {
  if (!line.trim() || line.startsWith("#")) continue;
  const m = /^(\d+)(~?)=(.+)$/.exec(line);
  if (!m) { errors.push(`Ligne illisible : ${line.slice(0, 80)}`); continue; }
  const [, id, deduced, text] = m;
  if (guides[id]) errors.push(`${id} : écrit deux fois`);
  const steps = text.split(";;").map((s) => s.trim().replace(/ (?=[:;?!»%])|(?<=«) /g, "\u00a0"));
  for (const s of steps) {
    // Il ne reste ni crochet isolé, ni barre, ni accolade une fois les noms du jeu retirés.
    const bare = s.replace(/\[[^[\]|]+(\|[^[\]|]+)?\]/g, "");
    if (!s || /[[\]|{}]/.test(bare)) errors.push(`${id} : étape mal écrite : ${s}`);
  }
  const f = facts[id] ?? {};
  const video = videos[id];
  if (video && !/^[\w-]{11}$/.test(video[0])) errors.push(`${id} : vidéo invalide ${video[0]}`);
  guides[id] = { s: steps, ...(f.d && { d: f.d }), ...(f.t && { t: 1 }), ...(deduced && { x: 1 }), ...(video && { v: video }) };
}

const known = new Map();
const pack = (file) => json(`../../src-tauri/catalogue/${file}`);
for (const list of [pack("fr.json").achievements, pack("complement.json").catalogue?.achievements, pack("suivi.json").achievements])
  for (const a of list ?? []) known.set(String(a.id), a.title);
const missing = [...known].filter(([id]) => !guides[id]);
const extra = Object.keys(guides).filter((id) => !known.has(id));

console.log(`${Object.keys(guides).length} guides, ${Object.values(guides).filter((g) => g.v).length} avec une vidéo.`);
if (missing.length) console.log(`${missing.length} succès sans guide :\n${missing.map(([id, t]) => `  ${id} ${t}`).join("\n")}`);
if (extra.length) console.log(`Guides hors du catalogue : ${extra.join(", ")}`);
if (errors.length) {
  console.error(errors.join("\n"));
  process.exit(1);
}
if (!process.argv.includes("--verifier")) writeFileSync(here(OUT), JSON.stringify(guides) + "\n");
