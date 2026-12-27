<script lang="ts">
  // Plan d'un étage : on le glisse, on zoome (molette, deux doigts, boutons,
  // clavier), et chaque point s'ouvre d'un clic.
  import type { Floor, Label, RawPoint } from "../../lib/carte";
  import { kindOf } from "../../lib/carte";
  import { carte } from "../../lib/carte.svelte";
  import Icon from "../Icon.svelte";

  let { floor, points, selected, covered = false, onselect, onmark }: {
    /** Le bas du plan est caché par la fiche du point (téléphone). */
    covered?: boolean;
    floor: Floor;
    points: readonly { raw: RawPoint; label: Label }[];
    selected: number;
    onselect: (id: number) => void;
    onmark: (id: number) => void;
  } = $props();

  const MAX = 3;
  let view: HTMLElement;
  let width = $state(0);
  let height = $state(0);
  let zoom = $state(1);
  let x = $state(0);
  let y = $state(0);
  let attempt = $state(0);
  /** Dernière image arrivée, et dernière refusée : l'état du plan en découle. */
  let arrived = $state("");
  let refused = $state("");
  const image = $derived(`${floor.img} ${attempt}`);

  /** Partie dessinée du plan, sans ses marges vides. */
  const box = $derived.by(() => {
    const [w, h] = floor.size;
    const [px, py] = floor.pad ?? [0, 0];
    return { w: Math.max(80, w - 2 * px), h: Math.max(80, h - 2 * py) };
  });
  const fitted = $derived(Math.min(1.6, (width - 40) / box.w, (height - 40) / box.h));
  const min = $derived(Math.min(fitted, 1) * 0.6);

  function fit() {
    zoom = Math.max(0.02, fitted);
    x = (width - floor.size[0] * zoom) / 2;
    y = (height - floor.size[1] * zoom) / 2;
  }
  // Nouveau plan, ou fenêtre redimensionnée : on le voit en entier.
  let shown = "";
  $effect(() => {
    const now = `${floor.id} ${width} ${height}`;
    if (!width || !height || now === shown) return;
    shown = now;
    fit();
  });
  // Un point choisi hors de vue (depuis la recherche) est amené au centre.
  $effect(() => {
    const p = points.find((q) => q.raw[0] === selected)?.raw;
    if (!p || !width) return;
    const [sx, sy] = [x + (floor.origin[0] + p[2]) * zoom, y + (floor.origin[1] + p[3]) * zoom];
    const bottom = covered ? height * 0.4 : height;
    if (sx < 24 || sy < 24 || sx > width - 24 || sy > bottom - 24) {
      x += width / 2 - sx;
      y += bottom / 2 - sy;
    }
  });

  /** Zoome autour d'un endroit de l'écran, qui ne bouge pas. */
  function zoomAt(factor: number, cx = width / 2, cy = height / 2) {
    const next = Math.min(MAX, Math.max(min, zoom * factor));
    x = cx - ((cx - x) * next) / zoom;
    y = cy - ((cy - y) * next) / zoom;
    zoom = next;
    keep();
  }
  /** Le plan ne sort jamais entièrement de la fenêtre. */
  function keep() {
    const [w, h] = [floor.size[0] * zoom, floor.size[1] * zoom];
    x = Math.min(width - 80, Math.max(80 - w, x));
    y = Math.min(height - 80, Math.max(80 - h, y));
  }

  // Doigts ou souris posés sur le plan. Un clic reste un clic : le glissement ne
  // commence qu'après quelques pixels.
  const down = new Map<number, { x: number; y: number }>();
  let dragging = $state(false);
  let travelled = 0;
  const at = (e: { clientX: number; clientY: number }) => {
    const r = view.getBoundingClientRect();
    return { x: e.clientX - r.left, y: e.clientY - r.top };
  };
  function onpointerdown(e: PointerEvent) {
    if (e.button !== 0) return;
    if (!down.size) travelled = 0;
    down.set(e.pointerId, at(e));
  }
  function onpointermove(e: PointerEvent) {
    const before = down.get(e.pointerId);
    if (!before) return;
    const now = at(e);
    travelled += Math.hypot(now.x - before.x, now.y - before.y);
    if (!dragging && travelled < 5) return;
    if (!dragging) {
      dragging = true;
      for (const id of down.keys()) view.setPointerCapture(id);
    }
    const other = [...down].find(([id]) => id !== e.pointerId)?.[1];
    down.set(e.pointerId, now);
    if (other) {
      const [a, b] = [Math.hypot(before.x - other.x, before.y - other.y), Math.hypot(now.x - other.x, now.y - other.y)];
      x += (now.x - before.x) / 2;
      y += (now.y - before.y) / 2;
      if (a > 0) zoomAt(b / a, (now.x + other.x) / 2, (now.y + other.y) / 2);
    } else {
      x += now.x - before.x;
      y += now.y - before.y;
      keep();
    }
  }
  function onpointerup(e: PointerEvent) {
    down.delete(e.pointerId);
    if (!down.size) dragging = false;
  }
  function onclick(e: MouseEvent) {
    if (travelled >= 5) return;
    if (!(e.target as Element).closest("button")) onselect(0);
  }
  // Posé à la main : la page ne doit pas défiler en même temps.
  function wheel(node: HTMLElement) {
    const on = (e: WheelEvent) => {
      e.preventDefault();
      const p = at(e);
      zoomAt(Math.exp(-Math.max(-120, Math.min(120, e.deltaY)) * 0.0022), p.x, p.y);
    };
    node.addEventListener("wheel", on, { passive: false });
    return () => node.removeEventListener("wheel", on);
  }
  function onkeydown(e: KeyboardEvent) {
    const step = 80;
    if (e.key === "+" || e.key === "=") zoomAt(1.3);
    else if (e.key === "-") zoomAt(1 / 1.3);
    else if (e.key === "0") fit();
    else if (e.key === "ArrowLeft") x += step;
    else if (e.key === "ArrowRight") x -= step;
    else if (e.key === "ArrowUp") y += step;
    else if (e.key === "ArrowDown") y -= step;
    else return;
    e.preventDefault();
    keep();
  }
</script>

<!-- Le plan se pilote aussi au clavier : flèches, + et -. -->
<!-- svelte-ignore a11y_no_noninteractive_tabindex, a11y_no_noninteractive_element_interactions -->
<div
  class="view" class:dragging bind:this={view} bind:clientWidth={width} bind:clientHeight={height}
  role="application" aria-label="Plan : flèches pour se déplacer, plus et moins pour zoomer" tabindex="0"
  {onpointerdown} {onpointermove} {onpointerup} onpointercancel={onpointerup} {onclick} {onkeydown} {@attach wheel}
>
  <div class="sheet" style:width="{floor.size[0]}px" style:height="{floor.size[1]}px" style:transform="translate({x}px, {y}px) scale({zoom})" style:--unscale={1 / zoom}>
    {#key image}
      <img src={carte.image(floor.img, "plan")} alt="" draggable="false" class:ready={arrived === image} onload={() => (arrived = image)} onerror={() => (refused = image)} />
    {/key}
    {#each points as { raw, label } (raw[0])}
      {@const done = carte.found.has(raw[0])}
      <button
        class="point {label.kind}" class:done class:selected={selected === raw[0]}
        style:left="{floor.origin[0] + raw[2]}px" style:top="{floor.origin[1] + raw[3]}px"
        aria-label="{kindOf(label.kind).one} : {label.name}{done ? ', trouvé' : ''}" aria-pressed={selected === raw[0]}
        onclick={() => travelled < 5 && onselect(raw[0])}
        oncontextmenu={(e) => { e.preventDefault(); onmark(raw[0]); }}
      >
        {#if label.icon}<img src={carte.image(label.icon, "icone")} alt="" draggable="false" loading="lazy" />{:else}<Icon name="place" size={16} />{/if}
        {#if raw[6] > 1}<span class="many">{raw[6]}</span>{/if}
        {#if done}<span class="tick"><Icon name="check" size={11} /></span>{/if}
      </button>
    {/each}
  </div>

  {#if refused !== image && arrived !== image}<p class="state dim">Le plan arrive…</p>
  {:else if refused === image}
    <div class="state stack">
      <p>Le plan n'a pas pu être chargé. Vérifie ta connexion.</p>
      <button onclick={() => attempt++}>Réessayer</button>
    </div>
  {/if}

  <div class="zoom">
    <button class="icon-only" aria-label="Zoomer" title="Zoomer" onclick={() => zoomAt(1.4)}><Icon name="plus" /></button>
    <button class="icon-only" aria-label="Dézoomer" title="Dézoomer" onclick={() => zoomAt(1 / 1.4)}><Icon name="minus" /></button>
    <button class="icon-only" aria-label="Voir tout le plan" title="Voir tout le plan" onclick={fit}><Icon name="wide" size={18} /></button>
  </div>
</div>

<style>
  .view { position: relative; width: 100%; height: 100%; overflow: hidden; cursor: grab; touch-action: none; user-select: none; -webkit-user-select: none; -webkit-touch-callout: none; }
  .view:focus-visible { outline-offset: -3px; }
  .dragging { cursor: grabbing; }
  .sheet { position: absolute; left: 0; top: 0; transform-origin: 0 0; }
  .sheet > img { width: 100%; height: 100%; opacity: 0; transition: opacity calc(var(--speed) * 2); pointer-events: none; }
  .sheet > img.ready { opacity: 1; filter: brightness(1.7); }
  /* Les plans sont dessinés pour un fond sombre, dans des gris très proches. */
  :global([data-scheme="light"]) .sheet > img.ready { filter: brightness(1.25); }
  .point {
    --ring: color-mix(in srgb, var(--text) 45%, transparent);
    position: absolute; width: 32px; height: 32px; min-height: 0; padding: 0; margin: -16px 0 0 -16px;
    border-radius: 50%; corner-shape: round; background: rgb(18 22 34 / 0.86); color: #f2f1ec; border: 1.5px solid var(--ring);
    transform: scale(var(--unscale)); transition: none;
  }
  .point:hover:not(:disabled) { background: rgb(18 22 34); z-index: 2; border-color: #fff; }
  .point:active:not(:disabled) { transform: scale(var(--unscale)); }
  .point img { width: 26px; height: 26px; object-fit: contain; pointer-events: none; }
  .visible { --ring: var(--r4); }
  .hidden { --ring: var(--danger); }
  .puzzle { --ring: var(--r5); }
  .collect { --ring: var(--ok); }
  .done { opacity: 0.45; }
  .selected { opacity: 1; z-index: 3; border-color: #fff; outline: 3px solid var(--accent); outline-offset: 2px; }
  .tick, .many { position: absolute; display: grid; place-items: center; min-width: 15px; height: 15px; border-radius: 8px; font-size: 0.68rem; font-weight: 700; }
  .tick { right: -1px; bottom: -1px; background: var(--ok); color: #10131c; }
  .many { right: -1px; top: -1px; padding: 0 3px; background: #f2f1ec; color: #10131c; }
  .state { position: absolute; inset: 0; place-content: center; align-items: center; justify-content: center; display: flex; text-align: center; padding: var(--s4); pointer-events: none; }
  .state button { pointer-events: auto; }
  .zoom { position: absolute; right: var(--s3); bottom: var(--s3); display: flex; flex-direction: column; gap: 6px; }
  .zoom button { background: var(--panel-strong); border-color: var(--edge); }
</style>
