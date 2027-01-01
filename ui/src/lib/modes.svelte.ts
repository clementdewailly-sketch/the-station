// Univers parallèle et Guerres des monnaies : données chargées, composition en
// cours et notes du joueur. Les calculs sont dans modes.ts.

import { api } from "./api";
import { characterName } from "./format";
import { arrange, serverOffset, type Bond, type Comp, type Equation, type Item, type ModeEntry, type ModeId, type ModesPack, type Quality, type Unit } from "./modes";
import { app, catalogue } from "./store.svelte";
import type { IconName } from "./icons";

const emptyComp = (): Comp => ({ name: "", front: [], back: [], emblems: {}, level: 8 });

/** Notes d'un mode pour le compte ouvert. */
class ModeLog {
  list = $state.raw<ModeEntry[]>([]);
  loaded = $state(false);
  private mode: ModeId;
  constructor(mode: ModeId) {
    this.mode = mode;
  }

  async load() {
    const acc = app.account;
    const list = acc ? await app.run(() => api.modeEntries<Record<string, unknown>>(acc.id, this.mode)) : [];
    // Le compte a pu changer pendant la lecture.
    if (list && acc?.id === app.account?.id) {
      this.list = list;
      this.loaded = true;
    }
  }
  of<T>(kind: ModeEntry["kind"]): ModeEntry<T>[] {
    return this.list.filter((e) => e.kind === kind) as ModeEntry<T>[];
  }
  async save(kind: ModeEntry["kind"], data: object, entry?: { id: string; at: number }, success?: string): Promise<boolean> {
    const acc = app.account;
    if (!acc) return false;
    const id = await app.run(() => api.modeEntrySave(acc.id, { id: entry?.id ?? "", mode: this.mode, kind, at: entry?.at ?? 0, data }), success);
    await this.load();
    return id !== undefined;
  }
  async remove(id: string) {
    const acc = app.account;
    if (!acc) return;
    await app.run(() => api.modeEntryDelete(acc.id, id));
    await this.load();
  }
}

class Modes {
  pack = $state.raw<ModesPack | null>(null);
  error = $state("");
  units = new Map<number, Unit>();
  bonds = new Map<number, Bond>();
  items = new Map<number, Item>();
  equations = new Map<number, Equation>();
  logs = { universe: new ModeLog("universe"), currency: new ModeLog("currency") };
  /** Composition en cours, gardée d'une ouverture à l'autre. */
  comp = $state<Comp>(emptyComp());
  /** Équations visées et bénédictions déjà en main. */
  plan = $state<{ targets: number[]; have: Record<number, number>; team: number[] }>({ targets: [], have: {}, team: [] });
  private reading: Promise<void> | null = null;
  private saved = "";

  load(): Promise<void> {
    this.reading ??= Promise.all([api.modesPack(), api.settingGet("modes.draft")]).then(
      ([p, draft]) => {
        this.set(p);
        if (draft && !this.saved) {
          this.saved = draft;
          const d = JSON.parse(draft);
          this.comp = { ...emptyComp(), ...d.comp };
          this.plan = { targets: [], have: {}, team: [], ...d.plan };
          this.prune();
        }
      },
      (e) => {
        this.reading = null;
        this.error = e instanceof Error ? e.message : String(e);
      },
    );
    return this.reading;
  }

  /** Relit le paquet après une mise à jour, si une page l'a déjà demandé. */
  async refresh() {
    if (!this.reading) return;
    await this.reading;
    this.set(await api.modesPack());
    this.prune();
  }

  private set(p: ModesPack) {
    this.units = new Map(p.currency.units.map((x) => [x.id, x]));
    this.bonds = new Map(p.currency.bonds.map((x) => [x.id, x]));
    this.items = new Map(p.currency.items.map((x) => [x.id, x]));
    this.equations = new Map(p.universe.equations.map((x) => [x.id, x]));
    this.error = "";
    this.pack = p;
  }

  /** Oublie ce qui n'existe plus : une nouvelle saison change les personnages. */
  private prune() {
    this.comp.front = this.comp.front.filter((id) => this.units.has(id));
    this.comp.back = this.comp.back.filter((id) => this.units.has(id));
    this.plan.targets = this.plan.targets.filter((id) => this.equations.has(id));
  }

  /** À appeler dans un effet : garde le brouillon à chaque changement. */
  keepDraft() {
    const now = JSON.stringify({ comp: this.comp, plan: this.plan });
    if (!this.pack || now === this.saved) return;
    this.saved = now;
    void api.settingSet("modes.draft", now);
  }

  use(units: readonly Unit[], emblems: Record<number, number> = this.comp.emblems) {
    this.comp = { ...emptyComp(), ...arrange(units), emblems: { ...emblems }, level: Math.max(this.comp.level, units.length) };
  }
  clear() {
    this.comp = { ...emptyComp(), level: this.comp.level };
  }
}

export const modes = new Modes();

export const offset = () => serverOffset(app.account?.server);
export const unitName = (u: Unit | undefined) => (u ? (u.name ?? characterName(catalogue.characters.get(u.character!))) : "?");
export const bondName = (id: number) => modes.bonds.get(id)?.name ?? "?";

// ---------------------------------------------------------------------------
// Mots de l'interface
// ---------------------------------------------------------------------------

export const placeNames = { front: "Première ligne", back: "Deuxième ligne" } as const;
export const bondKinds: Record<Bond["kind"], string> = {
  class: "Classes", faction: "Factions", unique: "Propres à un personnage", armor: "Données par une Armure en scénarium",
};
export const qualityNames: Record<Quality, string> = { silver: "Argent", gold: "Or", prismatic: "Prismatique" };
export const itemKinds: Record<Item["kind"], string> = {
  Craftable: "Équipement avancé", Emblem: "Emblèmes", Basic: "Pièces de base", Material: "Gemmes", Crown: "Gemmes", Trash: "Autres",
};
export const curioKinds = { common: "Communes", rare: "Rares", legendary: "Légendaires", negative: "Négatives" } as const;
export const rankNames: Record<number, string> = { 4: "Critique", 3: "3 étoiles", 2: "2 étoiles", 1: "1 étoile" };

/** Thèmes reconnus dans le texte des équations et des bénédictions. */
export const tagNames: Record<string, string> = {
  break: "Rupture", followup: "ATQ de suivi", dot: "Dégâts sur la durée", summon: "Invocations", ultimate: "Ultime", energy: "Énergie",
  basic: "ATQ normale", skill: "Compétence", shield: "Boucliers", heal: "Soins", hploss: "Perte de PV", elation: "Allégresse",
  speed: "Vitesse", crit: "Critiques", debuff: "Affaiblissements",
};

/** Voies de l'Univers parallèle : icône du catalogue quand elle existe. */
const pathIcons: Record<string, string> = {
  Remembrance: "Remembrance", Nihility: "Nihility", TheHunt: "Hunt", Destruction: "Destruction", Elation: "Elation", Erudition: "Erudition", Harmony: "Harmony", Propagation: "Propagation",
};
export const pathIcon = (key: string) => (pathIcons[key] ? `icon/path/${pathIcons[key]}.png` : "");
export const shortPath = (name: string) => name.replace(/^(L'|La |Le )/, "");

/** « 3 j 8 h », « 5 h 12 » */
export function left(until: number, now = Date.now() / 1000): string {
  const m = Math.max(0, Math.floor((until - now) / 60));
  const d = Math.floor(m / 1440);
  const h = Math.floor((m % 1440) / 60);
  return d ? `${d} j ${h} h` : h ? `${h} h ${String(m % 60).padStart(2, "0")}` : `${m} min`;
}

export const curioIcon: Record<string, IconName> = { common: "curio", rare: "curio", legendary: "star", negative: "boss" };
