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
