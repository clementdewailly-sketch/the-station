// Confronte les conseils de l'app à ce que jouent les joueurs, et mesure l'accord.
//
// Usage : node tools/fiabilite/comparer.mjs [--questions fichier] [--avant kits.json]
//
// Écrit bilan.json (pour nous, jamais montré dans l'app). Un désaccord n'est pas
// une erreur : il se tranche avec les règles du jeu (test Rust `fiabilite`, qui
// rejoue les deux choix) puis se note dans decisions.json. `--questions` écrit la
// liste des désaccords à rejouer ; `--avant` compare aux kits d'avant, face aux mêmes
// joueurs, et échoue si l'accord recule nettement : ces kits-là ne sont pas publiés.

import { existsSync, readFileSync, writeFileSync } from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";

const ICI = path.dirname(fileURLToPath(import.meta.url));
const lire = (f) => JSON.parse(readFileSync(path.join(ICI, f), "utf8"));
const option = (nom) => {
  const i = process.argv.indexOf(nom);
  return i > 0 ? process.argv[i + 1] : undefined;
};

const ref = lire("references.json");
const { decisions } = existsSync(path.join(ICI, "decisions.json")) ? lire("decisions.json") : { decisions: [] };

/** Part des joueurs à partir de laquelle un choix absent de nos kits pose question. */
const COURANT = { cones: 0.1, sets: 0.15, ornaments: 0.15, mains: 0.2 };
/** Notre premier choix, s'il est moins porté que cela, pose question aussi. */
const DELAISSE = 0.08;
/** Joueurs nécessaires pour conclure quoi que ce soit. */
const ASSEZ = 100;

/** Le kit prévoit-il cet ensemble ? « 115+117 » : deux moitiés, « ? » : moitié quelconque. */
const prevoit = (sets, choix) => {
  const m = choix.split("+");
  if (m.length === 1) return sets.some((s) => s.length === 1 && String(s[0]) === choix);
  return sets.some((s) => s.length > 1 && m.every((x) => x === "?" || s.includes(Number(x))));
};

/** Accord par type de conseil, et désaccords à trancher. */
function mesurer(kits) {
  const accord = {};
  const compter = (type, juste, poids = 1) => {
    const a = (accord[type] ??= { ok: 0, total: 0 });
    a.total += poids;
    if (juste) a.ok += poids;
  };
  const ecarts = [];
  const questions = [];

  for (const c of kits.characters) {
    const r = ref.characters[c.id];
    if (!r || r.n < ASSEZ) continue;
    for (const kit of c.kits.filter((k) => k.tier !== "casual")) {
      const champs = [
        ["cones", r.cones, (x) => kit.cones.includes(Number(x)), kit.cones[0]],
        ["sets", r.sets, (x) => prevoit(kit.sets, x), kit.sets[0].length === 1 ? String(kit.sets[0][0]) : null],
        ["ornaments", r.ornaments, (x) => kit.ornaments.includes(Number(x)), String(kit.ornaments[0])],
        ...["body", "feet", "sphere", "rope"].map((e) => [`mains.${e}`, r.mains[e], (x) => kit.mains[e].includes(x), kit.mains[e][0]]),
      ];
      for (const [champ, vus, prevu, premier] of champs) {
        const type = champ.split(".")[0];
        // Accord : part des joueurs dont le choix figure dans le kit.
        for (const [x, part] of vus) compter(`${kit.tier}.${type}`, prevu(x), part);
        const note = (genre, choix, v) => {
          if (decisions.some((d) => d.id === c.id && (!d.tier || d.tier === kit.tier) && d.field === champ && String(d.choice) === String(choix))) return;
          ecarts.push({ id: c.id, tier: kit.tier, field: champ, kind: genre, choice: choix, instead: premier, share: v?.[1] ?? 0, ...(v?.length > 2 && { gain: v[2], se: v[3] }) });
          questions.push({ id: c.id, tier: kit.tier, field: champ, choice: genre === "absent" ? choix : vus[0][0], instead: premier });
        };
        for (const v of vus) if (v[1] >= COURANT[type] && !prevu(v[0])) note("absent", v[0], v);
        // Un cône de signature peu porté coûte cher, c'est tout : on ne le retient pas.
        const p = vus.find((v) => String(v[0]) === String(premier));
        if (premier && type !== "cones" && (p?.[1] ?? 0) < DELAISSE) note("delaisse", premier, p);
      }
    }

    const expert = c.kits.find((k) => k.tier === "expert");
    if (!expert) continue;
    // Sous-stats : nos poids face à ce que rapporte vraiment chaque jet.
    if (r.effects) {
      const l = Object.entries(r.effects).map(([p, [b, se]]) => ({ p, b, se, w: expert.weights[p] ?? 0 }));
      for (let i = 0; i < l.length; i++) for (let j = 0; j < l.length; j++) {
        const [x, y] = [l[i], l[j]];
        // Paires que les résultats départagent nettement.
        if (x.b - y.b > 2 * Math.hypot(x.se, y.se) && x.b > 2 * x.se) compter("expert.weights", x.w >= y.w);
      }
      const utile = Math.max(...l.map((x) => x.b));
      for (const x of l) {
        const deja = decisions.some((d) => d.id === c.id && d.field === "weights" && d.choice === x.p);
        if (!deja && x.b > 3 * x.se && x.b >= 0.4 * utile && x.w < 0.25) ecarts.push({ id: c.id, tier: "expert", field: "weights", kind: "sous-estime", choice: x.p, weight: x.w, gain: x.b / 1000, se: x.se / 1000 });
        if (!deja && x.b < -3 * x.se && x.w >= 0.5) ecarts.push({ id: c.id, tier: "expert", field: "weights", kind: "surestime", choice: x.p, weight: x.w, gain: x.b / 1000, se: x.se / 1000 });
      }
    }
    // Stats visées, hors combat et hors cibles facultatives : au moins un joueur équipé sur quatre doit atteindre le minimum.
    const cle = { SpeedDelta: "spd", CriticalChanceBase: "cr", CriticalDamageBase: "cd", BreakDamageAddedRatioBase: "be", StatusProbabilityBase: "ehr", HPDelta: "hp", AttackDelta: "atk", DefenceDelta: "def" };
    for (const t of expert.targets ?? []) {
      const q = r.stats[cle[t.property]];
      if (!q || t.combat || t.either || t.min == null) continue;
      const min = t.min * (["SpeedDelta", "HPDelta", "AttackDelta", "DefenceDelta"].includes(t.property) ? 1 : 100);
      compter("expert.targets", min <= q[3] * 1.02);
      if (min > q[3] * 1.02 && !decisions.some((d) => d.id === c.id && d.field === "targets" && d.choice === t.property)) ecarts.push({ id: c.id, tier: "expert", field: "targets", kind: "trop-haut", choice: t.property, min, players: q });
    }
  }

  // Équipes : chacune des nôtres est-elle jouée, et les plus jouées sont-elles chez nous ?
  const double = (id) => (id > 8000 && id % 2 === 0 ? id - 1 : id);
  const nom = (ids) => ids.map(double).sort((a, b) => a - b).join();
  const jouees = new Map();
  for (const { teams } of Object.values(ref.teams)) for (const t of teams) jouees.set(nom(t.ids), (jouees.get(nom(t.ids)) ?? 0) + t.n);
  const proposees = new Map();
  for (const c of kits.characters) {
    if (c.id > 8000 && c.id % 2 === 0) continue;
    for (const t of c.teams) proposees.set(nom(t.map((m) => m.id)), "guide");
    for (const t of c.review?.teams ?? []) proposees.set(nom(t.ids), t.kind);
  }
  for (const [t, genre] of proposees) {
    // Les équipes « accessibles » visent un compte débutant : les joueurs relevés n'en ont plus besoin.
    if (genre === "accessible") continue;
    compter("teams.proposed", jouees.has(t));
    if (!jouees.has(t) && !decisions.some((d) => d.field === "teams" && d.choice === t)) ecarts.push({ field: "teams", kind: "jamais-jouee", choice: t });
  }
  const total = [...jouees.values()].reduce((s, x) => s + x, 0);
  for (const c of kits.characters) {
    if (c.id > 8000 && c.id % 2 === 0) continue;
    const siennes = [...jouees].filter(([t]) => t.split(",").includes(String(c.id))).sort((a, b) => b[1] - a[1]);
    const n = siennes.reduce((s, x) => s + x[1], 0);
    if (n < ASSEZ) continue;
    const nos = new Set([...c.teams.map((t) => nom(t.map((m) => m.id))), ...(c.review?.teams ?? []).map((t) => nom(t.ids))]);
    compter("teams.top", nos.has(siennes[0][0]));
    for (const [t, x] of siennes.slice(0, 3)) if (x >= 0.15 * n && !nos.has(t)) ecarts.push({ id: c.id, field: "teams", kind: "absente", choice: t, share: Math.round((1000 * x) / n) / 1000 });
  }

  const parts = Object.fromEntries(Object.entries(accord).map(([k, a]) => [k, Math.round((1000 * a.ok) / a.total) / 1000]));
  return { parts, ecarts, questions, total };
}

const { parts, ecarts, questions, total } = mesurer(lire("../../src-tauri/catalogue/kits.json"));
if (option("--avant")) {
  const avant = mesurer(JSON.parse(readFileSync(option("--avant"), "utf8"))).parts;
  const recul = Object.entries(avant).filter(([k, v]) => (parts[k] ?? 0) < v - 0.05);
  if (recul.length) {
    console.error(`accord en recul, kits retenus : ${recul.map(([k, v]) => `${k} ${v} → ${parts[k]}`).join(", ")}`);
    process.exit(1);
  }
}
const bilan = { edition: ref.info.edition, players: ref.info.players, runs: total, agreement: parts, open: ecarts };
writeFileSync(path.join(ICI, "bilan.json"), `${JSON.stringify(bilan, null, 1)}\n`);
if (option("--questions")) writeFileSync(option("--questions"), JSON.stringify([...new Map(questions.map((q) => [`${q.id}/${q.field}/${q.choice}/${q.instead}`, q])).values()]));
console.log(`${ref.info.edition}, ${ref.info.players} joueurs. Accord : ${Object.entries(parts).map(([k, v]) => `${k} ${Math.round(v * 100)} %`).join(", ")}. ${ecarts.length} écarts à trancher.`);
