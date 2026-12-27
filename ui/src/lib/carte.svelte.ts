// Carte d'exploration : paquet chargé, points trouvés, réglages de la page.

import { api } from "./api";
import { chestPoints, finished, imagePath, opened, type CartePack, type ChestReads, type Floor, type FoundEntry, type Kind, type Label, type World, type Zone } from "./carte";
import { app, catalogue } from "./store.svelte";
import { SvelteSet } from "svelte/reactivity";

interface View { hidden: Kind[]; left: boolean; floor: number }
export interface Place { world: World; zone: Zone; floor: Floor }

class Carte {
  pack = $state.raw<CartePack | null>(null);
  error = $state("");
  labels = new Map<number, Label>();
  /** Où se trouve chaque étage. */
  places = new Map<number, Place>();
  /** Points trouvés par le compte ouvert. */
  found = new SvelteSet<number>();
  /** Coffres ouverts d'après HoYoLAB, pour ce même compte. */
  chests = $state.raw<ChestReads | null>(null);
  /** Réglages gardés d'une ouverture à l'autre ; `left` : seulement ce qui reste à trouver. */
  view = $state<View>({ hidden: ["enemy", "reading"], left: false, floor: 0 });
  private entries = new Map<number, FoundEntry>();
  private owner = "";
  /** Zones déjà cochées d'après HoYoLAB, et leur total ce jour-là : jamais deux fois, pour respecter une coche retirée. */
  private ticked: Record<string, number> = {};
  private saving: Promise<unknown> = Promise.resolve();
  private loading: Promise<void> = Promise.resolve();
  private reading: Promise<void> | null = null;

  load(): Promise<void> {
    this.reading ??= Promise.all([api.cartePack(), api.settingGet("map.view")]).then(
      ([p, view]) => {
        if (view) this.view = { ...this.view, ...JSON.parse(view) };
        this.set(p);
      },
      (e) => {
        this.reading = null;
        this.error = e instanceof Error ? e.message : String(e);
      },
    );
    return this.reading;
  }

  /** Relit le paquet après une mise à jour, si la page l'a déjà demandé. */
  async refresh() {
    if (!this.reading) return;
    await this.reading;
    this.set(await api.cartePack());
  }

  private set(p: CartePack) {
    this.labels = new Map(p.labels.map((l) => [l.id, l]));
    this.places = new Map(p.worlds.flatMap((world) => world.zones.flatMap((zone) => zone.floors.map((floor) => [floor.id, { world, zone, floor }] as const))));
    this.error = "";
    this.pack = p;
  }

  image(img: string, size: "icone" | "capture" | "plan"): string {
    return this.pack ? catalogue.asset(imagePath(this.pack, img, size)) : "";
  }

  setView(v: Partial<View>) {
    this.view = { ...this.view, ...v };
    void api.settingSet("map.view", JSON.stringify(this.view));
  }

  /** L'une après l'autre : une relecture ne doit pas passer avant les coches de la précédente. Une relecture ratée n'arrête pas les suivantes. */
  loadFound(): Promise<void> {
    return (this.loading = this.loading.catch(() => {}).then(() => this.readFound()));
  }

  private async readFound() {
    const id = app.account?.id ?? "";
    // Une écriture en cours finit d'abord : sans quoi elle semblerait perdue.
    await this.saving;
    const [list, chests, ticked] = id ? await Promise.all([app.run(() => api.mapFound(id)).then((l) => l ?? []), api.settingGet(`map.chests.${id}`), api.settingGet(`map.ticked.${id}`)]) : [[], null, null];
    if (id !== (app.account?.id ?? "")) return;
    this.chests = chests ? JSON.parse(chests) : null;
    this.ticked = ticked ? JSON.parse(ticked) : {};
    this.owner = id;
    this.entries = new Map(list.map((e) => [e.data.zone, e]));
    const now = new Set(list.flatMap((e) => e.data.points));
    for (const p of this.found) if (!now.has(p)) this.found.delete(p);
    for (const p of now) this.found.add(p);
    await this.reading;
    if (id === (app.account?.id ?? "")) this.tickFinished();
  }

  /** Coche les coffres des zones que HoYoLAB dit finies. Ne décoche jamais rien. */
  private tickFinished() {
    if (!this.pack || !this.owner || !this.chests) return;
    const done = this.pack.worlds.flatMap((w) => finished(w, this.chests).map((z) => ({ w, z, total: opened([z], this.chests).total }))).filter((d) => (this.ticked[d.z.id] ?? 0) < d.total);
    if (!done.length) return;
    const changed = this.mark(done.flatMap((d) => chestPoints(d.w, d.z.id, this.labels)), true);
    for (const d of done) this.ticked[d.z.id] = d.total;
    void api.settingSet(`map.ticked.${this.owner}`, JSON.stringify(this.ticked));
    if (changed.length) app.toast("ok", `Coffres cochés d'après HoYoLAB dans tes zones finies : ${changed.length}.`, { label: "Annuler", run: () => void this.mark(changed, false) });
  }

  /** Coche ou décoche des points, zone par zone. Renvoie ceux qui ont changé. */
  mark(list: readonly { zone: number; id: number }[], on: boolean): { zone: number; id: number }[] {
    if (!app.account) {
      app.toast("info", "Ajoute d'abord ton compte pour garder ce que tu as trouvé.", { label: "Ajouter", run: () => void app.go("account") });
      return [];
    }
    if (this.owner !== app.account.id) return [];
    const changed = list.filter((p) => this.found.has(p.id) !== on);
    for (const p of changed) if (on) this.found.add(p.id); else this.found.delete(p.id);
    for (const zone of new Set(changed.map((p) => p.zone))) {
      const old = this.entries.get(zone);
      const points = new Set(old?.data.points);
      for (const p of changed) if (p.zone === zone) if (on) points.add(p.id); else points.delete(p.id);
      const entry: FoundEntry = { id: old?.id ?? "", mode: "map", kind: "found", at: 0, data: { zone, points: [...points].sort((a, b) => a - b) } };
      this.entries.set(zone, entry);
      const account = app.account.id;
      // L'une après l'autre : la première donne son numéro à l'entrée.
      this.saving = this.saving.then(async () => {
        const known = this.owner === account ? this.entries.get(zone) : undefined;
        const id = await app.run(() => api.mapFoundSave(account, { ...entry, id: entry.id || known?.id || "" }));
        if (id && known) known.id = id;
      });
    }
    return changed;
  }
}

export const carte = new Carte();
