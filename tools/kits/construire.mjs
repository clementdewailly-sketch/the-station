// Construit le paquet des kits recommandés (src-tauri/catalogue/kits.json).
//
// Usage : node tools/kits/construire.mjs [sortie] [--fribbels dossier-du-dépôt]
//
// Sources, assemblées puis contrôlées :
// - recommandations affichées en jeu (TurnBasedGameData) → « casu » et « recommandé » ;
// - tools/kits/expert.json : repères des guides d'experts, relevés à la main sur
//   Prydwen (reliques, stats visées, priorités), avec le lien de chaque guide → « expert » ;
// - tools/kits/analyses.json : présentation de chaque personnage, écrite pour l'app
//   à partir des textes du jeu (ne jamais y recopier le texte d'un guide) : résumé, rotation,
//   synergies, eidolons conseillés et équipes ;
// - fiches de Fribbels hsr-optimizer (licence MIT) → poids des sous-stats, équipes,
//   et kit « expert » des personnages qui n'ont pas encore de guide relevé ;
// - tools/fiabilite/references.json : équipes les plus jouées en fin de jeu et leurs
//   résultats (LvlUrArti/MocData, MIT), qui passent devant celles de Fribbels ;
// - tools/fiabilite/decisions.json : corrections tranchées lors du contrôle interne ;
// - tables du jeu → lieux où s'obtient chaque ensemble de reliques ;
// - StarRailRes → liste des personnages sortis, effets des cônes.
// Un personnage absent de StarRailRes et du complément (tools/complement) n'est pas
// encore sorti : il est ignoré.

import { execFileSync } from "node:child_process";
import { createHash } from "node:crypto";
import { mkdtempSync, readdirSync, readFileSync, rmSync, writeFileSync, existsSync } from "node:fs";
import { tmpdir } from "node:os";
import path from "node:path";
import { brut, INCONNU, Lecteur } from "./lecture-ts.mjs";

const FORMAT = 1;
const RAW = "https://raw.githubusercontent.com";
const JEU = "DimbreathBot/TurnBasedGameData";
const FRIBBELS = "fribbels/hsr-optimizer";
const RES = "Mar-7th/StarRailRes";

const args = process.argv.slice(2);
const iF = args.indexOf("--fribbels");
let dossier = iF >= 0 ? args.splice(iF, 2)[1] : null;
const sortie = args[0] ?? "src-tauri/catalogue/kits.json";

async function json(url) {
  for (let essai = 1; ; essai++) {
    const r = await fetch(url);
    if (r.ok) return r.json();
    if (essai === 4 || r.status === 404) throw new Error(`${url} : code ${r.status}`);
    await new Promise((f) => setTimeout(f, essai * 1500));
  }
}
const duJeu = (f) => json(`${RAW}/${JEU}/main/ExcelOutput/${f}.json`);
/** Même chose en gardant les empreintes de texte, trop longues pour un nombre. */
async function duJeuTexte(chemin) {
  for (let essai = 1; ; essai++) {
    const r = await fetch(`${RAW}/${JEU}/main/${chemin}.json`);
    if (r.ok) return JSON.parse((await r.text()).replace(/"Hash":\s*(\d+)/g, '"Hash":"$1"'));
    if (essai === 4 || r.status === 404) throw new Error(`${chemin} : code ${r.status}`);
    await new Promise((f) => setTimeout(f, essai * 1500));
  }
}
const res = (f) => json(`${RAW}/${RES}/master/index_new/fr/${f}.json`);

// ---------------------------------------------------------------------------
// Correspondances entre Fribbels et les identifiants du jeu
// ---------------------------------------------------------------------------

const STATS = {
  "ATK%": "AttackAddedRatio", ATK: "AttackDelta",
  "HP%": "HPAddedRatio", HP: "HPDelta",
  "DEF%": "DefenceAddedRatio", DEF: "DefenceDelta",
  SPD: "SpeedDelta", "SPD%": "SpeedAddedRatio",
  "CRIT Rate": "CriticalChanceBase", "CRIT DMG": "CriticalDamageBase",
  "Break Effect": "BreakDamageAddedRatioBase",
  "Effect Hit Rate": "StatusProbabilityBase", "Effect RES": "StatusResistanceBase",
  "Energy Regeneration Rate": "SPRatioBase", "Outgoing Healing Boost": "HealRatioBase",
  "Physical DMG Boost": "PhysicalAddedRatio", "Fire DMG Boost": "FireAddedRatio",
  "Ice DMG Boost": "IceAddedRatio", "Lightning DMG Boost": "ThunderAddedRatio",
  "Wind DMG Boost": "WindAddedRatio", "Quantum DMG Boost": "QuantumAddedRatio",
  "Imaginary DMG Boost": "ImaginaryAddedRatio", Elation: "ElationDamageAddedRatioBase",
};
const stat = (s) => {
  if (!STATS[s]) throw new Error(`stat inconnue chez Fribbels : ${String(s)}`);
  return STATS[s];
};
/** Un jet de PV/ATQ/DÉF fixe vaut environ 40 % d'un jet en pourcentage. */
const PART_FIXE = 0.4;
const FIXES = { HPDelta: "HPAddedRatio", AttackDelta: "AttackAddedRatio", DefenceDelta: "DefenceAddedRatio" };
const PROPRIETES = new Set(Object.values(STATS));
const TRACES = ["basic", "skill", "ult", "talent", "memo_skill", "memo_talent", "elation"];
const EMPLACEMENTS = [["Body", "body"], ["Feet", "feet"], ["PlanarSphere", "sphere"], ["LinkRope", "rope"]];

const unique = (l) => [...new Set(l)];

// ---------------------------------------------------------------------------
// Guides d'experts
// ---------------------------------------------------------------------------

const GUIDES = JSON.parse(readFileSync(new URL("./expert.json", import.meta.url), "utf8"));

const ANALYSES = JSON.parse(readFileSync(new URL("./analyses.json", import.meta.url), "utf8"));
/** Ce que jouent vraiment les joueurs, et ce que le contrôle interne en a conclu. */
const JOUEURS = JSON.parse(readFileSync(new URL("../fiabilite/references.json", import.meta.url), "utf8"));
const { decisions: DECISIONS } = JSON.parse(readFileSync(new URL("../fiabilite/decisions.json", import.meta.url), "utf8"));

/** Le Pionnier a deux identifiants par voie : l'impair sert de repère. */
const memeQue = (id) => (id > 8000 && id % 2 === 0 ? id - 1 : id);
/** Combats relevés à partir desquels une équipe est vraiment jouée, et part minimale de ceux du personnage. */
const EQUIPE_JOUEE = { combats: 40, part: 0.08 };

/**
 * Équipes réellement jouées dans les combats les plus durs, par personnage.
 * Classées par nombre de combats, corrigé du résultat : à équipements comparables,
 * une équipe qui finit nettement mieux que les autres remonte.
 */
function equipesJouees() {
  const par = new Map();
  for (const [mode, { teams }] of Object.entries(JOUEURS.teams)) {
    const mieux = mode === "pf" || mode === "as" ? 1 : -1;
    const combats = Map.groupBy(teams, (t) => t.node);
    for (const l of combats.values()) {
      const surs = l.filter((t) => t.n0 >= 15);
      const moy = surs.reduce((s, t) => s + t.mean0, 0) / surs.length;
      const ecart = Math.sqrt(surs.reduce((s, t) => s + (t.mean0 - moy) ** 2, 0) / surs.length);
      for (const t of l) {
        const e = par.get(t.ids.join()) ?? { ids: t.ids, n: 0, z: 0, poids: 0 };
        e.n += t.n;
        if (t.n0 >= 15 && ecart) { e.z += (t.n0 * mieux * (t.mean0 - moy)) / ecart; e.poids += t.n0; }
        par.set(t.ids.join(), e);
      }
    }
  }
  const out = new Map();
  for (const e of par.values()) for (const id of e.ids) out.set(id, [...(out.get(id) ?? []), e]);
  for (const [id, l] of out) {
    const total = l.reduce((s, e) => s + e.n, 0);
    const force = (e) => e.n * Math.exp(0.5 * (e.poids ? e.z / e.poids : 0));
    out.set(id, l.filter((e) => e.n >= EQUIPE_JOUEE.combats && e.n >= total * EQUIPE_JOUEE.part).sort((a, b) => force(b) - force(a)));
  }
  return out;
}

/**
 * Applique les corrections tranchées par le contrôle interne aux kits d'un personnage.
 * `add` ajoute le choix à la place `rank` (1 = premier, sinon à la fin), `weight`
 * change l'intérêt d'une sous-stat ; `keep` ne change rien : l'écart est voulu.
 */
function corriger(id, kits) {
  for (const d of DECISIONS.filter((d) => d.id === id && d.action !== "keep")) {
    for (const k of kits.filter((k) => k.tier !== "casual" && (!d.tier || d.tier === k.tier))) {
      if (d.action === "weight") {
        k.weights[d.choice] = d.value;
        continue;
      }
      const [champ, place] = d.field.split(".");
      const valeur = champ === "sets" ? d.choice.split("+").map(Number) : champ === "mains" ? d.choice : Number(d.choice);
      const liste = place ? k[champ][place] : k[champ];
      const autres = liste.filter((x) => String(x) !== String(valeur));
      autres.splice((d.rank ?? autres.length + 1) - 1, 0, valeur);
      if (place) k[champ] = { ...k[champ], [place]: autres };
      else k[champ] = autres;
    }
  }
}

/** 5★ de la bannière permanente. */
const PERMANENTS = new Set([1003, 1004, 1101, 1104, 1107, 1209, 1211]);
const ROLES = ["DPS principal", "DPS secondaire", "Amplificateur", "Affaiblisseur", "Survie"];
/** Le Pionnier a deux identifiants par voie (8001 et 8002…) pour une seule analyse. */
const analyse = (id) => {
  if (id < 8000 || id % 2) return ANALYSES[id];
  const a = ANALYSES[id - 1];
  return a && { ...a, teams: a.teams?.map((t) => ({ ...t, ids: t.ids.map((x) => (x === id - 1 ? id : x)) })) };
};

/**
 * Poids des sous-stats : ceux de Fribbels, ajustés pour respecter l'ordre du guide.
 * Une stat citée par le guide seul reçoit 0,5 ; aucune stat ne pèse moins qu'une
 * stat classée après elle ; ce que le guide ne cite pas passe en dernier.
 */
function poidsSelonGuide(groupes, base) {
  const w = {};
  let plancher = 0;
  for (const g of [...groupes].reverse()) {
    for (const s of g) w[s] = Math.max(base[s] ?? 0.5, plancher);
    plancher = Math.max(...g.map((s) => w[s]));
  }
  const dernier = Math.min(...Object.values(w));
  for (const [s, v] of Object.entries(base)) if (!(s in w) && !FIXES[s]) w[s] = Math.min(v, dernier);
  for (const [fixe, pct] of Object.entries(FIXES)) if (w[pct]) w[fixe] = Math.round(w[pct] * PART_FIXE * 100) / 100;
  return w;
}

// ---------------------------------------------------------------------------
// Fribbels
// ---------------------------------------------------------------------------

function fichiersTs(d) {
  return readdirSync(d, { withFileTypes: true }).flatMap((e) =>
    e.isDirectory() ? fichiersTs(path.join(d, e.name)) : e.name.endsWith(".ts") && !e.name.endsWith(".test.ts") ? [path.join(d, e.name)] : [],
  );
}

/** Charge toutes les configurations exportées (« export const X = { id, … } ») d'un dossier. */
function configurations(lecteur, dossier) {
  return fichiersTs(dossier).flatMap((f) => {
    const m = lecteur.module(f);
    const nom = path.basename(f, ".ts");
    const noms = m.noms.has(nom) ? [nom] : [...m.noms.keys()].filter((n) => m.noms.get(n).noeud && /^[A-Z]/.test(n));
    return noms.map((n) => lecteur.nom(m, n)).filter((o) => o?.champs?.has("id"));
  });
}

function lireFribbels(racine) {
  const src = path.join(racine, "src");
  const parStat = new Map();
  const lecteur = new Lecteur(src, {
    // Même règle que relics2pByStats : tous les ensembles dont le bonus 2 pièces donne cette stat.
    relics2pByStats: (...stats) => stats.flatMap((s) => parStat.get(s) ?? []),
  });
  const ensembles = new Map();
  for (const genre of ["relics", "ornaments"]) {
    for (const o of configurations(lecteur, path.join(src, "lib/sets", genre))) {
      const info = brut(o.get("info"));
      ensembles.set(o.get("id"), Number(info.ingameId));
      if (genre === "relics" && info.twoPieceStatTag) {
        parStat.set(info.twoPieceStatTag, [...(parStat.get(info.twoPieceStatTag) ?? []), o.get("id")]);
      }
    }
  }
  const ensemble = (nom) => {
    const id = ensembles.get(nom);
    if (!id) throw new Error(`ensemble inconnu chez Fribbels : ${String(nom)}`);
    return id;
  };

  const persos = new Map();
  for (const o of configurations(lecteur, path.join(src, "lib/conditionals/character"))) {
    const brutId = o.get("id");
    // « 1306b1 » : version renforcée d'un personnage, qui remplace l'ancienne.
    const [, id, renforce] = /^(\d+)(b\d+)?$/.exec(brutId) ?? [];
    if (!id) throw new Error(`identifiant inattendu chez Fribbels : ${brutId}`);
    if (!renforce && persos.get(Number(id))?.renforce) continue;
    const s = o.get("scoring");
    const simulations = ["simulation", "supportSimulation", "healSimulation", "shieldSimulation"]
      .map((k) => s.get(k))
      .filter((x) => x?.champs);
    const sim = simulations[0];
    const parts = brut(s.get("parts"));
    const poids = {};
    for (const [k, v] of Object.entries(brut(s.get("stats")))) {
      if (k !== "minWeightedRolls" && v > 0) poids[stat(k)] = Math.round((FIXES[stat(k)] ? v * PART_FIXE : v) * 100) / 100;
    }
    const fiche = {
      renforce: !!renforce,
      cone: Number(o.get("defaultLightCone")),
      mains: Object.fromEntries(EMPLACEMENTS.map(([a, b]) => [b, unique((parts[a] ?? []).map(stat))])),
      poids,
      ensembles: [],
      ornements: [],
      seuils: [],
      equipes: [],
    };
    if (sim) {
      // [X, X] = 4 pièces de X ; une liste plus longue = deux paires au choix dans la liste.
      const lisibles = (l) => l.filter((x) => x !== INCONNU || console.warn(`${brutId} : élément non lisible ignoré`));
      fiche.ensembles = lisibles(brut(sim.get("relicSets") ?? [])).map((l) => unique(l.map(ensemble)));
      const vus = new Set();
      fiche.ensembles = fiche.ensembles.filter((l) => !vus.has(l.join()) && vus.add(l.join()));
      fiche.ornements = unique(lisibles(brut(sim.get("ornamentSets") ?? [])).map(ensemble));
      for (const [champ, strict] of [["softBreakpoints", false], ["hardBreakpoints", true]]) {
        for (const b of brut(sim.get(champ) ?? [])) fiche.seuils.push({ property: stat(b.stat), value: b.threshold, hard: strict });
      }
      for (const x of simulations) {
        const base = brut(x.get("teammates") ?? []).map((t) => ({ id: parseInt(t.characterId, 10), cones: [Number(t.lightCone)] }));
        const autres = brut(x.get("leaderboardTeams") ?? []).map((e) =>
          e.teammates.map((t) => ({ id: parseInt(t.characterId, 10), cones: t.lightCones.map(Number) })),
        );
        fiche.equipes.push(...[base, ...autres].filter((e) => e.length === 3));
      }
    }
    if (JSON.stringify(fiche, (_, v) => (v === INCONNU || Number.isNaN(v) ? "?!" : v)).includes("?!")) {
      throw new Error(`fiche de Fribbels non lisible : ${brutId}`);
    }
    persos.set(Number(id), fiche);
  }
  return persos;
}

// ---------------------------------------------------------------------------
// Assemblage
// ---------------------------------------------------------------------------

/** Objectifs chiffrés par niveau. Repères choisis pour l'app, pas une donnée du jeu. */
const OBJECTIFS = {
  casual: { level: 70, cone_level: 70, relic_level: 12, relic_rarity: 4, basic: 4, skills: 6, rolls: 2.5 },
  recommended: { level: 80, cone_level: 80, relic_level: 15, relic_rarity: 5, basic: 5, skills: 8, rolls: 4 },
  expert: { level: 80, cone_level: 80, relic_level: 15, relic_rarity: 5, basic: 6, skills: 10, rolls: 5.5 },
};

/** Cônes obtenus sans vœux limités : 3★, 4★ et cônes 5★ de la boutique d'Herta. */
const accessible = (c) => c.rarity < 5 || (c.id >= 24000 && c.id < 25000);

function texte(desc, params) {
  return desc.replace(/#(\d+)\[(i|f\d)\](%?)/g, (_, n, f, pct) => {
    const vals = unique(
      params.map((p) => {
        const v = p[n - 1] * (pct ? 100 : 1);
        return v.toLocaleString("fr-FR", { maximumFractionDigits: f === "i" ? 0 : Number(f[1]), useGrouping: false });
      }),
    );
    return vals.join("/") + (pct ? " %" : "");
  }).replace(/<\/?[^>]+>/g, "").replace(/\\n/g, " ");
}

/**
 * Où s'obtiennent les reliques : cavernes de corrosion (deux ensembles chacune)
 * et extractions d'ornements. Les défis d'événement et les ensembles que le
 * catalogue ne connaît pas encore sont laissés de côté.
 */
async function lieux(setsRes) {
  const [ensembles, entrees, extractions, fr, en] = await Promise.all([
    duJeuTexte("ExcelOutput/RelicSetConfig"), duJeuTexte("ExcelOutput/MappingInfo"),
    duJeuTexte("ExcelOutput/RogueTournCocoonConfig"), duJeuTexte("TextMap/TextMapFR"), duJeuTexte("TextMap/TextMapEN"),
  ]);
  const parObjet = new Map(ensembles.flatMap((s) => [[s.DisplayItemID, s.SetID], [s.DisplayItemIDRarity4, s.SetID]]));
  parObjet.delete(undefined);
  const donnes = (x) => unique((x.DisplayItemList ?? []).map((i) => parObjet.get(i.ItemID)).filter(Boolean)).sort((a, b) => a - b);
  const dit = (langue, h) => String(langue[h?.Hash] ?? "").replace(/<[^>]+>/g, "").replace(/\{[^}]*\}/g, "").trim();
  const farms = new Map();
  const ajouter = (id, planar, x, name, name_en) => {
    const sets = donnes(x);
    if (sets.length === 2 && sets.every((s) => setsRes[s])) farms.set(id, { id, planar, sets, name, name_en });
  };
  for (const x of entrees) {
    if (x.Type === "FARM_ENTRANCE" && x.FarmType === "RELIC" && x.ID < 1900) ajouter(x.ID, false, x, dit(fr, x.Name), dit(en, x.Name));
  }
  for (const x of extractions) ajouter(x.ID + 10000, true, x, "", "");
  const sets_en = Object.fromEntries(ensembles.filter((s) => setsRes[s.SetID]).map((s) => [s.SetID, dit(en, s.SetName)]).filter(([, n]) => n));
  return { farms: [...farms.values()].sort((a, b) => a.id - b.id), sets_en };
}

async function main() {
  const [reliques, reliquesLD, cones, conesLD, persosRes, conesRes, rangs, setsRes] = await Promise.all([
    duJeu("AvatarRelicRecommend"), duJeu("AvatarRelicRecommendLD"),
    duJeu("AvatarEquipRecommend"), duJeu("AvatarEquipRecommendLD"),
    res("characters"), res("light_cones"), res("light_cone_ranks"), res("relic_sets"),
  ]);
  // Nouveautés que StarRailRes n'a pas encore (tools/complement, à lancer avant).
  const { catalogue: neuf, sheets: neuves } = JSON.parse(readFileSync(new URL("../../src-tauri/catalogue/complement.json", import.meta.url), "utf8"));
  for (const [table, liste] of [[persosRes, neuf.characters], [conesRes, neuf.light_cones], [setsRes, neuf.relic_sets], [rangs, neuves.cones]]) {
    for (const x of liste) table[x.id] ??= x;
  }

  const temporaire = dossier ? null : mkdtempSync(path.join(tmpdir(), "fribbels-"));
  if (temporaire) {
    dossier = path.join(temporaire, "depot");
    const git = (...a) => execFileSync("git", a, { stdio: ["ignore", "ignore", "inherit"] });
    git("clone", "-q", "--depth", "1", "--filter=blob:none", "--sparse", `https://github.com/${FRIBBELS}`, dossier);
    git("-C", dossier, "sparse-checkout", "set", "src/lib", "src/types");
  }
  const revision = existsSync(path.join(dossier, ".git"))
    ? execFileSync("git", ["-C", dossier, "rev-parse", "HEAD"], { encoding: "utf8" }).trim()
    : "";
  const fribbels = lireFribbels(dossier);
  if (temporaire) rmSync(temporaire, { recursive: true, force: true });

  const cone = (id) => {
    const c = conesRes[id];
    return c && { id: Number(id), rarity: c.rarity, path: c.path };
  };
  const connu = (id) => !!cone(id);
  const jeuR = new Map([...reliquesLD, ...reliques].map((r) => [r.AvatarID, r]));
  const jeuC = new Map([...conesLD, ...cones].map((r) => [r.AvatarID, r.EquipmentList.filter(connu)]));

  // Popularité des cônes accessibles par voie, pour compléter les fiches qui n'en citent aucun.
  const usages = new Map();
  for (const l of jeuC.values()) for (const id of l) usages.set(id, (usages.get(id) ?? 0) + 1);
  const secours = (voie) =>
    [...usages.keys()].filter((id) => cone(id).path === voie && accessible(cone(id)))
      .sort((a, b) => usages.get(b) - usages.get(a) || a - b).slice(0, 2);

  // Équipes où chaque personnage apparaît, y compris comme coéquipier.
  const equipes = new Map();
  const ajouter = (id, equipe, propre) => {
    const liste = equipes.get(id) ?? [];
    const cle = equipe.map((m) => m.id).sort().join();
    const deja = liste.find((e) => e.cle === cle);
    if (deja) deja.poids++;
    else liste.push({ cle, equipe, propre, poids: 1 });
    equipes.set(id, liste);
  };
  for (const [id, f] of fribbels) {
    for (const e of f.equipes) {
      const complete = [{ id, cones: [f.cone] }, ...e];
      if (!complete.every((m) => persosRes[m.id])) continue;
      const nette = complete.map((m) => ({ id: m.id, cone: m.cones.find(connu) ?? 0 }));
      ajouter(id, nette, true);
      for (const m of e) ajouter(m.id, nette, false);
    }
  }

  const jouees = equipesJouees();
  const characters = [];
  const manques = [];
  const sansGuide = [];
  const sansAnalyse = [];
  for (const cle of Object.keys(persosRes).sort((a, b) => a - b)) {
    const id = Number(cle);
    const voie = persosRes[cle].path;
    const r = jeuR.get(id);
    const c = jeuC.get(id) ?? [];
    const f = fribbels.get(id);
    const kits = [];
    if (r) {
      const mains = Object.fromEntries(["body", "feet", "sphere", "rope"].map((e, i) => [e, unique(r[`PropertyList${i + 3}`])]));
      const weights = {};
      for (const p of r.SubAffixPropertyList) {
        weights[p] = FIXES[p] ? PART_FIXE : 1;
        const fixe = Object.keys(FIXES).find((k) => FIXES[k] === p);
        if (fixe) weights[fixe] = PART_FIXE;
      }
      const base = { sets: r.Set4IDList.map((s) => [s]), ornaments: r.Set2IDList, mains, weights, thresholds: [] };
      const faciles = c.filter((x) => accessible(cone(x)));
      kits.push(
        { tier: "casual", source: "game", cones: faciles.length ? faciles : secours(voie), ...base, goals: OBJECTIFS.casual },
        { tier: "recommended", source: "game", cones: c, ...base, goals: OBJECTIFS.recommended },
      );
    }
    if (f) {
      const jeu = kits[1];
      const mains = Object.fromEntries(
        Object.entries(f.mains).map(([e, l]) => [e, l.length ? l : (jeu?.mains[e] ?? [])]),
      );
      const complet = f.ensembles.length > 0;
      kits.push({
        tier: "expert",
        source: complet ? "fribbels" : "mixed",
        cones: unique([f.cone, ...c]).filter(connu),
        sets: complet ? f.ensembles : (jeu?.sets ?? []),
        ornaments: complet ? f.ornements : (jeu?.ornaments ?? []),
        mains,
        weights: f.poids,
        thresholds: f.seuils,
        goals: OBJECTIFS.expert,
      });
    }
    const g = GUIDES.characters[cle];
    if (g) {
      const element = `${persosRes[cle].element}AddedRatio`;
      const jeu = kits[1];
      const fiche = f && kits.pop();
      const reperes = Object.fromEntries(Object.entries(g.mains).map(([e, l]) => [e, l.map((s) => (s === "element" ? element : s))]));
      kits.push({
        tier: "expert",
        source: "guide",
        cones: fiche?.cones ?? c,
        sets: g.sets,
        ornaments: g.ornaments,
        // Emplacement où le guide accepte toute stat : on garde celles de Fribbels ou du jeu.
        mains: { ...(fiche ?? jeu)?.mains, ...reperes },
        weights: poidsSelonGuide(g.subs, f?.poids ?? {}),
        thresholds: (fiche?.thresholds ?? []).filter((t) => !g.targets.some((x) => x.property === t.property)),
        targets: g.targets,
        traces: g.traces,
        guide: { url: `https://www.prydwen.gg/star-rail/characters/${g.slug}`, checked: g.checked ?? GUIDES.checked, also: g.also?.map(([name, url]) => ({ name, url })) },
        goals: OBJECTIFS.expert,
      });
    } else sansGuide.push(id);
    if (kits.length < 3) manques.push(`${id} (${kits.map((k) => k.tier).join(", ") || "aucun kit"})`);
    corriger(id, kits);
    // D'abord ce que jouent les joueurs, puis Fribbels : la seule source d'un personnage récent.
    const vraies = (jouees.get(memeQue(id)) ?? []).slice(0, 3).map(({ ids }) =>
      ids.map((x) => (x === memeQue(id) ? id : x)).map((x) => ({ id: x, cone: fribbels.get(memeQue(x))?.cone ?? 0 })));
    const vues = new Set();
    const teams = [...vraies, ...(equipes.get(id) ?? []).sort((a, b) => b.propre - a.propre || b.poids - a.poids).map((e) => e.equipe)]
      .filter((t) => {
        const cle = t.map((m) => memeQue(m.id)).sort().join();
        return !vues.has(cle) && vues.add(cle);
      }).slice(0, 6);
    const review = analyse(id);
    if (!review) sansAnalyse.push(id);
    characters.push({ id, enhanced: !!f?.renforce, kits, teams, review });
  }

  const cone_effects = Object.keys(rangs).sort((a, b) => a - b)
    .map((id) => ({ id: Number(id), name: rangs[id].skill ?? "", desc: texte(rangs[id].desc ?? "", rangs[id].params) }));

  const { farms, sets_en } = await lieux(setsRes);

  // Contrôles : tout identifiant cité doit exister dans le catalogue.
  const erreurs = [];
  if (farms.filter((f) => !f.planar).length < 15 || farms.filter((f) => f.planar).length < 14) erreurs.push(`seulement ${farms.length} lieux de farm`);
  for (const f of farms) if (!f.planar && !f.name) erreurs.push(`lieu ${f.id} sans nom`);
  for (const [id, a] of Object.entries(ANALYSES)) {
    if (!persosRes[id]) erreurs.push(`analyse ${id} : personnage inconnu`);
    if (!ROLES.includes(a.role)) erreurs.push(`analyse ${id} : rôle inconnu (${a.role})`);
    for (const k of ["tags", "summary", "pros", "cons", "play", "team"]) if (!a[k]?.length) erreurs.push(`analyse ${id} : ${k} manquant`);
    for (const k of ["rotation", "synergies", "eidolons", "teams"]) if (!a[k]?.length) erreurs.push(`analyse ${id} : ${k} manquant`);
    for (const x of [...a.synergies.flatMap((s) => s.ids), ...a.teams.flatMap((t) => t.ids)]) if (!persosRes[x]) erreurs.push(`analyse ${id} : personnage ${x} inconnu`);
    for (const t of a.teams) {
      if (new Set(t.ids).size !== 4) erreurs.push(`analyse ${id} : équipe incomplète`);
      const limites = t.ids.filter((x) => x !== Number(id) && persosRes[x].rarity === 5 && x < 8000 && !PERMANENTS.has(x));
      if (t.kind === "accessible" && limites.length) erreurs.push(`analyse ${id} : ${limites.join(", ")} n'est pas accessible`);
    }
  }
  for (const p of characters) for (const k of p.kits) {
    const ou = `${p.id}/${k.tier}`;
    if (!k.cones.length) erreurs.push(`${ou} : aucun cône`);
    if (!k.sets.length || !k.ornaments.length) erreurs.push(`${ou} : aucun ensemble`);
    if (!Object.keys(k.weights).length) erreurs.push(`${ou} : aucune sous-stat`);
    for (const [e, l] of Object.entries(k.mains)) if (!l.length) erreurs.push(`${ou} : aucune stat principale (${e})`);
    for (const [e, l] of Object.entries(k.mains)) for (const s of l) if (!PROPRIETES.has(s)) erreurs.push(`${ou} : stat ${s} inconnue (${e})`);
    for (const t of k.targets ?? []) {
      if (!PROPRIETES.has(t.property) || !(t.min > 0 || t.max > 0) || t.min > t.max) erreurs.push(`${ou} : stat visée invalide (${t.property})`);
    }
    for (const t of (k.traces ?? []).flat()) if (!TRACES.includes(t)) erreurs.push(`${ou} : trace ${t} inconnue`);
    for (const s of [...k.sets.flat(), ...k.ornaments]) if (!setsRes[s]) erreurs.push(`${ou} : ensemble ${s} inconnu`);
    for (const x of k.cones) if (cone(x).path !== voie(p.id)) erreurs.push(`${ou} : cône ${x} d'une autre voie`);
  }
  function voie(id) { return persosRes[id].path; }
  const complets = characters.filter((p) => p.kits.length === 3).length;
  if (complets < characters.length * 0.9) erreurs.push(`seulement ${complets} fiches complètes sur ${characters.length}`);
  if (erreurs.length) throw new Error(`paquet refusé :\n- ${erreurs.join("\n- ")}`);

  const contenu = { characters, cone_effects, farms, sets_en };
  const fingerprint = createHash("sha256").update(JSON.stringify(contenu)).digest("hex").slice(0, 16);
  if (existsSync(sortie)) {
    try {
      if (JSON.parse(readFileSync(sortie, "utf8")).info.fingerprint === fingerprint) {
        console.log("Kits déjà à jour.");
        return;
      }
    } catch { /* fichier abîmé : on le remplace */ }
  }
  const info = {
    format: FORMAT, lang: "fr", fingerprint, built_at: Math.floor(Date.now() / 1000),
    sources: [JEU, revision ? `${FRIBBELS}@${revision.slice(0, 7)}` : FRIBBELS, RES, `prydwen.gg (${GUIDES.checked})`, `${JOUEURS.info.source} (${JOUEURS.info.edition})`],
  };
  writeFileSync(sortie, JSON.stringify({ info, ...contenu }));
  console.log(`Kits écrits : ${characters.length} personnages, ${complets} fiches complètes, ${characters.filter((p) => p.teams.length).length} avec équipes.`);
  if (sansGuide.length) console.log(`Sans guide d'expert relevé (Fribbels seul) : ${sansGuide.join(", ")}`);
  if (sansAnalyse.length) console.log(`Sans analyse (à écrire dans analyses.json) : ${sansAnalyse.join(", ")}`);
  if (manques.length) console.log(`Fiches partielles : ${manques.join(" ; ")}`);
}

main().catch((e) => {
  console.error(`échec : ${e.message}`);
  process.exit(1);
});
