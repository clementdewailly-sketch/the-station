// Base de référence, lue à la première page qui en a besoin.

import { api } from "./api";
import type { Enemy, EnemyPack, ReferencePack } from "./reference";

class Reference {
  kits = $state.raw<ReferencePack | null>(null);
  enemies = $state.raw<EnemyPack | null>(null);
  error = $state("");
  private readingKits: Promise<void> | null = null;
  private readingEnemies: Promise<void> | null = null;

  loadKits(): Promise<void> {
    return (this.readingKits ??= api.referencePack().then(
      (p) => void (this.kits = p),
      (e) => {
        this.readingKits = null;
        this.failed(e);
      },
    ));
  }

  loadEnemies(): Promise<void> {
    return (this.readingEnemies ??= api.ennemisPack().then(
      (p) => void (this.enemies = p),
      (e) => {
        this.readingEnemies = null;
        this.failed(e);
      },
    ));
  }

  /** Fiche d'un ennemi d'après son image (« Monster_8025010 »), ou son numéro s'il n'en a pas : la même pour toutes ses variantes de combat. */
  enemy(icon: string, monster = 0): Enemy | undefined {
    const id = Number(/(\d+)/.exec(icon)?.[1] ?? monster);
    return this.enemies?.ennemis.find((e) => e.icone === icon || e.id === id || e.autres?.includes(id));
  }

  /** Relit ce qui est déjà affiché après une mise à jour. */
  async refresh() {
    const [kits, enemies] = [this.readingKits, this.readingEnemies];
    this.readingKits = this.readingEnemies = null;
    await Promise.all([kits && this.loadKits(), enemies && this.loadEnemies()]);
  }

  private failed(e: unknown) {
    this.error = e instanceof Error ? e.message : String(e);
  }
}

export const reference = new Reference();
