// Relève ce que jouent vraiment les joueurs, pour contrôler les conseils de l'app.
//
// Usage : node tools/fiabilite/relever.mjs [--edition 4.7.1] [--cache dossier] [--forcer]
//
// Source : LvlUrArti/MocData (Hugging Face, licence MIT), builds et résultats de
// fin de jeu de plusieurs milliers de comptes publics. Seuls des totaux sont gardés
// dans references.json : aucun compte, aucun identifiant de joueur.
//
// Le fichier sert de point de comparaison, pas de vérité : un choix peut être
// populaire parce qu'il est facile à obtenir. Les « écarts » de résultat, mesurés
// à équipe et eidolons égaux, disent si le choix fait vraiment mieux.

import { existsSync, mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import path from "node:path";
import { fileURLToPath } from "node:url";

const DEPOT = "LvlUrArti/MocData";
const ICI = path.dirname(fileURLToPath(import.meta.url));
const CATALOGUE = path.join(ICI, "../../src-tauri/catalogue");
const SORTIE = path.join(ICI, "references.json");
const option = (nom) => {
  const i = process.argv.indexOf(nom);
  return i > 0 ? process.argv[i + 1] : undefined;
};
const cache = option("--cache") ?? path.join(tmpdir(), "releves-joueurs");
const catalogue = (f) => JSON.parse(readFileSync(path.join(CATALOGUE, f), "utf8"));

async function telecharger(url) {
  for (let essai = 1; ; essai++) {
    const r = await fetch(url);
    if (r.ok) return r.text();
    if (essai === 4 || r.status === 404) throw new Error(`${url} : code ${r.status}`);
    await new Promise((f) => setTimeout(f, essai * 1500));
  }
}

/** Dernière édition complète : les six tableaux doivent être là. */
async function derniere() {
  const { siblings } = JSON.parse(await telecharger(`https://huggingface.co/api/datasets/${DEPOT}`));
  const noms = new Set(siblings.map((s) => s.rfilename));
  const rang = (v) => v.split(".").reduce((n, x) => n * 1000 + Number(x), 0);
  const v = [...noms].flatMap((n) => /^(\d+\.\d+\.\d+)_build\.csv$/.exec(n)?.[1] ?? [])
    .filter((v) => ["", "_aa", "_as", "_pf", "_char"].every((s) => noms.has(`${v}${s}.csv`)))
    .sort((a, b) => rang(b) - rang(a))[0];
  if (!v) throw new Error("aucune édition complète");
  return v;
}

async function tableau(nom) {
  const f = path.join(cache, nom);
  if (!existsSync(f)) {
    mkdirSync(cache, { recursive: true });
    writeFileSync(f, await telecharger(`https://huggingface.co/datasets/${DEPOT}/resolve/main/${nom}`));
  }
  const lire = (l) => {
    if (!l.includes('"')) return l.split(",");
    const out = [];
    let mot = "", cite = false;
    for (const x of l) {
      if (x === '"') cite = !cite;
      else if (x === "," && !cite) { out.push(mot); mot = ""; } else mot += x;
    }
    return [...out, mot];
  };
  const lignes = readFileSync(f, "utf8").split(/\r?\n/).filter(Boolean);
  const titres = lire(lignes[0]);
  return lignes.slice(1).map((l) => {
    const v = lire(l);
    return Object.fromEntries(titres.map((t, i) => [t, v[i] ?? ""]));
  });
}

// ---------------------------------------------------------------------------
// Noms anglais vers identifiants
// ---------------------------------------------------------------------------

const net = (s) => s.toLowerCase().replace(/[^a-z0-9]/g, "");
const noms = catalogue("noms-en.json");
const index = (t) => new Map(Object.entries(t).map(([id, n]) => [net(n), Number(id)]));
const PERSOS = index(noms.characters);
const CONES = index(noms.light_cones);
const SETS = index(noms.relic_sets);
/** Le Pionnier : un identifiant par élément, celui du personnage masculin. */
const PIONNIER = { Physical: 8001, Fire: 8003, Imaginary: 8005, Ice: 8007, Lightning: 8009 };
const MARCH = { Ice: 1001, Imaginary: 1224 };
const STAT = {
  "ATK": "AttackAddedRatio", "HP": "HPAddedRatio", "DEF": "DefenceAddedRatio", "SPD": "SpeedDelta",
  "CRIT Rate": "CriticalChanceBase", "CRIT DMG": "CriticalDamageBase", "Break Effect": "BreakDamageAddedRatioBase",
  "Effect Hit Rate": "StatusProbabilityBase", "Effect RES": "StatusResistanceBase",
  "Energy Regeneration Rate": "SPRatioBase", "Outgoing Healing Boost": "HealRatioBase",
  "Physical DMG Boost": "PhysicalAddedRatio", "Fire DMG Boost": "FireAddedRatio", "Ice DMG Boost": "IceAddedRatio",
  "Lightning DMG Boost": "ThunderAddedRatio", "Wind DMG Boost": "WindAddedRatio",
  "Quantum DMG Boost": "QuantumAddedRatio", "Imaginary DMG Boost": "ImaginaryAddedRatio",
};
/** Jet moyen d'une sous-stat 5★, dans l'unité du relevé (points de vitesse ou pour cent). */
const JET = {
  "SPD sub": 2.3, "HP sub": 3.888, "ATK sub": 3.888, "DEF sub": 4.86, "CRIT Rate sub": 2.916, "CRIT DMG sub": 5.832,
  "Effect RES sub": 3.888, "Effect Hit Rate sub": 3.888, "Break Effect sub": 5.832,
};

const inconnus = new Map();
function perso(nom, element) {
  // Plusieurs versions sous un même nom : l'élément tranche, devant le nom ou à part.
  const [, e, n] = /^(?:(\w+) )?(Trailblazer|March 7th)$/.exec(nom) ?? [];
  const id = n ? { Trailblazer: PIONNIER, "March 7th": MARCH }[n][e ?? element] : PERSOS.get(net(nom));
  if (!id && nom) inconnus.set(nom, (inconnus.get(nom) ?? 0) + 1);
  return id;
}
/** « 115 », « 115+117 », « 117+? » ; vide si illisible. Un nom d'ensemble peut contenir une virgule. */
function ensembles(texte) {
  const seul = SETS.get(net(texte));
  if (seul) return String(seul);
  const out = [];
  for (let reste = texte.split(", "); reste.length; ) {
    let n = reste.length;
    while (n > 0 && !SETS.has(net(reste.slice(0, n).join(", "))) && reste.slice(0, n).join() !== "Flex") n--;
    if (!n) return "";
    out.push(SETS.get(net(reste.slice(0, n).join(", "))) ?? "?");
    reste = reste.slice(n);
  }
  return out.map(String).sort().join("+");
}

// ---------------------------------------------------------------------------
// Totaux
// ---------------------------------------------------------------------------

const quantiles = (l, p) => {
  const t = l.filter(Number.isFinite).sort((a, b) => a - b);
  return p.map((q) => Math.round((t[Math.floor((t.length - 1) * q)] ?? 0) * 10) / 10);
};
const rond = (x, n = 3) => Number(x.toFixed(n));
const moyenne = (l) => l.reduce((s, x) => s + x, 0) / l.length;
const moyenneOu = (l) => (l.length ? moyenne(l) : NaN);

/** Régression linéaire de z sur x ; les erreurs types comptent un joueur, pas ses combats. */
function moindresCarres(l) {
  const n = l[0].x.length;
  const a = Array.from({ length: n }, (_, i) => Array.from({ length: 2 * n }, (_, j) => (j === n + i ? 1 : 0)));
  const y = new Array(n).fill(0);
  for (const e of l) for (let i = 0; i < n; i++) {
    y[i] += e.x[i] * e.z;
    for (let j = 0; j < n; j++) a[i][j] += e.x[i] * e.x[j];
  }
  // Une sous-stat absente chez tous ne doit pas bloquer l'inversion.
  for (let i = 0; i < n; i++) a[i][i] += 1e-6 * l.length;
  for (let i = 0; i < n; i++) {
    const p = a.findIndex((r, k) => k >= i && Math.abs(r[i]) === Math.max(...a.slice(i).map((q) => Math.abs(q[i]))));
    [a[i], a[p]] = [a[p], a[i]];
    const d = a[i][i];
    for (let j = 0; j < 2 * n; j++) a[i][j] /= d;
    for (let k = 0; k < n; k++) if (k !== i && a[k][i]) {
      const f = a[k][i];
      for (let j = 0; j < 2 * n; j++) a[k][j] -= f * a[i][j];
    }
  }
  const inv = a.map((r) => r.slice(n));
  const b = inv.map((r) => r.reduce((s, v, j) => s + v * y[j], 0));
  const joueurs = new Map();
  for (const e of l) {
    const r = e.z - b.reduce((s, c, i) => s + c * e.x[i], 0);
    const g = joueurs.get(e.uid) ?? new Array(n).fill(0);
    for (let i = 0; i < n; i++) g[i] += r * e.x[i];
    joueurs.set(e.uid, g);
  }
  const g = [...joueurs.values()];
  const se = inv.map((r) => Math.sqrt(g.reduce((s, u) => s + r.reduce((t, v, j) => t + v * u[j], 0) ** 2, 0)));
  return { b, se };
}
const mediane = (l) => l.sort((a, b) => a - b)[l.length >> 1];

class Compte {
  constructor() { this.m = new Map(); }
  plus(k) { this.m.set(k, (this.m.get(k) ?? 0) + 1); }
  /** Parts, de la plus à la moins fréquente, au-dessus de 1 %. */
  parts() {
    const n = [...this.m.values()].reduce((s, x) => s + x, 0);
    return [...this.m].filter((x) => x[1] >= n * 0.01).sort((a, b) => b[1] - a[1]).map(([k, x]) => [k, rond(x / n)]);
  }
}

/** Combat d'une ligne : mode, étage, moitié. Le plus dur de chaque mode seulement. */
const MODES = [
  // `mieux` : +1 si un grand résultat est meilleur (score), -1 sinon (cycles).
  { mode: "moc", suffixe: "", mieux: -1, garder: (r) => r.floor === "12" && r.is_starward === "True", noeud: (r) => Number(r.node) },
  { mode: "pf", suffixe: "_pf", mieux: 1, garder: (r) => r.floor === "4" && r.is_starward === "True", noeud: (r) => Number(r.node) },
  { mode: "as", suffixe: "_as", mieux: 1, garder: (r) => r.floor === "4" && r.is_starward === "True", noeud: (r) => Number(r.node) },
  // Échec et mat compte à part ; ses deux niveaux ne se mélangent pas.
  { mode: "aa", suffixe: "_aa", mieux: -1, garder: () => true, noeud: (r) => (r.floor === "4" && r.hard_mode === "True" ? 5 : Number(r.floor)) },
];

async function main() {
  const edition = option("--edition") ?? (await derniere());
  if (!process.argv.includes("--forcer") && existsSync(SORTIE) && JSON.parse(readFileSync(SORTIE, "utf8")).info.edition === edition) {
    console.log(`Relevé ${edition} déjà à jour.`);
    return;
  }
  const config = JSON.parse(await telecharger("https://huggingface.co/datasets/LvlUrArti/MocDataProcessed/resolve/main/config.json"))[edition];
  const [builds, ...combats] = await Promise.all([tableau(`${edition}_build.csv`), ...MODES.map((m) => tableau(`${edition}${m.suffixe}.csv`))]);

  // Équipement de chaque personnage de chaque joueur, le temps du calcul seulement.
  const equipement = new Map();
  const parPerso = new Map();
  for (const r of builds) {
    const id = perso(r.character, r.path);
    if (!id || Number(r.char_level) < 80 || Number(r.light_cone_level) < 80) continue;
    const subs = Object.keys(JET).map((k) => Number(r[k]) / JET[k]);
    const b = {
      cone: CONES.get(net(r.light_cone)), set: ensembles(r.relic), ornament: ensembles(r.ornament),
      body: STAT[r.Body], feet: STAT[r.Feet], sphere: STAT[r.Sphere], rope: STAT[r.Rope],
      spd: Number(r.SPD), cr: Number(r["CRIT Rate"]), cd: Number(r["CRIT DMG"]), be: Number(r["Break Effect"]), ehr: Number(r["Effect Hit Rate"]),
      hp: Number(r.HP), atk: Number(r.ATK), def: Number(r.DEF), err: Number(r["Energy Regeneration Rate"]),
      subs, jets: subs.reduce((s, x) => s + x, 0),
    };
    equipement.set(`${r.uid}/${id}`, b);
    if (!parPerso.has(id)) parPerso.set(id, []);
    parPerso.get(id).push(b);
  }

  // Résultats : par équipe, puis par choix d'équipement à équipe égale.
  const teams = {};
  const groupes = new Map();
  MODES.forEach(({ mode, mieux, garder, noeud }, i) => {
    const parEquipe = new Map();
    let total = 0;
    for (const r of combats[i]) {
      if (!r.ch1 || !garder(r)) continue;
      const ids = [r.ch1, r.ch2, r.ch3, r.ch4].map((n) => n && perso(n));
      if (!ids.every(Boolean)) continue;
      const cons = [r.cons1, r.cons2, r.cons3, r.cons4].map((c) => Number(c) || 0);
      const ordre = ids.map((id, k) => [id, cons[k]]).sort((a, b) => a[0] - b[0]);
      const n = noeud(r);
      const score = Number(r.round_num);
      total++;
      const cle = `${n}/${ordre.map((x) => x[0]).join()}`;
      const e = parEquipe.get(cle) ?? { all: [], e0: [] };
      e.all.push(score);
      // Sans eidolon : ceux des 5★ limités changent tout, les autres sont presque toujours là.
      if (ordre.every(([id, c]) => c === 0 || id >= 8000 || noms4.has(id))) e.e0.push(score);
      parEquipe.set(cle, e);
      const g = `${mode}/${cle}/${ordre.map(([id, c]) => (id >= 8000 || noms4.has(id) ? 0 : c)).join()}`;
      const l = groupes.get(g) ?? [];
      l.push({ uid: r.uid, ids: ordre.map((x) => x[0]), s: score * mieux });
      groupes.set(g, l);
    }
    const liste = [...parEquipe].filter(([, e]) => e.all.length >= 10).map(([k, e]) => {
      const [n, ids] = k.split("/");
      return { node: Number(n), ids: ids.split(",").map(Number), n: e.all.length, mean: rond(moyenne(e.all), 2), n0: e.e0.length, ...(e.e0.length >= 5 && { mean0: rond(moyenne(e.e0), 2), median0: mediane(e.e0) }) };
    });
    teams[mode] = { ...config[mode], runs: total, teams: liste.sort((a, b) => a.node - b.node || b.n - a.n || a.ids[0] - b.ids[0]) };
  });

  // Écart de chaque choix : résultat réduit, une fois retiré ce qu'expliquent
  // l'équipe, les eidolons et la qualité des sous-stats du personnage.
  const essais = new Map();
  for (const l of groupes.values()) {
    if (l.length < 8) continue;
    const m = moyenne(l.map((x) => x.s));
    const sd = Math.sqrt(moyenne(l.map((x) => (x.s - m) ** 2)));
    if (!sd) continue;
    for (const id of l[0].ids) {
      const portes = l.map((x) => ({ x, b: equipement.get(`${x.uid}/${id}`) })).filter((y) => y.b);
      if (portes.length < 8) continue;
      // Soin mis dans le reste de l'équipe : un joueur appliqué l'est partout.
      const reste = portes.map(({ x }) => moyenneOu(x.ids.filter((i) => i !== id).flatMap((i) => equipement.get(`${x.uid}/${i}`)?.jets ?? [])));
      const vus = reste.filter(Number.isFinite);
      const mr = vus.length ? moyenne(vus) : 0;
      const ms = portes[0].b.subs.map((_, i) => moyenne(portes.map((y) => y.b.subs[i])));
      if (!essais.has(id)) essais.set(id, []);
      portes.forEach(({ x, b }, i) => essais.get(id).push({
        z: (x.s - m) / sd, b, uid: x.uid,
        // Écarts à la moyenne du groupe : jets par sous-stat, puis reste de l'équipe.
        x: [...b.subs.map((v, k) => v - ms[k]), Number.isFinite(reste[i]) ? reste[i] - mr : 0],
      }));
    }
  }
  const modeles = new Map([...essais].filter(([, l]) => l.length >= 200).map(([id, l]) => [id, moindresCarres(l)]));
  const ecarts = (id, lire) => {
    const mod = modeles.get(id);
    if (!mod) return new Map();
    const par = new Map();
    for (const e of essais.get(id)) {
      const k = lire(e.b);
      if (!par.has(k)) par.set(k, new Map());
      // Un joueur ne compte qu'une fois par choix : ses combats se ressemblent.
      const u = par.get(k);
      u.set(e.uid, [...(u.get(e.uid) ?? []), e.z - mod.b.reduce((s, c, i) => s + c * e.x[i], 0)]);
    }
    return new Map([...par].filter(([, u]) => u.size >= 20).map(([k, u]) => {
      const v = [...u.values()].map(moyenne);
      const m = moyenne(v);
      return [k, { gain: rond(m, 2), se: rond(Math.sqrt(moyenne(v.map((x) => (x - m) ** 2)) / v.length), 2), n: v.length }];
    }));
  };

  const characters = {};
  for (const [id, l] of [...parPerso].sort((a, b) => a[0] - b[0])) {
    if (l.length < 30) continue;
    const choix = (lire) => {
      const c = new Compte();
      for (const b of l) { const k = lire(b); if (k) c.plus(k); }
      const e = ecarts(id, lire);
      // [choix, part des joueurs, écart de résultat, erreur type, joueurs]
      return c.parts().map(([k, p]) => (e.has(k) ? [k, p, e.get(k).gain, e.get(k).se, e.get(k).n] : [k, p]));
    };
    const q = (lire) => quantiles(l.map(lire), [0.1, 0.25, 0.5, 0.75, 0.9]);
    characters[id] = {
      n: l.length,
      cones: choix((b) => b.cone), sets: choix((b) => b.set), ornaments: choix((b) => b.ornament),
      mains: Object.fromEntries(["body", "feet", "sphere", "rope"].map((k) => [k, choix((b) => b[k])])),
      // Jets moyens par sous-stat, tous emplacements réunis.
      subs: Object.fromEntries(Object.keys(JET).map((k, i) => [STAT[k.replace(" sub", "")], rond(moyenne(l.map((b) => b.subs[i])), 1)])),
      // Ce que rapporte un jet de plus, à équipe égale : [effet, erreur type], en millièmes d'écart type.
      ...(modeles.has(id) && { effects: Object.fromEntries(Object.keys(JET).map((k, i) => [STAT[k.replace(" sub", "")], [modeles.get(id).b[i], modeles.get(id).se[i]].map((x) => Math.round(x * 1000))])) }),
      stats: { spd: q((b) => b.spd), cr: q((b) => b.cr), cd: q((b) => b.cd), be: q((b) => b.be), ehr: q((b) => b.ehr), hp: q((b) => b.hp), atk: q((b) => b.atk), def: q((b) => b.def), err: q((b) => b.err) },
    };
  }

  // Un nouveau nom en masse = correspondance à compléter, pas une donnée à perdre en silence.
  for (const [n, x] of inconnus) console.warn(`nom inconnu : ${n} (${x} lignes)`);
  if (Object.keys(characters).length < 60) throw new Error(`relevé refusé : ${Object.keys(characters).length} personnages`);
  const info = {
    source: DEPOT, credit: "LvlUrArti", license: "MIT", edition, collected: config.collect_date,
    players: new Set(builds.map((r) => r.uid)).size,
  };
  writeFileSync(SORTIE, `${JSON.stringify({ info, characters, teams })}\n`);
  console.log(`${edition} : ${info.players} joueurs, ${Object.keys(characters).length} personnages, ${Object.values(teams).map((t) => `${t.teams.length} équipes`).join(", ")}.`);
}

/** Personnages 4★ : leurs eidolons sont presque toujours complets. */
const noms4 = new Set(catalogue("fr.json").characters.filter((c) => c.rarity === 4).map((c) => c.id));

main().catch((e) => {
  console.error(`échec : ${e.message}`);
  process.exit(1);
});
