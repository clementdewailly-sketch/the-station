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
  main_affixes: unknown[];
  sub_affixes: unknown[];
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
export interface Target { property: string; min?: number; max?: number; also?: number[]; combat?: boolean; note?: string }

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
  guide?: { url: string; checked: string };
  goals: { level: number; cone_level: number; relic_level: number; relic_rarity: number; basic: number; skills: number; rolls: number };
}

export interface CharacterKits {
  id: number;
  enhanced: boolean;
  kits: Kit[];
  teams: { id: number; cone: number }[][];
}

export interface KitPack {
  info: { format: number; lang: string; fingerprint: string; built_at: number; sources: string[] };
  characters: CharacterKits[];
  cone_effects: { id: number; name: string; desc: string }[];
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
