// Comportement des ennemis : lit les scripts du jeu (décisions, capacités, états)
// et les réduit à ce qui change le combat (src-tauri/catalogue/comportements.json).
//
// Rien n'est écrit boss par boss : l'app possède un lecteur de ces scripts
// (crates/station-core/src/combat/book, combat/engine/foes). Un nouveau boss arrive donc avec son
// comportement. Une règle que le lecteur ne connaît pas est gardée telle quelle,
// pour que l'app puisse dire ce qu'elle ne reproduit pas.
//
// Forme : chaque instruction du jeu devient un tableau [nom, { champs }], une cible
// une chaîne « @Nom » ou un tableau, une formule { x: [...] } en notation postfixée
// où « #n » désigne une variable. Les noms de variables sont remplacés par leur
// empreinte, comme dans le jeu.

/** Fichiers de scripts où chercher les capacités d'un ennemi, d'après son fichier de configuration. */
export const candidats = (json) => {
  const base = json.replace(/\.json$/, "");
  const [souche, suite = ""] = base.split("_Config");
  const l = [`${souche}_Ability`, `${souche}_Ability${suite}`, `${souche}${suite}_Ability`];
  const m = souche.match(/^(.*_\d\d)(_.*)?$/);
  if (m) l.push(`${m[1]}_Ability`, `${m[1]}_Ability${m[2] ?? ""}`, `${m[1]}_Ability_IF`, `${m[1]}_IF_Ability`, `${m[1]}_Ability_RL`, `${m[1]}_Ability_IFEX`, `${m[1]}_IFEX_Ability`, `${m[1]}_IF_02_Ability`);
  return [...new Set(l)];
};

/** Instructions d'affichage : caméra, sons, animations, interface. */
const AFFICHAGE = new RegExp(
  [
    "Effect", "Anim", "Camera", "Visib", "BGM", "Sound", "Audio", "(^|[a-z])UI", "LookAt", "Blur", "Perform(Finish|Delay|Start)?$",
    "Timeline", "HUD", "Dialog", "Achievement", "Attachment", "Simulation", "Light(ing)?$", "ScaleChar", "DebugLog", "Shader",
    "Alert", "Screen", "Somato", "Emotion", "WaitSecond", "TimeSlow", "MoveTo", "Follow", "TeamRoot", "Formation(ByPos|Asset|Offset)?$",
    "MessageP", "FloatMessage", "WaitParallel", "Projectile", "BattleUI", "CharacterReaction", "Radial", "LevelStage", "Weapon",
    "Bone", "Material", "Voice", "Vibr", "LightTeamCenter", "ViewMode", "AimAt", "AimTarget", "InfoBar", "EnergyBar", "StatusDesc",
    "ComfortZone", "EntityPosition", "AlwaysIdle", "BossHead", "BossInfo", "AttachPoint", "CustomLocation", "SaveModel", "SkipDead",
    "CustomString", "Preload", "TimeStamp", "ClientOnly", "GlobalDynamicOffset", "OverrideNameForStatus", "ActionBar", "Model",
    "BattleEventButton", "Rotat", "Yaw", "LevelPerform", "PlayVideo", "Subtitle", "Billboard", "Texture", "Mesh", "Skybox", "Weather",
  ].join("|"),
);
/** Instructions que l'expression ci-dessus attrape à tort. */
const UTILES = new Set([
  "SetTargetTeamLocation", "RemoveEntityFromTeamFormation", "AddEntityToTeamFormation", "TargetMapTeamFormation", "TargetSortByFormation",
  "ByCompareSomatoType", "ByCharacterSomatoWidthType", "ModifierAddEffectHit", "TargetFetchAimAtTargetList", "TargetFetchProjectileHitEntity",
]);
export const estAffichage = (t) => !UTILES.has(t) && AFFICHAGE.test(t);

/**
 * Instructions dont le nom est masqué dans la source, avec le sens déduit de leur
 * usage. Ces noms changent à chaque version du jeu : une entrée périmée ne gêne
 * pas, et une instruction absente d'ici est signalée comme non reproduite.
 * `null` : affichage.
 */
const MASQUEES = {
  JDOLDFECMPL: (c) => ["ModifyPunchline", { Value: c.AJHHCOHFIFA }],
  BIEFKHPDHPI: (c) => [
    "SetDynamicValueByProperty",
    { DynamicKey: `#${empreinteCle(c.FHLJGDGMMHK)}`, ReadTargetType: c.OLPAJJAEEHH, Value: c.IMOPHAJMIFO ?? "MaxHP" },
  ],
  DIHCJLDIMNA: (c) => [
    "SetDynamicValueByElationPoint",
    { DynamicKey: `#${empreinteCle(c.FHLJGDGMMHK)}`, ...(c.AMEKHLANFKP ? { ContextScope: c.AMEKHLANFKP } : {}) },
  ],
  // Condition : l'action insérée est une comicompétence.
  IMNNDJAAKBC: (c) => ["ByIsElationSkillInsert", c],
  ...Object.fromEntries(
    [
      "PBEMMHIOJBO", "EONGCCMIMIJ", "FFHMNHPIJNH", "LHOKPKHEBIK", "IKAHOOLKHDN", "HGHNFLIFOGP", "PGFAJJBCMDK", "FJLJAAFGCBN",
      "OPBLGCPAKKI", "FBCGHKLKHJN", "MFHGBPDJJPE", "MJAPKPPJNLF", "IFHFADIDGGD",
    ].map((n) => [n, null]),
  ),
};

/** Champs qui nomment une variable. */
const VARIABLES = new Set([
  "DynamicKey", "Key", "FromDynamicKey", "ToDynamicKey", "MonsterIDFromCustomValue", "CustomValueKey", "MaxDynamicKey",
]);
/** Champs sans effet sur le combat. */
const INUTILES = new Set([
  "$type", "UIConfig", "DisplayData", "HitAnimation", "HitEffect", "PerformTime", "MuteAllVisualEffect", "ShowUIMessageInternalTime",
  "CustomOffset", "IsSkillPerform", "ShowInActionBar", "InitAnimStateName", "ApplyBehaviorFlagBindEffects", "AlignYawWithCaster",
  "PhaseAnimConfig", "ModifierAffectedPreshowConfig", "ShowText", "Projectile", "CancelRecoverAnim", "MuteHpChange", "AddPerformTime",
  "ScoreEvaluatorType", "DecisionName", "AttachPoint", "EffectPath", "TeamFormationOverride", "RefreshTeamLocation", "SkillPerformConfig",
]);

/** À augmenter quand la forme du fichier change ; voir BOOK_FORMAT dans combat/book. */
const FORMAT = 1;

/**
 * Écarts entre les scripts lus et le jeu filmé, corrigés un par un.
 * Roulette du Crâne divin de l'indulgence, combat filmé le 24 décembre 2026 : le
 * premier tir est annoncé « 1x DMG, 0% », le deuxième 2x, le troisième 4x. Le
 * compteur de tirs part donc de -1, ce que les scripts ne disent pas.
 * Le combat automatique du jeu abandonne au moindre risque qui tuerait un allié ;
 * un joueur accepte un petit risque, compté ici jusqu'à 15 %.
 */
function corriger(sortie) {
  const compteur = "#-2027692504", risque = "#-1054034435";
  const visiter = (x, f) => {
    if (x && typeof x === "object") {
      f(x);
      for (const y of Object.values(x)) visiter(y, f);
    }
  };
  for (const n of ["Monster_W5_Gluttony_00_Skill06_Phase02", "Monster_W5_Gluttony_00_Skill07_Phase02"]) {
    visiter(sortie.abilities[n], (x) => {
      if (x.ModifierName === "MMonster_W5_Gluttony_00_Part2_Game" && x.DynamicValues) x.DynamicValues[compteur] = -1;
    });
  }
  visiter(sortie.templates.BattleEvent_Monster_W5_Gluttony_00_Part2_Phase02, (x) => {
    if (x.DynamicKey === risque && x.CompareType === "Greater") x.CompareValue = 0.15;
  });
}

/** Empreinte d'un nom de variable, celle du jeu. */
export function empreinteCle(s) {
  let a = 5381;
  let b = 5381;
  for (let i = 0; i < s.length; i += 2) {
    a = (Math.imul(a, 33) ^ s.charCodeAt(i)) | 0;
    if (i + 1 < s.length) b = (Math.imul(b, 33) ^ s.charCodeAt(i + 1)) | 0;
  }
  return (a + Math.imul(b, 1566083941)) | 0;
}

const nom = (x) => (x && typeof x === "object" ? (x.Value ?? x.RawString ?? x.Name ?? "") : (x ?? ""));
const court = (t) => t.split(".").pop();
const cle = (x) => {
  if (x && typeof x === "object" && "Hash" in x) return `#${x.Hash}`;
  const s = nom(x);
  return s ? `#${empreinteCle(String(s))}` : null;
};

/** Fonctions que les formules appellent par leur empreinte. */
const FONCTIONS = new Map(["floor", "ceil", "round", "int", "abs", "min", "max", "clamp", "mod", "pow"].map((n) => [`#${empreinteCle(n)}`, n]));

/** Formule du jeu : opérations codées sur un octet, en notation postfixée. */
function formule(e) {
  const code = Buffer.from(e.OpCodes ?? "", "base64");
  // Chaque case de la pile garde les termes de son opérande.
  const pile = [];
  const applique = (n, op) => pile.push([...pile.splice(-n).flat(), op]);
  for (let i = 0; i < code.length; i++) {
    const o = code[i];
    if (o === 0) pile.push([Number(e.FixedValues[code[++i]]?.Value ?? 0)]);
    else if (o === 1) pile.push([`#${e.DynamicHashes[code[++i]]}`]);
    else if (o >= 2 && o <= 5) applique(2, "+-*/"[o - 2]);
    else if (o === 6) applique(2, "mod");
    else if (o === 14) applique(1, "neg");
    else if (o === 16) {
      const n = code[++i];
      const args = pile.splice(-n);
      const f = pile.pop()?.[0];
      pile.push([...args.flat(), FONCTIONS.get(f) ?? `?${f}`]);
    } else if (o === 17) break;
    else pile.push([`?${o}`]);
  }
  const out = pile.flat();
  return out.length === 1 && typeof out[0] === "number" ? out[0] : { x: out };
}

/** Réduit une valeur ; `undefined` si elle ne sert qu'à l'affichage. */
function reduire(x) {
  if (Array.isArray(x)) return x.map(reduire).filter((y) => y !== undefined);
  if (!x || typeof x !== "object") return x;
  if ("$type" in x) return instruction(x);
  if ("PostfixExpr" in x || "IsDynamic" in x || "FixedValue" in x) {
    return x.IsDynamic && x.PostfixExpr ? formule(x.PostfixExpr) : reduire(x.FixedValue ?? 0);
  }
  const k = Object.keys(x);
  if (k.length === 1 && k[0] === "Value" && typeof x.Value !== "object") return x.Value;
  if (k.length === 1 && k[0] === "RawString") return x.RawString;
  if (k.length === 1 && k[0] === "Hash") return `#${x.Hash}`;
  if (k.length === 1 && k[0] === "DamageType") return x.DamageType;
  return champs(x);
}

function champs(x) {
  const out = {};
  for (const [k, y] of Object.entries(x)) {
    if (INUTILES.has(k) || /^OnEffect|Camera|Effect(Path|List)|Anim(State|Name)/.test(k)) continue;
    if (VARIABLES.has(k)) {
      const c = cle(y);
      if (c) out[k] = c;
    } else if (k === "DynamicValues") {
      out[k] = variables(y);
    } else {
      const r = reduire(y);
      if (r !== undefined && !(Array.isArray(r) && !r.length && !/TaskList$/.test(k))) out[k] = r;
    }
  }
  return out;
}

/** Variables données à un état ou une capacité, par empreinte. */
function variables(y) {
  const out = {};
  for (const [k, z] of Object.entries(y ?? {})) {
    if (k === "Floats") {
      for (const [h, f] of Object.entries(z)) {
        const r = f.ReadInfo;
        if (r?.Type === "SkillParam") out[`#${h}`] = { p: [nom(r.TriggerKey), r.Index ?? 0] };
      }
    } else if (k !== "$type" && !["Strings", "Entities", "Ints", "Bools"].includes(k)) {
      out[/^#/.test(k) ? k : `#${empreinteCle(k)}`] = reduire(z);
    }
  }
  return out;
}

const vide = (l) => !l || (Array.isArray(l) && !l.length);

function instruction(x) {
  const t = court(x.$type);
  if (t === "TargetAlias") return `@${nom(x.Alias)}`;
  if (estAffichage(t) || MASQUEES[t] === null) return undefined;
  const c = champs(x);
  if (MASQUEES[t]) return MASQUEES[t](c);
  // Une condition qui ne menait qu'à de l'affichage ne sert plus à rien.
  if (t === "PredicateTaskList") {
    if (vide(c.SuccessTaskList)) delete c.SuccessTaskList;
    if (vide(c.FailedTaskList)) delete c.FailedTaskList;
    if (!c.SuccessTaskList && !c.FailedTaskList) return undefined;
  }
  if (["Retarget", "RetargetList", "LoopExecuteTaskList", "LoopExecuteTaskListWithInterval"].includes(t) && vide(c.TaskList) && vide(c.FailedTaskList)) return undefined;
  if (t === "SwitchCaseByAttackDamageType" || t === "SwitchCaseByDynamicValue") {
    c.CaseTaskList = (c.CaseTaskList ?? []).filter((y) => !vide(y.TaskList));
    if (!c.CaseTaskList.length && vide(c.DefaultTaskList)) return undefined;
  }
  return Object.keys(c).length ? [t, c] : [t];
}

function etat(m) {
  const ecouteurs = [];
  const cb = m._CallbackList ?? [];
  for (const c of cb) {
    const faire = reduire(c.CallbackConfig ?? []);
    if (faire.length) ecouteurs.push([nom(c.Event), c.Priority ?? 0, faire]);
  }
  const c = champs({ ...m, _CallbackList: undefined });
  delete c._CallbackList;
  delete c.TaskListTemplate;
  return { ...c, ...(ecouteurs.length ? { on: ecouteurs } : {}) };
}

function capacite(a) {
  const c = {};
  const t = a.TargetInfo?.TargetType;
  if (t) c.target = typeof t === "string" ? t : reduire(t);
  for (const [k, y] of Object.entries(a)) {
    if (!/^On[A-Z]/.test(k) || !Array.isArray(y)) continue;
    const l = reduire(y);
    if (l.length) c[k] = l;
  }
  if (a.DynamicValues) c.vars = variables(a.DynamicValues);
  return c;
}

/** Noms cités : capacités, états, listes d'instructions, cibles, invocations. */
function citations(x, vu) {
  if (Array.isArray(x)) {
    x.forEach((y) => citations(y, vu));
  } else if (x && typeof x === "object") {
    for (const [k, y] of Object.entries(x)) {
      if (/^(AbilityName|StageAbilityName|EntryAbility)$/.test(k) && typeof y === "string") vu.abilities.add(y);
      else if (/^ModifierName/.test(k) && typeof y === "string") vu.modifiers.add(y);
      // États maintenus autour du porteur d'un autre état.
      else if (k === "SubModifierList") {
        for (const z of [].concat(y)) {
          vu.modifiers.add(z.Name);
          vu.poses?.add(z.Name);
        }
        citations(y, vu);
      } else if (k === "ModifierNameList" || k === "ModifierNames") [].concat(y).forEach((z) => vu.modifiers.add(z));
      else citations(y, vu);
    }
    // IncludeTaskListTemplate
  } else if (typeof x === "string" && x[0] === "@") {
    for (const m of x.slice(1).split(/\s[-+|]\s/)) vu.alias.add(m.trim().split(".")[0]);
  }
  if (Array.isArray(x)) {
    if (x[0] === "IncludeTaskListTemplate") vu.templates.add(x[1]?.Name);
    if (x[0] === "CreateBattleEvent" && typeof x[1]?.EventID === "number") vu.events?.add(x[1].EventID);
    // Un état seulement testé peut appartenir à un ennemi absent : ce n'est pas un manque.
    if (x[0] === "AddModifier" && typeof x[1]?.ModifierName === "string") vu.poses?.add(x[1].ModifierName);
  }
}

/**
 * Comportement des ennemis demandés et de ceux qu'ils invoquent.
 *
 * `lire(chemin)` renvoie un fichier du dossier Config, ou null s'il n'existe pas.
 */
export async function comportements(ids, { monstres, modeles, attaques, evenements, apparences, gestes, lire, dire, arrondi }) {
  const v = (x) => (x && typeof x === "object" ? (x.Value ?? 0) : (x ?? 0));
  const cache = new Map();
  const fichier = (p) => {
    if (!cache.has(p)) cache.set(p, lire(p));
    return cache.get(p);
  };

  const communs = { modifiers: {}, abilities: {}, alias: {}, templates: {} };
  const ranger = (dans, f) => {
    if (!f) return;
    // Une capacité ou un état peut porter ses propres listes d'instructions.
    const listes = (l) => (l ?? []).forEach((x) => (dans.templates[x.Name] ??= x.TaskList));
    const etats = (l) => {
      for (const [k, m] of Object.entries(l ?? {})) {
        dans.modifiers[k] ??= m;
        listes(m.TaskListTemplate);
      }
    };
    for (const a of f.AbilityList ?? []) {
      dans.abilities[a.Name] ??= a;
      listes(a.TaskListTemplate);
      etats(a.Modifiers);
    }
    etats(f.GlobalModifiers ?? f.ModifierMap);
    for (const [k, m] of Object.entries(f.GlobalTargetAlias ?? {})) dans.alias[k] ??= m;
    listes(f.GlobalTemplates);
  };
  const globaux = ["Monster", "Monster2", "Common_Gluttony", "Common_Specific", "Common_Property", "Level", "Avatar"].map((n) => `GlobalModifier_${n}`);
  for (const n of [...globaux, "GlobalModifier"]) ranger(communs, await fichier(`ConfigGlobalModifier/${n}.json`));
  ranger(communs, await fichier("ConfigAbility/Monster/Monster_Common_Ability.json"));
  ranger(communs, await fichier("ConfigAbility/Common_Additional_Ability.json"));
  // Ombre apocalyptique : la barrière et la frénésie communes à tous ses boss.
  ranger(communs, await fichier("ConfigAbility/BattleEvent/StrongChallengeEX_Environment_Ability.json"));
  Object.assign(communs.alias, (await fichier("GlobalConfig/TargetAliasConfig.json"))?.AliasDict ?? {});
  for (const f of ["GlobalTaskListTemplate", "GlobalTaskTemplate"]) {
    const g = await fichier(`ConfigGlobalTaskListTemplate/${f}.json`);
    for (const m of g?.TaskListTemplate ?? g?.GlobalTemplates ?? []) communs.templates[m.Name] ??= m.TaskList;
  }

  /** Fichiers de capacités possibles pour un nom de capacité. */
  const parNom = (a) => {
    const m = a.match(/^M?(Monster_\w+?_\d\d)(_|$)/);
    const b = a.match(/^Boss_Cocolia_P(\d)/);
    const s = b ? `Monster_W1_CocoliaP${b[1]}_00` : m?.[1];
    return s ? [`${s}_Ability`, `${s}_Ability_IF`, `${s}_IF_Ability`, `${s}_Ability_IFEX`, `${s}_IFEX_Ability`, `${s}_Ability_RL`] : [];
  };

  const sortie = { monsters: {}, events: {}, abilities: {}, modifiers: {}, alias: {}, templates: {}, missing: [] };
  const manque = new Set();
  /** Deux variantes d'un même nom peuvent différer : la seconde reçoit un suffixe. */
  const deposer = (table, n, objet) => {
    const s = JSON.stringify(objet);
    for (let i = 0; ; i++) {
      const k = i ? `${n}~${i}` : n;
      if (!(k in table)) table[k] = objet;
      if (JSON.stringify(table[k]) === s) return k;
    }
  };

  /**
   * Intervenant qui n'est pas un ennemi : compte à rebours, choix laissé au
   * joueur, jauge du combat. Même forme qu'un ennemi.
   */
  const intervenant = async (id) => {
    const t = evenements.get(id);
    if (!t) return null;
    const lien = apparences.get(id)?.Config?.replace(/^Config\//, "");
    const conf =
      (lien ? await fichier(lien) : null) ??
      (await fichier(`ConfigCharacter/BattleEvent/Avatar_BattleEvent${id}_Config.json`)) ??
      (await fichier(`ConfigCharacter/BattleEvent/Avatar_MissionBattleEvent${id}_Config.json`)) ?? {};
    const ia = (await fichier(`ConfigAI/ComplexSkillAIGlobalGroup/BattleEvent/Avatar_BattleEvent${id}_ComplexSkillAI.json`))?.GroupsMap ?? {};
    const lots = gestes.filter((s) => Math.floor(s.SkillID / 100) === id);
    const params = Object.fromEntries(lots.map((s) => [s.SkillTriggerKey, (s.ParamList ?? []).map((y) => arrondi(v(y)))]));
    // Quand le jeu automatique préfère un choix à un autre.
    const quand = (s) =>
      (s.ComplexSkillAI?.Groups ?? []).flatMap((g) => ia[g.GroupName]?.Factors ?? []).flatMap((f) => {
        const k = f.Source?.DynamicValueKey;
        if (!k) return [];
        const refus = /Break$/.test(f.PostProcess?.$type ?? "");
        const x = refus ? v(f.PostProcess.CompareValue) : v(f.Mapper?.Ranges?.[0]?.xmax);
        return [[`#${empreinteCle(k)}`, x, refus ? 0 : 1]];
      });
    const skills = {};
    for (const s of conf.SkillList ?? []) {
      if (s.UseType === "Passive") continue;
      const w = quand(s);
      skills[s.Name] = {
        ability: s.EntryAbility, target: s.TargetInfo?.TargetType, type: s.SkillType ?? "Normal", use: s.UseType,
        name: dire(lots.find((l) => l.SkillTriggerKey === s.Name)?.SkillName),
        ...(s.TargetInfo?.TargetFilter ? { filter: reduire(s.TargetInfo.TargetFilter) } : {}),
        ...(w.length ? { when: w } : {}),
      };
    }
    const vars = {};
    for (const [k, y] of Object.entries(conf.CustomValues ?? {})) vars[`#${empreinteCle(k)}`] = v(y);
    for (const [h, f] of Object.entries(conf.DynamicValues?.Floats ?? {})) {
      const l = f.ReadInfo;
      vars[`#${h}`] = l?.Type === "SkillParam" ? (params[nom(l.TriggerKey)]?.[l.Index ?? 0] ?? 0) : 0;
    }
    const p = Object.fromEntries((t.OverrideProperty ?? []).map((x) => [x.PropertyType, v(x.Value)]));
    return {
      name: dire(lots[0]?.SkillName), desc: dire(t.ActionBarDescrptionText, (t.ParamList ?? []).map(v)),
      team: t.Team, kind: t.EventSubType,
      base: [p.BaseHP ?? 0, p.BaseAttack ?? 0, p.BaseSpeed ?? 0, p.MaxSP ?? 0],
      passives: [...(t.AbilityList ?? []), ...(conf.AbilityList ?? []), ...(conf.SkillList ?? []).filter((s) => s.UseType === "Passive").map((s) => s.EntryAbility)]
        .filter((a, i, l) => a && l.indexOf(a) === i && !/Camera|AutoCenter|^Avatar_Common_/.test(a)),
      skills, vars, params, list: (t.ParamList ?? []).map((y) => arrondi(v(y))),
    };
  };

  const file = [...ids];
  const vus = new Set(file);
  // Tout ce que définissent les fichiers des ennemis présents : un boss emprunte
  // parfois l'état d'un autre.
  const voisins = { modifiers: {}, abilities: {}, alias: {}, templates: {} };
  for (const id of ids) {
    const json = modeles.get(monstres.get(id)?.MonsterTemplateID)?.JsonConfig.split("/").pop();
    for (const f of json ? candidats(json) : []) ranger(voisins, await fichier(`ConfigAbility/Monster/${f}.json`));
  }
  while (file.length) {
    const id = file.shift();
    const m = monstres.get(id);
    const t = m && modeles.get(m.MonsterTemplateID);
    if (!t) continue;
    for (const s of m.SummonIDList ?? []) if (monstres.has(s) && !vus.has(s)) vus.add(s), file.push(s);
    const json = t.JsonConfig.split("/").pop();
    let conf = await fichier(`ConfigCharacter/Monster/${json}`);
    if (!conf) {
      manque.add(`config ${json}`);
      continue;
    }
    // Une variante ne redonne que ce qu'elle change de son modèle.
    for (let p = conf.ParentConfigPath, k = 0; p && k < 4; k++) {
      const base = (await fichier(p.replace(/^Config\//, ""))) ?? {};
      conf = {
        ...base, ...conf,
        CustomValues: { ...base.CustomValues, ...conf.CustomValues },
        DynamicValues: { Floats: { ...base.DynamicValues?.Floats, ...conf.DynamicValues?.Floats } },
      };
      p = base.ParentConfigPath;
    }
    const lib = { modifiers: {}, abilities: {}, alias: {}, templates: {} };
    for (const f of candidats(json)) ranger(lib, await fichier(`ConfigAbility/Monster/${f}.json`));

    // Paramètres des compétences, avec ceux que cette version de l'ennemi remplace.
    const params = {};
    const noms = {};
    const skills = m.SkillList.map((s) => attaques.get(s)).filter(Boolean);
    const change = new Map();
    for (const o of m.OverrideSkillParams ?? []) {
      const l = Object.values(o);
      change.set(l.find((y) => typeof y === "number"), l.find(Array.isArray) ?? []);
    }
    const infos = {};
    for (const s of skills) {
      const p = (s.ParamList ?? []).map((y) => arrondi(v(y)));
      (change.get(s.SkillID) ?? []).forEach((y, i) => v(y) !== -1 && (p[i] = arrondi(v(y))));
      params[s.SkillTriggerKey] = p;
      noms[s.SkillID] = s.SkillTriggerKey;
      infos[s.SkillTriggerKey] = {
        name: dire(s.SkillName),
        energy: v(s.SPHitBase),
        delay: v(s.DelayRatio ?? 1),
        cd: [s.AI_CD ?? 1, s.AI_ICD ?? 1],
        ...(s.DamageType ? { el: s.DamageType } : {}),
      };
    }
    const capas = {};
    for (const s of conf.SkillList ?? []) {
      if (s.UseType === "Passive") continue;
      const i = infos[s.Name] ?? {};
      capas[s.Name] = { ability: s.EntryAbility, target: s.TargetInfo?.TargetType, type: s.SkillType ?? "Normal", ...i };
    }

    // Variables de départ : celles du modèle, puis celles de cette version.
    const vars = {};
    for (const [k, y] of Object.entries(conf.CustomValues ?? {})) vars[`#${empreinteCle(k)}`] = v(y);
    for (const [h, f] of Object.entries(conf.DynamicValues?.Floats ?? {})) {
      const r = f.ReadInfo;
      vars[`#${h}`] = r?.Type === "SkillParam" ? (params[nom(r.TriggerKey)]?.[r.Index ?? 0] ?? 0) : 0;
    }
    for (const o of [...(m.CustomValues ?? []), ...(m.DynamicValues ?? [])]) {
      const [k, y] = Object.values(o);
      vars[`#${empreinteCle(String(k))}`] = v(y);
    }
    // Un boss à plusieurs phases part prêt à en changer : le jeu ne l'écrit pas dans toutes ses fiches.
    const pret = `#${empreinteCle("InsertCheck")}`;
    const ecrit = [conf.CustomValues ?? {}, ...(m.CustomValues ?? []).map((o) => ({ [Object.values(o)[0]]: 1 }))].some((o) => "InsertCheck" in o);
    if (conf.MaxMonsterPhase > 1 && !ecrit) vars[pret] = 1;
    // La liste des renforts est lisible par les règles sous huit clés qui se suivent
    // (même mot, chiffre 1 à 8 à la fin). Le mot est inconnu ; l'ordre se voit dans leurs empreintes.
    (m.SummonIDList ?? []).slice(0, 8).forEach((s, i) => (vars[`#${1509106745 + (i < 7 ? i + 1 : -8)}`] ??= s));
    for (const k of m.CustomValueTags ?? []) vars[`#${empreinteCle(k)}`] = 1;

    // Une phase peut avoir plus de PV ou de robustesse que la première.
    const part = (x) => (x?.IsDynamic ? vars[`#${x.PostfixExpr?.DynamicHashes?.[0]}`] || 1 : v(x ?? 1));
    const ampleurs = [];
    for (const p of conf.PhaseList ?? []) ampleurs[p.PhaseNum - 1] = [arrondi(part(p.PhaseMaxHPRatio)), arrondi(part(p.PhaseStanceRatio))];
    const bulk = Array.from(ampleurs, (x) => x ?? [1, 1]);

    // Décisions : règles pesées, ou simple enchaînement.
    const ia = await fichier((m.OverrideAIPath || t.AIPath || "").replace(/^Config\//, "") || "x");
    const suite = (l) => (l ?? []).map((o) => noms[v(Object.values(o)[0])]).filter(Boolean);
    const seq = suite(m.OverrideAISkillSequence).length ? suite(m.OverrideAISkillSequence) : suite(t.AISkillSequence);
    const regles = reduire(ia?.DecisionList ?? []);

    // Tout ce qui est atteint depuis les capacités de l'ennemi.
    const depart = new Set([
      ...(conf.AbilityList ?? []), ...(m.AbilityNameList ?? []),
      ...(conf.SkillAbilityList ?? []).flatMap((s) => s.AbilityList), ...(conf.SkillList ?? []).map((s) => s.EntryAbility).filter(Boolean),
    ].filter((a) => !/Camera/.test(a)));
    const vu = { abilities: new Set(depart), modifiers: new Set(), alias: new Set(), templates: new Set(), poses: new Set(), events: new Set() };
    citations(regles, vu);
    const absents = [];
    const noms2 = { abilities: {}, modifiers: {}, alias: {}, templates: {} };
    const fait = { abilities: new Set(), modifiers: new Set(), alias: new Set(), templates: new Set() };
    const compiler = {
      abilities: capacite, modifiers: etat,
      alias: (x) => reduire(x), templates: (x) => reduire(x ?? []),
    };
    const faits = {};
    for (let bouge = true; bouge; ) {
      bouge = false;
      for (const e of [...vu.events]) {
        if (faits[e]) continue;
        bouge = true;
        faits[e] = (await intervenant(e)) ?? {};
        // Un allié de passage range ses capacités à côté de sa fiche, pas avec les ennemis.
        const lien = apparences.get(e)?.Config?.match(/ConfigCharacter\/(Activity\/.*)_Config\w*\.json$/);
        if (lien) ranger(lib, await fichier(`ConfigAbility/${lien[1]}_Ability.json`));
        // Ce qui manquait est peut-être défini là : on cherche à nouveau.
        for (const a of absents.splice(0)) {
          const [genre, n] = a.split(" ");
          fait[genre].delete(n);
        }
        for (const a of [...(faits[e].passives ?? []), ...Object.values(faits[e].skills ?? {}).map((y) => y.ability)]) vu.abilities.add(a);
        citations(faits[e], vu);
      }
      for (const genre of Object.keys(fait)) {
        for (const n of [...vu[genre]]) {
          if (!n || fait[genre].has(n)) continue;
          fait[genre].add(n);
          bouge = true;
          if (genre === "abilities" && /Camera/.test(n)) continue;
          let d = lib[genre][n] ?? communs[genre][n];
          if (!d && (genre === "abilities" || genre === "modifiers")) {
            for (const f of parNom(n)) ranger(lib, await fichier(`ConfigAbility/Monster/${f}.json`));
            d = lib[genre][n] ?? voisins[genre][n];
          }
          if (!d) {
            absents.push(`${genre} ${n}`);
            continue;
          }
          const c = compiler[genre](d);
          citations(c, vu);
          const k = deposer(sortie[genre], n, c);
          if (k !== n) noms2[genre][n] = k;
        }
      }
    }
    for (const a of absents) {
      const [genre, n] = a.split(" ");
      if (genre === "templates" || (genre === "modifiers" && vu.poses.has(n)) || (genre === "abilities" && !depart.has(n))) manque.add(a);
    }
    const renomme = Object.fromEntries(Object.entries(noms2).filter(([, y]) => Object.keys(y).length));
    const toutes = [...(conf.SkillList ?? []).filter((s) => s.UseType === "Passive").map((s) => s.EntryAbility), ...(m.AbilityNameList ?? []), ...(conf.AbilityList ?? [])]
      .filter((a, i, l) => a && l.indexOf(a) === i && !/Camera/.test(a));
    const passives = toutes.filter((a) => !conf.AbilityList?.includes(a) || conf.SkillList?.some((s) => s.UseType === "Passive" && s.EntryAbility === a));
    const reserve = toutes.filter((a) => !passives.includes(a));
    sortie.monsters[id] = {
      name: dire(m.MonsterName) || String(id),
      template: m.MonsterTemplateID,
      group: t.TemplateGroupID ?? m.MonsterTemplateID,
      rank: ["Minion", "MinionLv2", "Elite", "LittleBoss", "BigBoss"].indexOf(t.Rank) + 1,
      delay: arrondi(v(t.InitialDelayRatio ?? 1)),
      ...(t.StanceCount > 1 ? { stances: t.StanceCount } : {}),
      phases: conf.MaxMonsterPhase ?? 1,
      ...(bulk.some((x) => x[0] !== 1 || x[1] !== 1) ? { bulk } : {}),
      ...(m.DebuffResist?.length ? { resist: Object.fromEntries(m.DebuffResist.map((r) => [r.Key, v(r.Value)])) } : {}),
      skills: capas,
      passives,
      // Capacités seulement déclarées : une règle les lancera plus tard.
      ...(reserve.length ? { stock: reserve } : {}),
      vars,
      params,
      ...(regles.length ? { ai: regles } : {}),
      ...(seq.length ? { sequence: seq } : {}),
      ...(m.SummonIDList?.length ? { summons: m.SummonIDList.filter((s) => monstres.has(s)) } : {}),
      ...(Object.keys(renomme).length ? { rename: renomme } : {}),
    };
    for (const [e, x] of Object.entries(faits)) {
      if (x.name === undefined) manque.add(`event ${e}`);
      else sortie.events[e] ??= { ...x, ...(Object.keys(renomme).length ? { rename: renomme } : {}) };
    }
  }
  corriger(sortie);
  // Alias que seul un autre ennemi définit (un boss et ses invocations se citent).
  const cites = { abilities: new Set(), modifiers: new Set(), alias: new Set(), templates: new Set() };
  citations(sortie, cites);
  for (const n of cites.alias) if (!(n in sortie.alias)) manque.add(`alias ${n}`);
  sortie.info = { format: FORMAT };
  sortie.missing = [...manque].sort();
  return sortie;
}
