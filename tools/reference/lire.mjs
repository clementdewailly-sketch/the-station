// Lit les scripts d'un kit (personnage, mnémesprit, cône, ensemble) et en tire une fiche
// d'effets : qui le porte, quand, à quelles conditions, dans quel facteur, combien, combien
// de temps, avec quel cumul. Rien n'est interprété « de mémoire » : tout vient du script.
//
// Écriture des valeurs : « $131003.1 » est le premier paramètre de la compétence 131003 (ses
// niveaux sont dans fiches.json), « $t1.1 » celui de la trace majeure 1, « $e2.1 » celui de
// l'eidolon 2, « $c.1 » celui du cône, « $s4.1 » celui de l'ensemble à 4 pièces.

import { empreinteCle, estAffichage } from "../combat/scripts.mjs";

const court = (t) => (t ?? "").split(".").pop();
const txt = (x) => (x && typeof x === "object" ? (x.Value ?? x.RawString ?? (x.Hash !== undefined ? `#${x.Hash}` : "")) : (x ?? ""));
const uniq = (l) => [...new Set(l)];
const OPS = { 2: "+", 3: "-", 4: "*", 5: "/" };
/** Déduit de l'usage (Louve d'argent 999, Anaxa, Cygne noir) : 13 choisit, 7 et 11 comparent. */
const COMPARE = { 7: "==", 11: ">=" };
const RANG = { "+": 1, "-": 1, "*": 2, "/": 2 };
const FONCTIONS = new Map(["floor", "ceil", "round", "int", "abs", "min", "max", "clamp", "mod", "pow"].map((n) => [empreinteCle(n), n]));

export const CIBLES = {
  Caster: "lanceur", ModifierOwnerEntity: "porteur", ParamEntity: "autre", ParamEntity2: "autre2", AbilityTargetEntity: "cible",
  AbilityTargetAdjoinEntity: "voisins", AbilityTargetAndAdjoinEntity: "cible+voisins", AllEnemy: "ennemis", AllEnemyWithUnSelectable: "ennemis",
  AllDarkTeam: "camp ennemi", AllDarkTeamWithAllDarkTeamUnselectable: "camp ennemi", AllLightTeam: "camp allié",
  AllLightTeamWithAllLightTeamUnselectable: "camp allié", AllTeamMember: "équipe", AllTeamMemberWithUnselectable: "équipe",
  AllTeammate: "coéquipiers", AllTeammateWithUnselectable: "coéquipiers", CasterServant: "mnémesprit", CasterSummoner: "maître",
  DamageDefenderEntity: "défenseur", AttackTargetList: "cibles touchées", BattleEventCaster: "lanceur", SkillTargetEntityList: "cibles",
  CurrentTurnActionEntity: "unité active", CurrentTurnOwnerEntity: "unité du tour", TemplateParamEntityList: "autre",
  ParamEntityAttackTargetList: "cibles de l'autre", LevelEntity: "terrain",
};

/** Facteur où entre chaque propriété du jeu. Les suffixes Base et Convert s'ajoutent à la même stat. */
export function facteur(p) {
  const el = { Physical: "Physical", Fire: "Fire", Ice: "Ice", Thunder: "Thunder", Wind: "Wind", Quantum: "Quantum", Imaginary: "Imaginary" };
  const s = p.replace(/^(Attacker|Defender|AttackData)_/, "");
  const m = s.match(/^(Physical|Fire|Ice|Thunder|Wind|Quantum|Imaginary)(AddedRatio|Penetrate|ResistanceDelta|Resistance|TakenRatio|Absorb)$/);
  if (m) return [{ AddedRatio: "dgt", Penetrate: "pen", ResistanceDelta: "res", Resistance: "res", TakenRatio: "vuln", Absorb: "absorb" }[m[2]], el[m[1]]];
  return FACTEURS[s] ? [FACTEURS[s]] : [`?${s}`];
}
export const FACTEURS = {
  AttackAddedRatio: "atk%", AttackDelta: "atk", AttackConvert: "atk.conv", BaseAttack: "atk.base",
  DefenceAddedRatio: "def%", DefenceDelta: "def", DefenceConvert: "def.conv", DefenceOverride: "def.fixe",
  HPAddedRatio: "pv%", HPDelta: "pv", HPConvert: "pv.conv", BaseHP: "pv.base", DirtyHPRatio: "pv.bloques",
  SpeedAddedRatio: "vit%", SpeedDelta: "vit", SpeedConvert: "vit.conv", BaseSpeed: "vit.base", SpeedOverride: "vit.fixe",
  CriticalChanceBase: "tc", CriticalChance: "tc", CriticalChanceConvert: "tc.conv", FixedCriticalChance: "tc.fixe", ForceCritical: "crit.force",
  CriticalDamageBase: "dc", CriticalDamage: "dc", CriticalDamageConvert: "dc.conv", FixedCriticalDamage: "dc.fixe",
  CriticalDamageTakenRatio: "dc.subis", CriticalChanceTakenRatio: "tc.subis",
  AllDamageTypeAddedRatio: "dgt", DotDamageAddedRatio: "dgt.dot", BaseDamageMultiRatio: "initiaux", Level_FinalDamageAddedRatio: "finaux",
  FinalDamageAddedRatio: "finaux", AllDamageTypeTakenRatio: "vuln", AllDamageReduce: "reduction", FatigueRatio: "affaiblissement",
  AllDamageTypePenetrate: "pen", AllDamageTypeResistance: "res", AllDamageTypeResistanceOverrideBase: "res.fixe",
  BreakDamageAddedRatioBase: "er", BreakDamageAddedRatio: "er", BreakDamageAddedRatioConvert: "er.conv", BreakDamageExtraAddedRatio: "dgt.rupture",
  StanceBreakAddedRatio: "efficacite", StanceBreakTakenRatio: "robustesse.subie", ForceStanceBreakRatio: "robustesse.hors.faiblesse", StanceBreakResistance: "robustesse.res",
  StatusProbabilityBase: "ehr", StatusProbability: "ehr", StatusProbabilityConvert: "ehr.conv", StatusResistanceBase: "eres", StatusResistance: "eres", StatusResistanceConvert: "eres.conv",
  SPRatioBase: "regen", SPRatio: "regen", SPRatioConvert: "regen.conv", MaxSP: "energie.max", MaxSpecialSP: "jauge.max", MaxExtraSpecialSP: "jauge2.max", CurExtraSpecialSP: "jauge2",
  HealRatioBase: "soins", HealRatio: "soins", HealRatioConvert: "soins.conv", HealTakenRatio: "soins.recus", ShieldAddedRatio: "boucliers", ShieldTakenRatio: "boucliers.recus",
  AggroAddedRatio: "agressivite%", AggroDelta: "agressivite", AggroBase: "agressivite.base",
  ElationDamageAddedRatioBase: "allegresse", ElationDamageAddedRatio: "allegresse", ElationDamageAddedRatioConvert: "allegresse.conv",
  ElationDamageExtraAddedRatio: "egaiement", ElationEchoPoint: "panache", ElationPointNum: "panache.compte", ElationPointNumDelta: "panache.compte+",
  EnableElationPointMultiplier: "panache.actif", DamageValue: "montant", JointDamageAddedRatio: "dgt.joint", MaxBP: "pc.max", CriticalResistanceBase: "tc.res",
};

/**
 * Types de coups du jeu, dans la langue de combat.txt. Un effet sans type vaut pour tous les
 * dégâts que son facteur touche (voir la page des règles).
 */
export const TYPES = {
  Normal: "basic", BPSkill: "skill", Ultra: "ult", Insert: "fua", DOT: "dot", ElementDamage: "brk", ElationDamage: "ela", Pursued: "sup",
  TrueDamage: "reel", Maze: "tech", Assist: "assist", RangeAttack: "projectile", Unknown: "?", Servant: "memo",
};
const CHAMP_TYPE = new Set(["ByAttackType"]);

/** Moment de chaque événement : qui le vit, et quand. `cote` : place du porteur dans le coup. */
const COTE = {
  OnBeforeHitAll: "attaquant", OnBeforeHit: "attaquant", OnAttackerPrepareDamageData: "attaquant", OnAttackerPrepareAttackData: "attaquant",
  OnBeforeBeingHitAll: "cible", OnBeforeBeingHit: "cible", OnListenBeforeHitAll: "tous",
};

/** Instructions qui donnent une ressource, soignent, frappent… : gardées comme actions. */
const ACTIONS = new Set([
  "DamageByAttackProperty", "HealHP", "ModifySPNew", "ModifySP", "ModifyActionDelay", "SetActionDelay", "ModifyTeamBoostPoint", "DispelStatus",
  "InitShield", "LoseHPByRatio", "LoseHP", "TurnInsertAbility", "TurnInsertAction", "ModifyCurrentHP", "SetHP", "Revive", "ForceKill", "AttachStanceWeak",
  "ModifySpecialSP", "SummonServant", "CreateServant", "CreateBattleEvent", "ModifyMaxTeamBoostPoint", "AddMaxTeamBoostPoint", "ModifyStance", "StanceDamage",
  "TriggerDotDamage", "ModifyPunchline", "TriggerBreakDamage", "DealSuperBreakDamage", "DamageStance", "RemoveServant", "ClearActionDelay", "SetBPMax",
]);
/** Structures : on les traverse sans les compter comme manquantes. */
const STRUCTURE = new Set([
  "PredicateTaskList", "Retarget", "RetargetList", "LoopExecuteTaskList", "LoopExecuteTaskListWithInterval", "SetDynamicValue", "SetDynamicValueByProperty",
  "SetDynamicValueByModifierValue", "DefineDynamicValue", "AddModifier", "RemoveModifier", "RemoveSelfModifier", "TriggerAbility", "IncludeTaskListTemplate",
  "StackProperty", "ModifyDamageData", "SetModifierValue", "RandomConfig", "SetResilience", "SetDynamicValueByAddValue", "SetDynamicValueByCharacterCount",
]);

export class Lecteur {
  /** `global` : états et suites communs à tous les personnages ; `noms` : noms d'état du jeu. */
  constructor({ global, statuts }) {
    this.global = global;
    this.statuts = statuts;
  }

  /**
   * `fichiers` : contenus de Config/ConfigAbility ; `config` : ConfigCharacter ; `param` : ReadInfo → « $… » ;
   * `racines` : nom de capacité → origine (« 131003 », « t1 », « e2 », « tech »).
   */
  lire({ fichiers, configs, param, racines }) {
    const k = new Kit(this, { fichiers, configs, param, racines });
    return k.fiche();
  }
}

class Kit {
  constructor(lecteur, { fichiers, configs, param, racines }) {
    Object.assign(this, { lecteur, param, racines });
    this.capacites = new Map();
    this.modeles = new Map();
    this.suites = new Map();
    this.alias = new Map();
    this.noms = new Map();
    this.lus = new Map();
    this.manques = new Map();
    const noter = (o) => {
      if (Array.isArray(o)) return o.forEach(noter);
      if (typeof o === "string") return o.length < 80 && this.noms.set(empreinteCle(o), o);
      if (!o || typeof o !== "object") return;
      for (const [c, y] of Object.entries(o)) {
        if (c.length < 80) this.noms.set(empreinteCle(c), c);
        noter(y);
      }
    };
    for (const n of ["Normal", "MDF_PropertyValue", ...Array.from({ length: 6 }, (_, i) => `Rank0${i + 1}`), "ExRank01"]) this.noms.set(empreinteCle(n), n);
    for (const f of fichiers) {
      noter(f);
      for (const a of f.AbilityList ?? []) {
        this.capacites.set(a.Name, a);
        for (const [n, m] of Object.entries(a.Modifiers ?? {})) this.modeles.set(n, m);
        this.lireParametres(a.DynamicValues);
      }
      for (const [n, m] of Object.entries(f.GlobalModifiers ?? {})) this.modeles.set(n, m);
      const paires = (x) => (Array.isArray(x) ? x.map((y) => [txt(y.Name), y]) : Object.entries(x ?? {}));
      for (const [n, t] of paires(f.GlobalTemplates)) this.suites.set(n, t);
      for (const [n, t] of paires(f.GlobalTargetAlias)) this.alias.set(n, t);
    }
    for (const c of configs) this.lireParametres(c?.DynamicValues);
    this.sites = new Map(); // état → poses
    this.retraits = new Map();
    this.effets = new Map();
    this.actions = [];
    this.variables = new Map();
    this.appels = new Map(); // capacité → origines
    this.vus = new Set();
  }

  lireParametres(d) {
    for (const [h, f] of Object.entries(d?.Floats ?? {})) {
      const r = f.ReadInfo;
      if (!r || !r.Type || r.Type === "None") continue;
      const p = this.param(r);
      if (p) this.lus.set(Number(h), p);
    }
  }

  // ---- Valeurs -------------------------------------------------------------------------

  nom(h) {
    return this.lus.get(h) ?? this.noms.get(h) ?? `#${h}`;
  }

  /** Une valeur du jeu, écrite comme un calcul. */
  valeur(x) {
    if (x === undefined || x === null) return null;
    if (typeof x !== "object") return x;
    if (!x.IsDynamic) return x.FixedValue ? (x.FixedValue.Value ?? 0) : (x.Value ?? 0);
    const e = x.PostfixExpr ?? {};
    const code = Buffer.from(e.OpCodes ?? "", "base64");
    const pile = [];
    for (let i = 0; i < code.length; i++) {
      const o = code[i];
      if (o === 0) pile.push([String(arrondi(e.FixedValues[code[++i]]?.Value ?? 0)), 9]);
      else if (o === 1) pile.push([this.nom(e.DynamicHashes[code[++i]]), 9, e.DynamicHashes[code[i]]]);
      else if (OPS[o]) {
        const [b, a] = [pile.pop(), pile.pop()];
        const op = OPS[o], r = RANG[op];
        if (!a || !b) return "?";
        const g = a[1] < r ? `(${a[0]})` : a[0];
        const d = b[1] < r || (b[1] === r && (op === "-" || op === "/")) ? `(${b[0]})` : b[0];
        pile.push([`${g} ${op} ${d}`, r]);
      } else if (o === 6) { const [b, a] = [pile.pop(), pile.pop()]; pile.push([`mod(${a[0]}, ${b[0]})`, 9]); }
      else if (o === 14) { const a = pile.pop(); pile.push([`-${a[1] < 9 ? `(${a[0]})` : a[0]}`, 3]); }
      else if (o === 16) {
        const n = code[++i];
        const args = pile.splice(-n).map((a) => a[0]);
        const f = pile.pop();
        pile.push([`${FONCTIONS.get(f?.[2]) ?? f?.[0]}(${args.join(", ")})`, 9]);
      } else if (COMPARE[o] && pile.length > 1) { const [b, a] = [pile.pop(), pile.pop()]; pile.push([`${a[0]} ${COMPARE[o]} ${b[0]}`, 0]); }
      else if (o === 13 && pile.length > 2) { const [c, b, a] = [pile.pop(), pile.pop(), pile.pop()]; pile.push([`(${a[0]} ? ${b[0]} : ${c[0]})`, 9]); }
      else if (o === 17) break;
      else { this.manques.set(`opération ${o} : ${[...code]}`, 1); pile.push([`?${o}`, 9]); }
    }
    const r = pile.at(-1)?.[0] ?? "0";
    return /^-?[\d.]+$/.test(r) ? Number(r) : r;
  }

  // ---- Cibles et conditions --------------------------------------------------------------

  cible(t, ctx, prof = 0) {
    if (!t) return ctx?.defaut ?? "porteur";
    if (typeof t === "string") return t;
    const ty = court(t.$type);
    if (ty === "TargetAlias") {
      const a = txt(t.Alias);
      if ((a === "ParamEntity" || a === "TemplateParamEntityList") && ctx?.autre) return ctx.autre;
      if (CIBLES[a]) return CIBLES[a];
      const d = this.alias.get(a);
      if (d && prof < 4) {
        const corps = d.TargetType ?? d.Target ?? d.Config ?? d.TargetConfig ?? d;
        if (corps?.$type) return this.cible(corps, ctx, prof + 1);
      }
      return a.split(/\s*([+-])\s*/).map((m) => {
        const [racine, ...suite] = m.split(".");
        return [CIBLES[racine] ?? racine, ...suite].join(".");
      }).join(" ").trim();
    }
    if (ty === "TargetSequence" || ty === "TargetConcat") {
      const l = t.Sequence ?? t.TargetList ?? t.Targets ?? t.TargetTypeList ?? Object.values(t).find(Array.isArray) ?? [];
      return l.map((x) => this.cible(x, ctx, prof + 1)).join(ty === "TargetConcat" ? " + " : " > ");
    }
    if (ty === "TargetFilter") return `[${this.condition(t.Predicate, { ...ctx, autre: "x" })}]`;
    if (ty === "TargetFetchPartner") return `partenaire(${txt(t.PartnerType) || ""})`;
    if (ty === "TargetFetchCaster") return "lanceur";
    const reste = Object.entries(t).filter(([c]) => c !== "$type").map(([c, v]) => `${c}=${this.simple(v, ctx)}`);
    return `${ty.replace(/^Target/, "")}(${reste.join(", ")})`;
  }

  simple(v, ctx) {
    if (v === null || v === undefined) return "";
    if (typeof v !== "object") return String(v);
    if (Array.isArray(v)) return v.map((x) => this.simple(x, ctx)).join("|");
    if ("IsDynamic" in v || "FixedValue" in v) return String(this.valeur(v));
    if (v.$type) return /^By/.test(court(v.$type)) ? this.condition(v, ctx) : this.cible(v, ctx);
    if ("Hash" in v) return this.nom(v.Hash);
    if ("DamageType" in v) return v.DamageType;
    return String(txt(v) || JSON.stringify(v));
  }

  condition(p, ctx) {
    if (!p) return "";
    const t = court(p.$type);
    const non = p.Inverse ? "!" : "";
    const qui = (d) => this.cible(p.TargetType, { ...ctx, defaut: d ?? ctx?.defaut });
    const comp = () => ({ Equal: "==", GreaterEqual: ">=", Greater: ">", LessEqual: "<=", Less: "<", NotEqual: "!=" })[p.CompareType ?? "Equal"] ?? p.CompareType;
    const val = (x) => this.simple(x, ctx);
    switch (t) {
      case "ByAnd": case "ByAny": {
        const l = uniq((p.PredicateList ?? []).map((x) => this.condition(x, ctx)).filter(Boolean));
        if (!l.length) return "";
        const s = l.map((x) => (/ (&&|\|\|) /.test(x) ? `(${x})` : x)).join(t === "ByAnd" ? " && " : " || ");
        return non ? `!(${s})` : s;
      }
      case "ByNot": return `!(${this.condition(p.Predicate ?? p.PredicateList?.[0], ctx)})`;
      case "ByRankActivated": {
        const r = val(p.TriggerKey);
        return `${non}${/^ExRank/.test(r) ? "ex()" : `e(${Number(r.replace(/\D/g, "")) || r})`}`;
      }
      case "BySkillPointActivated": return `${non}${/^PointB\d$/.test(p.PointTriggerKey) ? `tr(${p.PointTriggerKey.slice(-1)})` : `trace(${val(p.PointTriggerKey)})`}`;
      case "ByIsContainModifier": return `${non}has(${qui()}, ${val(p.ModifierName)})${p.CasterFilter ? ".du(lanceur)" : ""}`;
      case "ByContainBehaviorFlag": return `${non}flag(${qui()}, ${[p.Flag, ...(p.Flags ?? [])].filter(Boolean).map(val).join("|")})`;
      case "ByAttackType": return `${non}type(${(p.AttackTypes ?? [p.AttackType ?? "Normal"]).map((x) => TYPES[x] ?? x).join("|")})`;
      case "ByCurrentSkillType": return `${non}action(${p.SkillType ?? "Normal"})`;
      case "ByCurrentSkillName": return `${non}competence(${val(p.SkillName ?? p.SkillNames ?? p.SkillTriggerKey)})`;
      case "ByCharacterDamageType": return `${non}element(${qui()}, ${val(p.DamageType ?? "Physical")})`;
      case "ByHasStanceWeak": return `${non}faible(${qui()}, ${val(p.WeakType ?? p.StanceWeakType ?? "")})`;
      case "ByCompareDynamicValue": return `${non}${val(p.DynamicKey)} ${comp()} ${this.valeur(p.CompareValue) ?? 0}`;
      case "ByCompareModifierValue": return `${non}${p.ValueType === "Layer" ? "cumuls" : "duree"}(${qui()}, ${val(p.ModifierName) || "cet état"}) ${comp()} ${this.valeur(p.CompareValue) ?? 0}`;
      case "ByCompareHPRatio": return `${non}pv(${qui()}) ${comp()} ${this.valeur(p.CompareValue) ?? 0}`;
      case "ByCompareAbilityProperty": return `${non}${facteurStat(p.Property)}(${qui()}) ${comp()} ${this.valeur(p.CompareValue ?? p.CompareValue1) ?? 0}`;
      case "ByCompareTarget": return `${non}${this.cible(p.TargetType ?? p.Target1 ?? p.FirstTargetType, ctx)} == ${this.cible(p.CompareTargetType ?? p.CompareTarget ?? p.Target2 ?? p.SecondTargetType, ctx)}`;
      case "ByRandomChance": return `${non}chance ${this.valeur(p.Chance ?? p.RandomChance) ?? 0}`;
      case "ByTargetTeam": return `${non}camp(${qui()}, ${p.Team === "TeamDark" ? "ennemi" : p.Team === "TeamNeutral" ? "neutre" : "allié"})`;
      case "ByAvatarBaseType": return `${non}voie(${qui()}, ${val(p.AvatarBaseType ?? p.BaseType)})`;
      case "ByTargetAliveState": case "ByHaveEnemyAlive": case "ByIsAutoBattle": case "ByCompareWaveCount": case "ByCurrentAudioLanguage": if (t !== "ByCompareWaveCount") return ""; 
      // falls through
      default: {
        if (estAffichage(t)) return "";
        const reste = Object.entries(p).filter(([c]) => !["$type", "Inverse"].includes(c)).map(([c, v]) => (c === "CompareType" ? comp() : c === "TargetType" ? this.cible(v, ctx) : `${this.simple(v, ctx)}`));
        return `${non}${t.replace(/^By(Compare|Is)?/, "")}(${reste.filter(Boolean).join(", ")})`;
      }
    }
  }

  // ---- Parcours ----------------------------------------------------------------------------

  pousser(carte, cle, v) {
    if (!carte.has(cle)) carte.set(cle, []);
    const l = carte.get(cle);
    if (!l.some((x) => JSON.stringify(x) === JSON.stringify(v))) l.push(v);
  }

  /** Où l'on est : capacité ou état, événement, conditions. */
  lieu(ctx) {
    const o = {};
    if (ctx.capacite) o.par = ctx.capacite;
    if (ctx.etat) o.etat = ctx.etat;
    if (ctx.moment) o.quand = ctx.moment;
    const si = uniq(ctx.si.filter(Boolean));
    if (si.length) o.si = si;
    return o;
  }

  suivre(l, ctx) {
    for (const x of Array.isArray(l) ? l : l ? [l] : []) this.instruction(x, ctx);
  }

  instruction(x, ctx) {
    if (!x || typeof x !== "object") return;
    const t = court(x.$type);
    const sous = (plus) => ({ ...ctx, ...plus });
    const v = (y) => this.valeur(y);
    switch (t) {
      case "PredicateTaskList": {
        const c = this.condition(x.Predicate, ctx);
        this.suivre(x.SuccessTaskList, sous({ si: [...ctx.si, c] }));
        this.suivre(x.FailedTaskList, sous({ si: [...ctx.si, c && (/^!\S+$/.test(c) ? c.slice(1) : `!(${c})`)] }));
        return;
      }
      case "Retarget": case "RetargetList":
        this.suivre(x.TaskList, sous({ autre: this.cible(x.TargetType, ctx) }));
        this.suivre(x.FailedTaskList, ctx);
        return;
      case "IncludeTaskListTemplate": {
        const n = txt(x.Name);
        const s = this.suites.get(n) ?? this.lecteur.global.suites.get(n);
        if (!s || ctx.prof > 12 || estAffichage(n)) return;
        for (const [c, y] of Object.entries(x.DynamicValues ?? {})) this.definir(c, v(y), ctx);
        this.suivre(s.TaskList ?? s.OnStart ?? s.Tasks, sous({ prof: ctx.prof + 1, ...(x.ParamTarget ? { autre: this.cible(x.ParamTarget, ctx) } : {}) }));
        // Suites données au modèle, qu'il joue sur la cible qu'il choisit (« Bounce » : au hasard).
        const parmi = x.ParamTarget ? this.cible(x.ParamTarget, ctx) : ctx.autre;
        const visee = parmi && /Bounce|Random/.test(n) ? `au hasard(${parmi})` : parmi;
        for (const q of Object.values(x.TemplateParamSequences ?? {})) this.suivre(q.TaskList ?? q, sous({ prof: ctx.prof + 1, ...(visee ? { autre: visee } : {}) }));
        return;
      }
      case "TriggerAbility": case "TurnInsertAbility": {
        const n = txt(x.AbilityName);
        for (const [c, y] of Object.entries(x.DynamicValues ?? {})) this.definir(c, v(y), ctx);
        for (const o of ctx.origines) this.pousser(this.appels, n, o);
        if (t === "TurnInsertAbility") this.agir("insère", { quoi: n, sur: this.cible(x.AbilityTarget, ctx) }, ctx);
        this.capacite(n, ctx.origines, ctx.prof + 1);
        return;
      }
      case "AddModifier": {
        const n = txt(x.ModifierName);
        if (!n) return;
        const site = { ...this.lieu(ctx), sur: this.cible(x.TargetType, ctx) };
        const vals = {};
        for (const [c, y] of Object.entries(x.DynamicValues ?? {})) if (c !== "$type" && y && typeof y === "object" && ("IsDynamic" in y || "FixedValue" in y)) vals[c] = v(y);
        if (Object.keys(vals).length) site.valeurs = vals;
        if (x.LifeTime) site.duree = v(x.LifeTime);
        if (x.Chance) site.chance = v(x.Chance);
        if (x.MaxLayer) site.max = v(x.MaxLayer);
        if (x.LayerAddWhenStack) site.gagne = v(x.LayerAddWhenStack);
        if (x.Count) site.compte = v(x.Count);
        if (x.LifeStepImmediately) site.immediat = true;
        if (x.InheritCaster) site.herite = true;
        site.de = ctx.origines;
        this.poser(n, site, txt(x.ReferenceModifierName));
        this.suivre(x.SuccessTaskList, sous({ si: [...ctx.si, "posé"] }));
        this.suivre(x.FailTaskList, sous({ si: [...ctx.si, "résisté"] }));
        return;
      }
      case "RemoveModifier": case "RemoveSelfModifier": {
        const n = t === "RemoveSelfModifier" ? ctx.etat : txt(x.ModifierName);
        if (n) this.pousser(this.retraits, n, { ...this.lieu(ctx), ...(x.TargetType ? { sur: this.cible(x.TargetType, ctx) } : {}) });
        return;
      }
      case "StackProperty": {
        const [f, el] = facteur(x.Property);
        this.effet(ctx, { f, ...(el ? { el } : {}), v: v(x.PropertyValue) ?? 0, sur: this.cible(x.TargetType, ctx), ...(ctx.moment === "OnStack" ? {} : { quand: ctx.moment }) });
        return;
      }
      case "ModifyDamageData": {
        const cote = COTE[ctx.moment] ?? ctx.moment;
        for (const [c, y] of Object.entries(x)) {
          if (c === "$type") continue;
          const [f, el] = facteur(c);
          const e = { f, ...(el ? { el } : {}), v: typeof y === "object" ? v(y) : y, cote };
          // Sur l'attaquant ou sur la cible du coup : le nom du champ le dit, le porteur est l'autre indice.
          e.champ = c.split("_")[0] === "Defender" ? "ennemi" : "attaquant";
          this.effet(ctx, e);
        }
        return;
      }
      case "SetDynamicValue": this.definir(txt(x.DynamicKey), v(x.Value), ctx); return;
      case "SetDynamicValueByAddValue": this.definir(txt(x.DynamicKey), `+= ${v(x.AddValue ?? x.Value)}${x.Max ? ` max ${v(x.Max)}` : ""}`, ctx); return;
      case "SetDynamicValueByProperty": this.definir(txt(x.DynamicKey), `${facteurStat(x.Value)}(${this.cible(x.ReadTargetType, ctx)})`, ctx); return;
      case "SetDynamicValueByModifierValue":
        this.definir(txt(x.DynamicKey), `${{ Layer: "cumuls", MaxLayer: "cumuls max", LifeTime: "duree", CurrentShield: "bouclier" }[x.ValueType] ?? "duree"}(${this.cible(x.ReadTargetType ?? x.TargetType, ctx)}, ${txt(x.ModifierName) || "cet état"})${x.Multiplier ? ` * ${v(x.Multiplier)}` : ""}`, ctx);
        return;
      case "SetDynamicValueByCharacterCount": this.definir(txt(x.DynamicKey), `nombre(${this.cible(x.TargetType ?? x.ReadTargetType, ctx)})`, ctx); return;
      case "SetDynamicValueByCopying": this.definir(txt(x.ToDynamicKey ?? x.DynamicKey), txt(x.FromDynamicKey), ctx); return;
      case "SetDynamicValueByHPRatio": this.definir(txt(x.DynamicKey), `pv(${this.cible(x.ReadTargetType, ctx)})`, ctx); return;
      case "SetModifierValue": this.definir(`${x.ValueType === "Layer" ? "cumuls" : "duree"}(${this.cible(x.TargetType, ctx)}, ${txt(x.ModifierName) || "cet état"})`, `${x.ModifyFunction === "Add" ? "+= " : ""}${v(x.ModifyValue ?? x.Value)}`, ctx); return;
      case "DamageByAttackProperty": this.frapper(x, ctx); return;
      case "HealHP": this.agir("soin", { sur: this.cible(x.TargetType, ctx), base: { HealByHealerMaxHP: "pv(soigneur)", HealByTargetMaxHP: "pv(cible)", HealByHealerDefence: "def(soigneur)", HealByHealerAttack: "atk(soigneur)", HealByTargetLostHP: "pv perdus(cible)", HealByBaseValue: "fixe" }[x.FormulaType] ?? x.FormulaType ?? "atk(soigneur)", pct: v(x.HealPercentage), plus: v(x.ModifyValue) }, ctx); return;
      case "InitShield": this.agir("bouclier", { sur: this.cible(x.TargetType, ctx), base: { ShieldByCasterAttack: "atk(lanceur)", ShieldByCasterDefence: "def(lanceur)" }[x.FormulaType] ?? x.FormulaType ?? "fixe", pct: v(x.ShieldPercentage), plus: v(x.ShieldValue) }, ctx); return;
      case "ModifySPNew": this.agir("énergie", { sur: this.cible(x.TargetType, ctx), v: v(x.AddValue), fixe: v(x.FixedAddValue), part: v(x.AddRatio), partFixe: v(x.FixedAddMaxSPRatio), pose: v(x.SetMaxSPRatio) }, ctx); return;
      case "ModifySP": this.agir("énergie", { sur: this.cible(x.TargetType, ctx), mode: x.ModifyFunction, v: v(x.ModifyValue) }, ctx); return;
      case "ModifyActionDelay": this.agir("action", { sur: this.cible(x.TargetType, ctx), v: v(x.AddNormalizedValue) }, ctx); return;
      case "SetActionDelay": this.agir("action", { sur: this.cible(x.TargetType, ctx), mode: "Set", v: v(x.Value ?? x.SetNormalizedValue ?? x.NormalizedValue) }, ctx); return;
      case "ModifyTeamBoostPoint": this.agir("pc", { mode: x.ModifyFunction, v: v(x.ModifyValue) }, ctx); return;
      case "DispelStatus": this.agir("purge", { sur: this.cible(x.TargetType, ctx), nombre: v(x.Numbers) ?? "tous", ...(x.Order ? { ordre: "dernier posé" } : {}), ...(x.BuffType ? { type: x.BuffType } : { type: "Debuff" }), ...(x.BehaviorFlags ? { flags: x.BehaviorFlags.map(txt) } : {}) }, ctx); return;
      case "LoseHPByRatio": this.agir("perte de PV", { sur: this.cible(x.TargetType, ctx), base: x.RatioType, v: v(x.Ratio), reste: v(x.Floor) }, ctx); return;
      default:
    }
    if (ACTIONS.has(t) || (t && !estAffichage(t) && !STRUCTURE.has(t) && !/^(By|Target)/.test(t))) {
      const champs = {};
      let listes = false;
      for (const [c, y] of Object.entries(x)) {
        if (c === "$type" || /Effect|Anim|UI|Camera|Display|Perform/.test(c)) continue;
        if (Array.isArray(y) && y.some((z) => z?.$type)) { listes = true; continue; }
        if (y && typeof y === "object" && !Array.isArray(y) && y.$type === undefined && !("IsDynamic" in y) && !("Value" in y) && !("Hash" in y) && !("FixedValue" in y)) continue;
        champs[c === "TargetType" ? "sur" : c] = this.simple(y, ctx);
      }
      if (!listes) this.agir(`script:${t}`, champs, ctx);
    }
    // Instruction inconnue : on lit quand même ce qu'elle contient.
    const dedans = (o, c2) => {
      for (const [c, y] of Object.entries(o)) {
        if (!y || typeof y !== "object" || /Predicate|Target|DisplayData|PreCheck/.test(c)) continue;
        const c3 = /^Fail/.test(c) ? { ...c2, si: [...c2.si, `sinon ${t}`] } : c2;
        if (Array.isArray(y)) for (const z of y) z?.$type ? this.instruction(z, c3) : z && typeof z === "object" && dedans(z, c3);
        else if (y.$type) this.instruction(y, c3);
        else dedans(y, c3);
      }
    };
    dedans(x, ctx);
  }

  definir(n, val, ctx) {
    if (!n) return;
    const si = uniq(ctx.si.filter(Boolean));
    this.pousser(this.variables, n, si.length ? { v: val, si } : { v: val });
  }

  agir(quoi, champs, ctx) {
    const a = { a: quoi };
    for (const [c, y] of Object.entries(champs)) if (y !== null && y !== undefined && y !== "") a[c] = y;
    Object.assign(a, this.lieu(ctx));
    a.de = ctx.origines;
    const cle = JSON.stringify(a);
    if (this.vus.has(cle)) return;
    this.vus.add(cle);
    this.actions.push(a);
  }

  frapper(x, ctx) {
    const p = x.AttackProperty ?? {};
    const v = (y) => this.valeur(y);
    const base = { ByMaxHP: "pv", ByElationDamage: "allégresse", ByBreakDamage: "rupture", ByDefence: "def", BySummonerMaxHP: "pv(maître)" }[p.FormulaType] ?? p.FormulaType ?? "atk";
    const part = v(p.HitSplitRatio) ?? 1;
    const a = { a: "dégâts", sur: this.cible(x.TargetType, ctx), type: p.AttackType ? (TYPES[p.AttackType] ?? p.AttackType) : null, el: this.simple(p.DamageType, ctx) || "lanceur", base, pct: v(p.DamagePercentage) ?? v(p.ElationDamagePercentage) ?? v(p.BreakDamagePercentage), plus: v(p.DamageValue), robustesse: v(p.StanceValue), nom: txt(p.CustomName ?? p.DamageCustomName) || null, tag: this.simple(p.DamageTagList ?? p.DamageTag, ctx) || null };
    for (const c of Object.keys(a)) if (a[c] === null || a[c] === undefined || a[c] === 0) delete a[c];
    Object.assign(a, this.lieu(ctx));
    a.de = ctx.origines;
    const cle = JSON.stringify(a);
    const deja = this.actions.find((y) => y.cle === cle);
    if (deja) deja.parts.push(part);
    else this.actions.push({ ...a, parts: [part], cle });
  }

  effet(ctx, e) {
    const si = uniq(ctx.si.filter(Boolean));
    const types = [];
    const reste = [];
    for (const c of si) {
      const m = c.match(/^type\(([^)]*)\)$/);
      if (m) types.push(m[1]);
      else reste.push(c);
    }
    const r = { ...e, ...(types.length ? { types: types.length === 1 ? types[0].split("|") : types } : {}), ...(reste.length ? { si: reste } : {}) };
    if (ctx.etat) this.pousser(this.effets, ctx.etat, r);
    else this.pousser(this.effets, `(${ctx.capacite})`, { ...r, de: ctx.origines });
  }

  poser(n, site, modele) {
    const m = this.modeles.get(n) ?? this.modeles.get(modele) ?? this.lecteur.global.etats.get(n) ?? this.lecteur.global.etats.get(modele);
    if (!m) return void this.manques.set(`état ${n}`, (this.manques.get(`état ${n}`) ?? 0) + 1);
    const avant = this.sites.get(n)?.length ?? 0;
    this.pousser(this.sites, n, site);
    const nouveau = uniq([...(this.origines?.get(n) ?? []), ...site.de]);
    this.origines ??= new Map();
    const ancien = this.origines.get(n) ?? [];
    if (avant && nouveau.length === ancien.length) return;
    this.origines.set(n, nouveau);
    this.lireEtat(n, m, nouveau, site);
  }

  lireEtat(n, m, origines) {
    // Relu quand son origine s'élargit : les anciennes lignes sont remplacées.
    this.actions = this.actions.filter((a) => a.etat !== n);
    for (const c of [...this.vus]) if (JSON.parse(c).etat === n) this.vus.delete(c);
    const ctx = (moment) => ({ etat: n, moment, si: [], origines, prof: 0 });
    for (const [t, s] of Object.entries(Array.isArray(m.TaskListTemplate) ? Object.fromEntries(m.TaskListTemplate.map((x) => [txt(x.Name), x])) : (m.TaskListTemplate ?? {}))) if (!this.suites.has(t)) this.suites.set(t, s);
    this.lireParametres(m.DynamicValues);
    // États attachés : posés tant que celui-ci dure (« halo »), ou par lui.
    for (const q of m.AdditionConfig?.SubModifierList ?? []) {
      const c0 = { ...ctx(q.IsHaloStatus ? "tant que présent" : "OnStack"), defaut: "porteur" };
      const c = this.condition(q.Predicate, { ...c0, autre: "chacun" });
      this.instruction({ ...q, $type: "AddModifier", ModifierName: q.Name ?? q.ModifierName }, { ...c0, si: [c] });
    }
    for (const c of m._CallbackList ?? []) this.suivre(c.CallbackConfig, ctx(c.Event));
    for (const p of m.OnAbilityPropertyChange ?? []) for (const r of p.Ranges ?? []) {
      const b = [r.Min && `>= ${this.valeur(r.Min)}`, r.Max && `<= ${this.valeur(r.Max)}`].filter(Boolean).join(" et ");
      const c = b && `${facteurStat(p.Property)}(porteur) ${b}`;
      this.suivre(r.OnEnterRange, { ...ctx("stat"), si: [c] });
      this.suivre(r.OnExitRange, { ...ctx("stat"), si: [c && `!(${c})`] });
      this.suivre(r.OnChange ?? r.OnUpdate, { ...ctx("stat"), si: [c] });
    }
    for (const c of ["OnDynamicValueChange", "OnElationPointChange"]) for (const p of m[c] ?? []) {
      this.suivre(p.TaskList ?? p.OnChange, ctx(`${c}`));
      for (const r of p.Ranges ?? []) {
        const b = [r.Min && `>= ${this.valeur(r.Min)}`, r.Max && `<= ${this.valeur(r.Max)}`].filter(Boolean).join(" et ");
        const s = `${p.DynamicKey || p.Key ? this.simple(p.DynamicKey ?? p.Key) : "panache"} ${b}`;
        this.suivre(r.OnEnterRange, { ...ctx("variable"), si: [s] });
        this.suivre(r.OnExitRange, { ...ctx("variable"), si: [`!(${s})`] });
        this.suivre(r.OnChange ?? r.OnUpdate, { ...ctx("variable"), si: [s] });
      }
    }
  }

  capacite(n, origines, prof = 0) {
    const a = this.capacites.get(n);
    if (!a || prof > 12 || /_Camera$/.test(n)) return;
    this.faites ??= new Map();
    const deja = this.faites.get(n) ?? [];
    const o = uniq([...deja, ...origines]);
    if (deja.length === o.length) return;
    this.faites.set(n, o);
    this.actions = this.actions.filter((x) => x.par !== n);
    for (const c of [...this.vus]) if (JSON.parse(c).par === n) this.vus.delete(c);
    for (const [t, s] of Object.entries(Array.isArray(a.TaskListTemplate) ? Object.fromEntries(a.TaskListTemplate.map((x) => [txt(x.Name), x])) : (a.TaskListTemplate ?? {}))) if (!this.suites.has(t)) this.suites.set(t, s);
    for (const [moment, l] of [["", a.OnStart], ["OnAdd", a.OnAdd], ["interrompu", a.OnInsertAbort]]) this.suivre(l, { capacite: n, moment, si: [], origines: o, prof });
  }

  /**
   * Valeurs possibles d'un calcul, une fois ses variables remplacées par ce que chaque pose
   * leur donne : une variable d'état vient de la pose, elle-même parfois faite par un autre état.
   */
  resoudre(expr, etat, prof = 0) {
    if (typeof expr !== "string") return [expr];
    if (!etat || prof > 6) return [expr];
    const locales = new Set(expr.match(/(?<![\w$#.])[A-Za-z_]\w*(?!\w*\()/g) ?? []);
    if (!locales.size) return [expr];
    const out = [];
    for (const p of this.sites.get(etat) ?? []) {
      const vals = Object.entries(p.valeurs ?? {}).filter(([c]) => locales.has(c));
      if (!vals.length) continue;
      let combis = [expr];
      for (const [c, x] of vals) {
        const re = new RegExp(`(?<![\\w$#.])${c}(?!\\w)`, "g");
        const dedans = p.etat && p.etat !== etat ? this.resoudre(x, p.etat, prof + 1) : [x];
        combis = combis.flatMap((e) => dedans.map((d) => e.replace(re, () => (typeof d === "string" && / /.test(d) && e !== c ? `(${d})` : String(d)))));
      }
      out.push(...combis);
    }
    const l = uniq(out).map((e) => (/^-?[\d.]+$/.test(e) ? Number(e) : e));
    return l.length ? l.slice(0, 12) : [expr];
  }

  // ---- Fiche --------------------------------------------------------------------------------

  fiche() {
    for (const [n, o] of this.racines) this.capacite(n, [o]);
    // Capacités que rien n'appelle dans les tables (comptes à rebours, événements) : lues quand même.
    for (const n of this.capacites.keys()) if (!this.faites?.has(n) && !/_Camera/.test(n)) this.capacite(n, ["?"]);
    const etats = {};
    const noms = uniq([...this.sites.keys(), ...this.effets.keys()]);
    for (const n of noms) {
      const m = this.modeles.get(n) ?? this.lecteur.global.etats.get(n) ?? this.modeles.get(this.sites.get(n)?.[0]?.modele) ?? {};
      const st = this.lecteur.statuts.get(n);
      const effets = this.effets.get(n) ?? [];
      const e = {};
      if (st) {
        e.type = st.StatusType === "Buff" ? "bienfait" : st.StatusType === "Debuff" ? "malus" : "autre";
        if (st.CanDispel) e.purgeable = true;
      }
      const flags = (m.BehaviorFlagList ?? []).map(txt).filter(Boolean);
      if (flags.length) e.flags = flags;
      if (m.Stacking) e.cumul = m.Stacking;
      if (m.MaxLayer) e.max = this.valeur(m.MaxLayer);
      if (m.LayerAddWhenStack) e.gagne = this.valeur(m.LayerAddWhenStack);
      if (m.LifeTime) e.duree = this.valeur(m.LifeTime);
      if (m.Count) e.compte = this.valeur(m.Count);
      if (m.LifeStepMoment) e.baisse = m.LifeStepMoment === "ModifierPhase1End" ? "début de tour" : m.LifeStepMoment;
      if (this.sites.has(n)) e.poses = this.sites.get(n);
      if (this.retraits.has(n)) e.retraits = this.retraits.get(n);
      if (effets.length) e.effets = effets.map((x) => {
        const l = this.resoudre(x.v, n);
        return l.length === 1 ? { ...x, v: l[0] } : { ...x, v: l };
      });
      etats[n] = e;
    }
    const lire = (a) => {
      if (!a.etat) return a;
      for (const c of ["v", "pct", "plus", "part", "fixe", "robustesse", "nombre"]) if (typeof a[c] === "string") { const l = this.resoudre(a[c], a.etat); a[c] = l.length === 1 ? l[0] : l; }
      return a;
    };
    return { etats, actions: this.actions.map(({ cle, ...a }) => lire(a)), variables: Object.fromEntries(this.variables), manques: Object.fromEntries(this.manques) };
  }
}

const arrondi = (x) => (typeof x === "number" ? Number(x.toPrecision(7)) : x);
/** Stat lue par une condition ou une conversion. */
export function facteurStat(p) {
  if (!p) return "?";
  const c = { MaxHP: "pv.max", CurrentHP: "pv.actuels", CurrentSP: "energie", CurrentSpecialSP: "jauge", MaxSpecialSP: "jauge.max", Attack: "atk", Defence: "def", Speed: "vit", CurrentStance: "robustesse", MaxStance: "robustesse.max" };
  return c[p] ?? facteur(String(p))[0];
}
