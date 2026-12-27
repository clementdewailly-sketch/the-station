// État partagé de l'interface : catalogue, comptes, réglages, notifications.

import { artworkUrl } from "./art/art";
import { imageUrl } from "./carte";
import { convertFileSrc } from "@tauri-apps/api/core";
import { tick, type Component } from "svelte";
import { api, inTauri, inWeb, type Account, type AppInfo, type HoyolabStatus, type ScreenStatus } from "./api";
import { inEnglish } from "./names";
import { route, routes, type Page } from "./routes";
import { applyScale, type Scale } from "./scale";
import { applyTheme, defaultTheme, sanitizeTheme, type SavedTheme, type ThemeSettings } from "./theme";
import type { ConeSheet, Achievement, Character, CharacterKits, Element, KitPack, LightCone, Pack, PathInfo, Property, GameItem, RelicPiece, RelicSet, Sheet, SheetPack, SuiviPack } from "./types";

export type { Page };
export type Params = Record<string, string>;

/** Un bloc de l'accueil : sa place dans la liste est sa place à l'écran. */
export interface HomeBlock {
  id: string;
  /** Nombre de colonnes occupées, sur trois. */
  size: 1 | 2 | 3;
  hidden: boolean;
}

export interface Prefs {
  /** Noms simples (« Vœux ») plutôt que les noms de gare (« Registre des vœux »). */
  plainNames: boolean;
  /** Forme des textes genrés du jeu (Pionnier / Pionnière). */
  trailblazer: "M" | "F";
  /** Mises à jour de l'app : automatiques, demander, ou désactivées. */
  appUpdates: "auto" | "ask" | "off";
  activeAccount: string;
  /** Pages retirées du menu. */
  hiddenPages: Page[];
  /** Page ouverte au démarrage. */
  startPage: Page;
  /** Disposition de l'accueil ; vide = celle de départ. */
  home: HomeBlock[];
  savedThemes: SavedTheme[];
  /** Noms des personnages, cônes et reliques : ceux du jeu en français ou en anglais. */
  names: "fr" | "en";
  /** Taille de l'interface, en pour cent, ou adaptée à la fenêtre. */
  scale: Scale;
  version: number;
}

const defaultPrefs: Prefs = {
  plainNames: true, trailblazer: "M", appUpdates: "auto", activeAccount: "",
  hiddenPages: [], startPage: "home", home: [], savedThemes: [], names: "fr", scale: "auto", version: 2,
};

/** Une étape de navigation, avec sa position de défilement pour le retour. */
interface Stop {
  page: Page;
  params: Params;
  scroll: number;
}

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

  /** Fiches détaillées : lourdes, donc lues à la première page de personnage. */
  sheetPack = $state.raw<SheetPack | null>(null);
  sheets = new Map<number, Sheet>();
  coneSheets = new Map<number, ConeSheet>();
  items = new Map<number, GameItem>();
  private reading: Promise<void> | null = null;

  needSheets(): Promise<void> {
    this.reading ??= api.sheetsPack().then(
      (p) => {
        this.sheets = new Map(p.characters.map((x) => [x.id, x]));
        this.coneSheets = new Map(p.cones.map((x) => [x.id, x]));
        this.items = new Map(p.items.map((x) => [x.id, x]));
        this.sheetPack = p;
      },
      (e) => {
        this.reading = null;
        throw e;
      },
    );
    return this.reading;
  }

  /** Bannières, jades et titres anglais des succès : lus à la première page qui les demande. */
  /** Version web : adresses des images absentes de la source habituelle. */
  images = $state.raw(new Map<string, string>());
  suivi = $state.raw<SuiviPack | null>(null);
  private readingSuivi: Promise<void> | null = null;

  needSuivi(): Promise<void> {
    this.readingSuivi ??= api.suiviPack().then(
      (p) => void (this.suivi = p),
      (e) => {
        this.readingSuivi = null;
        throw e;
      },
    );
    return this.readingSuivi;
  }

  async refreshSuivi() {
    this.readingSuivi = null;
    await this.needSuivi();
  }

  /** Relit les fiches après une mise à jour, si une page les a déjà demandées. */
  async refreshSheets() {
    if (!this.reading) return;
    this.reading = null;
    await this.needSheets();
  }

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

  /** Illustration verticale d'un personnage (376 × 512), légère à afficher en grille. */
  preview(c: Character): string {
    return `image/character_preview/${c.id}.png`;
  }

  /** Adresse d'une image du jeu. Dans l'app, elle est servie depuis l'ordinateur (images.rs). */
  asset(path: string): string {
    if (!path || !this.pack) return "";
    // Image ajoutée par le joueur, déjà dans l'app.
    if (path.startsWith("data:")) return path;
    if (inTauri) return convertFileSrc(path, "station");
    if (path.startsWith("artwork/")) return artworkUrl(path);
    if (path.startsWith("carte/")) return imageUrl(path);
    const extra = this.images.get(path);
    if (extra) return extra;
    const [, dir, file] = /^monster\/(icon|figure)\/(.+)$/.exec(path) ?? [];
    if (dir) return `https://raw.githubusercontent.com/umaichanuwu/StarRailTextures/main/assets/asbres/spriteoutput/monster${dir === "icon" ? "roundicon" : "figure"}/${file}`;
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
  /** Page affichée et ses paramètres : à lire seulement, on navigue avec go() et back(). */
  page = $state<Page>("home");
  params = $state.raw<Params>({});
  component = $state.raw<Component | null>(null);
  /** Personnage dont le portrait accompagne le changement de page. */
  hero = $state(0);
  /** Zone défilante de la page (posée par App). */
  scroller = $state.raw<HTMLElement | null>(null);
  private trail = $state.raw<Stop[]>([]);
  private going = 0;
  info = $state<AppInfo | null>(null);
  accounts = $state<Account[]>([]);
  prefs = $state<Prefs>({ ...defaultPrefs });
  theme = $state<ThemeSettings>({ ...defaultTheme });
  accentAdjusted = $state(false);
  toasts = $state<Toast[]>([]);
  /** Recherche rapide ouverte. */
  searching = $state(false);
  /** État de la lecture à l'écran, tenu à jour par le cœur. */
  screen = $state.raw<ScreenStatus | null>(null);
  /** Connexion à HoYoLAB ; nul dans la page web. */
  hoyolab = $state.raw<HoyolabStatus | null>(null);
  /** Incrémenté à chaque changement de données, pour recharger les pages. */
  revision = $state(0);
  /** Vérification des données du jeu (catalogue, fiches, kits) ; `checkedAt` en secondes. */
  data = $state<{ checking: boolean; checkedAt: number | null; error: string }>({ checking: false, checkedAt: null, error: "" });
  private nextToast = 1;

  get account(): Account | null {
    return this.accounts.find((a) => a.id === this.prefs.activeAccount) ?? this.accounts[0] ?? null;
  }

  get canGoBack(): boolean {
    return this.trail.length > 0;
  }

  /** Ouvre une page. La précédente reste accessible avec back(). */
  async go(page: Page, params: Params = {}) {
    const here: Stop = { page: this.page, params: this.params, scroll: this.scroller?.scrollTop ?? 0 };
    const same = page === here.page && JSON.stringify(params) === JSON.stringify(here.params);
    if (same) {
      this.scroller?.scrollTo({ top: 0, behavior: "smooth" });
      return;
    }
    await this.show({ page, params, scroll: 0 }, () => (this.trail = [...this.trail.slice(-30), here]));
    // Dans un navigateur, le bouton ou le geste « retour » doit suivre la même piste.
    if (inWeb) history.pushState({ depth: this.trail.length }, "");
  }

  /** `followed` : le navigateur a déjà reculé, il ne reste qu'à changer de page. */
  async back(followed = false) {
    if (inWeb && !followed && this.trail.length && history.state?.depth) return history.back();
    const last = this.trail.at(-1);
    if (last) await this.show(last, () => (this.trail = this.trail.slice(0, -1)));
    else await this.go("home");
  }

  /** Change un paramètre de la page ouverte (onglet…), sans étape de retour. */
  setParams(p: Params) {
    this.params = { ...this.params, ...p };
  }

  private async show(stop: Stop, commit: () => void) {
    const turn = ++this.going;
    let component: Component;
    try {
      component = (await route(stop.page).load()).default;
    } catch (e) {
      this.toast("error", `Cette page n'a pas pu s'ouvrir : ${e instanceof Error ? e.message : e}`);
      return;
    }
    if (turn !== this.going) return;
    const change = async () => {
      commit();
      this.page = stop.page;
      this.params = stop.params;
      this.component = component;
      await tick();
      this.scroller?.scrollTo({ top: stop.scroll });
    };
    const animated = this.theme.motion === "full" && !document.hidden && "startViewTransition" in document;
    if (!animated || !this.component) return change();
    if (stop.params.id) this.hero = Number(stop.params.id);
    await tick();
    const t = document.startViewTransition(change);
    // Une transition interrompue par la suivante n'est pas une erreur.
    t.ready.catch(() => {});
    t.finished.catch(() => {});
    await t.updateCallbackDone;
  }

  async init() {
    try {
      await this.loadBase();
      await applyScale(this.prefs.scale);
      const start = this.prefs.startPage in routes ? this.prefs.startPage : "home";
      await this.show({ page: start, params: {}, scroll: 0 }, () => {});
      this.ready = true;
      void this.followScreen();
    } catch (e) {
      this.fatal = e instanceof Error ? e.message : String(e);
    }
  }

  /** Démarrage d'une petite fenêtre : mêmes données, sans page ni relecture du compte. */
  async initSmall() {
    try {
      await this.loadBase();
      if (inTauri) {
        const { listen } = await import("@tauri-apps/api/event");
        await listen<ScreenStatus>("screen", (e) => (this.screen = e.payload));
      }
      this.screen = await api.screenStatus();
      this.ready = true;
    } catch (e) {
      this.fatal = e instanceof Error ? e.message : String(e);
    }
  }

  private async loadBase() {
    const [info, pack, kits, accounts, prefs, theme] = await Promise.all([
      api.appInfo(),
      api.cataloguePack(),
      api.kitsPack(),
      api.accounts(),
      api.settingGet("prefs"),
      api.settingGet("theme"),
    ]);
    this.info = info;
    this.accounts = accounts;
    if (prefs) {
      const saved = JSON.parse(prefs);
      // Avant la version 2, les noms de gare étaient la valeur de départ, pas un choix.
      if (!saved.version) delete saved.plainNames;
      this.prefs = { ...defaultPrefs, ...saved, version: defaultPrefs.version };
    }
    this.loadPack(pack);
    catalogue.loadKits(kits);
    if (theme) this.theme = sanitizeTheme(JSON.parse(theme));
    this.applyTheme();
  }

  private async followScreen() {
    if (inWeb) addEventListener("popstate", () => void this.back(true));
    if (inTauri) {
      const { listen } = await import("@tauri-apps/api/event");
      await listen<ScreenStatus>("screen", (e) => (this.screen = e.payload));
      await listen<HoyolabStatus>("hoyolab", (e) => (this.hoyolab = e.payload));
      await listen("data-changed", () => void this.refreshAccounts());
    }
    this.screen = await api.screenStatus();
    if (inWeb) return;
    this.hoyolab = await api.hoyolabStatus();
    await api.hoyolabRead(true);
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

  private loadPack(pack: Pack) {
    catalogue.load(this.prefs.names === "en" ? inEnglish(pack) : pack);
  }

  async setNames(names: Prefs["names"]) {
    await this.savePrefs({ names });
    await this.reloadCatalogue();
  }

  async setScale(scale: Scale) {
    await this.savePrefs({ scale });
    await applyScale(scale);
  }

  async reloadCatalogue() {
    this.loadPack(await api.cataloguePack());
    await catalogue.refreshSheets();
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
