// Petits outils de dessin pour les images à partager.
// Tout passe par un canevas, qui rend pareil sur Windows et sur iPhone.

import { crop, type Focus } from "../art/art";
import { catalogue } from "../store.svelte";

export interface Palette {
  bg: string; bg2: string; panel: string; line: string; text: string; dim: string; accent: string;
  r5: string; r4: string; r3: string; ok: string; danger: string;
  light: boolean;
  display: string; body: string; figures: string;
  element: (id: string) => string;
}

/** Couleurs et polices du thème en cours : l'image ressemble à l'app de celui qui partage. */
export function themePalette(): Palette {
  const css = getComputedStyle(document.documentElement);
  const v = (name: string) => css.getPropertyValue(name).trim();
  return {
    bg: v("--bg"), bg2: v("--bg-2"), panel: v("--panel-strong"), line: v("--line"), text: v("--text"), dim: v("--text-dim"), accent: v("--accent"),
    r5: v("--r5"), r4: v("--r4"), r3: v("--r3"), ok: v("--ok"), danger: v("--danger"),
    light: document.documentElement.dataset.scheme === "light",
    display: v("--font-display"), body: v("--font-body"), figures: v("--font-figures"),
    element: (id) => v(`--el-${id.toLowerCase()}`) || v("--accent"),
  };
}

export type Picture = HTMLImageElement | null;
const pictures = new Map<string, Promise<Picture>>();

/** Attente des images, pour toute la carte : plusieurs se suivent, et leur
 *  source peut être très lente. Passé ce temps, chacune n'a plus qu'un instant. */
const PATIENCE = 12000;
const LAST_CHANCE = 1500;
let deadline = 0;
export const startPictures = () => { deadline = Date.now() + PATIENCE; };

const marked = (url: string) => `${url}${url.includes("?") ? "&" : "?"}carte`;

/** Image du jeu, ou null si elle manque : une carte se dessine toujours. */
export function picture(path: string | undefined): Promise<Picture> {
  if (!path) return Promise.resolve(null);
  // Le suffixe évite une copie gardée par l'affichage normal, sans l'accord
  // demandé par le canevas pour pouvoir exporter le dessin.
  const src = path.startsWith("./") || path.startsWith("/") || path.startsWith("data:") ? path : marked(catalogue.asset(path));
  let p = pictures.get(src);
  if (!p) {
    p = new Promise((done) => {
      const img = new Image();
      img.crossOrigin = "anonymous";
      const fail = () => { pictures.delete(src); done(null); };
      const late = setTimeout(fail, Math.max(deadline - Date.now(), LAST_CHANCE));
      img.onload = () => { clearTimeout(late); done(img); };
      img.onerror = () => { clearTimeout(late); fail(); };
      img.src = src;
    });
    // Une image du joueur pèse lourd et peut changer : pas la peine de la retenir.
    if (!path.startsWith("data:")) pictures.set(src, p);
  }
  return p;
}

export interface Box { x: number; y: number; w: number; h: number }
export interface TextStyle {
  size: number;
  weight?: 400 | 500 | 600 | 700;
  color?: string;
  font?: "display" | "body" | "figures";
  align?: "left" | "right" | "center";
  /** Largeur maximale : le texte rétrécit un peu, puis se coupe avec « … ». */
  max?: number;
  alpha?: number;
}

export class Drawing {
  readonly ctx: CanvasRenderingContext2D;

  constructor(readonly canvas: HTMLCanvasElement, readonly w: number, readonly h: number, scale: number, readonly p: Palette) {
    canvas.width = Math.round(w * scale);
    canvas.height = Math.round(h * scale);
    this.ctx = canvas.getContext("2d")!;
    this.ctx.scale(scale, scale);
    this.ctx.textBaseline = "alphabetic";
    this.ctx.imageSmoothingQuality = "high";
  }

  private font(s: TextStyle, size: number) {
    this.ctx.font = `${s.weight ?? 500} ${size}px ${this.p[s.font ?? "body"]}`;
  }

  /** Écrit une ligne, `y` étant la ligne de base. Renvoie la largeur écrite. */
  text(value: string, x: number, y: number, s: TextStyle): number {
    const { ctx } = this;
    let size = s.size;
    this.font(s, size);
    let width = ctx.measureText(value).width;
    if (s.max && width > s.max) {
      size = Math.max(size * 0.82, (size * s.max) / width);
      this.font(s, size);
      width = ctx.measureText(value).width;
      while (width > s.max && value.length > 2) {
        value = value.replace(/…$/, "").slice(0, -1).trimEnd() + "…";
        width = ctx.measureText(value).width;
      }
    }
    ctx.save();
    ctx.globalAlpha *= s.alpha ?? 1;
    ctx.fillStyle = s.color ?? this.p.text;
    ctx.textAlign = s.align ?? "left";
    ctx.fillText(value, x, y);
    ctx.restore();
    return width;
  }

  /** Écrit sur plusieurs lignes ; renvoie la ligne de base suivante. */
  lines(value: string, x: number, y: number, s: TextStyle & { max: number }, count: number, step: number): number {
    this.font(s, s.size);
    const words = value.split(" ");
    let line = "";
    let n = 1;
    while (words.length) {
      const next = line ? `${line} ${words[0]}` : words[0];
      if (line && n < count && this.ctx.measureText(next).width > s.max) {
        this.text(line, x, y, s);
        this.font(s, s.size);
        y += step;
        n++;
        line = "";
        continue;
      }
      line = next;
      words.shift();
    }
    this.text(line, x, y, s);
    return y + step;
  }

  path(b: Box, r: number) {
    this.ctx.beginPath();
    this.ctx.roundRect(b.x, b.y, b.w, b.h, Math.min(r, b.w / 2, b.h / 2));
  }

  fill(b: Box, r: number, color: string, alpha = 1) {
    this.ctx.save();
    this.ctx.globalAlpha *= alpha;
    this.ctx.fillStyle = color;
    this.path(b, r);
    this.ctx.fill();
    this.ctx.restore();
  }

  panel(b: Box, r = 18) {
    this.fill(b, r, this.p.panel, 0.82);
    this.ctx.save();
    this.ctx.strokeStyle = this.p.line;
    this.ctx.lineWidth = 1;
    this.path({ x: b.x + 0.5, y: b.y + 0.5, w: b.w - 1, h: b.h - 1 }, r);
    this.ctx.stroke();
    this.ctx.restore();
  }

  /** Remplit le cadre avec l'image. `top` : part du haut à garder quand elle dépasse (0 = tout en haut). */
  image(img: Picture, b: Box, o: { r?: number; top?: number; contain?: boolean; tint?: string } = {}) {
    if (!img) return;
    const { ctx } = this;
    const k = (o.contain ? Math.min : Math.max)(b.w / img.naturalWidth, b.h / img.naturalHeight);
    const [w, h] = [img.naturalWidth * k, img.naturalHeight * k];
    const x = b.x + (b.w - w) / 2;
    const y = b.y + (b.h - h) * (o.contain ? 0.5 : (o.top ?? 0.5));
    ctx.save();
    if (!o.contain) {
      this.path(b, o.r ?? 0);
      ctx.clip();
    }
    ctx.drawImage(o.tint ? tinted(img, o.tint) : img, x, y, w, h);
    ctx.restore();
  }

  /** Image qui se fond dans la carte sur les bords demandés (part de la taille). */
  faded(img: Picture, b: Box, edges: { left?: number; right?: number; bottom?: number; top?: number }, alpha = 1, focus?: Focus) {
    if (!img) return;
    const t = this.ctx.getTransform();
    const layer = document.createElement("canvas");
    layer.width = Math.ceil(b.w * t.a);
    layer.height = Math.ceil(b.h * t.d);
    const c = layer.getContext("2d")!;
    c.scale(t.a, t.d);
    c.imageSmoothingQuality = "high";
    // Sans cadrage choisi : centrée, et le haut gardé en entier.
    const { sx, sy, sw, sh } = crop(img.naturalWidth, img.naturalHeight, b.w, b.h, focus ?? { x: 50, y: 0, zoom: 100 });
    c.drawImage(img, sx, sy, sw, sh, 0, 0, b.w, b.h);
    c.globalCompositeOperation = "destination-in";
    const mask = (x0: number, y0: number, x1: number, y1: number) => {
      const g = c.createLinearGradient(x0, y0, x1, y1);
      g.addColorStop(0, "rgba(0,0,0,0)");
      g.addColorStop(0.5, "rgba(0,0,0,0.55)");
      g.addColorStop(1, "#000");
      c.fillStyle = g;
      c.fillRect(0, 0, b.w, b.h);
    };
    if (edges.left) mask(0, 0, b.w * edges.left, 0);
    if (edges.right) mask(b.w, 0, b.w * (1 - edges.right), 0);
    if (edges.top) mask(0, 0, 0, b.h * edges.top);
    if (edges.bottom) mask(0, b.h, 0, b.h * (1 - edges.bottom));
    this.ctx.save();
    this.ctx.globalAlpha = alpha;
    this.ctx.drawImage(layer, b.x, b.y, b.w, b.h);
    this.ctx.restore();
  }

  /** Fond de la carte : dégradé du thème, lueur et quelques étoiles, toujours les mêmes. */
  sky(glow: string, gx: number, gy: number) {
    const { ctx, w, h, p } = this;
    const g = ctx.createLinearGradient(0, 0, w * 0.6, h);
    g.addColorStop(0, p.bg);
    g.addColorStop(1, p.bg2);
    ctx.fillStyle = p.bg;
    ctx.fillRect(0, 0, w, h);
    ctx.save();
    ctx.globalAlpha = 0.7;
    ctx.fillStyle = g;
    ctx.fillRect(0, 0, w, h);
    ctx.globalAlpha = p.light ? 0.28 : 0.34;
    // Un dégradé vers un noir transparent salit les fonds clairs : même teinte, sans opacité.
    const halo = ctx.createRadialGradient(gx, gy, 0, gx, gy, Math.max(w, h) * 0.62);
    const n = 8;
    for (let i = 0; i <= n; i++) halo.addColorStop(i / n, withAlpha(glow, (1 - i / n) ** 2));
    ctx.fillStyle = halo;
    ctx.fillRect(0, 0, w, h);
    ctx.fillStyle = p.text;
    let seed = 7;
    const random = () => (seed = (seed * 16807) % 2147483647) / 2147483647;
    for (let i = 0; i < 110; i++) {
      ctx.globalAlpha = 0.08 + random() * 0.32;
      ctx.beginPath();
      ctx.arc(random() * w, random() * h, 0.5 + random() * 1.1, 0, 7);
      ctx.fill();
    }
    ctx.restore();
  }

  /** Voile vers le bas du cadre, pour que le texte posé dessus reste lisible. */
  veil(b: Box, color: string, alpha: number, reverse = false) {
    const g = this.ctx.createLinearGradient(0, b.y, 0, b.y + b.h);
    g.addColorStop(reverse ? 1 : 0, withAlpha(color, 0));
    g.addColorStop(reverse ? 0 : 1, withAlpha(color, alpha));
    this.ctx.fillStyle = g;
    this.ctx.fillRect(b.x, b.y, b.w, b.h);
  }

  stars(n: number, x: number, y: number, size: number): number {
    const color = n >= 5 ? this.p.r5 : n === 4 ? this.p.r4 : this.p.r3;
    return this.text("★".repeat(n), x, y, { size, color, font: "body" });
  }

  bar(b: Box, share: number, color: string) {
    this.fill(b, 99, this.p.text, 0.14);
    if (share > 0.004) this.fill({ ...b, w: Math.max(b.h, b.w * Math.min(1, share)) }, 99, color);
  }

  /** Étiquette arrondie ; renvoie sa largeur. */
  tag(label: string, x: number, y: number, color: string, size = 18): number {
    this.ctx.font = `600 ${size}px ${this.p.body}`;
    const w = this.ctx.measureText(label).width + size * 1.4;
    this.fill({ x, y, w, h: size * 1.75 }, 99, color, 0.18);
    this.text(label, x + size * 0.7, y + size * 1.22, { size, weight: 600, color });
    return w;
  }
}

/** #rrggbb et une opacité. */
function withAlpha(color: string, a: number): string {
  return /^#[0-9a-f]{6}$/i.test(color) ? color + Math.round(a * 255).toString(16).padStart(2, "0") : a > 0.5 ? color : "rgba(0,0,0,0)";
}

/** Les icônes blanches du jeu, dans la couleur du texte. */
function tinted(img: HTMLImageElement, color: string): HTMLCanvasElement {
  const c = document.createElement("canvas");
  c.width = img.naturalWidth;
  c.height = img.naturalHeight;
  const x = c.getContext("2d")!;
  x.drawImage(img, 0, 0);
  x.globalCompositeOperation = "source-in";
  x.fillStyle = color;
  x.fillRect(0, 0, c.width, c.height);
  return c;
}
