// Construit le paquet des combats de fin de jeu (src-tauri/catalogue/rotations.json)
// et, à côté, le comportement des ennemis (comportements.json, voir scripts.mjs).
//
// Usage : node tools/combat/construire.mjs [sortie] [--local dossier] [--aussi 2027,3022]
//
// Source : tables du jeu publiées par DimbreathBot/TurnBasedGameData, déjà utilisées
// pour les kits. On en tire les boss et les effets de chaque mode, leurs dates, les
// stats des ennemis, et ce que coûte ou rapporte chaque compétence des personnages
// (énergie, points de compétence, robustesse).
//
// Une rotation à venir n'est gardée que si elle commence dans les 14 jours, pour que
// l'app reste juste le jour du changement même sans réseau ; l'app ne la montre pas
// avant sa date. Les personnages absents de StarRailRes ne sont pas sortis : ignorés.
//
// --local : dossier contenant ExcelOutput/ et TextMap/ déjà téléchargés.

import { createHash } from "node:crypto";
import { existsSync, readFileSync, writeFileSync } from "node:fs";
import path from "node:path";

import { repartitions } from "./coups.mjs";
import { comportements } from "./scripts.mjs";

const FORMAT = 1;
const RAW = "https://raw.githubusercontent.com";
const JEU = "DimbreathBot/TurnBasedGameData";
const RES = "Mar-7th/StarRailRes";
const ELEMENTS = ["Physical", "Fire", "Ice", "Thunder", "Wind", "Quantum", "Imaginary"];
const JOUR = 86_400_000;

const args = process.argv.slice(2);
const iL = args.indexOf("--local");
const local = iL >= 0 ? args.splice(iL, 2)[1] : null;
const iA = args.indexOf("--aussi");
const aussiListe = iA >= 0 ? args.splice(iA, 2)[1] : "";
const sortie = args[0] ?? "src-tauri/catalogue/rotations.json";
const sortieScripts = path.join(path.dirname(sortie), "comportements.json");

async function texte(url) {
  for (let essai = 1; ; essai++) {
    const r = await fetch(url);
    if (r.ok) return r.text();
    if (essai === 4 || r.status === 404) throw new Error(`${url} : code ${r.status}`);
    await new Promise((f) => setTimeout(f, essai * 1500));
  }
}

/** Les empreintes de texte dépassent la précision des nombres : lues comme du texte. */
const lire = (s) => JSON.parse(s.replace(/"Hash":\s*(\d+)/g, '"Hash":"$1"'));

async function table(chemin) {
  const f = local && path.join(local, chemin);
  return lire(f && existsSync(f) ? readFileSync(f, "utf8") : await texte(`${RAW}/${JEU}/main/${chemin}`));
}
const excel = (f) => table(`ExcelOutput/${f}.json`);
const v = (x) => (x && typeof x === "object" ? (x.Value ?? 0) : (x ?? 0));
const par = (liste, cle) => new Map(liste.map((x) => [typeof cle === "function" ? cle(x) : x[cle], x]));
const arrondi = (x, n = 4) => Number(x.toPrecision(n + 3));
const exiger = (x, quoi) => {
  if (x === undefined || x === null) throw new Error(`introuvable : ${quoi}`);
  return x;
};

const noms = [
  "StageConfig", "MonsterConfig", "MonsterUniqueConfig", "MonsterTemplateConfig", "MonsterTemplateUniqueConfig",
  "EliteGroup", "InfiniteEliteGroup", "HardLevelGroup", "MonsterSkillConfig", "MonsterSkillUniqueConfig", "MazeBuff",
  "StageInfiniteGroup", "StageInfiniteWaveConfig", "StageInfiniteMonsterGroup",
  "ScheduleDataChallengeMaze", "ScheduleDataChallengeStory", "ScheduleDataChallengeBoss",
  "ChallengeGroupConfig", "ChallengeStoryGroupConfig", "ChallengeBossGroupConfig",
  "ChallengeMazeConfig", "ChallengeStoryMazeConfig", "ChallengeBossMazeConfig",
  "ChallengeMazeTierce", "ChallengeStoryMazeTierce", "ChallengeBossMazeTierce",
  "ChallengeStoryGroupExtra", "ChallengeBossGroupExtra",
  "ChallengePeakGroupConfig", "ChallengePeakConfig", "ChallengePeakBossConfig", "BattleTargetConfig",
  "AvatarConfig", "AvatarConfigLD", "AvatarConfigEnhanced", "AvatarServantConfig",
  "AvatarSkillConfig", "AvatarSkillConfigLD", "AvatarServantSkillConfig", "ElationSkill", "StatusConfig", "MonsterStatusConfig", "BattleEventConfig", "BattleEventData", "BattleEventSkillConfig",
];
const T = Object.fromEntries(await Promise.all(noms.map(async (n) => [n, await excel(n)])));
const [FR, EN] = await Promise.all([table("TextMap/TextMapFR.json"), table("TextMap/TextMapEN.json")]);
const persos = JSON.parse(
  local && existsSync(path.join(local, "characters.json"))
    ? readFileSync(path.join(local, "characters.json"), "utf8")
    : await texte(`${RAW}/${RES}/master/index_new/fr/characters.json`),
);
// Pour mémoire seulement : une panne de l'API ne doit pas empêcher la mise à jour.
const revision = local
  ? "local"
  : await texte(`https://api.github.com/repos/${JEU}/commits/main`).then((t) => JSON.parse(t).sha).catch(() => "main");

const etages = par(T.StageConfig, "StageID");
const monstres = par([...T.MonsterConfig, ...T.MonsterUniqueConfig], "MonsterID");
const modeles = par([...T.MonsterTemplateConfig, ...T.MonsterTemplateUniqueConfig], "MonsterTemplateID");
const elites = par([...T.InfiniteEliteGroup, ...T.EliteGroup], "EliteGroup");
const niveaux = par(T.HardLevelGroup, (h) => `${h.HardLevelGroup}/${h.Level}`);
const attaques = par([...T.MonsterSkillConfig, ...T.MonsterSkillUniqueConfig], "SkillID");
const buffs = par(T.MazeBuff, (b) => `${b.ID}/${b.Lv}`);
const groupes = par(T.StageInfiniteGroup, "WaveGroupID");
const vagues = par(T.StageInfiniteWaveConfig, "InfiniteWaveID");
const lots = par(T.StageInfiniteMonsterGroup, "InfiniteMonsterGroupID");
const cibles = par(T.BattleTargetConfig, "ID");

/** Texte du jeu, sans balises, avec ses valeurs. */
function dire(h, params = [], langue = FR) {
  const brut = (h && langue[String(h.Hash)]) || "";
  return brut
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

// ---------------------------------------------------------------------------
// Ennemis
// ---------------------------------------------------------------------------

const fiches = {};

function fiche(id) {
  if (fiches[id]) return;
  const m = exiger(monstres.get(id), `ennemi ${id}`);
  const t = exiger(modeles.get(m.MonsterTemplateID), `modèle ${m.MonsterTemplateID}`);
  const res = ELEMENTS.map(() => 0);
  for (const r of m.DamageTypeResistance) res[ELEMENTS.indexOf(r.DamageType)] = arrondi(v(r.Value));
  const skills = m.SkillList.map((s) => attaques.get(s)).filter(Boolean);
  const boss = ["LittleBoss", "BigBoss"].includes(t.Rank);
  const elite = boss || t.Rank === "Elite";
  const coups = [];
  const textes = [];
  for (const s of skills) {
    const p = (s.ParamList ?? []).map(v);
    const en = dire(s.SkillDesc, p, EN);
    // Le premier paramètre d'une attaque est sa part d'ATQ.
    if (s.DamageType && /DMG/.test(en) && p[0] > 0 && p[0] < 40) {
      const portee = /all (ally )?targets|all allies|all enem|to all/i.test(en) ? 2 : /adjacent/i.test(en) ? 1 : 0;
      coups.push([arrondi(p[0]), portee, v(s.SPHitBase)]);
    }
    const nom = dire(s.SkillName);
    if (elite && nom && s.SkillDesc) {
      const desc = dire(s.SkillDesc, p);
      if (desc && !textes.some((x) => x.name === nom)) textes.push({ name: nom, desc });
    }
  }
  fiches[id] = {
    name: dire(m.MonsterName) || String(id),
    // Fichier de ses images dans les textures du jeu.
    icon: /\/(Monster_(?!Unknown)\w+)\.png$/.exec(t.ImagePath ?? "")?.[1] ?? "",
    rank: boss ? 2 : elite ? 1 : 0,
    weak: m.StanceWeakList.map((e) => ELEMENTS.indexOf(e)).filter((e) => e >= 0),
    res,
    phases: Math.max(1, ...skills.flatMap((s) => s.PhaseList ?? [])),
    attacks: coups.slice(0, 6),
    ...(textes.length ? { abilities: textes.slice(0, 8) } : {}),
  };
}

/** Ennemi d'un étage : [fiche, PV, ATQ, VIT, robustesse, résistance aux effets]. */
function ennemi(id, etage, groupe, plus = [0, 0]) {
  fiche(id);
  const m = monstres.get(id);
  const t = modeles.get(m.MonsterTemplateID);
  const h = exiger(niveaux.get(`${etage.HardLevelGroup}/${etage.Level}`), `niveau ${etage.Level}`);
  const e = exiger(elites.get(groupe || etage.EliteGroup || m.EliteGroup), `groupe ${groupe}`);
  const x = (k) => v(h[k] ?? 1) * v(e[k] ?? 1);
  return [
    id,
    Math.round(v(t.HPBase) * v(m.HPModifyRatio) * x("HPRatio") * (1 + plus[1])),
    Math.round(v(t.AttackBase) * v(m.AttackModifyRatio) * x("AttackRatio") * (1 + plus[0])),
    arrondi(v(t.SpeedBase) * v(m.SpeedModifyRatio) * x("SpeedRatio")),
    arrondi(v(t.StanceBase) * v(m.StanceModifyRatio) * x("StanceRatio")),
    arrondi(v(t.StatusResistanceBase) + v(h.StatusResistance)),
  ];
}

/** Ennemis que ceux d'un combat peuvent invoquer, avec les stats de cet étage. */
function invoques(foes, etage, groupe) {
  const vus = new Set(foes.map((f) => f[0]));
  const file = [...vus];
  const out = [];
  while (file.length) {
    const m = monstres.get(file.shift());
    // Certains renforts ne sont nommés que dans les réglages de l'ennemi.
    const reglages = (m?.CustomValues ?? []).map((o) => Object.values(o).find((x) => typeof x === "number" && x >= 1e6));
    for (const i of [...(m?.SummonIDList ?? []), ...reglages]) {
      if (vus.has(i) || !monstres.has(i)) continue;
      vus.add(i);
      file.push(i);
      out.push(ennemi(i, etage, groupe));
    }
  }
  return out;
}

/** DÉF de base de tout ennemi : 1000 au niveau 80, 1200 à partir du niveau 100. */
const DEF_BASE = 210;

/**
 * Combat d'un étage. `part` : en Fiction pure, part des PV de l'élite que retire chaque
 * petit ennemi vaincu.
 */
function deroule(id, part = 0) {
  const s = exiger(etages.get(id), `étage ${id}`);
  const reglages = new Map(s.StageConfigData.map((x) => Object.values(x)));
  const infini = Number(reglages.get("_StageInfiniteGroup") ?? 0);
  let waves;
  if (infini) {
    waves = groupes.get(infini).WaveIDList.map((w) => {
      const g = exiger(vagues.get(w), `vague ${w}`);
      // « FantasticStory_Wave_Ability » : bonus d'ATQ et de PV de tous les ennemis de la vague.
      // L'Arbitrage n'en a pas.
      const plus = g.Ability ? g.ParamList.map(v) : [0, 0];
      if (g.Ability && (!/^FantasticStory_Wave_Ability_/.test(g.Ability) || plus.length !== 2)) throw new Error(`vague ${w} : aptitude ${g.Ability} inconnue`);
      return {
        chip: part,
        ...(plus.some(Boolean) ? { boost: plus.map((x) => arrondi(1 + x)) } : {}),
        foes: g.MonsterGroupIDList.flatMap((l) => {
          const lot = exiger(lots.get(l), `lot ${l}`);
          return lot.MonsterList.map((m) => ennemi(m, s, lot.EliteGroup, plus));
        }),
      };
    });
  } else {
    waves = s.MonsterList.map((w) => ({
      chip: 0,
      foes: Object.values(w).filter(Boolean).map((m) => ennemi(m, s, s.EliteGroup)),
    }));
  }
  const minions = invoques(waves.flatMap((w) => w.foes), s, s.EliteGroup);
  const niveau = exiger(niveaux.get(`${s.HardLevelGroup}/${s.Level}`), `niveau ${s.Level}`);
  return {
    level: s.Level, def: Math.round(DEF_BASE * v(niveau.DefenceRatio)), ...(v(niveau.StatusProbability) ? { proba: arrondi(v(niveau.StatusProbability)) } : {}), waves: waves.filter((w) => w.foes.length), ...(minions.length ? { minions } : {}),
    power: arrondi(v(niveau.AttackRatio ?? 1)),
    pace: arrondi(v(niveau.SpeedRatio ?? 1)),
  };
}

// ---------------------------------------------------------------------------
// Effets
// ---------------------------------------------------------------------------

const effets = {};
function effet(id) {
  const b = buffs.get(`${id}/1`);
  if (!b) return null;
  const p = b.ParamList.map(v);
  const desc = dire(b.BuffDesc, p);
  if (!desc) return null;
  effets[id] = { name: dire(b.BuffName), desc, params: p.map((x) => arrondi(x)) };
  return id;
}
const liste = (ids) => (ids ?? []).map(effet).filter(Boolean);

// ---------------------------------------------------------------------------
// Rotations
// ---------------------------------------------------------------------------

const bits = (l) => (l ?? []).map((e) => ELEMENTS.indexOf(e)).filter((e) => e >= 0);
const maintenant = Date.now();
const heure = (s) => Date.parse(`${s.replace(" ", "T")}Z`);
// --aussi 2027,3022 : garde aussi ces rotations passées, pour les comparer aux relevés de joueurs.
const aussi = new Set(iA >= 0 ? aussiListe.split(",").map(Number) : []);
const garder = (d) => heure(d.EndTime) + JOUR > maintenant && heure(d.BeginTime) < maintenant + 14 * JOUR;
const rotations = [];

/** Troisième équipe : les clés de cette table sont masquées par la source. */
const TIERCE = { id: "PHFMCACHFIJ", parent: "DLCKKJFMJOB", events: "HFIAAGAKFMD", types: "LOJCIDLKPKG" };
function troisieme(liste, id) {
  const t = liste.find((x) => x[TIERCE.id] === id);
  if (!t) return null;
  return { event: exiger(t[TIERCE.events]?.[0], "étage de la 3e équipe"), types: t[TIERCE.types] };
}

function mode(cle, horaires, groupesMode, labyrinthes, tierces, { limite, objectif, communs, choix, part = () => 0 }) {
  for (const d of horaires) {
    const g = groupesMode.find((x) => x.ScheduleDataID === d.ID);
    if (!g || !(garder(d) || aussi.has(g.GroupID))) continue;
    const etage = labyrinthes
      .filter((m) => m.GroupID === g.GroupID)
      .sort((a, b) => b.Floor - a.Floor)[0];
    if (!etage) continue;
    const combats = [
      { event: etage.EventIDList1[0], types: etage.DamageType1 },
      { event: etage.EventIDList2[0], types: etage.DamageType2 },
      troisieme(tierces, g.TierceID),
    ].filter(Boolean);
    rotations.push({
      mode: cle,
      id: g.GroupID,
      name: dire(g.GroupName),
      begin: d.BeginTime,
      end: d.EndTime,
      nodes: combats.map((c, i) => ({
        name: `Équipe ${i + 1}`,
        advised: bits(c.types),
        limit: limite,
        goal: objectif,
        effects: liste(communs(g, etage)),
        choices: liste(choix(g, i)),
        ...deroule(c.event, part(g)),
      })),
    });
  }
}

const valeur = (cycles) => 150 + 100 * (cycles - 1);

mode("moc", T.ScheduleDataChallengeMaze, T.ChallengeGroupConfig, T.ChallengeMazeConfig, T.ChallengeMazeTierce, {
  // 3 étoiles : 10 cycles pour deux équipes, 15 pour trois.
  limite: valeur(15), objectif: valeur(5),
  communs: (g, e) => [e.MazeBuffID], choix: () => [],
});
mode("pf", T.ScheduleDataChallengeStory, T.ChallengeStoryGroupConfig, T.ChallengeStoryMazeConfig, T.ChallengeStoryMazeTierce, {
  // Quatre cycles ; le repère vaut 30 000 points sur 40 000, la moitié des trois étoiles à deux équipes.
  limite: valeur(4), objectif: valeur(4) / 0.75,
  communs: (g) => T.ChallengeStoryGroupExtra.find((x) => x.GroupID === g.GroupID)?.SubMazeBuffList,
  choix: (g) => T.ChallengeStoryGroupExtra.find((x) => x.GroupID === g.GroupID)?.BuffList,
  // Règles communes de la Ferveur, juste avant les effets affichés : jauge, puis part
  // d'une Résonance, part de l'élite, gains par ennemi vaincu, VIT du compte à rebours.
  part: (g) => {
    const id = T.ChallengeStoryGroupExtra.find((x) => x.GroupID === g.GroupID).SubMazeBuffList[0] - 1;
    const p = exiger(buffs.get(`${id}/1`), `règles ${id}`).ParamList.map(v);
    if (p.join() !== "100,0.3,0.03,0.05,0.05,100") throw new Error(`règles de la Ferveur ${id} changées : ${p}`);
    return p[2];
  },
});
mode("as", T.ScheduleDataChallengeBoss, T.ChallengeBossGroupConfig, T.ChallengeBossMazeConfig, T.ChallengeBossMazeTierce, {
  // 2000 valeurs d'action par nœud (Strong_Challenge_Battle_MaxDelaySliceScore).
  limite: 2000, objectif: valeur(5),
  communs: (g, e) => [e.MazeBuffID],
  choix: (g, i) => T.ChallengeBossGroupExtra.find((x) => x.GroupID === g.GroupID)?.[`BuffList${i + 1}`],
});

// Arbitrage d'anomalie : la source ne donne pas de dates, seulement la dernière édition.
{
  const g = T.ChallengePeakGroupConfig.at(-1);
  // Particularité du mode : le premier cycle dure 300 au lieu de 150.
  const first = 300;
  // Le compte à rebours part de 7 (3 en Désespérance) et baisse à 300, 400, 500… : défaite à 900 ou 500.
  // « En n cycles » laisse donc 300 + 100 n (BattleEventAbility_ChallengePeakBattle_CountDown).
  const cycles = (n) => first + 100 * n;
  const niveau = (id) => exiger(T.ChallengePeakConfig.find((x) => x.ID === id), `arbitrage ${id}`);
  const tours = (ids) => {
    const l = ids.map((i) => cibles.get(i)).filter((c) => /TurnLimit/.test(c?.AbilityName ?? "")).map((c) => c.TargetParam);
    return l.length ? Math.min(...l) : 4;
  };
  const noeuds = g.PreLevelIDList.map(niveau).map((n) => ({
    name: dire(n.Title), advised: bits(n.DamageType), limit: cycles(6), goal: cycles(tours(n.NormalTargetList)),
    first, effects: liste(n.TagList), choices: [], ...deroule(n.EventIDList[0]),
  }));
  const roi = niveau(g.BossLevelID);
  const dur = T.ChallengePeakBossConfig.find((x) => x.ID === g.BossLevelID);
  noeuds.push({
    name: dire(roi.Title), advised: bits(roi.DamageType), limit: cycles(6), goal: cycles(tours(roi.NormalTargetList)),
    first, effects: liste(roi.TagList), choices: liste(dur?.BuffList), ...deroule(roi.EventIDList[0]),
  });
  if (dur) {
    noeuds.push({
      name: dire(dur.HardTitle), advised: bits(roi.DamageType), limit: cycles(2), goal: cycles(cibles.get(dur.HardTarget)?.TargetParam ?? 2),
      first, effects: liste(dur.HardTagList), choices: liste(dur.BuffList), ...deroule(dur.HardEventIDList[0]),
    });
  }
  rotations.push({ mode: "aa", id: g.ID, name: dire(g.Title), begin: null, end: null, nodes: noeuds });
}

// ---------------------------------------------------------------------------
// Compétences des personnages sortis
// ---------------------------------------------------------------------------

const complement = new URL("../../src-tauri/catalogue/complement.json", import.meta.url);
const nouveaux = existsSync(complement) ? JSON.parse(readFileSync(complement, "utf8")).catalogue.characters.map((c) => c.id) : [];
const sortis = new Set([...Object.keys(persos).map(Number), ...nouveaux]);
const skills = {};
for (const s of [...T.AvatarSkillConfig, ...T.AvatarSkillConfigLD, ...T.AvatarServantSkillConfig]) {
  if (s.Level !== 1) continue;
  let perso = Math.floor(s.SkillID / 100);
  if (perso > 10_000) perso -= 10_000;
  if (!sortis.has(perso)) continue;
  const cout = v(s.BPNeed);
  const gain = v(s.BPAdd);
  const tough = (s.ShowStanceList ?? []).map(v);
  const l = [v(s.SPBase), cout > 0 ? -cout : gain, tough[0] ?? 0, tough[1] ?? 0, tough[2] ?? 0].map((x) => arrondi(x));
  if (l.some(Boolean)) skills[s.SkillID] = l;
}
// Part de chaque coup des attaques en plusieurs coups (voir coups.mjs).
const cles = new Map([...T.AvatarSkillConfig, ...T.AvatarSkillConfigLD, ...T.AvatarServantSkillConfig].map((s) => [s.SkillID, s.SkillTriggerKey]));
const porteurs = [...T.AvatarConfig, ...T.AvatarConfigLD, ...T.AvatarConfigEnhanced].filter((a) => sortis.has(a.AvatarID));
const facultatif = (f) => table(f).catch((e) => (/code 404/.test(e.message) ? null : Promise.reject(e)));
const { hits, flous } = await repartitions(
  [
    ...porteurs.map((a) => ({ chemin: a.JsonPath, liste: a.SkillList })),
    ...T.AvatarServantConfig.filter((a) => sortis.has(a.ServantID - 10_000)).map((a) => ({ chemin: a.Config, liste: a.SkillIDList })),
  ].map(({ chemin, liste }) => ({ chemin, competences: liste.map((id) => ({ id, cle: cles.get(id) })) })),
  facultatif,
);
if (flous.length) console.log(`Coups non répartis (joués en un seul coup) :\n  ${flous.join("\n  ")}`);
const elation = {};
for (const e of T.ElationSkill) {
  const perso = Math.floor((e.ElationSkillID ?? e.SkillID ?? 0) / 100);
  if (sortis.has(perso)) elation[perso] = e.PriorityValue ?? 0;
}

// ---------------------------------------------------------------------------
// Comportement des ennemis
// ---------------------------------------------------------------------------

const presents = [...new Set(rotations.flatMap((r) => r.nodes.flatMap((n) => [...n.waves.flatMap((w) => w.foes), ...(n.minions ?? [])].map((f) => f[0]))))];
const scripts = await comportements(presents, {
  monstres, modeles, attaques, evenements: par(T.BattleEventConfig, "BattleEventID"), apparences: par(T.BattleEventData, "BattleEventID"), gestes: T.BattleEventSkillConfig,
  lire: (f) => table(`Config/${f}`).catch((e) => (/code 404/.test(e.message) ? null : Promise.reject(e))),
  dire, arrondi,
});
// Noms affichés par le jeu pour les états, et s'ils sont néfastes
// (1 : un soigneur peut les retirer, 2 : non) ; 3 : bonus qu'une attaque peut dissiper.
scripts.titles = {};
for (const x of [...T.MonsterStatusConfig.filter((s) => s.StatusType !== "Other"), ...T.StatusConfig]) {
  const nom = scripts.modifiers[x.ModifierName] && dire(x.StatusName);
  if (nom) scripts.titles[x.ModifierName] = [nom, x.StatusType === "Debuff" ? (x.CanDispel ? 1 : 2) : x.StatusType === "Buff" && x.CanDispel ? 3 : 0];
}
const compris = presents.filter((i) => scripts.monsters[i]);
if (compris.length < presents.length * 0.8) throw new Error(`comportements : ${compris.length} ennemis sur ${presents.length}`);

// ---------------------------------------------------------------------------
// Contrôles et écriture
// ---------------------------------------------------------------------------

for (const m of ["moc", "pf", "as", "aa"]) {
  const r = rotations.filter((x) => x.mode === m);
  const active = r.some((x) => !x.begin || (heure(x.begin) <= maintenant + JOUR && heure(x.end) >= maintenant - JOUR));
  if (!active) throw new Error(`aucune rotation en cours pour ${m}`);
  for (const n of r.flatMap((x) => x.nodes)) {
    if (!n.waves.length || n.waves.some((w) => w.foes.some((f) => !(f[1] > 0 && f[3] > 0)))) {
      throw new Error(`${m} : ennemis incomplets`);
    }
  }
}
if (Object.keys(hits).length < 100) throw new Error("répartition des coups trop courte");
if (Object.keys(skills).length < 400) throw new Error("table des compétences trop courte");

const contenu = { rotations, monsters: fiches, effects: effets, skills, hits, elation };
// La description des effets part avec les rotations : si l'une change, l'app
// doit reprendre les deux.
const effetsEcrits = readFileSync(new URL("../../src-tauri/catalogue/combat.txt", import.meta.url));
const empreinte = createHash("sha256").update(JSON.stringify(contenu)).update(JSON.stringify(scripts)).update(effetsEcrits).digest("hex").slice(0, 16);
const ancien = existsSync(sortie) ? JSON.parse(readFileSync(sortie, "utf8")).info : null;
if (ancien?.fingerprint === empreinte && existsSync(sortieScripts) && ancien.revision !== "local") {
  console.log("Rien de nouveau.");
  process.exit(0);
}
const paquet = {
  info: {
    format: FORMAT, source: JEU, revision, built_at: Math.floor(maintenant / 1000),
    fingerprint: empreinte,
  },
  ...contenu,
};
scripts.info.fingerprint = empreinte;
writeFileSync(sortie, JSON.stringify(paquet) + "\n");
writeFileSync(sortieScripts, JSON.stringify(scripts) + "\n");
console.log(
  `${rotations.map((r) => `${r.mode} ${r.id} (${r.nodes.length} combats)`).join(", ")} ; ` +
    `${Object.keys(fiches).length} ennemis, ${Object.keys(skills).length} compétences, ${Object.keys(scripts.monsters).length} comportements`,
);
