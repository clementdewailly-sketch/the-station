// Actualités officielles et équipes de joueurs des Guerres des monnaies.
// Relevées sur HoYoLAB par tools/actus : titres, dates et liens seulement.

import { api } from "./api";

export interface News {
  id: string;
  kind: "notice" | "event" | "info";
  title: string;
  at: number;
}

export interface Stage {
  phase: "early" | "middle" | "final";
  /** Personnages des Guerres des monnaies (numéros de modes.json). */
  front: number[];
  back: number[];
  carry: number[];
  /** Personnage → équipement conseillé, dans l'ordre. */
  items: Record<string, number[]>;
  /** Invités sans numéro connu, par leur nom. */
  others: string[];
}

export interface Lineup {
  id: string;
  title: string;
  author: string;
  /** Version du jeu visée. */
  version: string;
  edited_at: number;
  labels: string[];
  /** « Compatible avec Jeu surcadencé », selon HoYoLAB. */
  hard: boolean;
  stages: Stage[];
  strategies: number[];
  environments: number[];
}

export interface ActusPack {
  format: number;
  season: number;
  built_at: number;
  news: News[];
  lineups: Lineup[];
}

export const newsKinds: Record<News["kind"], string> = { notice: "Annonces", event: "Événements", info: "Infos" };
export const phaseNames: Record<Stage["phase"], string> = { early: "Début", middle: "Milieu", final: "Fin" };

export const newsUrl = (n: News) => `https://www.hoyolab.com/article/${n.id}`;
export const lineupUrl = (l: Lineup) => `https://act.hoyolab.com/sr/event/currency-wars/index.html?lang=fr-fr#/lineup/${l.id}`;

class Actus {
  pack = $state.raw<ActusPack | null>(null);
  error = $state("");

  /** Le cœur espace lui-même les demandes à la source. */
  async load(force = false) {
    try {
      this.pack = await api.actusPack(force);
      this.error = "";
    } catch (e) {
      this.error = e instanceof Error ? e.message : String(e);
      if (force) throw e;
    }
  }
}

export const actus = new Actus();
