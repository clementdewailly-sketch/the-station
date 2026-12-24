// Construit le paquet des deux modes à construction de partie
// (src-tauri/catalogue/modes.json) : Univers parallèle (Divergent Universe) et
// Guerres des monnaies (Currency Wars).
//
// Usage : node tools/modes/construire.mjs [sortie] [--local dossier]
//
// Source : tables du jeu publiées par DimbreathBot/TurnBasedGameData. Seule la
// saison en cours de chaque mode est gardée. Les noms anglais accompagnent les
// noms français : on retrouve ainsi un élément quelle que soit la langue du jeu.
//
// Une partie des tables a des noms de champs masqués, qui changent à chaque
// version. On les reconnaît à leur contenu (voir `champ`) ; si l'un manque, la
// construction s'arrête et l'app garde son paquet précédent.
//
// --local : dossier contenant ExcelOutput/ et TextMap/ déjà téléchargés.

import { createHash } from "node:crypto";
import { existsSync, readFileSync, writeFileSync } from "node:fs";
import path from "node:path";

const FORMAT = 1;
const RAW = "https://raw.githubusercontent.com";
const JEU = "DimbreathBot/TurnBasedGameData";
const RES = "Mar-7th/StarRailRes";
const SEMAINE = 7 * 86_400_000;

/**
 * Lundi (heure du serveur) d'un défi hebdomadaire connu. La source ne donne pas
 * les dates : ce repère vient du wiki Fandom (Divergent Universe/Cyclical
 * Extrapolation : n° 100 le 3 août 2026, n° 105 le 7 septembre 2026), et le
 * défi change chaque lundi à 4 h. À corriger si une semaine est sautée.
 */
const REPERE = { id: 105, lundi: "2026-09-07" };

/** Invités propres aux Guerres des monnaies, sans fiche de personnage. */
const INVITES = { 6042: "Pom-Pom" };
const ELEMENTS = ["Physical", "Fire", "Ice", "Thunder", "Wind", "Quantum", "Imaginary"];

const args = process.argv.slice(2);
const iL = args.indexOf("--local");
const local = iL >= 0 ? args.splice(iL, 2)[1] : null;
const sortie = args[0] ?? "src-tauri/catalogue/modes.json";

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

const exiger = (x, quoi) => {
  if (x === undefined || x === null) throw new Error(`introuvable : ${quoi}`);
  return x;
};
const v = (x) => (x && typeof x === "object" ? (x.Value ?? 0) : (x ?? 0));
const par = (liste, cle) => new Map(liste.map((x) => [typeof cle === "function" ? cle(x) : x[cle], x]));

const noms = [
  // Guerres des monnaies
  "GridFightSeasonModule", "GridFightRoleBasicInfo", "GridFightRoleStar", "GridFightTraitBasicInfo", "GridFightTraitLayer",
  "GridFightTraitRemark", "GridFightTraitMazebuffS2", "GridFightRolePropertyConfig", "GridFightRoleRecommendEquip", "GridFightRoleRecomSpotLight",
  "GridFightEquipment", "GridFightItems", "GridFightCraftConfig", "GridFightSeasonCraft", "GridFightEquipCategoryInfo",
  "GridFightSeasonAugment", "GridFightAugment", "GridFightPortalBuff", "GridFightSeasonPortal", "GridFightSpotLight",
  "GridFightSpotLightTag", "GridFightPetPal", "GridFightPetPalEffHandBook", "GridFightPlayerLevel", "GridFightDivisionLevelShow",
  "GridFightShopPrice", "GridFightModuleBanAugment", "GridFightModuleBanPortal", "GridFightModuleBanRole",
  // Univers parallèle
  "RogueTournModule", "RogueTournFormula", "RogueTournBuff", "RogueTournBuffType", "RogueTournKeyword", "RogueMazeBuff", "MazeBuff",
  "RogueTournMiracle", "RogueTournHandbookMiracle", "RogueTournMiracleDisplay", "RogueMiracleDisplay", "RogueMiracleEffect", "RogueTournHex",
  "RogueTournHexDisplay", "RoguePersonaStyle", "RoguePersonaRoomCompType", "RoguePersonaRoomAttribute", "RogueTournWeeklyChallenge", "RogueTournWeeklyDisplay", "RogueMonsterGroup",
  "RogueMonster", "NPCMonsterData", "StageConfig", "MonsterConfig", "MonsterUniqueConfig",
  "RogueTournDivision", "RogueTournDivisionEffect",
  // Objectifs
  "ActivityQuestRewardConfig", "ActivityQuestRewardTab", "ActivityQuestRewardData", "QuestData", "FinishWay", "RewardData",
];
const T = Object.fromEntries(await Promise.all(noms.map(async (n) => [n, await table(`ExcelOutput/${n}.json`)])));
const [FR, EN] = await Promise.all([table("TextMap/TextMapFR.json"), table("TextMap/TextMapEN.json")]);
const [persos, persosEn] = (await Promise.all(["fr", "en"].map((l) => texte(`${RAW}/${RES}/master/index_new/${l}/characters.json`)))).map((t) => JSON.parse(t));
/** Images de bizarreries qui existent dans la source d'images de l'app. */
const images = new Set(Object.values(JSON.parse(await texte(`${RAW}/${RES}/master/index_new/fr/simulated_curios.json`))).map((c) => c.icon));
const revision = local
  ? "local"
  : await texte(`https://api.github.com/repos/${JEU}/commits/main`).then((t) => JSON.parse(t).sha).catch(() => "main");

// ---------------------------------------------------------------------------
// Textes
// ---------------------------------------------------------------------------

const proprietes = par(T.GridFightRolePropertyConfig, "PropertyType");
/** Zones de l'Univers parallèle et leurs balises : identifiant et nom sont les premiers champs (masqués). */
const premiers = (liste) => new Map(liste.map((z) => [Object.values(z)[0], Object.values(z).find((x) => x?.Hash)]));
const zones = premiers(T.RoguePersonaRoomCompType);
const balises = premiers(T.RoguePersonaRoomAttribute);
const nombre = (x, decimales) => String(Number(x.toFixed(decimales))).replace(".", ",");

/** Texte du jeu en clair, avec ses valeurs. */
function dire(h, params = [], langue = FR) {
  const fr = langue === FR;
  return ((h && langue[String(h.Hash)]) || "")
    // « augmente de <icône> l'ATQ » : le nom de la stat ne sert que si rien ne la nomme ensuite.
    .replace(/<property type=(\w+) display=(\w+)>/g, (_, type, forme) => {
      const nom = dire(proprietes.get(type)?.PropertyName, [], langue);
      return forme === "all" ? nom : `\u0001${nom}\u0002`;
    })
    .replace(/#\{room_comp_type:(\d+)\}/g, (_, id) => dire(zones.get(Number(id)), [], langue))
    .replace(/#\{room_attribute:(\d+)\}/g, (tout, id) => dire(balises.get(Number(id)), [], langue) || tout)
    // « évolue en telle bizarrerie » : la valeur est un identifiant.
    .replace(/#\{miracle:excel_(\d+)\}/g, (tout, i) => nomDeBizarrerie(params[i - 1], langue) || tout)
    .replace(/<variableproperty[^>]*>/g, "")
    // Objets et personnages cités par leur identifiant ; les parenthèses angulaires restantes sont retirées plus bas.
    .replace(/<gridfightinfo type=(\w+) id=(\w+)[^>]*>(?:<name><\/gridfightinfo>)?/g, (_, type, id) => {
      const nom = type === "role" ? nomDePerso(Number(id)) : dire(objetsGF.get(Number(id))?.ItemName, [], langue);
      return exiger(nom || undefined, `${type} ${id} cité dans un texte`);
    })
    .replace(/#(\d+)(?:\[(\w*)\])?(%?)/g, (tout, i, forme, pct) => {
      const x = params[i - 1];
      if (typeof x === "string") return x;
      if (x === undefined) return tout;
      const n = nombre(pct ? x * 100 : x, forme === "f2" ? 2 : 1);
      return (fr ? n : n.replace(",", ".")) + (pct ? (fr ? "\u00a0%" : "%") : "");
    })
    .replace(/<[^>]+>/g, "")
    .replace(/\u0001([^\u0002]*)\u0002(?=\s*(?:[.,;)\n]|et |and |de \d|by \d|$))/g, "$1")
    .replace(/\u0001[^\u0002]*\u0002/g, "")
    .replace(/\{SPACE\}/g, " ")
    .replace(/\{RUBY_[^}]*\}/g, "")
    // Formes selon le Pionnier : masculin par défaut, l'app n'affiche pas ces rares cas autrement.
    .replace(/\{M#([^}]*)\}\{F#[^}]*\}/g, "$1")
    .replace(/\{F#[^}]*\}\{M#([^}]*)\}/g, "$1")
    .replace(/\{[^}]*\}/g, "")
    .replace(/\\n/g, "\n")
    .replace(/[ \u00a0]{2,}/g, " ")
    .replace(/ +([.,])/g, "$1")
    // Espaces insécables : un « % » ou un « : » ne passe pas seul à la ligne.
    .replace(/ (?=[%:;!?»])/g, fr ? "\u00a0" : " ")
    .replace(/« /g, "«\u00a0")
    .replace(/\b([Ll])[ea] (?=Amplification)/g, "$1'")
    .trim();
}
const toutesBizarreries = par(T.RogueTournMiracle, "MiracleID");
const affichagesBizarreries = par([...T.RogueMiracleDisplay, ...T.RogueTournMiracleDisplay], "MiracleDisplayID");
const nomDeBizarrerie = (id, langue = FR) => dire(affichagesBizarreries.get(toutesBizarreries.get(Number(id))?.MiracleDisplayID)?.MiracleName, [], langue);
const objetsGF = par(T.GridFightItems, "ID");
const rolesGF = par(T.GridFightRoleBasicInfo, "ID");
const nomDePerso = (id) => {
  const avatar = rolesGF.get(id)?.AvatarID ?? id;
  return (persos[avatar]?.name ?? INVITES[avatar])?.replace("{NICKNAME}", "Pionnier");
};
const vals = (l) => (l ?? []).map(v);
/** Nom français et anglais ; l'anglais est omis s'il est identique. */
function nommer(h, params = []) {
  const name = dire(h, params);
  const en = dire(h, params, EN);
  return en && en !== name ? { name, en } : { name };
}
/** Un texte qui dépend de l'état de la partie n'a pas de sens hors du jeu. */
const vivant = (h) => /<(variable|layerparam) /.test((h && FR[String(h.Hash)]) || "");

/** Nom réel d'un champ masqué, reconnu sur toutes les lignes de la table. */
function champ(liste, quoi, test) {
  const noms = [...new Set(liste.flatMap(Object.keys))].filter((k) => test(liste.map((x) => x[k]).filter((x) => x !== undefined), k));
  if (noms.length !== 1) throw new Error(`champ « ${quoi} » : ${noms.length} candidats`);
  return noms[0];
}

// ---------------------------------------------------------------------------
// Objectifs avec récompense
// ---------------------------------------------------------------------------

const quetes = par(T.QuestData, "QuestID");
const conditions = par(T.FinishWay, "ID");
const recompenses = par(T.RewardData, "RewardID");
const onglets = par(T.ActivityQuestRewardTab, "QuestTabGroupID");
const contenus = par(T.ActivityQuestRewardData, "QuestTabID");

function objectifs(module) {
  const c = T.ActivityQuestRewardConfig.filter((x) => x.ActivityModule === module);
  return c
    .flatMap((x) => x.QuestTabGroupList)
    .flatMap((g) => onglets.get(g)?.QuestTabList ?? [])
    .map((t) => contenus.get(t))
    .filter(Boolean)
    .map((t) => ({
      ...nommer(t.QuestTabName),
      goals: t.QuestList.map((id) => {
        const q = exiger(quetes.get(id), `objectif ${id}`);
        const f = conditions.get(q.FinishWayID) ?? {};
        const p = [f.ParamInt1 ?? 0, f.ParamInt2 ?? 0, f.ParamInt3 ?? 0, f.Progress ?? 1];
        const jades = recompenses.get(q.RewardID)?.Hcoin ?? 0;
        // Objectif « gagner avec telle synergie à tel palier » : l'app propose une composition.
        const bond = f.FinishType === "GridFightTraitAfterGameplaySettle" ? { bond: f.ParamInt1, tier: f.ParamInt2 } : {};
        const { name: text, en } = nommer(q.QuestTitle, p);
        return { id, text, ...(en ? { en } : {}), ...(jades ? { jades } : {}), ...bond };
      }).filter((g) => g.text),
    }))
    .filter((t) => t.goals.length);
}

// ---------------------------------------------------------------------------
// Guerres des monnaies
// ---------------------------------------------------------------------------

function guerres() {
  const module = T.GridFightSeasonModule.at(-1);
  const S = module.SeasonID;
  const deSaison = (l) => l.filter((x) => x.SeasonID === S);
  /** Retirés du jeu pendant ce volet de la saison. */
  const retires = (l, cle) => new Set(l.filter((x) => x.ModuleId === module.ActivityModuleID).map((x) => x[cle]));
  const sansRole = retires(T.GridFightModuleBanRole, "RoleId");
  const sansStrategie = retires(T.GridFightModuleBanAugment, "BanAugmentId");
  const sansPortail = retires(T.GridFightModuleBanPortal, "BanPortalId");
  const etoiles = par(T.GridFightRoleStar, (x) => `${x.ID}/${x.Star}`);
  const equipements = T.GridFightRoleRecommendEquip;
  const armures = T.GridFightRoleRecomSpotLight;

  const traits = deSaison(T.GridFightTraitBasicInfo);
  // Un personnage absent de StarRailRes n'est pas sorti : ignoré, sauf les invités
  // du mode. Celui qui a plusieurs formes (Aha) n'est gardé que dans la première.
  const roles = deSaison(T.GridFightRoleBasicInfo)
    .filter((r) => r.IsInPool && r.IsInBook && (persos[r.AvatarID] || INVITES[r.AvatarID]) && !sansRole.has(r.AvatarID) && !sansRole.has(r.ID))
    .filter((r, i, l) => l.findIndex((x) => x.AvatarID === r.AvatarID) === i);
  const unites = roles.map((r) => {
    const e = exiger(etoiles.get(`${r.ID}/1`), `personnage ${r.ID}`);
    const conseils = (l, cles) => {
      const lignes = l.filter((x) => x.RoleID === r.ID);
      return [...new Set(cles.flatMap((k) => lignes.flatMap((x) => x[k] ?? [])))];
    };
    return {
      id: r.ID,
      ...(persos[r.AvatarID] ? { character: r.AvatarID } : { name: INVITES[r.AvatarID] }),
      ...(persosEn[r.AvatarID] && persosEn[r.AvatarID].name !== persos[r.AvatarID]?.name ? { en: persosEn[r.AvatarID].name.replace("{NICKNAME}", "Trailblazer") } : {}),
      cost: r.Rarity,
      ...(r.FrontBackType ? { place: r.FrontBackType === "Front" ? "front" : "back" } : {}),
      bonds: r.TraitList,
      front: dire(e.FrontOneWordDesc),
      back: dire(e.BackOneWordDesc),
      equips: conseils(equipements, ["FirstRecommendEquipList"]).slice(0, 5),
      armors: conseils(armures, ["FirstRecommendSpotLightList"]).slice(0, 5),
    };
  });

  // Valeurs d'une remarque sans les siennes : celles des paliers, « 10/20/30 ».
  const buffs = par(T.GridFightTraitMazebuffS2, "ID");
  const parPalier = (id) => {
    const l = T.GridFightTraitLayer.filter((x) => x.TraitID === id && x.Layer).map((x) => vals(buffs.get(x.MazebuffID)?.ParamList));
    return Math.max(0, ...l.map((x) => x.length)) ? l : null;
  };
  const remarque = (n) => {
    if (n.TraitRemarkParamList?.length) return dire(n.TraitRemark, vals(n.TraitRemarkParamList));
    const l = parPalier(n.ID);
    if (!l) return dire(n.TraitRemark);
    const brut = FR[String(n.TraitRemark.Hash)] ?? "";
    const p = l[0].map((_, i) => {
      const pct = new RegExp(`#${i + 1}\\[\\w*\\]%`).test(brut);
      return [...new Set(l.map((x) => nombre(pct ? x[i] * 100 : x[i], 1)))].join("/") + (pct ? "\u00a0%" : "");
    });
    return dire(n.TraitRemark, p);
  };

  const connus = new Set(unites.map((u) => u.id));
  const membres = new Set(unites.flatMap((u) => u.bonds));
  const bonds = traits.map((t) => {
    const base = vals(t.BaseDescParamList);
    return {
      id: t.ID,
      ...nommer(t.TraitName),
      kind: t.TraitType === "Class" ? "class" : t.TraitType === "Unique" ? "unique" : t.TraitType === "Spotlight" ? "armor" : "faction",
      exact: t.ActivationType !== "GreaterEqualThan",
      desc: dire(t.TraitBaseDesc, base),
      tiers: T.GridFightTraitLayer.filter((l) => l.TraitID === t.ID && l.Layer).map((l) => ({
        at: l.Layer,
        ...(l.PropertyDesc ? { desc: dire(l.PropertyDesc, vals(l.PropertyParamList)) } : {}),
      })),
      notes: T.GridFightTraitRemark
        .filter((n) => n.ID === t.ID && !vivant(n.TraitRemark))
        .map((n) => remarque(n))
        .filter((n, i, l) => n && !/#\d/.test(n) && l.indexOf(n) === i),
    };
  }).filter((b) => b.kind === "armor" || membres.has(b.id));

  const equips = par(T.GridFightEquipment, "ID");
  const plans = new Set(deSaison(T.GridFightSeasonCraft).map((x) => x.CraftID));
  const recettes = T.GridFightCraftConfig.filter((c) => plans.has(c.CraftID)).map((c) => [c.CraftEquipID, c.CostEquipList]);
  const parts = new Map(recettes);
  const utiles = new Set([...recettes.flatMap(([a, b]) => [a, ...b]), ...unites.flatMap((u) => u.equips)]);
  const items = [...utiles].sort((a, b) => a - b).map((id) => {
    const e = exiger(equips.get(id), `équipement ${id}`);
    const p = vals(e.ParamList?.length ? e.ParamList : e.EffectParamList);
    const stats = (e.GeneralPropertyList ?? []).map((x) => {
      const nom = dire(proprietes.get(x.PropertyType)?.PropertyName);
      return nom && `${nom} +${v(x.Value) < 5 ? `${nombre(v(x.Value) * 100, 1)}\u00a0%` : nombre(v(x.Value), 1)}`;
    }).filter(Boolean);
    return {
      id,
      ...nommer(exiger(objetsGF.get(id), `objet ${id}`).ItemName),
      kind: e.EquipCategory,
      // Un emblème donne sa synergie au porteur.
      ...(e.EquipCategory === "Emblem" ? { bond: exiger(e.EquipFuncParamList?.[0], `synergie de l'emblème ${id}`) } : {}),
      desc: [stats.join(", "), dire(e.EquipDesc, p)].filter(Boolean).join("\n"),
      ...(parts.has(id) ? { parts: parts.get(id) } : {}),
    };
  });

  const deLaSaison = new Set(deSaison(T.GridFightSeasonAugment).map((x) => x.AugmentID));
  // Une même stratégie existe en plusieurs forces selon le plan : regroupées par nom.
  const strategies = new Map();
  for (const a of T.GridFightAugment.filter((x) => deLaSaison.has(x.ID) && !sansStrategie.has(x.ID))) {
    const n = nommer(a.HexName);
    if (!n.name) continue;
    const cle = `${n.name}/${a.Quality}`;
    const s = strategies.get(cle) ?? { id: a.ID, ...n, quality: a.Quality.toLowerCase(), desc: dire(a.HexDesc, vals(a.EffectParamList)), planes: [], bonds: a.AugmentGameRefTrait ?? [] };
    s.planes = [...new Set([...s.planes, ...(a.ChapterLimitList ?? [])])].sort();
    strategies.set(cle, s);
  }
  const portails = new Set(deSaison(T.GridFightSeasonPortal).map((x) => x.PortalID));
  const tags = par(T.GridFightSpotLightTag, "ID");
  const compagnons = par(T.GridFightPetPal, "ID");

  return {
    season: S,
    expansion: module.SubSeasonID,
    units: unites,
    bonds,
    items,
    strategies: [...strategies.values()],
    environments: T.GridFightPortalBuff.filter((x) => portails.has(x.ID) && x.IfInBook && !sansPortail.has(x.ID)).map((x) => ({
      id: x.ID, ...nommer(x.PortalBuffTitle), desc: dire(x.PortalBuffDesc, vals(x.EffectParamList)),
    })),
    armors: T.GridFightSpotLight.map((x) => ({
      id: x.ID, ...nommer(x.Name), desc: dire(x.Desc, vals(x.EffectParamList)),
      tags: (x.Tag ?? []).map((t) => dire(tags.get(t)?.Name)).filter(Boolean),
      units: [...new Set(x.SuitableAvatarList)].filter((id) => connus.has(id)),
    })).filter((x) => x.name && x.desc),
    companions: T.GridFightPetPal.map((p) => ({
      id: p.ID, ...nommer(p.Name), effects: [...new Set(T.GridFightPetPalEffHandBook.filter((x) => x.PetPalID === p.ID).map((x) => dire(x.GroupDesc)).filter(Boolean))],
    })).filter((p) => p.name && p.effects.length && compagnons.has(p.id)),
    /** Par niveau : personnages déployables, EXP pour le suivant, chances de la boutique par coût. */
    levels: T.GridFightPlayerLevel.map((l) => ({
      size: l.AvatarMaxNumber, exp: l.LevelUpExp ?? 0, odds: [1, 2, 3, 4, 5].map((r) => l[`Rarity${r}Weight`] ?? 0),
    })),
    ranks: deSaison(T.GridFightDivisionLevelShow).filter((d) => d.DivisionLevel).map((d) => ({ id: d.DivisionLevel, ...nommer(d.DivisionName) })),
    goals: objectifs(module.ActivityModuleID),
  };
}

// ---------------------------------------------------------------------------
// Univers parallèle
// ---------------------------------------------------------------------------

function univers() {
  const module = T.RogueTournModule.at(-1);
  const mode = `Tourn${module.MainTournID}`;
  const effets = par([...T.MazeBuff, ...T.RogueMazeBuff], (b) => `${b.ID}/${b.Lv ?? 1}`);
  const effet = (id, niveau = 1) => exiger(effets.get(`${id}/${niveau}`), `effet ${id}/${niveau}`);

  const formules = T.RogueTournFormula.filter((f) => f.TournMode === mode);
  const equations = formules.map((f) => {
    const b = effet(f.MazeBuffID);
    const p = vals(b.ParamList);
    return {
      id: f.FormulaID,
      ...nommer(b.BuffName),
      rank: { Rare: 1, Epic: 2, Legendary: 3, PathEcho: 4 }[exiger(f.FormulaCategory, `rang ${f.FormulaID}`)],
      needs: [[f.MainBuffTypeID, f.MainBuffNum], ...(f.SubBuffTypeID ? [[f.SubBuffTypeID, f.SubBuffNum]] : [])],
      desc: dire(b.BuffDesc, p),
      tags: themes(dire(b.BuffDesc, p, EN)),
    };
  });

  const voies = [...new Set(equations.flatMap((e) => e.needs.map((n) => n[0])))].sort();
  const types = par(T.RogueTournBuffType, "RogueBuffType");
  // Les bénédictions n'ont pas de saison dans la source : la série la plus récente
  // est celle que citent les effets des équations critiques de la saison.
  const serie = Math.floor(exiger(formules.find((f) => f.FormulaCategory === "PathEcho"), "équation critique").MazeBuffID / 1000);
  const blessings = T.RogueTournBuff
    .filter((b) => b.MazeBuffLevel === 1 && Math.floor(b.MazeBuffID / 1000) === serie && voies.includes(b.RogueBuffType))
    .map((b) => {
      const n1 = effet(b.MazeBuffID);
      const n2 = effets.get(`${b.MazeBuffID}/2`);
      const desc = dire(n1.BuffDesc, vals(n1.ParamList));
      const plus = n2 ? dire(n2.BuffDesc, vals(n2.ParamList)) : "";
      return {
        id: b.MazeBuffID, ...nommer(n1.BuffName), path: b.RogueBuffType,
        rarity: { Common: 1, Rare: 2, Legendary: 3 }[b.RogueBuffCategory], desc,
        ...(plus && plus !== desc ? { plus } : {}),
        tags: themes(dire(n1.BuffDesc, vals(n1.ParamList), EN)),
      };
    });

  const textes = par(T.RogueMiracleEffect, "MiracleEffectID");
  const carnet = new Set(T.RogueTournHandbookMiracle.map((x) => x.HandbookMiracleID));
  const bizarreries = new Map();
  for (const m of T.RogueTournMiracle.filter((x) => x.TournMode === mode)) {
    const a = affichagesBizarreries.get(m.MiracleDisplayID);
    const e = textes.get(m.MiracleEffectID);
    const n = nommer(a?.MiracleName);
    const desc = dire(e?.MiracleDesc, vals(e?.ParamList));
    if (!n.name || !desc || !m.MiracleCategory || !carnet.has(m.HandbookMiracleID)) continue;
    const cle = `${n.name}/${desc}`;
    if (bizarreries.has(cle)) continue;
    const icone = /\/(\d+)\.png$/.exec(a.MiracleIconPath ?? "")?.[1];
    bizarreries.set(cle, { id: m.MiracleID, ...n, kind: m.MiracleCategory.toLowerCase(), desc, ...(images.has(`icon/curio/${icone}.png`) ? { icon: Number(icone) } : {}) });
  }

  const vitrines = par(T.RogueTournHexDisplay, "HexDisplayID");
  const wonders = T.RogueTournHex.filter((h) => h.TournMode === mode).map((h) => {
    const b = effet(h.MazeBuffID);
    return { id: h.HexID, ...nommer(vitrines.get(h.DisplayID)?.Name ?? b.BuffName), paths: h.AvatarType ?? [], elements: h.AvatarDamageType ?? [], desc: dire(b.BuffDesc, vals(b.ParamList)) };
  });

  // Masques : table aux champs masqués.
  const P = T.RoguePersonaStyle;
  const texteFr = (x) => (x?.Hash ? FR[String(x.Hash)] ?? "" : "");
  const pId = champ(P, "identifiant du masque", (l) => l.length === P.length && l.every((x) => Number.isInteger(x) && x > 100) && new Set(l).size === l.length);
  const pNom = champ(P, "nom du masque", (l) => l.length === P.length && l.filter((x) => /^Masque /.test(texteFr(x))).length > l.length / 2);
  const pParams = champ(P, "valeurs du masque", (l) => l.length > P.length / 2 && l.every((x) => Array.isArray(x) && x.every((y) => y && typeof y === "object" && Object.keys(y).every((k) => k === "Value"))));
  const pTextes = Object.keys(P[0]).filter((k) => k !== pNom && P[0][k]?.Hash);
  const masks = P.map((m) => {
    const p = vals(m[pParams]);
    const [histoire, ...effetsMasque] = pTextes.map((k) => dire(m[k], p)).filter(Boolean);
    return { id: m[pId], ...nommer(m[pNom]), story: histoire, effects: effetsMasque };
  }).filter((m) => m.effects?.length);

  // Défi de la semaine : seuls le passé récent et les 14 jours à venir sont gardés.
  const groupes = par(T.RogueMonsterGroup, "RogueMonsterGroupID");
  const rogues = par(T.RogueMonster, "RogueMonsterID");
  const pnj = par(T.NPCMonsterData, "ID");
  const nomEquation = par(equations, "id");
  const nomMasque = par(masks, "id");
  const etages = par(T.StageConfig, "StageID");
  const monstres = par([...T.MonsterConfig, ...T.MonsterUniqueConfig], "MonsterID");
  const boss = (g) => {
    const l = Object.entries(groupes.get(g)?.RogueMonsterListAndWeight ?? {}).filter(([, w]) => w > 0);
    // Au-delà, le boss est tiré au hasard parmi trop d'ennemis pour s'y préparer.
    if (l.length > 4) return [];
    return l.map(([id]) => {
      const r = rogues.get(Number(id));
      const n = nommer(pnj.get(r?.NpcMonsterID)?.NPCName);
      const ennemis = Object.values(etages.get(r?.EventID)?.MonsterList?.at(-1) ?? {}).map((m) => monstres.get(m)).filter(Boolean);
      const faible = [...new Set(ennemis.flatMap((m) => m.StanceWeakList ?? []))].filter((e) => ELEMENTS.includes(e));
      const court = (x) => x?.replace(/ \((bug|complet|complete)\)$/i, "");
      return { name: court(n.name), ...(n.en ? { en: court(n.en) } : {}), weak: faible };
    }).filter((n) => n.name);
  };
  const plusHaut = (o) => Object.entries(o ?? {}).sort((a, b) => b[0] - a[0])[0]?.[1];
  const D = T.RogueTournWeeklyDisplay;
  const lignes = par(D, "WeeklyDisplayID");
  const refs = D.flatMap((d) => d.DescParams ?? []);
  const rType = refs.length ? champ(refs, "type de référence", (l) => l.length === refs.length && l.every((x) => /^[A-Z][A-Za-z]+$/.test(x)) && l.includes("Formula")) : "";
  const rId = refs.length ? champ(refs, "référence", (l) => l.some((x) => /^\d+$/.test(x)) && !l.includes("Formula")) : "";
  const cite = (d) => {
    const citations = (d.DescParams ?? []).map((r) => {
      const id = Number(r[rId]);
      if (r[rType] === "Formula") return { equation: id, name: nomEquation.get(id)?.name };
      if (r[rType] === "PersonaStyle") return { mask: id, name: nomMasque.get(id)?.name };
      if (r[rType] === "Miracle") return { curio: id, name: nomDeBizarrerie(id) };
      return { name: r[rId] };
    });
    return { text: dire(d.WeeklyDisplayContent, citations.map((c) => c.name ?? "?")).replace(/^● /, ""), equations: citations.map((c) => c.equation).filter(Boolean), masks: citations.map((c) => c.mask).filter(Boolean) };
  };
  const maintenant = Date.now();
  const weeks = T.RogueTournWeeklyChallenge
    .map((w) => ({ w, debut: Date.parse(`${REPERE.lundi}T04:00:00Z`) + (w.ChallengeID - REPERE.id) * SEMAINE }))
    .filter(({ debut }) => debut > maintenant - 9 * SEMAINE && debut < maintenant + 2 * SEMAINE)
    .map(({ w, debut }) => {
      const textes = [...w.WeeklyContentList, ...w.WeeklyContentDetailList].map((id) => lignes.get(id)).filter(Boolean).map(cite);
      return {
        id: w.ChallengeID,
        ...nommer(w.WeeklyName),
        begin: new Date(debut).toISOString().slice(0, 10),
        planes: [w.DisplayMonsterGroups1, w.DisplayMonsterGroups2, w.DisplayFinalMonsterGroups].map((g) => boss(plusHaut(g))),
        rules: [...new Set(textes.map((t) => t.text))],
        equations: textes.flatMap((t) => t.equations),
        masks: textes.flatMap((t) => t.masks),
      };
    });

  const protocoles = T.RogueTournDivisionEffect.map((d) => ({ level: d.DivisionLevel ?? 0, desc: dire(d.DescText, vals(d.DescParamList)).replace(/^● /, "") }));
  return {
    season: module.MainTournID,
    paths: voies.map((id) => ({ id, ...nommer(types.get(id).RogueBuffTypeName), key: types.get(id).RogueBuffTypeDecoName })),
    equations, blessings, curios: [...bizarreries.values()], wonders, masks, weeks, protocols: protocoles,
    goals: objectifs(module.ActivityModuleID),
  };
}

/** Mécaniques citées par un effet, d'après son texte anglais. */
const MECANIQUES = {
  "break": /weakness break|break dmg|break effect|toughness|super break/i,
  "followup": /follow-up/i,
  "dot": /\bdots?\b|wind shear|\bburn\b|\bshock(ed)?\b|\bbleed/i,
  "summon": /memosprite|summon/i,
  "ultimate": /ultimate/i,
  "energy": /\benergy\b/i,
  "basic": /basic atk/i,
  "skill": /\bskill dmg|skill points?|using (a |their )?skill|uses? (a |their )?skill/i,
  "shield": /shield/i,
  "heal": /heal|restores? hp|restore hp/i,
  "hploss": /consumes? hp|lose(s)? hp|losing hp|hp (is )?consumed/i,
  "elation": /elation|punchline|certified banger/i,
  "speed": /\bspd\b|action advanc|advances? .*action/i,
  "crit": /crit/i,
  "debuff": /debuff|weakened|def.*(reduc|decreas)|dmg (received|taken)/i,
};
function themes(en) {
  return Object.entries(MECANIQUES).filter(([, re]) => re.test(en)).map(([k]) => k);
}

// ---------------------------------------------------------------------------
// Contrôles et écriture
// ---------------------------------------------------------------------------

const contenu = { currency: guerres(), universe: univers() };
const c = contenu.currency;
const u = contenu.universe;
const verifier = (ok, quoi) => {
  if (!ok) throw new Error(`contrôle : ${quoi}`);
};
const idsBonds = new Set(c.bonds.map((b) => b.id));
verifier(c.units.length >= 40, `${c.units.length} personnages`);
verifier(c.units.every((x) => x.bonds.length && x.bonds.every((b) => idsBonds.has(b))), "synergies inconnues");
verifier(c.bonds.every((b) => b.name && (b.kind === "armor" || b.tiers.length)), "synergies sans palier");
verifier(c.levels.length >= 9 && c.levels.every((l) => l.odds.reduce((a, b) => a + b, 0) === 100), "chances de la boutique");
verifier(c.items.length >= 40 && c.strategies.length >= 100 && c.armors.length >= 30, "équipement ou stratégies");
verifier(u.equations.length >= 60 && u.equations.every((e) => e.name && e.desc), "équations");
verifier(u.blessings.length >= 100 && u.curios.length >= 80 && u.masks.length >= 5, "bénédictions, bizarreries ou masques");
verifier(c.goals.length && u.goals.length, "objectifs");
const reste = JSON.stringify(contenu).match(/[^"]{0,60}(<[a-z/][^>]*>|#\d+\[|#(?= |\.)|\u0001)[^"]{0,40}/);
verifier(!reste, `balise oubliée : ${reste?.[0]}`);

const empreinte = createHash("sha256").update(JSON.stringify(contenu)).digest("hex").slice(0, 16);
const ancien = existsSync(sortie) ? JSON.parse(readFileSync(sortie, "utf8")).info : null;
if (ancien?.fingerprint === empreinte && ancien.revision !== "local") {
  console.log("Rien de nouveau.");
  process.exit(0);
}
writeFileSync(sortie, JSON.stringify({
  info: { format: FORMAT, source: JEU, revision, built_at: Math.floor(Date.now() / 1000), fingerprint: empreinte },
  ...contenu,
}) + "\n");
console.log(
  `Guerres des monnaies saison ${c.season} : ${c.units.length} personnages, ${c.bonds.length} synergies, ${c.items.length} équipements, ${c.strategies.length} stratégies, ${c.environments.length} environnements, ${c.armors.length} armures\n` +
  `Univers parallèle saison ${u.season} : ${u.equations.length} équations, ${u.blessings.length} bénédictions, ${u.curios.length} bizarreries, ${u.wonders.length} miracles prodigieux, ${u.masks.length} masques, semaines ${u.weeks.map((w) => w.id).join(", ") || "aucune"}`,
);
