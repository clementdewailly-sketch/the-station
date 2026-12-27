// Images à partager : une mise en page par sujet, en paysage (Discord, PC) et
// en portrait (téléphone). Dessinées avec le thème du joueur.

import type { Focus } from "../art/art";
import type { BuildData } from "../api";
import { catalogue } from "../store.svelte";
import { characterName, date, endgameNames, finalStat, finalStats, gendered, int, runOutcome, slotNames, statName, statValue, traceNames } from "../format";
import { duration, modeNames, percent, verdict } from "../simulation.svelte";
import { Drawing, picture, startPictures, themePalette, type Box, type Picture } from "./draw";
import type { SharedBuild, Snapshot } from "./snapshot";

export type Format = "wide" | "tall";
const sizes: Record<Format, [number, number]> = { wide: [1600, 900], tall: [1080, 1350] };
/** Illustration choisie pour un personnage, à la place de celle du jeu. */
export interface CardArt extends Focus { path: string; author: string; own: boolean }
export type Arts = ReadonlyMap<number, CardArt>;
const SCALE = 1.5;
const FOOT = 54;

type Of<K extends Snapshot["kind"]> = Extract<Snapshot, { kind: K }>;
const character = (id: number) => catalogue.characters.get(id);
const name = (id: number) => characterName(character(id));
const color = (d: Drawing, id: number) => d.p.element(character(id)?.element ?? "");

/** Dessine l'instantané et renvoie le canevas. */
export async function drawCard(s: Snapshot, format: Format, arts: Arts = new Map(), onto = document.createElement("canvas")): Promise<HTMLCanvasElement> {
  const [w, h] = sizes[format];
  const p = themePalette();
  // Les polices ne se chargent qu'à la première utilisation : on les attend.
  const fonts = [...new Set([p.display, p.body, p.figures])].flatMap((f) => [400, 500, 600, 700].map((n) => document.fonts.load(`${n} 20px ${f}`, "Aé★")));
  await Promise.all(fonts).catch(() => {});
  const d = new Drawing(onto, w, h, SCALE, p);
  startPictures();
  if (s.kind === "build") await build(d, s, format, arts);
  else if (s.kind === "team") await team(d, s, format, arts);
  else if (s.kind === "run") await run(d, s, format);
  else if (s.kind === "sim") await sim(d, s, format, arts);
  else await roster(d, s, format);
  await footer(d, s, arts);
  return onto;
}

export function toBlob(c: HTMLCanvasElement): Promise<Blob> {
  return new Promise((ok, no) => c.toBlob((b) => (b ? ok(b) : no(new Error("L'image n'a pas pu être créée."))), "image/png"));
}

async function footer(d: Drawing, s: Snapshot, arts: Arts) {
  const y = d.h - 20;
  const m = d.w > d.h ? 44 : 36;
  d.image(await picture(`${import.meta.env.BASE_URL}logo.svg`), { x: m, y: y - 23, w: 30, h: 30 }, { r: 8 });
  const w = d.text("The Station", m + 42, y, { size: 21, weight: 600, font: "display" });
  d.text(`${s.by ? `Partagé par ${s.by}, le ` : ""}${date(s.at)}`, m + 42 + w + 18, y, { size: 17, color: d.p.dim, max: d.w * 0.4 });
  // L'auteur d'une image ajoutée par le joueur est toujours cité.
  const authors = [...new Set([...arts.values()].filter((a) => a.own).map((a) => a.author.trim() || "auteur non précisé"))];
  const credit = authors.length ? `Illustration${authors.length > 1 ? "s" : ""} : ${authors.join(", ")}. Jeu © HoYoverse` : "Projet de fan. Images © HoYoverse";
  d.text(credit, d.w - m, y, { size: 15, color: d.p.dim, align: "right", max: d.w * 0.4 });
}

// ---------------------------------------------------------------------------
// Build
// ---------------------------------------------------------------------------

const setsOf = (b: BuildData) => {
  const n = new Map<number, number>();
  for (const r of b.relics) n.set(r.set_id, (n.get(r.set_id) ?? 0) + 1);
  return [...n].filter(([, k]) => k >= 2).sort((a, b) => b[1] - a[1]).map(([id, k]) => ({ set: catalogue.relicSets.get(id), n: k >= 4 ? 4 : 2 }));
};

const keyTraces = (b: BuildData) =>
  b.traces.filter(([id]) => traceNames[id % 1000]).sort((a, c) => (a[0] % 1000) - (c[0] % 1000)).map(([id, level]) => [shortTrace[id % 1000] ?? traceNames[id % 1000], level] as const);
const shortTrace: Record<number, string> = { 1: "Attaque", 2: "Compétence", 3: "Ultime", 4: "Talent", 301: "Mnémesprit", 302: "Talent mném.", 420: "Comicomp." };

/** Stats finales si elles sont connues, sinon ce que donnent les reliques. */
export function statRows(b: BuildData, max: number): { title: string; rows: [string, string][] } {
  if (b.stats && Object.keys(b.stats).length) {
    const always = ["MaxHP", "Attack", "Defence", "Speed", "CriticalChance", "CriticalDamage"];
    const rows = finalStats.filter(([k]) => b.stats![k] !== undefined && (always.includes(k) || b.stats![k] > 0)).map(([k, label, pct]) => [label, finalStat(b.stats![k], pct)] as [string, string]);
    return { title: "Stats finales", rows: rows.slice(0, max) };
  }
  const sum = new Map<string, number>();
  for (const r of b.relics) for (const s of [r.main, ...r.subs]) sum.set(s.property, (sum.get(s.property) ?? 0) + s.value);
  const order = (p: string) => catalogue.properties.get(p)?.order ?? 99;
  // Les valeurs fixes de PV, ATQ et DÉF pèsent peu : en dernier.
  const minor = (p: string) => Number(/^(HP|Attack|Defence)Delta$/.test(p));
  return {
    title: "Apporté par les reliques",
    rows: [...sum].sort((a, c) => minor(a[0]) - minor(c[0]) || order(a[0]) - order(c[0])).slice(0, max).map(([p, v]) => [statName(p), statValue(p, v)]),
  };
}

/** Sous-stats qui servent au personnage, d'après son kit recommandé. */
function useful(id: number): (p: string) => boolean {
  const w = catalogue.kits.get(id)?.kits.find((k) => k.tier === "recommended")?.weights;
  return (p) => !w || (w[p] ?? 0) >= 0.5;
}

async function build(d: Drawing, s: Of<"build">, format: Format, arts: Arts) {
  const id = s.build.character;
  const c = character(id);
  const b = s.build.data;
  const el = color(d, id);
  const wide = format === "wide";
  const art = arts.get(id);
  const [chosen, portrait, elIcon, pathIcon, cone, ...pieces] = await Promise.all([
    art ? picture(art.path) : null,
    picture(c?.portrait).then((i) => i ?? (c ? picture(catalogue.preview(c)) : null)),
    picture(catalogue.elements.get(c?.element ?? "")?.icon),
    picture(catalogue.paths.get(c?.path ?? "")?.icon),
    picture(catalogue.lightCones.get(b?.light_cone?.id ?? 0)?.icon),
    ...(b?.relics ?? []).map((r) => picture(catalogue.relics.get(r.piece_id)?.icon ?? catalogue.relicSets.get(r.set_id)?.icon)),
  ]);

  d.sky(el, wide ? 330 : 760, wide ? 380 : 260);
  if (art && chosen) {
    // Un voile de l'image sur toute la carte, et l'image elle-même à la place du portrait.
    d.faded(chosen, { x: 0, y: 0, w: d.w, h: d.h }, {}, 0.2, art);
    d.faded(chosen, wide ? { x: 0, y: 0, w: 800, h: 900 } : { x: 0, y: 0, w: d.w, h: 660 }, wide ? { right: 0.3 } : { bottom: 0.4 }, 1, art);
    if (!wide) {
      d.veil({ x: 0, y: 130, w: d.w, h: 240 }, d.p.bg, 0.78);
      d.fill({ x: 0, y: 370, w: d.w, h: d.h - 370 }, 0, d.p.bg, 0.78);
    }
  } else if (wide) d.faded(portrait, { x: -170, y: 0, w: 900, h: 900 }, { right: 0.36, bottom: 0.3 });
  else d.faded(portrait, { x: 270, y: -40, w: 860, h: 640 }, { left: 0.4, bottom: 0.45 });

  if (wide) {
    d.veil({ x: 0, y: 480, w: d.w, h: 220 }, d.p.bg, 0.8);
    d.fill({ x: 0, y: 700, w: d.w, h: 200 }, 0, d.p.bg, 0.8);
  }

  // Identité, en bas à gauche de l'illustration.
  const x = wide ? 44 : 36;
  let y = wide ? 716 : 330;
  const nameMax = wide ? 520 : 640;
  d.stars(c?.rarity ?? 5, x, y - 66, 24);
  d.text(name(id), x, y, { size: 58, weight: 600, font: "display", max: nameMax });
  y += 44;
  d.image(elIcon, { x, y: y - 24, w: 30, h: 30 }, { contain: true });
  let tx = x + 38 + d.text(catalogue.elements.get(c?.element ?? "")?.name ?? "", x + 38, y, { size: 21, color: d.p.dim }) + 16;
  d.image(pathIcon, { x: tx, y: y - 23, w: 28, h: 28 }, { contain: true, tint: d.p.dim });
  d.text(catalogue.paths.get(c?.path ?? "")?.text ?? "", tx + 36, y, { size: 21, color: d.p.dim });
  if (!b) return;
  y += 22;
  tx = x + d.tag(`Niveau ${b.level}`, x, y, d.p.text, 19) + 10;
  d.tag(`Eidolon ${b.eidolon}${b.ex_eidolon ? " + Ex" : ""}`, tx, y, d.p.accent, 19);

  // Cône, compétences, stats.
  const col: Box = wide ? { x: 604, y: 40, w: 336, h: 0 } : { x: 36, y: 440, w: 494, h: 0 };
  const lc = catalogue.lightCones.get(b.light_cone?.id ?? 0);
  const coneBox = { ...col, h: 124 };
  d.panel(coneBox);
  d.image(cone, { x: col.x + 12, y: col.y + 12, w: 100, h: 100 }, { contain: true });
  if (b.light_cone) {
    const next = d.lines(gendered(lc?.name ?? "Cône inconnu"), col.x + 122, col.y + 40, { size: 20, weight: 600, max: col.w - 136 }, 2, 24);
    d.text(`Superposition ${b.light_cone.superimposition} · Niv. ${b.light_cone.level}`, col.x + 122, next + 4, { size: 16, color: d.p.dim, max: col.w - 136 });
  } else d.text("Aucun cône", col.x + 24, col.y + 70, { size: 20, color: d.p.dim });

  const traces = keyTraces(b).slice(0, 6);
  const right: Box = wide ? col : { x: 550, y: 440, w: 494, h: 0 };
  let ty = wide ? col.y + 136 : right.y;
  if (traces.length) {
    const cells = traces.length > 4 ? 3 : traces.length;
    const rows = Math.ceil(traces.length / cells);
    const th = rows * 60 + 18;
    d.panel({ x: right.x, y: ty, w: right.w, h: th });
    const cw = (right.w - 20) / cells;
    traces.forEach(([label, level], i) => {
      const cx = right.x + 10 + cw * (i % cells) + cw / 2;
      const cy = ty + Math.floor(i / cells) * 60;
      d.text(String(level), cx, cy + 40, { size: 28, weight: 600, font: "figures", align: "center", color: d.p.accent });
      d.text(label, cx, cy + 61, { size: 14, color: d.p.dim, align: "center", max: cw - 6 });
    });
    ty += th + 12;
  }

  const bottom = wide ? d.h - FOOT - 14 : 832;
  const statsBox = { x: right.x, y: ty, w: right.w, h: bottom - ty };
  const room = Math.floor((statsBox.h - 56) / (wide ? 40 : 33));
  const stats = statRows(b, Math.max(3, room));
  d.panel(statsBox);
  d.text(stats.title, statsBox.x + 20, statsBox.y + 34, { size: 18, weight: 600, color: d.p.dim });
  const step = Math.min(wide ? 58 : 42, (statsBox.h - 56) / Math.max(1, stats.rows.length));
  stats.rows.forEach(([label, value], i) => {
    const sy = statsBox.y + 48 + step * i + step * 0.62;
    d.text(label, statsBox.x + 20, sy, { size: 19, color: d.p.dim, max: statsBox.w - 150 });
    d.text(value, statsBox.x + statsBox.w - 20, sy, { size: 23, weight: 600, font: "figures", align: "right" });
  });

  // Ensembles actifs, sous le cône en portrait, avec les reliques en paysage.
  const setBox: Box = wide ? { x: 956, y: 40, w: 600, h: 58 } : { x: 36, y: col.y + 136, w: 494, h: 832 - col.y - 136 };
  const active = setsOf(b);
  const setIcons = await Promise.all(active.map((a) => picture(a.set?.icon)));
  d.panel(setBox);
  if (wide) {
    const cw = (setBox.w - 16) / Math.max(1, active.length);
    active.forEach((a, i) => {
      const sx = setBox.x + 10 + cw * i;
      d.image(setIcons[i], { x: sx, y: setBox.y + 9, w: 40, h: 40 }, { contain: true });
      d.text(`${a.n} pièces`, sx + 46, setBox.y + 24, { size: 13, color: d.p.accent, weight: 600 });
      d.text(gendered(a.set?.name ?? "Ensemble"), sx + 46, setBox.y + 44, { size: 16, weight: 500, max: cw - 56 });
    });
  } else {
    d.text("Ensembles", setBox.x + 20, setBox.y + 34, { size: 18, weight: 600, color: d.p.dim });
    active.forEach((a, i) => {
      const sy = setBox.y + 52 + i * 66;
      d.image(setIcons[i], { x: setBox.x + 16, y: sy, w: 52, h: 52 }, { contain: true });
      d.text(gendered(a.set?.name ?? "Ensemble"), setBox.x + 80, sy + 23, { size: 18, weight: 600, max: setBox.w - 96 });
      d.text(`${a.n} pièces`, setBox.x + 80, sy + 46, { size: 16, color: d.p.accent });
    });
  }
  if (!active.length) d.text(b.relics.length ? "Aucun effet d'ensemble actif" : "Reliques inconnues", setBox.x + 20, setBox.y + (wide ? 36 : 74), { size: 18, color: d.p.dim });

  // Reliques.
  const area: Box = wide ? { x: 956, y: 110, w: 600, h: d.h - FOOT - 14 - 110 } : { x: 36, y: 844, w: 1008, h: d.h - FOOT - 14 - 844 };
  const cols = wide ? 2 : 3;
  const rowsN = wide ? 3 : 2;
  const gap = 12;
  const tw = (area.w - gap * (cols - 1)) / cols;
  const th = (area.h - gap * (rowsN - 1)) / rowsN;
  const good = useful(id);
  Object.keys(slotNames).forEach((slot, i) => {
    const t: Box = { x: area.x + (i % cols) * (tw + gap), y: area.y + Math.floor(i / cols) * (th + gap), w: tw, h: th };
    d.panel(t, 16);
    const k = b.relics.findIndex((r) => r.slot === slot);
    if (k < 0) {
      d.text(slotNames[slot], t.x + 18, t.y + 34, { size: 17, color: d.p.dim });
      d.text("Vide", t.x + 18, t.y + 62, { size: 20, color: d.p.dim });
      return;
    }
    const r = b.relics[k];
    d.image(pieces[k], { x: t.x + 10, y: t.y + 10, w: 72, h: 72 }, { contain: true });
    d.text(slotNames[slot], t.x + 92, t.y + 28, { size: 14, color: d.p.dim, max: tw - 150 });
    d.text(`+${r.level}`, t.x + tw - 16, t.y + 30, { size: 19, weight: 600, font: "figures", align: "right", color: r.rarity === 5 ? d.p.r5 : d.p.r4 });
    d.text(statName(r.main.property), t.x + 92, t.y + 50, { size: 17, weight: 600, color: d.p.accent, max: tw - 108 });
    d.text(statValue(r.main.property, r.main.value), t.x + 92, t.y + 77, { size: 25, weight: 600, font: "figures" });
    const top = t.y + 94;
    d.fill({ x: t.x + 14, y: top, w: tw - 28, h: 1 }, 0, d.p.text, 0.14);
    const sh = Math.min(34, (t.y + t.h - 8 - top) / 4);
    r.subs.forEach((sub, j) => {
      const sy = top + 4 + sh * j + sh * 0.66;
      const on = good(sub.property);
      const alpha = on ? 1 : 0.55;
      const v = d.text(statValue(sub.property, sub.value), t.x + tw - 16, sy, { size: 19, weight: 600, font: "figures", align: "right", alpha });
      d.text(statName(sub.property), t.x + 34, sy, { size: 16.5, weight: on ? 600 : 400, max: tw - 60 - v, alpha });
      // Un trait par jet tombé sur cette sous-stat.
      for (let n = 0; n < Math.min(5, sub.rolls); n++) d.fill({ x: t.x + 15 + (n % 3) * 5, y: sy - 12 + Math.floor(n / 3) * 7, w: 3, h: 5 }, 1, on ? d.p.accent : d.p.dim, alpha);
    });
  });
}

// ---------------------------------------------------------------------------
// Équipe
// ---------------------------------------------------------------------------

function heading(d: Drawing, over: string, title: string): number {
  const m = d.w > d.h ? 44 : 36;
  d.text(over, m, 58, { size: 20, weight: 600, color: d.p.accent });
  d.text(title, m, 104, { size: 42, weight: 600, font: "display", max: d.w - m * 2 });
  return m;
}

/** Places de 1 à 4 cadres : une rangée en paysage, deux par deux en portrait. */
function seats(d: Drawing, n: number, area: Box, wide: boolean): Box[] {
  const cols = wide ? Math.max(3, n) : Math.min(2, n);
  const rows = wide ? 1 : Math.ceil(n / 2);
  const gap = 16;
  const w = (area.w - gap * (cols - 1)) / cols;
  const h = (area.h - gap * (rows - 1)) / rows;
  const left = area.x + (area.w - (Math.min(n, cols) * (w + gap) - gap)) / 2;
  return Array.from({ length: n }, (_, i) => ({ x: left + (i % cols) * (w + gap), y: area.y + Math.floor(i / cols) * (h + gap), w, h }));
}

const previewOf = async (id: number): Promise<Picture> => {
  const c = character(id);
  return c ? ((await picture(catalogue.preview(c))) ?? picture(c.icon)) : null;
};

/** L'illustration choisie, ou celle du jeu si elle ne charge pas. */
const pictureOf = async (id: number, arts: Arts): Promise<Picture> => (await picture(arts.get(id)?.path)) ?? previewOf(id);

async function team(d: Drawing, s: Of<"team">, format: Format, arts: Arts) {
  const wide = format === "wide";
  const lead = s.builds[0].character;
  d.sky(color(d, lead), d.w * 0.5, d.h * 0.3);
  const known = s.builds.filter((b) => b.data).length;
  const m = heading(d, "Équipe", s.builds.map((b) => name(b.character)).join(", "));
  const area: Box = { x: m, y: 132, w: d.w - 2 * m, h: d.h - FOOT - 14 - 132 };
  const boxes = seats(d, s.builds.length, area, wide);
  const art = await Promise.all(s.builds.map((b) => pictureOf(b.character, arts)));
  for (const [i, b] of s.builds.entries()) await member(d, b, boxes[i], art[i], known > 0, wide, arts.get(b.character));
}

async function member(d: Drawing, b: SharedBuild, t: Box, art: Picture, detailed: boolean, wide: boolean, focus?: CardArt) {
  const el = color(d, b.character);
  const c = character(b.character);
  d.panel(t);
  const ah = detailed ? (wide ? 330 : t.h * 0.46) : t.h;
  d.ctx.save();
  d.path(t, 18);
  d.ctx.clip();
  d.veil({ ...t, h: detailed ? ah + 40 : t.h }, el, 0.2, true);
  d.faded(art, { x: t.x, y: t.y, w: t.w, h: detailed ? ah + 40 : t.h }, { bottom: detailed ? 0.4 : 0.28 }, 1, focus);
  d.ctx.restore();
  const [elIcon, pathIcon] = await Promise.all([picture(catalogue.elements.get(c?.element ?? "")?.icon), picture(catalogue.paths.get(c?.path ?? "")?.icon)]);
  d.fill({ x: t.x + 12, y: t.y + 12, w: 38, h: 76 }, 19, d.p.bg, 0.6);
  d.image(elIcon, { x: t.x + 17, y: t.y + 18, w: 28, h: 28 }, { contain: true });
  d.image(pathIcon, { x: t.x + 18, y: t.y + 54, w: 26, h: 26 }, { contain: true, tint: d.p.text });

  let y = t.y + (detailed ? ah : t.h - 48);
  d.text(name(b.character), t.x + 20, y, { size: 26, weight: 600, font: "display", max: t.w - 40 });
  const data = b.data;
  if (!data) return void d.text(detailed ? "Build non partagé" : "", t.x + 20, y + 30, { size: 17, color: d.p.dim });
  y += 28;
  d.text(`Niv. ${data.level}`, t.x + 20, y, { size: 18, color: d.p.dim });
  d.text(`Eidolon ${data.eidolon}${data.ex_eidolon ? " + Ex" : ""}`, t.x + t.w - 20, y, { size: 18, weight: 600, color: d.p.accent, align: "right" });
  y += 16;

  const lc = catalogue.lightCones.get(data.light_cone?.id ?? 0);
  if (data.light_cone) {
    d.image(await picture(lc?.icon), { x: t.x + 14, y, w: 56, h: 56 }, { contain: true });
    d.text(gendered(lc?.name ?? "Cône inconnu"), t.x + 78, y + 24, { size: 17, weight: 600, max: t.w - 96 });
    d.text(`S${data.light_cone.superimposition} · Niv. ${data.light_cone.level}`, t.x + 78, y + 46, { size: 15, color: d.p.dim });
    y += 62;
  }
  for (const a of setsOf(data).slice(0, wide ? 3 : 2)) {
    d.image(await picture(a.set?.icon), { x: t.x + 22, y, w: 36, h: 36 }, { contain: true });
    d.text(`${a.n} ×`, t.x + 78, y + 25, { size: 16, weight: 600, color: d.p.accent });
    d.text(gendered(a.set?.name ?? "Ensemble"), t.x + 108, y + 25, { size: 16, max: t.w - 124 });
    y += 40;
  }
  // Ce qui reste de place va aux stats.
  y += 8;
  const step = 27;
  const lines = Math.max(0, Math.floor((t.y + t.h - 10 - y) / step));
  let rows = statRows(data, lines);
  // Sans stats finales, on dit que ces chiffres ne viennent que des reliques.
  if (!data.stats && rows.rows.length) {
    rows = statRows(data, lines - 1);
    d.text(rows.title, t.x + 20, y + 18, { size: 15, weight: 600, color: d.p.accent, max: t.w - 40 });
    y += step;
  }
  rows.rows.forEach(([label, value], i) => {
    d.text(label, t.x + 20, y + 18 + i * step, { size: 16.5, color: d.p.dim, max: t.w - 130 });
    d.text(value, t.x + t.w - 20, y + 18 + i * step, { size: 19, weight: 600, font: "figures", align: "right" });
  });
}

// ---------------------------------------------------------------------------
// Résultat de fin de jeu
// ---------------------------------------------------------------------------

/** Portraits carrés d'une équipe, sur une ligne. */
async function faces(d: Drawing, ids: number[], x: number, y: number, size: number, gap = 14) {
  const imgs = await Promise.all(ids.map((id) => picture(character(id)?.icon)));
  ids.forEach((id, i) => {
    const b = { x: x + i * (size + gap), y, w: size, h: size };
    d.fill(b, size * 0.18, color(d, id), 0.22);
    d.image(imgs[i], b, { r: size * 0.18 });
    d.text(name(id), b.x + size / 2, y + size + 24, { size: 17, weight: 500, align: "center", max: size + gap - 6 });
  });
}

async function run(d: Drawing, s: Of<"run">, format: Format) {
  const wide = format === "wide";
  const lead = s.teams[0]?.[0];
  d.sky(lead ? color(d, lead) : d.p.accent, d.w * 0.25, d.h * 0.4);
  const m = heading(d, `Fin de jeu${s.stage !== null ? `, étage ${s.stage}` : ""}`, endgameNames[s.mode]);

  // Le résultat, en grand.
  const left = wide ? 520 : d.w - 2 * m;
  let y = wide ? 330 : 236;
  const outcome = s.score !== null ? int(s.score) : s.cycles !== null ? String(s.cycles) : s.success ? "Réussi" : "Échec";
  const unit = s.score !== null ? "points" : s.cycles !== null ? `cycle${s.cycles > 1 ? "s" : ""}` : "";
  const w = d.text(outcome, m, y, { size: 120, weight: 600, font: "figures", max: left - 120 });
  d.text(unit, m + w + 18, y, { size: 32, color: d.p.dim });
  if (wide) {
    y += 64;
    if (s.stars !== null) d.text(s.stars ? "★".repeat(Math.min(9, s.stars)) : "Aucune étoile", m, y, { size: 40, color: d.p.r5 });
    y += 60;
  } else {
    if (s.stars) d.text("★".repeat(Math.min(9, s.stars)), d.w - m, y, { size: 38, color: d.p.r5, align: "right" });
    y += 46;
  }
  if (!s.success) d.tag("Échec", m, y - 26, d.p.danger, 20);
  d.text(`Joué le ${date(s.date || s.at)}`, m + (s.success ? 0 : 100), y, { size: 22, color: d.p.dim });

  // Une équipe par nœud.
  const area: Box = wide ? { x: 600, y: 150, w: d.w - 600 - m, h: d.h - FOOT - 14 - 150 } : { x: m, y: 312, w: d.w - 2 * m, h: d.h - FOOT - 14 - 312 };
  const n = s.teams.length;
  if (!n) {
    d.panel({ ...area, h: Math.min(area.h, 160) });
    d.text("Équipes non renseignées", area.x + 30, area.y + 90, { size: 24, color: d.p.dim });
    return;
  }
  const gap = 16;
  const h = Math.min(330, (area.h - gap * (n - 1)) / n);
  const size = Math.min(h - 104, (area.w - 60 - 14 * 3) / 4, 210);
  const top = area.y + (wide ? (area.h - (h * n + gap * (n - 1))) / 2 : 0);
  for (const [i, t] of s.teams.entries()) {
    const b = { ...area, y: top + i * (h + gap), h };
    d.panel(b);
    d.text(n > 1 ? `Équipe ${i + 1}` : "Équipe", b.x + 30, b.y + 38, { size: 21, weight: 600, color: d.p.dim });
    const node = s.nodes[i];
    if (node !== undefined && s.nodes.length === n) d.text(s.score !== null ? `${int(node)} points` : `${node} cycle${node > 1 ? "s" : ""}`, b.x + b.w - 30, b.y + 38, { size: 24, weight: 600, font: "figures", align: "right" });
    await faces(d, t, b.x + 30, b.y + 56, size, Math.min(40, (b.w - 60 - size * 4) / 3));
  }
}

// ---------------------------------------------------------------------------
// Simulation
// ---------------------------------------------------------------------------

async function sim(d: Drawing, s: Of<"sim">, format: Format, arts: Arts) {
  const wide = format === "wide";
  const top = s.team[s.shares.indexOf(Math.max(...s.shares))] ?? s.team[0];
  d.sky(color(d, top), d.w * (wide ? 0.2 : 0.5), d.h * 0.35);
  const m = heading(d, `Simulation, ${modeNames[s.mode]}`, s.bossName || s.fight);
  const max = wide ? 480 : d.w - 2 * m;
  d.text([s.title, s.fight].filter(Boolean).join(", "), m, 140, { size: 21, color: d.p.dim, max: d.w - 2 * m });

  const v = verdict(s.clear, s.goal, s.mode);
  const time = duration(s.mode, s.clear, s.first);
  let y = wide ? 268 : 196;
  d.tag(v.title, m, y - 34, d.p[v.tone], 22);
  y += wide ? 120 : 104;
  // « 7 cycles » : le nombre en grand, l'unité à côté.
  const [, figure, unit] = time.match(/^(.*\d)\s+(\D+)$/) ?? [null, time, ""];
  const w = d.text(figure!, m, y, { size: 116, weight: 600, font: "figures", max: max - 130 });
  d.text(unit!, m + w + 16, y, { size: 32, color: d.p.dim });
  const facts = [
    `Repère : ${duration(s.mode, s.goal, s.first)}`,
    `Selon le déroulé : ${duration(s.mode, s.best, s.first)} à ${duration(s.mode, s.worst, s.first)}`,
    ...(s.choice ? [`Effet choisi : ${s.choice}`] : []),
    ...(s.assumed.length ? [`Build supposé : ${s.assumed.map(name).join(", ")}`] : []),
  ];
  y += 50;
  for (const f of facts) {
    d.text(f, m, y, { size: 20, color: d.p.dim, max });
    y += 32;
  }
  const note = "Durée estimée par simulation, pas un combat réel.";
  if (wide) d.lines(note, m, d.h - FOOT - 40, { size: 17, color: d.p.dim, max }, 2, 24);

  const area: Box = wide ? { x: 560, y: 176, w: d.w - 560 - m, h: d.h - FOOT - 14 - 176 } : { x: m, y: 490, w: d.w - 2 * m, h: d.h - FOOT - 14 - 490 };
  const boxes = seats(d, s.team.length, area, wide);
  const art = await Promise.all(s.team.map((id) => pictureOf(id, arts)));
  s.team.forEach((id, i) => {
    const t = boxes[i];
    const share = s.shares[i] ?? 0;
    d.panel(t);
    d.ctx.save();
    d.path(t, 18);
    d.ctx.clip();
    d.fill(t, 0, color(d, id), 0.14);
    d.faded(art[i], { ...t, h: t.h - 60 }, { bottom: 0.4 }, 1, arts.get(id));
    d.ctx.restore();
    const by = t.y + t.h - 34;
    d.text(name(id), t.x + 18, by - 58, { size: 22, weight: 600, max: t.w - 36 });
    d.text(percent(share), t.x + 18, by - 16, { size: 32, weight: 600, font: "figures", color: d.p.accent });
    d.text("des dégâts", t.x + t.w - 18, by - 18, { size: 15, color: d.p.dim, align: "right" });
    d.bar({ x: t.x + 18, y: by, w: t.w - 36, h: 8 }, share, d.p.accent);
  });
}

// ---------------------------------------------------------------------------
// Personnages d'un joueur
// ---------------------------------------------------------------------------

async function roster(d: Drawing, s: Of<"roster">, format: Format) {
  const wide = format === "wide";
  d.sky(d.p.accent, d.w * 0.8, d.h * 0.1);
  const fives = s.characters.filter(([id]) => character(id)?.rarity === 5).length;
  const m = heading(d, s.by || "Mes personnages", `${s.characters.length} personnage${s.characters.length > 1 ? "s" : ""}, dont ${fives} en 5★`);
  let top = 132;
  if (s.records.length) {
    const cols = wide ? s.records.length : Math.min(2, s.records.length);
    const rows = Math.ceil(s.records.length / cols);
    const w = (d.w - 2 * m - 12 * (cols - 1)) / cols;
    s.records.forEach((r, i) => {
      const b = { x: m + (i % cols) * (w + 12), y: top + Math.floor(i / cols) * 90, w, h: 78 };
      d.panel(b, 14);
      d.text(endgameNames[r.mode] + (r.stage !== null ? `, étage ${r.stage}` : ""), b.x + 18, b.y + 29, { size: 16, color: d.p.dim, max: w - 36 });
      const o = d.text(runOutcome(r), b.x + 18, b.y + 60, { size: 26, weight: 600, font: "figures" });
      if (r.stars) d.text("★".repeat(Math.min(6, r.stars)), b.x + 30 + o, b.y + 58, { size: 19, color: d.p.r5 });
    });
    top += rows * 90 + 4;
  }
  // La plus grande taille de vignette qui fait tout tenir.
  const area = { x: m, y: top, w: d.w - 2 * m, h: d.h - FOOT - 14 - top };
  const gap = 10;
  let size = 170;
  const fits = (z: number) => Math.floor((area.w + gap) / (z + gap)) * Math.floor((area.h + gap) / (z + 26 + gap)) >= s.characters.length;
  while (size > 40 && !fits(size)) size--;
  const cols = Math.floor((area.w + gap) / (size + gap));
  const icons = await Promise.all(s.characters.map(([id]) => picture(character(id)?.icon)));
  s.characters.forEach(([id, level, eidolon], i) => {
    const b = { x: area.x + (i % cols) * (size + gap), y: area.y + Math.floor(i / cols) * (size + 26 + gap), w: size, h: size };
    const rare = character(id)?.rarity === 5 ? d.p.r5 : d.p.r4;
    d.fill(b, size * 0.16, rare, 0.2);
    d.image(icons[i], b, { r: size * 0.16 });
    d.fill({ x: b.x, y: b.y + size + 3, w: size, h: 3 }, 2, rare, 0.9);
    const small = Math.max(12, Math.min(18, size * 0.17));
    d.text(`Niv. ${level}`, b.x, b.y + size + 22, { size: small, color: d.p.dim, max: size * 0.64 });
    d.text(`E${eidolon}`, b.x + size, b.y + size + 22, { size: small, weight: 600, align: "right", color: eidolon ? d.p.accent : d.p.dim });
  });
}
