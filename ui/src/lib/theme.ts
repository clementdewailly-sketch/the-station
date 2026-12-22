// Système de thème : chaque couleur, taille et forme est une variable CSS
// (« jeton de design »). Les règles de lisibilité (contraste WCAG AA) sont
// vérifiées et corrigées automatiquement : un thème ne peut pas les casser.

export type BaseTheme = "nuit" | "clair" | "contraste" | "jarilo" | "luofu" | "penacony" | "amphoreus";
export type Corners = "cut" | "round" | "square";
export type Density = "compact" | "normal" | "airy";
export type Motion = "full" | "reduced" | "none";
export type Background = "plain" | "gradient" | "stars" | "image";

export interface ThemeSettings {
  version: 1;
  base: BaseTheme;
  /** Couleur d'accent libre (#rrggbb) ; vide = accent du thème de base. */
  accent: string;
  textSize: 1 | 2 | 3 | 4 | 5;
  density: Density;
  corners: Corners;
  background: Background;
  /** Image de fond (data URL), utilisée si background = "image". */
  image: string;
  imageBlur: number;
  imageOpacity: number;
  motion: Motion;
}

export const defaultTheme: ThemeSettings = {
  version: 1,
  base: "nuit",
  accent: "",
  textSize: 3,
  density: "normal",
  corners: "cut",
  background: "stars",
  image: "",
  imageBlur: 6,
  imageOpacity: 35,
  motion: "full",
};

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
    bg: "#090c18",
    bg2: "#141a36",
    panel: "rgba(22, 28, 58, 0.72)",
    panelStrong: "#1a2146",
    line: "rgba(255, 255, 255, 0.14)",
    text: "#eef0f7",
    textDim: "#a9b0c8",
    accent: "#e3c27e",
    r5: "#e8c477",
    r4: "#b79cf0",
    r3: "#7fb2ee",
    danger: "#ff8a8a",
    ok: "#7fdca4",
  },
  clair: {
    label: "Clair",
    dark: false,
    bg: "#eef0f6",
    bg2: "#dfe4f1",
    panel: "rgba(255, 255, 255, 0.82)",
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

const textSizes = { 1: 13, 2: 14.5, 3: 16, 4: 17.5, 5: 19 } as const;
const densities = { compact: 0.75, normal: 1, airy: 1.3 } as const;

export interface AppliedTheme {
  accent: string;
  accentAdjusted: boolean;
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
  const vars: Record<string, string> = {
    "--bg": p.bg,
    "--bg-2": p.bg2,
    "--panel": p.panel,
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
  root.dataset.scheme = p.dark ? "dark" : "light";
  root.style.colorScheme = p.dark ? "dark" : "light";
  return { accent, accentAdjusted: a1.adjusted || a2.adjusted };
}

/** Vérifie et complète un thème importé (champs manquants ou invalides → défaut). */
export function sanitizeTheme(input: unknown): ThemeSettings {
  const t = { ...defaultTheme };
  if (!input || typeof input !== "object") return t;
  const o = input as Record<string, unknown>;
  if (typeof o.base === "string" && o.base in palettes) t.base = o.base as BaseTheme;
  if (typeof o.accent === "string" && (o.accent === "" || /^#[0-9a-f]{6}$/i.test(o.accent))) t.accent = o.accent;
  if (typeof o.textSize === "number" && [1, 2, 3, 4, 5].includes(o.textSize)) t.textSize = o.textSize as ThemeSettings["textSize"];
  if (o.density === "compact" || o.density === "normal" || o.density === "airy") t.density = o.density;
  if (o.corners === "cut" || o.corners === "round" || o.corners === "square") t.corners = o.corners;
  if (o.background === "plain" || o.background === "gradient" || o.background === "stars" || o.background === "image") t.background = o.background;
  if (typeof o.image === "string" && (o.image === "" || o.image.startsWith("data:image/"))) t.image = o.image;
  if (typeof o.imageBlur === "number") t.imageBlur = Math.max(0, Math.min(30, o.imageBlur));
  if (typeof o.imageOpacity === "number") t.imageOpacity = Math.max(0, Math.min(100, o.imageOpacity));
  if (o.motion === "full" || o.motion === "reduced" || o.motion === "none") t.motion = o.motion;
  if (t.background === "image" && !t.image) t.background = "stars";
  return t;
}
