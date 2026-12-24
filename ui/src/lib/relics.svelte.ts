// Optimisation des reliques : analyse gardée tant que rien ne change, priorités
// des personnages et textes des conseils.

import { api, type JudgedRelic, type KnownRelic, type RelicOverview, type RelicRank, type RelicVerdict } from "./api";
import { app, catalogue } from "./store.svelte";
import { setName } from "./kits";
import type { IconName } from "./icons";

class Relics {
  data = $state.raw<RelicOverview | null>(null);
  error = $state("");
  working = $state(false);
  private stamp = "";
  private turn = 0;

  /** Refait l'analyse si les personnages, les reliques ou les priorités ont changé. */
  async load(force = false) {
    const account = app.account?.id;
    const stamp = `${account}/${app.revision}`;
    if (!force && stamp === this.stamp) return;
    if (!this.stamp.startsWith(`${account}/`)) this.data = null;
    this.stamp = stamp;
    const turn = ++this.turn;
    this.error = "";
    if (!account) {
      this.data = null;
      return;
    }
    this.working = true;
    try {
      const data = await api.relicsReport(account);
      if (turn === this.turn) this.data = data;
    } catch (e) {
      if (turn !== this.turn) return;
      this.error = e instanceof Error ? e.message : String(e);
      this.stamp = "";
    } finally {
      if (turn === this.turn) this.working = false;
    }
  }

  /** Place d'un personnage dans la répartition. */
  async rank(character: number, rank: RelicRank) {
    const account = app.account?.id;
    if (!account) return;
    const key = `relics.ranks.${account}`;
    await app.run(async () => {
      const ranks = JSON.parse((await api.settingGet(key)) || "{}") as Record<string, RelicRank>;
      if (rank === "normal") delete ranks[character];
      else ranks[character] = rank;
      await api.settingSet(key, JSON.stringify(ranks));
    });
    await this.load(true);
  }
}

export const relics = new Relics();

export const rankNames: { id: RelicRank; label: string; hint: string }[] = [
  { id: "normal", label: "Normal", hint: "Servi selon son niveau" },
  { id: "first", label: "Prioritaire", hint: "Servi avant les autres" },
  { id: "locked", label: "Ne pas toucher", hint: "Garde ses reliques, n'en reçoit pas" },
  { id: "donor", label: "Peut donner", hint: "Ses reliques sont libres pour les autres" },
];

export const verdictNames: Record<RelicVerdict, { label: string; plural: string; icon: IconName; tone: "ok" | "accent" | "danger" | "" }> = {
  give: { label: "À donner", plural: "À donner", icon: "to", tone: "accent" },
  level: { label: "À monter", plural: "À monter", icon: "up", tone: "accent" },
  replace: { label: "À remplacer", plural: "À remplacer", icon: "refresh", tone: "danger" },
  keep: { label: "À garder", plural: "Bien placées", icon: "check", tone: "ok" },
  reserve: { label: "En réserve", plural: "En réserve", icon: "save", tone: "ok" },
  salvage: { label: "À recycler", plural: "À recycler", icon: "recycle", tone: "" },
};

const nf0 = new Intl.NumberFormat("fr-FR", { maximumFractionDigits: 0 });
export const score = (x: number) => nf0.format(x);

/** « environ 3 jours », « moins d'un jour ». */
export function inDays(d: number): string {
  if (d < 1) return "moins d'un jour";
  if (d > 60) return "plus de deux mois";
  return `environ ${nf0.format(d)} jour${Math.round(d) > 1 ? "s" : ""}`;
}

/** Une probabilité dite simplement. */
export function odds(p: number): string {
  if (p >= 0.95) return "presque à coup sûr";
  if (p >= 0.6) return `${nf0.format(p * 10)} fois sur 10`;
  if (p >= 0.4) return "une fois sur deux";
  const n = Math.round(1 / Math.max(p, 0.01));
  return `une fois sur ${n}`;
}

/** Nom anglais d'un ensemble, pour le retrouver dans un jeu en anglais. */
export const setEnglish = (id: number) => catalogue.kitPack?.sets_en?.[id] ?? "";

/** Ce qu'il faut faire d'une relique, en une phrase. */
export function advice(j: JudgedRelic, name: (id: number) => string): string {
  const fit = j.best.find((b) => b.id === j.to) ?? j.worn;
  const to = j.to === null ? "" : name(j.to);
  switch (j.verdict) {
    case "give":
      return j.unfinished ? `Donne-la à ${to}, puis monte-la.` : `Donne-la à ${to}.`;
    case "level":
      return j.owner === j.to ? `Continue de la monter pour ${to}.` : `Monte-la pour ${to} : elle sera meilleure que l'actuelle ${odds(fit?.chance ?? 0)}.`;
    case "replace":
      return `${to} la porte faute de mieux : la première à remplacer.`;
    case "keep":
      return to ? `Elle est à sa place sur ${to}.` : "Garde-la.";
    case "reserve":
      return j.later ? `Garde-la si tu comptes obtenir ${to}.` : `Garde-la en réserve pour ${to}.`;
    case "salvage":
      return "Personne n'en a l'usage : tu peux la recycler.";
  }
}

export const byId = (list: KnownRelic[]) => new Map(list.map((r) => [r.id, r]));
