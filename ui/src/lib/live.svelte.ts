// Aide en direct : partie reçue de la lecture à l'écran, et conseils à jour.

import { api, inTauri } from "./api";
import { advise, type LiveState } from "./live";
import { modes, unitName } from "./modes.svelte";
import { app } from "./store.svelte";

class Live {
  state = $state.raw<LiveState>({ open: false, board: null });
  /** Synergie que le joueur veut suivre, à la place de celle proposée. */
  pinned = $state<number | null>(null);
  advice = $derived(
    this.state.board && modes.pack ? advise(modes.pack.currency, this.state.board, { unit: unitName, bond: (b) => b.name }, this.pinned) : null,
  );
  private following = false;

  /** À appeler dans un effet : les conseils suivent la partie. */
  async follow() {
    void modes.load();
    if (this.following) return;
    this.following = true;
    if (inTauri) {
      const { listen } = await import("@tauri-apps/api/event");
      await listen<LiveState>("live", (e) => (this.state = e.payload));
    }
    this.state = await api.liveState();
  }

  async open() {
    await app.run(async () => {
      if (app.screen?.phase === "off") await api.settingSet("screen.enabled", "1");
      await api.liveOpen();
      if (!inTauri) [this.state, app.screen] = [await api.liveState(), await api.screenStatus()];
    });
  }

  async close() {
    await app.run(async () => {
      await api.liveClose();
      if (!inTauri) this.state = await api.liveState();
    });
  }
}

export const live = new Live();

/** Ce que l'aide attend, quand aucune partie n'est lue. */
export function waiting(): string {
  const s = app.screen;
  switch (s?.phase) {
    case "loading": return "Préparation de la lecture…";
    case "no_game": return "J'attends Star Rail : lance le jeu.";
    case "hidden": return "Star Rail est réduit ou recouvert : reviens dans le jeu.";
    case "black": return "L'image du jeu est noire. Dans ses réglages graphiques, choisis un mode fenêtré.";
    case "too_small": return "La fenêtre du jeu est trop petite pour être lue : choisis au moins 1280 × 720.";
    case "error": return `Lecture arrêtée : ${s.message ?? "erreur inconnue"}. Nouvel essai automatique.`;
    case "off": return "La lecture à l'écran est arrêtée : relance l'aide depuis The Station.";
    default: return "J'attends la phase de préparation d'une partie de Guerres des monnaies.";
  }
}
