// Blocs de l'accueil. Pour en ajouter un : une ligne ici, un composant dans
// components/home/. L'utilisateur choisit l'ordre, la largeur et ce qui est affiché.

import type { Component } from "svelte";
import type { EndgameRun, OwnedCharacter, PoolStats } from "./api";
import type { HomeBlock } from "./store.svelte";
import type { IconName } from "./icons";
import type { Page } from "./routes";
import type { Comparison } from "./types";
import AchievementsBlock from "../components/home/AchievementsBlock.svelte";
import BossBlock from "../components/home/BossBlock.svelte";
import CharactersBlock from "../components/home/CharactersBlock.svelte";
import FarmBlock from "../components/home/FarmBlock.svelte";
import EndgameBlock from "../components/home/EndgameBlock.svelte";
import ModesBlock from "../components/home/ModesBlock.svelte";
import NewsBlock from "../components/home/NewsBlock.svelte";
import RelicsBlock from "../components/home/RelicsBlock.svelte";
import UpgradesBlock from "../components/home/UpgradesBlock.svelte";
import WarpsBlock from "../components/home/WarpsBlock.svelte";

/** Données du compte, chargées une fois pour tous les blocs. */
export interface HomeData {
  characters: OwnedCharacter[];
  compared: [number, Comparison[]][];
  pools: PoolStats[];
  achieved: number[];
  runs: EndgameRun[];
}

interface BlockInfo {
  title: string;
  icon: IconName;
  /** Page ouverte par le titre du bloc. */
  page: Page;
  size: HomeBlock["size"];
  component: Component<{ data: HomeData; size: HomeBlock["size"] }>;
}

export const blocks: Record<string, BlockInfo> = {
  characters: { title: "Mes personnages", icon: "characters", page: "roster", size: 2, component: CharactersBlock },
  warps: { title: "Pitié", icon: "warps", page: "warps", size: 1, component: WarpsBlock },
  bosses: { title: "Boss du moment", icon: "boss", page: "simulation", size: 2, component: BossBlock },
  endgame: { title: "Derniers résultats", icon: "endgame", page: "endgame", size: 1, component: EndgameBlock },
  farm: { title: "À faire aujourd'hui", icon: "calendar", page: "farm", size: 2, component: FarmBlock },
  relics: { title: "Reliques", icon: "relics", page: "relics", size: 1, component: RelicsBlock },
  upgrades: { title: "À améliorer en premier", icon: "upgrade", page: "roster", size: 2, component: UpgradesBlock },
  news: { title: "Actualités", icon: "news", page: "news", size: 1, component: NewsBlock },
  achievements: { title: "Succès", icon: "achievements", page: "achievements", size: 1, component: AchievementsBlock },
  modes: { title: "Univers parallèle et Guerres des monnaies", icon: "universe", page: "universe", size: 2, component: ModesBlock },
};

/** Disposition enregistrée, complétée par les blocs apparus depuis. */
export function layoutOf(saved: HomeBlock[]): HomeBlock[] {
  const known = saved.filter((b) => b.id in blocks);
  const fresh = Object.entries(blocks).filter(([id]) => !known.some((b) => b.id === id));
  return [...known, ...fresh.map(([id, b]) => ({ id, size: b.size, hidden: false }))];
}
