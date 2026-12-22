// État partagé de l'interface : catalogue, comptes, réglages, notifications.

import { api, inTauri, type Account, type AppInfo, type ScreenStatus } from "./api";
import { applyTheme, defaultTheme, sanitizeTheme, type ThemeSettings } from "./theme";
import type { Achievement, Character, CharacterKits, Element, KitPack, LightCone, Pack, PathInfo, Property, RelicPiece, RelicSet } from "./types";

export type Page = "home" | "roster" | "builds" | "endgame" | "warps" | "achievements" | "settings";

export interface Prefs {
  /** Noms simples (« Vœux ») plutôt que les noms de gare (« Registre des vœux »). */
  plainNames: boolean;
  /** Forme des textes genrés du jeu (Pionnier / Pionnière). */
  trailblazer: "M" | "F";
  /** Mises à jour de l'app : automatiques, demander, ou désactivées. */
  appUpdates: "auto" | "ask" | "off";
  activeAccount: string;
}

const defaultPrefs: Prefs = { plainNames: false, trailblazer: "M", appUpdates: "auto", activeAccount: "" };

class Catalogue {
  pack = $state.raw<Pack | null>(null);
  characters = new Map<number, Character>();
  lightCones = new Map<number, LightCone>();
  relicSets = new Map<number, RelicSet>();
  relics = new Map<number, RelicPiece>();
  properties = new Map<string, Property>();
  paths = new Map<string, PathInfo>();
  elements = new Map<string, Element>();
  achievements = new Map<number, Achievement>();

  kitPack = $state.raw<KitPack | null>(null);
  kits = new Map<number, CharacterKits>();
  coneEffects = new Map<number, KitPack["cone_effects"][number]>();

  loadKits(p: KitPack) {
    this.kits = new Map(p.characters.map((x) => [x.id, x]));
    this.coneEffects = new Map(p.cone_effects.map((x) => [x.id, x]));
    this.kitPack = p;
  }

  load(p: Pack) {
    this.characters = new Map(p.characters.map((x) => [x.id, x]));
    this.lightCones = new Map(p.light_cones.map((x) => [x.id, x]));
    this.relicSets = new Map(p.relic_sets.map((x) => [x.id, x]));
    this.relics = new Map(p.relics.map((x) => [x.id, x]));
    this.properties = new Map(p.properties.map((x) => [x.id, x]));
    this.paths = new Map(p.paths.map((x) => [x.id, x]));
    this.elements = new Map(p.elements.map((x) => [x.id, x]));
    this.achievements = new Map(p.achievements.map((x) => [x.id, x]));
    this.pack = p;
  }

  /** Adresse d'une image de la source (icônes, portraits). */
  asset(path: string): string {
    if (!path || !this.pack) return "";
    return `https://raw.githubusercontent.com/${this.pack.info.source}/${this.pack.info.revision}/${path}`;
  }
}

export const catalogue = new Catalogue();

export interface Toast {
  id: number;
  kind: "info" | "ok" | "error";
  text: string;
  action?: { label: string; run: () => void };
}

class AppState {
  ready = $state(false);
  fatal = $state("");
  page = $state<Page>("home");
  info = $state<AppInfo | null>(null);
  accounts = $state<Account[]>([]);
  prefs = $state<Prefs>({ ...defaultPrefs });
  theme = $state<ThemeSettings>({ ...defaultTheme });
  accentAdjusted = $state(false);
  toasts = $state<Toast[]>([]);
  /** État de la lecture à l'écran, tenu à jour par le cœur. */
  screen = $state.raw<ScreenStatus | null>(null);
  /** Incrémenté à chaque changement de données, pour recharger les pages. */
  revision = $state(0);
  private nextToast = 1;

  get account(): Account | null {
    return this.accounts.find((a) => a.id === this.prefs.activeAccount) ?? this.accounts[0] ?? null;
  }

  async init() {
    try {
      const [info, pack, kits, accounts, prefs, theme] = await Promise.all([
        api.appInfo(),
        api.cataloguePack(),
        api.kitsPack(),
        api.accounts(),
        api.settingGet("prefs"),
        api.settingGet("theme"),
      ]);
      catalogue.load(pack);
      catalogue.loadKits(kits);
      this.info = info;
      this.accounts = accounts;
      if (prefs) this.prefs = { ...defaultPrefs, ...JSON.parse(prefs) };
      if (theme) this.theme = sanitizeTheme(JSON.parse(theme));
      this.applyTheme();
      this.ready = true;
      void this.followScreen();
    } catch (e) {
      this.fatal = e instanceof Error ? e.message : String(e);
    }
  }

  private async followScreen() {
    if (inTauri) {
      const { listen } = await import("@tauri-apps/api/event");
      await listen<ScreenStatus>("screen", (e) => (this.screen = e.payload));
      await listen("data-changed", () => this.revision++);
    }
    this.screen = await api.screenStatus();
  }

  applyTheme() {
    const applied = applyTheme(this.theme);
    this.accentAdjusted = applied.accentAdjusted;
  }

  async saveTheme(t: ThemeSettings) {
    this.theme = t;
    this.applyTheme();
    await api.settingSet("theme", JSON.stringify(t));
  }

  async savePrefs(p: Partial<Prefs>) {
    this.prefs = { ...this.prefs, ...p };
    await api.settingSet("prefs", JSON.stringify(this.prefs));
  }

  async refreshAccounts() {
    this.accounts = await api.accounts();
    this.revision++;
  }

  async reloadCatalogue() {
    catalogue.load(await api.cataloguePack());
    this.info = await api.appInfo();
    this.revision++;
  }

  async reloadKits() {
    catalogue.loadKits(await api.kitsPack());
    this.revision++;
  }

  toast(kind: Toast["kind"], text: string, action?: Toast["action"], ms = 6000) {
    const id = this.nextToast++;
    this.toasts = [...this.toasts, { id, kind, text, action }];
    if (ms > 0) setTimeout(() => this.dismiss(id), ms);
  }

  dismiss(id: number) {
    this.toasts = this.toasts.filter((t) => t.id !== id);
  }

  /** Exécute une action et affiche l'erreur éventuelle de façon lisible. */
  async run<T>(fn: () => Promise<T>, success?: string): Promise<T | undefined> {
    try {
      const r = await fn();
      if (success) this.toast("ok", success);
      return r;
    } catch (e) {
      this.toast("error", e instanceof Error ? e.message : String(e), undefined, 10000);
      return undefined;
    }
  }
}

export const app = new AppState();
