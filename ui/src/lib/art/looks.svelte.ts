// Réglages des pages de personnages, gardés sur l'appareil.

import { api, inTauri } from "../api";
import { app, catalogue } from "../store.svelte";
import { artPath, defaultLook, readLook, slim, type ArtRef, type Look } from "./art";

const KEY = "characters.look";
const ownKey = (id: number) => `art.own.${id}`;

class Looks {
  private all = $state.raw(new Map<number, Look>());
  /** Images ajoutées par le joueur, lues à la demande (chaîne vide : aucune). */
  private own = $state.raw(new Map<number, string>());
  private reading: Promise<void> | null = null;
  private saving = 0;
  /** Réglages lus : la page peut se dessiner sans changer d'aspect ensuite. */
  ready = $state(false);

  need(): Promise<void> {
    this.reading ??= api.settingGet(KEY).then((text) => {
      try {
        const saved = JSON.parse(text ?? "{}") as Record<string, unknown>;
        this.all = new Map(Object.entries(saved).map(([id, l]) => [Number(id), readLook(l)]));
      } catch {
        // Réglages illisibles : les pages reprennent leur aspect de départ.
      }
    }, () => { this.reading = null; }).finally(() => { this.ready = true; });
    return this.reading;
  }

  of(id: number): Look {
    return this.all.get(id) ?? (defaultLook as Look);
  }

  customized(id: number): boolean {
    return this.all.has(id);
  }

  /** Change la page tout de suite ; l'écriture attend que les curseurs s'arrêtent. */
  set(id: number, change: Partial<Look>) {
    const next = readLook({ ...this.of(id), ...change });
    const all = new Map(this.all);
    if (Object.keys(slim(next)).length) all.set(id, next);
    else all.delete(id);
    this.all = all;
    clearTimeout(this.saving);
    this.saving = window.setTimeout(() => void this.save(), 300);
  }

  private save() {
    return app.run(() => api.settingSet(KEY, JSON.stringify(Object.fromEntries([...this.all].map(([id, l]) => [id, slim(l)])))));
  }

  async needOwn(id: number): Promise<string> {
    const known = this.own.get(id);
    if (known !== undefined) return known;
    const image = (await api.settingGet(ownKey(id))) ?? "";
    this.own = new Map(this.own).set(id, image.startsWith("data:image/") ? image : "");
    return this.own.get(id)!;
  }

  ownImage(id: number): string {
    return this.own.get(id) ?? "";
  }

  async setOwn(id: number, image: string) {
    await api.settingSet(ownKey(id), image);
    this.own = new Map(this.own).set(id, image);
  }

  /** Chemin de l'illustration choisie ; vide : celle du jeu. */
  path(id: number, ref: ArtRef = this.of(id).art): string {
    return ref === "own" ? this.ownImage(id) : artPath(ref);
  }

  /** Couleur choisie pour la page, vide : celle du thème. */
  color(id: number): string {
    const { color } = this.of(id);
    if (color !== "element") return color;
    return getComputedStyle(document.documentElement).getPropertyValue(`--el-${catalogue.characters.get(id)?.element.toLowerCase()}`).trim();
  }
}

export const looks = new Looks();

/** Sur le web, HoYoLAB laisse afficher ses images mais pas les redessiner dans une autre. */
export const shareable = (ref: ArtRef) => inTauri || !ref.startsWith("hoyolab:");

const SIDE = 1600;

/** Image du joueur, réduite et recompressée : quelques centaines de Ko au plus. */
export async function readImage(file: File): Promise<string> {
  const url = URL.createObjectURL(file);
  try {
    const img = new Image();
    img.src = url;
    await img.decode().catch(() => {
      throw new Error("Cette image n'a pas pu être lue. Essaie avec un fichier PNG, JPEG ou WebP.");
    });
    const k = Math.min(1, SIDE / Math.max(img.naturalWidth, img.naturalHeight));
    const c = document.createElement("canvas");
    c.width = Math.max(1, Math.round(img.naturalWidth * k));
    c.height = Math.max(1, Math.round(img.naturalHeight * k));
    c.getContext("2d")!.drawImage(img, 0, 0, c.width, c.height);
    // Safari ne sait pas écrire le WebP : il rend alors un PNG, trop lourd.
    const webp = c.toDataURL("image/webp", 0.86);
    if (webp.startsWith("data:image/webp")) return webp;
    const flat = c.getContext("2d")!;
    flat.globalCompositeOperation = "destination-over";
    flat.fillStyle = "#101420";
    flat.fillRect(0, 0, c.width, c.height);
    return c.toDataURL("image/jpeg", 0.86);
  } finally {
    URL.revokeObjectURL(url);
  }
}
