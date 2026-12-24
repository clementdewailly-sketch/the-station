// Tranche les désaccords de bilan.json et note les décisions dans decisions.json.
//
// Usage : node tools/fiabilite/trancher.mjs juge.json
//   juge.json : sortie du test Rust `juge`, qui rejoue chaque choix (voir LISEZMOI.md).
//
// Trois témoins : le simulateur (règles du jeu), les résultats des joueurs à équipe
// égale, et leur choix le plus courant. Le nombre de joueurs seul ne décide jamais,
// sauf entre deux choix que le simulateur ne sépare pas. Les décisions écrites à la
// main (`manual`) sont gardées telles quelles.

import { readFileSync, writeFileSync } from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";

const ICI = path.dirname(fileURLToPath(import.meta.url));
const lire = (f) => JSON.parse(readFileSync(path.join(ICI, f), "utf8"));
const juge = JSON.parse(readFileSync(process.argv[2], "utf8"));
const bilan = lire("bilan.json");
const ref = lire("references.json");
const kits = lire("../../src-tauri/catalogue/kits.json");
const { light_cones } = lire("../../src-tauri/catalogue/fr.json");
const rarete = new Map(light_cones.map((c) => [String(c.id), c.rarity]));

/** Écart de temps, en %, sous lequel deux choix se valent. */
const EGAL = 1.5;
/** Retard maximal, en %, d'un choix qu'on ajoute au kit. */
const RETARD = -2;

const anciennes = lire("decisions.json").decisions.filter((d) => d.manual);
const decisions = [...anciennes];
const fait = new Set();
let ouverts = 0;
for (const e of bilan.open) {
  if (!/^(cones|sets|ornaments|mains)/.test(e.field)) continue;
  const c = kits.characters.find((k) => k.id === e.id);
  const role = c.review?.role;
  const chemin = (o) => e.field.split(".").reduce((x, k) => x[k], o);
  const cle = (x) => (Array.isArray(x) ? x.join("+") : String(x));
  const kit = c.kits.find((k) => k.tier === e.tier);
  const expert = c.kits.find((k) => k.tier === "expert");
  const vus = chemin(ref.characters[e.id]);
  // « Délaissé » : la question porte sur le choix qui l'a remplacé.
  const choix = e.kind === "delaisse" ? String(vus[0][0]) : String(e.choice);
  if (choix.includes("?") || fait.has(`${e.id}/${e.tier}/${e.field}/${choix}`)) continue;
  fait.add(`${e.id}/${e.tier}/${e.field}/${choix}`);
  if (decisions.some((d) => d.manual && d.id === e.id && d.field === e.field && d.choice === choix)) continue;

  const essais = juge[e.id]?.trials ?? [];
  const base = essais.find((t) => t[0] === "base")?.[2];
  const temps = (x) => {
    const t = essais.find((t) => t[0] === e.field && t[1] === x)?.[2];
    return t && base ? (100 * t.reduce((s, y, i) => s + Math.log(base[i] / y), 0)) / t.length : null;
  };
  const joueur = (x) => vus.find((v) => String(v[0]) === x) ?? [x, 0];
  const liste = chemin(kit).map(cle).filter((x) => x !== choix);
  const moi = { s: temps(choix), j: joueur(choix) };
  /** Le choix vaut-il mieux que cet autre ? */
  const bat = (x) => {
    const lui = { s: temps(x), j: joueur(x) };
    // Résultats des joueurs nettement séparés : ils comptent si le simulateur hésite.
    const net = moi.j.length > 2 && lui.j.length > 2 ? (moi.j[2] - lui.j[2]) / Math.hypot(moi.j[3], lui.j[3]) : 0;
    const muet = moi.s == null || lui.s == null || role === "Survie";
    if (!muet && Math.abs(moi.s - lui.s) > EGAL) return moi.s > lui.s;
    if (Math.abs(net) > 2) return net > 0;
    return moi.j[1] >= 2 * lui.j[1];
  };
  let rank = liste.findIndex(bat) + 1 || liste.length + 1;
  // Un cône 4★ ne passe pas devant la signature : c'est un choix par défaut.
  if (e.field === "cones" && rarete.get(choix) < 5 && rarete.get(liste[0]) === 5) rank = Math.max(rank, 2);

  const battus = liste.filter(bat).length;
  const guide = e.tier === "recommended" && chemin(expert).map(cle).includes(choix);
  const valable =
    guide ||
    (e.field === "cones" ? battus > 0 : moi.s != null && role !== "Survie" ? moi.s >= RETARD : role === "Survie" && moi.j[1] >= 0.2) ;
  if (moi.s == null && !guide && role !== "Survie") {
    ouverts++;
    continue; // Personne pour trancher : le désaccord reste ouvert.
  }
  const preuve = {
    share: moi.j[1],
    ...(moi.j.length > 2 && { players: moi.j[2], se: moi.j[3] }),
    ...(moi.s != null && { sim: Math.round(moi.s * 10) / 10 }),
    ...(guide && { guide: true }),
  };
  decisions.push(
    valable
      ? { id: e.id, tier: e.tier, field: e.field, choice: choix, action: "add", rank, evidence: preuve }
      : { id: e.id, tier: e.tier, field: e.field, choice: choix, action: "keep", evidence: preuve },
  );
  // Notre premier choix reste devant malgré le peu de porteurs : écart voulu.
  if (e.kind === "delaisse" && !(valable && rank === 1)) decisions.push({ id: e.id, tier: e.tier, field: e.field, choice: String(e.choice), action: "keep", evidence: preuve });
}
decisions.sort((a, b) => a.id - b.id || a.field.localeCompare(b.field) || (a.tier ?? "").localeCompare(b.tier ?? "") || (a.rank ?? 9) - (b.rank ?? 9));
writeFileSync(path.join(ICI, "decisions.json"), `{\n "edition": "${bilan.edition}",\n "decisions": [\n${decisions.map((d) => `  ${JSON.stringify(d)}`).join(",\n")}\n ]\n}\n`);
const n = (a) => decisions.filter((d) => d.action === a).length;
console.log(`${n("add")} ajouts ou changements de rang, ${n("keep")} écarts voulus, ${n("weight")} poids, ${ouverts} sans juge.`);
