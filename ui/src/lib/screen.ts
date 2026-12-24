// Ce que la lecture à l'écran transmet, et ce qu'on peut lui demander.

export interface ScreenStatus {
  supported: boolean;
  /** The Station a été lancée en administrateur. */
  elevated: boolean;
  phase: "off" | "loading" | "no_game" | "hidden" | "black" | "too_small" | "watching" | "error";
  message: string | null;
  character_id: number | null;
  last_character: number | null;
  parts: string[];
  needs_summary: boolean;
  account_id: string | null;
  unknown_uid: string | null;
  unknown_name: { name: string; path: string } | null;
  samples_left: number;
  /** Succès et reliques libres lus depuis l'ouverture du jeu. */
  achievements: number;
  bag: number;
  /** Largeur et hauteur de l'image du jeu. */
  image: [number, number] | null;
  tour: {
    running: boolean;
    started: boolean;
    characters: number;
    /** Passés, car déjà lus en entier récemment. */
    skipped: number;
    /** Lus en entier pendant cet import. */
    complete: number;
    missed: { character_id: number; parts: string[] }[];
    /** Équipes lues, et emplacements qui n'ont pas pu l'être. */
    teams: number;
    teams_missed: number[];
    /** Page en cours, ou au moment de l'arrêt. */
    page: "characters" | "teams" | null;
    /** Personnage et partie en cours, ou au moment de l'arrêt. */
    at: [number, string] | null;
    end: "finished" | "no_sheet" | "no_response" | "lost" | "user" | "not_in_front" | "denied" | "failed" | null;
  } | null;
}

/** Ce que l'import automatique doit lire dans le jeu. */
export interface TourChoice {
  characters: boolean;
  teams: boolean;
  /** Équipement complet à partir de ce niveau. */
  minLevel: number;
  /** Passer les personnages lus en entier récemment. */
  resume: boolean;
}
