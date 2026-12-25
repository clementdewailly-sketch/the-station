// Types du paquet de catalogue (miroir de station-core/src/catalogue.rs).

export interface PackInfo {
  format: number;
  lang: string;
  source: string;
  revision: string;
  built_at: number;
  fingerprint: string;
}

export interface Character {
  id: number;
  name: string;
  rarity: number;
  path: string;
  element: string;
  icon: string;
  portrait: string;
}

export interface LightCone {
  id: number;
  name: string;
  rarity: number;
  path: string;
  icon: string;
}

export interface RelicSet {
  id: number;
  name: string;
  desc: string[];
  icon: string;
  planar: boolean;
}

export interface RelicPiece {
  id: number;
  set_id: number;
  name: string;
  rarity: number;
  slot: string;
  max_level: number;
  main_group: number;
  sub_group: number;
  icon: string;
}

export interface AffixGroup { id: number; affixes: { property: string }[] }

export interface Property {
  id: string;
  name: string;
  percent: boolean;
  order: number;
  icon: string;
}

export interface PathInfo {
  id: string;
  text: string;
  name: string;
  icon: string;
}

export interface Element {
  id: string;
  name: string;
  color: string;
  icon: string;
}

export interface Achievement {
  id: number;
  series: number;
  title: string;
  desc: string;
  hide_desc?: string;
  hidden: boolean;
}

export interface AchievementSeries {
  id: number;
  name: string;
  count: number;
}

export interface Pack {
  info: PackInfo;
  characters: Character[];
  light_cones: LightCone[];
  relic_sets: RelicSet[];
  relics: RelicPiece[];
  main_affixes: AffixGroup[];
  sub_affixes: AffixGroup[];
  properties: Property[];
  paths: PathInfo[];
  elements: Element[];
  achievement_series: AchievementSeries[];
  achievements: Achievement[];
}

// Paquet des kits recommandés (miroir de station-core/src/kits.rs).

export type Tier = "casual" | "recommended" | "expert";
export type SlotId = "head" | "hands" | "body" | "feet" | "sphere" | "rope";

export type TraceName = "basic" | "skill" | "ult" | "talent" | "memo_skill" | "memo_talent" | "elation";
export interface Target { property: string; min?: number; max?: number; also?: number[]; combat?: boolean; /** Un choix parmi deux, l'autre est dit dans la note. */ either?: boolean; note?: string }

export interface Kit {
  tier: Tier;
  source: "game" | "guide" | "fribbels" | "mixed";
  cones: number[];
  /** Un seul ensemble : 4 pièces. Plusieurs : 2 + 2 pièces au choix. */
  sets: number[][];
  ornaments: number[];
  mains: Record<"body" | "feet" | "sphere" | "rope", string[]>;
  weights: Record<string, number>;
  thresholds: { property: string; value: number; hard: boolean }[];
  /** Stats visées en fin de jeu ; `also` : autres paliers utiles. */
  targets?: Target[];
  /** De la plus à la moins prioritaire ; à égalité dans un groupe. */
  traces?: TraceName[][];
  guide?: { url: string; checked: string; also?: { name: string; url: string }[] };
  goals: { level: number; cone_level: number; relic_level: number; relic_rarity: number; basic: number; skills: number; rolls: number };
}

export interface CharacterKits {
  id: number;
  enhanced: boolean;
  kits: Kit[];
  teams: { id: number; cone: number }[][];
  review?: Review;
}

/** Analyse écrite pour l'app (tools/kits/analyses.json). */
export interface Review {
  role: string;
  tags: string[];
  summary: string;
  pros: string[];
  cons: string[];
  play: string[];
  team: string;
  /** Rotation conseillée, dans l'ordre des tours. */
  rotation?: string[];
  tips?: string[];
  synergies?: { ids: number[]; why: string }[];
  /** Eidolons qui changent vraiment quelque chose, du plus au moins intéressant. */
  eidolons?: { rank: number; why: string }[];
  /** Équipes proposées par l'app ; « accessible » : aucun autre 5★ limité. */
  teams?: { kind: "accessible" | "proposed"; ids: number[] }[];
}

export interface KitPack {
  info: { format: number; lang: string; fingerprint: string; built_at: number; sources: string[] };
  characters: CharacterKits[];
  cone_effects: { id: number; name: string; desc: string }[];
  /** Nom anglais des ensembles, pour qui joue en anglais. */
  sets_en?: Record<string, string>;
}

export type Improvement = { effort: "materials" | "farm" | "cone"; points: number } & (
  | { kind: "level"; from: number; to: number }
  | { kind: "trace"; index: number; from: number; to: number }
  | { kind: "cone"; from: number | null; to: number[] }
  | { kind: "cone_level"; from: number; to: number }
  | { kind: "missing_relic"; slot: SlotId }
  | { kind: "main_stat"; slot: SlotId; from: string; to: string[] }
  | { kind: "set"; planar: boolean; to: number[]; have: number; need: number }
  | { kind: "relic_level"; slot: SlotId; from: number; to: number }
  | { kind: "relic_rarity"; slot: SlotId; from: number; to: number }
  | { kind: "sub_stats"; slot: SlotId; rolls: number; goal: number }
);

export interface Comparison {
  tier: Tier;
  progress: number;
  improvements: Improvement[];
  relics: { slot: SlotId; main_ok: boolean; set_ok: boolean; level_ok: boolean; rolls: number }[];
  relics_known: boolean;
  traces_known: boolean;
}

// Fiches détaillées (miroir de station-core/src/sheets.rs).
// Les champs vides sont absents du paquet.

/** Valeur au niveau 1, puis gain par niveau. */
export type Growth = [base: number, step: number];
/** Objet du jeu et quantité. */
export type Cost = [item: number, count: number];

export interface Promotion { hp: Growth; atk: Growth; def: Growth; /** Pour passer au palier suivant. */ cost?: Cost[] }

export type SkillKind = "Normal" | "BPSkill" | "Ultra" | "Talent" | "Maze" | "MemospriteSkill" | "MemospriteTalent" | "ElationDamage" | "Assist";

export interface Skill {
  id: number;
  name: string;
  kind: SkillKind;
  kind_text: string;
  effect?: string;
  element?: string;
  max_level: number;
  /** Les valeurs sont des repères « #1[i]% », à remplir avec `params[niveau - 1]`. */
  desc: string;
  params?: number[][];
  icon: string;
  /** Trace dont elle suit le niveau. */
  point: number;
}

export interface Eidolon { rank: number; name: string; desc: string; icon: string; boosts?: [skill: number, levels: number][] }

/** Eidolon d'affinité, à part des six autres. */
export interface ExEidolon { name: string; desc: string; icon: string; params: number[] }

export interface TracePoint {
  id: number;
  name?: string;
  desc?: string;
  params?: number[];
  icon: string;
  max_level: number;
  after?: number[];
  levels: { promotion: number; level: number; stats?: [property: string, value: number][]; cost?: Cost[] }[];
}

export interface Variant { skills: Skill[]; eidolons: Eidolon[]; points: TracePoint[] }

export interface Sheet {
  id: number;
  energy?: number;
  preview: string;
  speed: number;
  crit_rate: number;
  crit_dmg: number;
  taunt: number;
  promotions: Promotion[];
  base: Variant;
  /** Version renforcée, pour les personnages remis à niveau par le jeu. */
  enhanced?: Variant;
  ex?: ExEidolon;
  /** Source, quand la fiche précède la source habituelle. */
  source?: string;
}

export interface ConeSheet {
  id: number;
  promotions: Promotion[];
  skill: string;
  desc: string;
  params: number[][];
  stats?: [string, number][][];
}

export interface GameItem { id: number; name: string; rarity: number; icon: string; from?: string[] }

export interface SheetPack {
  info: PackInfo & { game_version: string };
  characters: Sheet[];
  cones: ConeSheet[];
  items: GameItem[];
}

// Paquet du suivi (miroir de station-core/src/suivi.rs).

export interface AchievementExtra {
  id: number;
  jades: number;
  /** Titre et description en anglais. */
  title: string;
  desc: string;
  /** Version d'arrivée, connue à partir de la 4.8. */
  since?: string;
  /** Texte français d'un succès pas encore au catalogue. */
  fr?: { series: number; title: string; desc: string; hide_desc?: string; hidden: boolean };
}

export interface SuiviPack {
  info: { format: number; fingerprint: string; built_at: number };
  version: string;
  /** Objets des bannières, même absents du catalogue. */
  items: { id: number; name: string; path: string; element?: string }[];
  /** Objet vedette de chaque bannière, par numéro. */
  featured: Record<string, number>;
  /** Cône de signature de chaque personnage limité. */
  signatures: Record<string, number>;
  gifts: { id: number; text: string }[];
  income: { id: string; name: string; jades: number; passes: number; until: number }[];
  news: { text: string; url: string; until: number }[];
  series: AchievementSeriesOrder[];
  achievements: AchievementExtra[];
}
export interface AchievementSeriesOrder { id: number; name: string; order: number }
