// Combat filmé par le cœur : étapes à regarder, phrases et moments clés.

import type { Frame, Live, Shot } from "./api";
import { catalogue } from "./store.svelte";
import { gendered } from "./format";
import { big, who } from "./simulation.svelte";

/** Places des personnages de l'équipe dans le combat. */
const TEAM = 4;

const nf = new Intl.NumberFormat("fr-FR", { maximumFractionDigits: 0 });
export const whole = (n: number) => nf.format(n);
/** « 41 k », « 1,2 M » : assez court pour s'afficher au-dessus d'un ennemi. */
export const short = (n: number) => (n >= 1e6 ? big(n) : n >= 1e4 ? `${nf.format(n / 1e3)} k` : nf.format(n));

/** Étapes utiles : les rafales identiques sont réunies, les débuts de tour vides disparaissent. */
export function steps(film: Frame[]): Frame[] {
  const out: Frame[] = [];
  for (const f of film) {
    if ((f.kind === "turn" || f.kind === "aha") && !f.marks.length && !f.blows.length) continue;
    const last = out.at(-1);
    if (last && last.kind === f.kind && last.who === f.who && last.label === f.label && last.at === f.at && f.kind !== "start") {
      out[out.length - 1] = { ...f, blows: [...last.blows, ...f.blows], marks: [...last.marks, ...f.marks] };
    } else out.push(f);
  }
  return out;
}

export const total = (f: Frame) => f.blows.reduce((n, b) => n + b.dmg, 0);

const kinds: Record<string, string> = { basic: "Normal", skill: "BPSkill", ult: "Ultra", ela: "ElationDamage", fua: "Talent" };
const plain: Record<string, string> = { basic: "attaque normale", skill: "compétence", ult: "ultime", ela: "comicompétence", fua: "attaque de suivi", ab: "action spéciale" };

export class Replay {
  steps: Frame[];
  keys: { step: number; title: string }[];

  constructor(private live: Live) {
    this.steps = steps(live.film);
    this.keys = this.moments();
  }

  /** Une unité à cette étape, ou la dernière fois qu'on l'a vue. */
  unit(step: number, u: number): Shot | undefined {
    for (let i = step; i >= 0; i--) {
      const s = this.steps[i].state.find((x) => x.unit === u);
      if (s) return s;
    }
    return this.steps[step + 1]?.state.find((x) => x.unit === u);
  }

  face(s: Shot | undefined) {
    return s?.foe ? this.live.foes[s.foe] : undefined;
  }

  name(step: number, u: number): string {
    if (u >= 0 && u < this.live.team.length) return who(this.live.team[u].id);
    const s = this.unit(step, u);
    if (!s) return "Ennemi";
    if (s.foe) return gendered(this.face(s)?.name || "Effet du combat");
    return s.owner >= 0 && s.owner < TEAM ? `Allié de ${who(this.live.team[s.owner].id)}` : "Moment d'Aha";
  }

  private ability(u: number, f: Frame): string {
    const id = this.live.team[u]?.id;
    const sheet = catalogue.sheets.get(id);
    const skill = (sheet?.enhanced ?? sheet?.base)?.skills.find((s) => s.kind === kinds[f.kind]);
    return skill?.name ? gendered(skill.name) : (plain[f.kind] ?? "action");
  }

  /** Ce qui se passe à cette étape, en deux lignes. */
  text(i: number): { title: string; detail: string } {
    const f = this.steps[i];
    const names = (what: string) => [...new Set(f.marks.filter((m) => m[0] === what).map((m) => this.name(i, m[1])))];
    const list = (l: string[]) => new Intl.ListFormat("fr-FR").format(l);
    const more: string[] = [];
    const dmg = total(f);
    if (dmg) more.push(`${short(dmg)} de dégâts en ${f.blows.length} coup${f.blows.length > 1 ? "s" : ""}`);
    const hit = names("touche");
    if (hit.length) more.push(hit.length >= this.live.team.length ? "touche toute l'équipe" : `touche ${list(hit)}`);
    if (names("faille").length) more.push("Rupture de faiblesse");
    if (names("invoque").length) more.push(`fait venir ${list(names("invoque"))}`);
    if (names("vaincu").length) more.push(`${list(names("vaincu"))} à terre`);
    if (names("terre").length) more.push(`${list(names("terre"))} ${names("terre").length > 1 ? "tombent" : "tombe"}`);
    const detail = more.join(", ");
    const n = this.name(i, f.who);
    switch (f.kind) {
      case "start":
        return { title: "Le combat commence", detail: names("technique").length ? `Techniques de ${list(names("technique"))}` : "" };
      case "cycle":
        return { title: "Nouveau cycle", detail };
      case "wave":
        return { title: `Vague ${f.attack + 1}`, detail };
      case "foe":
      case "state":
        return { title: f.label ? `${n} : ${gendered(f.label)}` : `${n} agit`, detail };
      case "event":
        return { title: gendered(f.label || n), detail };
      case "aha":
        return { title: "Moment d'Aha", detail };
      case "turn":
        return { title: `Tour de ${n}`, detail };
      default:
        return { title: `${n} : ${f.who < this.live.team.length ? this.ability(f.who, f) : (plain[f.kind] ?? "action")}`, detail };
    }
  }

  private moments() {
    const keys: { step: number; title: string }[] = [];
    let best = 0;
    this.steps.forEach((f, i) => {
      if (total(f) > total(this.steps[best])) best = i;
      if (f.kind === "start") keys.push({ step: i, title: "Début" });
      if (f.kind === "wave") keys.push({ step: i, title: `Vague ${f.attack + 1}` });
      for (const [what, u] of f.marks) {
        const s = this.unit(i, u);
        const big = (this.face(s)?.rank ?? 0) > 0;
        if (what === "phase" && big) keys.push({ step: i, title: `${this.name(i, u)} change de phase` });
        if (what === "faille" && big) keys.push({ step: i, title: `Rupture : ${this.name(i, u)}` });
        if (what === "vaincu" && big) keys.push({ step: i, title: `${this.name(i, u)} vaincu` });
        if (what === "terre" && u < TEAM) keys.push({ step: i, title: `${this.name(i, u)} tombe` });
      }
    });
    if (total(this.steps[best])) keys.push({ step: best, title: `Plus gros coup : ${short(total(this.steps[best]))}` });
    const last = this.steps.length - 1;
    keys.push({ step: last, title: this.live.won ? "Victoire" : "Défaite" });
    return keys.sort((a, b) => a.step - b.step);
  }
}

/** Unités dans l'ordre où elles vont jouer. */
export function order(f: Frame): Shot[] {
  const acting = f.kind === "ult" || f.kind === "fua" || f.kind === "ela" ? -1 : f.who;
  return f.state
    .filter((s) => !s.paused && s.speed > 0 && (s.foe || s.hp > 0 || s.unit < TEAM) && (s.unit === acting || s.wait < 5000))
    .sort((a, b) => (a.unit === acting ? -1 : a.wait) - (b.unit === acting ? -1 : b.wait));
}

const scales: Record<string, [string, string]> = {
  atk: ["ATQ", "Avec tous ses bonus à cet instant"],
  hp: ["PV max", "Avec tous ses bonus à cet instant"],
  def: ["DÉF", "Avec tous ses bonus à cet instant"],
  break: ["Base de Rupture", "Fixée par le niveau"],
  ela: ["Base de comidégâts", "Fixée par le niveau"],
};
const n2 = new Intl.NumberFormat("fr-FR", { minimumFractionDigits: 2, maximumFractionDigits: 2 });

/** Calcul d'un coup, facteur par facteur. */
export function sums(b: Frame["blows"][number]): [string, string, string][] {
  const x = (v: number) => `× ${n2.format(v)}`;
  const p = b.parts;
  if (b.scale === "true") return [["Dégâts bruts", "Montant fixe : ni défense, ni résistance", whole(b.dmg)]];
  const [base, note] = scales[b.scale] ?? ["Base", ""];
  const rows: [string, string, string][] = [
    [base, note, whole(p[0])],
    ["Multiplicateur", b.scale === "break" ? "Selon la robustesse de l'ennemi" : "Niveau de la capacité", x(p[1])],
    ["Bonus de dégâts", "Élément, équipement et alliés", x(p[2])],
  ];
  if (b.crit !== null) rows.push([b.crit ? "Coup critique" : "Pas de critique", b.crit ? "Avec ses dégâts critiques" : "Le tirage a échoué", x(p[3])]);
  rows.push(
    ["Défense", "Celle de l'ennemi, moins ce qui est ignoré", x(p[4])],
    ["Résistance", "Faiblesse et pénétration comprises", x(p[5])],
    ["Dégâts subis", "Malus posés sur l'ennemi", x(p[6])],
    ["Robustesse", p[7] < 1 ? "Pas encore brisée" : "Brisée", x(p[7])],
  );
  if (Math.abs(p[8] - 1) > 0.001) rows.push(["Effets spéciaux", p[8] < 1 ? "Protection de l'ennemi" : "Bonus uniques", x(p[8])]);
  return rows;
}
