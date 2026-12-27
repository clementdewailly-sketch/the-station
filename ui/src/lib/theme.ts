// Système de thème : chaque couleur, taille et forme est une variable CSS
// (« jeton de design »). Les règles de lisibilité (contraste WCAG AA) sont
// vérifiées et corrigées automatiquement : un thème ne peut pas les casser.

export type BaseTheme = "nuit" | "express" | "clair" | "contraste" | "jarilo" | "luofu" | "penacony" | "amphoreus" | "herta";
export type Corners = "soft" | "round" | "cut" | "square";
export type Density = "compact" | "normal" | "airy";
export type Motion = "full" | "reduced" | "none";
export type Background = "plain" | "gradient" | "stars" | "image" | "character";
export type Surface = "soft" | "glass" | "outline";
export type Font = "barlow" | "condensed" | "sora" | "exo" | "legible";
export type NavLayout = "full" | "compact" | "top";
export type Buttons = "pale" | "accent";
export type Cards = "portrait" | "compact";

export interface ThemeSettings {
  version: 2;
  base: BaseTheme;
  /** Couleur d'accent libre (#rrggbb) ; vide = accent du thème de base. */
  accent: string;
  font: Font;
  textSize: 1 | 2 | 3 | 4 | 5;
  density: Density;
  corners: Corners;
  surface: Surface;
  buttons: Buttons;
  /** Menu : colonne avec les noms, colonne d'icônes, ou barre en haut. */
  nav: NavLayout;
  /** Cartes de personnages : grandes illustrations ou lignes compactes. */
  cards: Cards;
  /** Contenu sur toute la largeur de la fenêtre. */
  wide: boolean;
  /** Teinte les pages de personnages avec la couleur de leur élément. */
  elementTint: boolean;
  background: Background;
  /** Ciel étoilé : quantité d'étoiles (0 à 100) et défilement. */
  stars: number;
  starsMove: boolean;
  /** Image de fond (data URL), utilisée si background = "image". */
  image: string;
  /** Personnage illustré en fond, si background = "character". */
  artwork: number;
  imageBlur: number;
  imageOpacity: number;
  motion: Motion;
}

export const defaultTheme: ThemeSettings = {
  version: 2,
  base: "nuit",
  accent: "",
  font: "barlow",
  textSize: 3,
  density: "normal",
  corners: "soft",
  surface: "soft",
  buttons: "pale",
  nav: "full",
  cards: "portrait",
  wide: false,
  elementTint: true,
  background: "stars",
  stars: 50,
  starsMove: true,
  image: "",
  artwork: 1308,
  imageBlur: 6,
  imageOpacity: 35,
  motion: "full",
};

/** Un thème enregistré sous un nom par l'utilisateur. */
export interface SavedTheme {
  name: string;
  theme: ThemeSettings;
}

interface Palette {
  label: string;
  dark: boolean;
  bg: string;
  bg2: string;
  panel: string;
  panelStrong: string;
  line: string;
  text: string;
  textDim: string;
  accent: string;
  r5: string;
  r4: string;
  r3: string;
  danger: string;
  ok: string;
}

export const palettes: Record<BaseTheme, Palette> = {
  nuit: {
    label: "Nuit astrale",
    dark: true,
    bg: "#0f131d",
    bg2: "#28334d",
    panel: "rgba(38, 46, 66, 0.55)",
    panelStrong: "#1d2433",
    line: "rgba(226, 234, 255, 0.11)",
    text: "#f2f1ec",
    textDim: "#a8b0c2",
    accent: "#f0c98a",
    r5: "#e8c477",
    r4: "#b79cf0",
    r3: "#7fb2ee",
    danger: "#ff8a8a",
    ok: "#7fdca4",
  },
  express: {
    label: "Express (noir)",
    dark: true,
    bg: "#0b0b0d",
    bg2: "#1f1e21",
    panel: "rgba(255, 255, 255, 0.05)",
    panelStrong: "#1a1a1d",
    line: "rgba(255, 255, 255, 0.1)",
    text: "#f4f2ee",
    textDim: "#aaa7a1",
    accent: "#e9e4d8",
    r5: "#e8c477",
    r4: "#b79cf0",
    r3: "#7fb2ee",
    danger: "#ff8a8a",
    ok: "#7fdca4",
  },
  herta: {
    label: "Station Herta (lilas)",
    dark: true,
    bg: "#15131f",
    bg2: "#3a3357",
    panel: "rgba(64, 57, 94, 0.5)",
    panelStrong: "#272239",
    line: "rgba(232, 224, 255, 0.12)",
    text: "#f4f1fa",
    textDim: "#b6aecb",
    accent: "#c9b3ff",
    r5: "#e8c477",
    r4: "#c8a8ff",
    r3: "#8fc0f5",
    danger: "#ff9b9b",
    ok: "#7fdca4",
  },
  clair: {
    label: "Clair",
    dark: false,
    bg: "#e9ecf2",
    bg2: "#d3dbea",
    panel: "rgba(255, 255, 255, 0.86)",
    panelStrong: "#ffffff",
    line: "rgba(20, 26, 54, 0.16)",
    text: "#141a36",
    textDim: "#4a5270",
    accent: "#8a6420",
    r5: "#8a6420",
    r4: "#6a46b8",
    r3: "#2a62a8",
    danger: "#b3261e",
    ok: "#1e7a46",
  },
  contraste: {
    label: "Contraste élevé",
    dark: true,
    bg: "#000000",
    bg2: "#000000",
    panel: "#0b0b0b",
    panelStrong: "#141414",
    line: "rgba(255, 255, 255, 0.6)",
    text: "#ffffff",
    textDim: "#e2e2e2",
    accent: "#ffd866",
    r5: "#ffd866",
    r4: "#d6b8ff",
    r3: "#9fd0ff",
    danger: "#ff9b9b",
    ok: "#8cffb6",
  },
  jarilo: {
    label: "Jarilo-VI (givre)",
    dark: true,
    bg: "#0a1220",
    bg2: "#16283f",
    panel: "rgba(20, 38, 62, 0.72)",
    panelStrong: "#18304d",
    line: "rgba(200, 230, 255, 0.16)",
    text: "#eef6ff",
    textDim: "#a8bdd3",
    accent: "#9fd4ff",
    r5: "#e8c477",
    r4: "#b79cf0",
    r3: "#7fb2ee",
    danger: "#ff8a8a",
    ok: "#7fdca4",
  },
  luofu: {
    label: "Luofu (jade)",
    dark: true,
    bg: "#08140f",
    bg2: "#12281f",
    panel: "rgba(18, 40, 32, 0.72)",
    panelStrong: "#163228",
    line: "rgba(210, 255, 235, 0.15)",
    text: "#edf7f1",
    textDim: "#a5c0b2",
    accent: "#7fe0b8",
    r5: "#e8c477",
    r4: "#b79cf0",
    r3: "#7fb2ee",
    danger: "#ff8a8a",
    ok: "#a6e39a",
  },
  penacony: {
    label: "Penacony (rêve)",
    dark: true,
    bg: "#140a1c",
    bg2: "#2a1440",
    panel: "rgba(40, 20, 58, 0.72)",
    panelStrong: "#311a4a",
    line: "rgba(255, 220, 255, 0.15)",
    text: "#f8eefc",
    textDim: "#c6aed2",
    accent: "#ff9ad5",
    r5: "#e8c477",
    r4: "#c8a8ff",
    r3: "#8fc0f5",
    danger: "#ff9b9b",
    ok: "#7fdca4",
  },
  amphoreus: {
    label: "Amphoreus (marbre)",
    dark: true,
    bg: "#14100a",
    bg2: "#2a2014",
    panel: "rgba(46, 36, 22, 0.72)",
    panelStrong: "#33281a",
    line: "rgba(255, 240, 210, 0.16)",
    text: "#fbf5ea",
    textDim: "#cdbfa5",
    accent: "#f0c674",
    r5: "#f0c674",
    r4: "#c4a6f2",
    r3: "#8cbcf2",
    danger: "#ff9b8a",
    ok: "#9edc8f",
  },
};

/** Couleurs des éléments (texte toujours accompagné de l'icône et du nom). */
export const elementColors: Record<string, string> = {
  Physical: "#d7dbe3",
  Fire: "#f27e5b",
  Ice: "#8fd3f2",
  Thunder: "#c98cf2",
  Wind: "#7fdcb0",
  Quantum: "#9a94f5",
  Imaginary: "#f2d66b",
};

// ---------------------------------------------------------------------------
// Contraste (WCAG 2.x)
// ---------------------------------------------------------------------------

type Rgb = [number, number, number];

export function parseColor(c: string): Rgb | null {
  const hex = c.trim().match(/^#([0-9a-f]{6})$/i);
  if (hex) {
    const n = parseInt(hex[1], 16);
    return [(n >> 16) & 255, (n >> 8) & 255, n & 255];
  }
  const rgb = c.match(/rgba?\(\s*(\d+)[\s,]+(\d+)[\s,]+(\d+)/i);
  if (rgb) return [+rgb[1], +rgb[2], +rgb[3]];
  return null;
}

function channel(v: number): number {
  const s = v / 255;
  return s <= 0.03928 ? s / 12.92 : Math.pow((s + 0.055) / 1.055, 2.4);
}

export function luminance([r, g, b]: Rgb): number {
  return 0.2126 * channel(r) + 0.7152 * channel(g) + 0.0722 * channel(b);
}

export function contrast(a: string, b: string): number {
  const ca = parseColor(a);
  const cb = parseColor(b);
  if (!ca || !cb) return 21;
  const la = luminance(ca);
  const lb = luminance(cb);
  return (Math.max(la, lb) + 0.05) / (Math.min(la, lb) + 0.05);
}

function toHex([r, g, b]: Rgb): string {
  return "#" + [r, g, b].map((v) => Math.round(Math.min(255, Math.max(0, v))).toString(16).padStart(2, "0")).join("");
}

/** Mélange une couleur vers le blanc (t > 0) ou le noir (t < 0). */
function shade(c: Rgb, t: number): Rgb {
  const target = t > 0 ? 255 : 0;
  const k = Math.abs(t);
  return [c[0] + (target - c[0]) * k, c[1] + (target - c[1]) * k, c[2] + (target - c[2]) * k];
}

/**
 * Ajuste une couleur jusqu'à atteindre le contraste demandé sur le fond,
 * en l'éclaircissant (fond sombre) ou en l'assombrissant (fond clair).
 */
export function ensureContrast(color: string, background: string, min = 4.5): { color: string; adjusted: boolean } {
  const c = parseColor(color);
  const bg = parseColor(background);
  if (!c || !bg) return { color, adjusted: false };
  if (contrast(color, background) >= min) return { color, adjusted: false };
  const lighten = luminance(bg) < 0.4;
  for (let i = 1; i <= 20; i++) {
    const candidate = toHex(shade(c, (lighten ? 1 : -1) * i * 0.05));
    if (contrast(candidate, background) >= min) return { color: candidate, adjusted: true };
  }
  return { color: lighten ? "#ffffff" : "#000000", adjusted: true };
}

// ---------------------------------------------------------------------------
// Application
// ---------------------------------------------------------------------------

const textSizes = { 1: 13, 2: 14, 3: 15.5, 4: 17, 5: 19 } as const;
const densities = { compact: 0.75, normal: 1, airy: 1.3 } as const;

const fallback = '"Noto Sans", "Segoe UI", system-ui, sans-serif';
export const fonts: Record<Font, { label: string; body: string; display: string; figures: string }> = {
  barlow: { label: "Barlow", body: `"Barlow", ${fallback}`, display: `"Barlow", ${fallback}`, figures: `"Barlow Condensed", "Barlow", ${fallback}` },
  condensed: { label: "Barlow étroite", body: `"Barlow", ${fallback}`, display: `"Barlow Condensed", "Barlow", ${fallback}`, figures: `"Barlow Condensed", "Barlow", ${fallback}` },
  sora: { label: "Sora", body: `"Barlow", ${fallback}`, display: `"Sora", ${fallback}`, figures: `"Sora", ${fallback}` },
  exo: { label: "Exo", body: `"Exo 2", ${fallback}`, display: `"Exo 2", ${fallback}`, figures: `"Exo 2", ${fallback}` },
  legible: { label: "Atkinson (très lisible)", body: `"Atkinson Hyperlegible Next", ${fallback}`, display: `"Atkinson Hyperlegible Next", ${fallback}`, figures: `"Atkinson Hyperlegible Next", ${fallback}` },
};

export interface AppliedTheme {
  accent: string;
  accentAdjusted: boolean;
}

/** Une couleur d'accent lisible sur ce thème, et ce qui va avec, pour une partie de l'écran. */
export function accentVars(color: string, t: ThemeSettings): Record<string, string> {
  const p = palettes[t.base] ?? palettes.nuit;
  const accent = ensureContrast(ensureContrast(color, p.panelStrong).color, p.bg).color;
  return {
    "--accent": accent,
    "--accent-ink": contrast("#000000", accent) >= contrast("#ffffff", accent) ? "#0a0a12" : "#ffffff",
    "--accent-soft": accent + "26",
  };
}

/** Applique un thème à la page et renvoie les ajustements de lisibilité faits. */
export function applyTheme(t: ThemeSettings, root: HTMLElement = document.documentElement): AppliedTheme {
  const p = palettes[t.base] ?? palettes.nuit;
  const panelSolid = p.panelStrong;
  // L'accent sert aussi de couleur de texte : il doit être lisible sur les panneaux.
  const wanted = /^#[0-9a-f]{6}$/i.test(t.accent) ? t.accent : p.accent;
  const a1 = ensureContrast(wanted, panelSolid);
  const a2 = ensureContrast(a1.color, p.bg);
  const accent = a2.color;
  const accentInk = contrast("#000000", accent) >= contrast("#ffffff", accent) ? "#0a0a12" : "#ffffff";

  const dim = ensureContrast(p.textDim, panelSolid).color;
  const f = fonts[t.font] ?? fonts.barlow;
  const button = t.buttons === "accent" ? accent : p.text;
  const buttonInk = t.buttons === "accent" ? accentInk : p.dark ? p.bg : "#ffffff";
  const vars: Record<string, string> = {
    "--font-body": f.body,
    "--font-display": f.display,
    "--font-figures": f.figures,
    "--button": button,
    "--button-ink": buttonInk,
    "--bg": p.bg,
    "--bg-2": p.bg2,
    // Presque opaque par défaut, pour que rien ne passe derrière le texte ; vitré sur demande.
    "--panel": t.surface === "glass" || !p.dark ? p.panel : p.panelStrong + "e0",
    "--panel-strong": p.panelStrong,
    "--line": p.line,
    "--text": p.text,
    "--text-dim": dim,
    "--accent": accent,
    "--accent-ink": accentInk,
    "--accent-soft": accent + "26",
    "--r5": ensureContrast(p.r5, panelSolid).color,
    "--r4": ensureContrast(p.r4, panelSolid).color,
    "--r3": ensureContrast(p.r3, panelSolid).color,
    "--danger": ensureContrast(p.danger, panelSolid).color,
    "--ok": ensureContrast(p.ok, panelSolid).color,
    "--font-size": `${textSizes[t.textSize] ?? 16}px`,
    "--space": String(densities[t.density] ?? 1),
    "--bg-blur": `${Math.max(0, Math.min(30, t.imageBlur))}px`,
    "--bg-opacity": String(Math.max(0, Math.min(100, t.imageOpacity)) / 100),
  };
  for (const [el, color] of Object.entries(elementColors)) {
    vars[`--el-${el.toLowerCase()}`] = ensureContrast(color, panelSolid, 3).color;
  }
  for (const [k, v] of Object.entries(vars)) root.style.setProperty(k, v);
  root.dataset.corners = t.corners;
  root.dataset.motion = t.motion;
  root.dataset.background = t.background;
  root.dataset.surface = t.base === "contraste" ? "outline" : t.surface;
  root.dataset.wide = String(t.wide);
  root.dataset.scheme = p.dark ? "dark" : "light";
  root.style.colorScheme = p.dark ? "dark" : "light";
  return { accent, accentAdjusted: a1.adjusted || a2.adjusted };
}

const choices: { [K in keyof ThemeSettings]?: readonly ThemeSettings[K][] } = {
  base: Object.keys(palettes) as BaseTheme[],
  font: Object.keys(fonts) as Font[],
  textSize: [1, 2, 3, 4, 5],
  density: ["compact", "normal", "airy"],
  corners: ["soft", "round", "cut", "square"],
  surface: ["soft", "glass", "outline"],
  buttons: ["pale", "accent"],
  nav: ["full", "compact", "top"],
  cards: ["portrait", "compact"],
  wide: [true, false],
  elementTint: [true, false],
  background: ["plain", "gradient", "stars", "image", "character"],
  starsMove: [true, false],
  motion: ["full", "reduced", "none"],
};

/** Vérifie et complète un thème importé (champs manquants ou invalides → défaut). */
export function sanitizeTheme(input: unknown): ThemeSettings {
  const t = { ...defaultTheme };
  if (!input || typeof input !== "object") return t;
  const o = { ...(input as Record<string, unknown>) };
  // Avant la version 2, les coins coupés étaient la valeur de départ, pas un choix.
  if (o.version === 1 && o.corners === "cut") delete o.corners;
  for (const [key, allowed] of Object.entries(choices)) {
    if ((allowed as readonly unknown[]).includes(o[key])) Object.assign(t, { [key]: o[key] });
  }
  const between = (v: unknown, max: number, or: number) => (typeof v === "number" && Number.isFinite(v) ? Math.max(0, Math.min(max, v)) : or);
  if (typeof o.accent === "string" && (o.accent === "" || /^#[0-9a-f]{6}$/i.test(o.accent))) t.accent = o.accent;
  if (typeof o.image === "string" && (o.image === "" || o.image.startsWith("data:image/"))) t.image = o.image;
  t.stars = between(o.stars, 100, t.stars);
  t.artwork = between(o.artwork, 1e6, t.artwork);
  t.imageBlur = between(o.imageBlur, 30, t.imageBlur);
  t.imageOpacity = between(o.imageOpacity, 100, t.imageOpacity);
  if (t.background === "image" && !t.image) t.background = "stars";
  return t;
}
