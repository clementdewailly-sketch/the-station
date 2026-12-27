<script lang="ts">
  // Fond de l'app : uni, dégradé, ciel étoilé ou image choisie.
  // Les étoiles sont dessinées une seule fois dans des tuiles, puis seulement
  // déplacées par la carte graphique : aucun calcul par image.
  import { looks } from "../lib/art/looks.svelte";
  import { app, catalogue } from "../lib/store.svelte";

  const TILE = 900;
  /** Trois profondeurs : [étoiles au maximum, taille en pixels, durée d'un tour en secondes]. */
  const depths = [
    [260, 0.7, 420],
    [70, 1, 260],
    [14, 1.4, 160],
  ] as const;

  /** Hasard reproductible : le ciel est le même à chaque ouverture. */
  function dice(seed: number) {
    return () => {
      seed = (seed + 0x6d2b79f5) | 0;
      let t = Math.imul(seed ^ (seed >>> 15), 1 | seed);
      t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t;
      return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
    };
  }

  function tile(count: number, size: number, seed: number): string {
    const c = document.createElement("canvas");
    const k = Math.min(2, window.devicePixelRatio || 1);
    c.width = c.height = TILE * k;
    const g = c.getContext("2d");
    if (!g) return "";
    g.scale(k, k);
    const r = dice(seed);
    const tints = ["#ffffff", "#ffffff", "#dfe8ff", "#ffe9c9"];
    for (let i = 0; i < count; i++) {
      const x = 4 + r() * (TILE - 8);
      const y = 4 + r() * (TILE - 8);
      const s = size * (0.6 + r() * 0.8);
      g.globalAlpha = 0.25 + r() * 0.75;
      g.fillStyle = tints[Math.floor(r() * tints.length)];
      g.beginPath();
      g.arc(x, y, s, 0, 7);
      g.fill();
    }
    return `url(${c.toDataURL()})`;
  }

  // Page d'un personnage : son illustration, floutée, si le joueur l'a demandé.
  const behind = $derived.by(() => {
    const id = app.page === "character" ? Number(app.params.id) : 0;
    if (!id || !looks.of(id).backdrop) return null;
    const look = looks.of(id);
    return { src: catalogue.asset(looks.path(id) || (catalogue.characters.get(id)?.portrait ?? "")), at: `${look.x}% ${look.y}%` };
  });

  const t = $derived(app.theme);
  const layers = $derived(t.background === "stars" ? depths.map(([n, size, time], i) => ({ image: tile(Math.round((n * t.stars) / 50), size, 7 + i), time })) : []);
</script>

<div class="backdrop {t.background}" aria-hidden="true">
  {#if t.background === "image" && t.image}
    <div class="image" style:background-image="url({t.image})"></div>
  {/if}
  {#if t.background === "character" && catalogue.pack}
    {#key t.artwork}<img class="artwork" src={catalogue.asset(catalogue.characters.get(t.artwork)?.portrait ?? "")} alt="" decoding="async" />{/key}
  {/if}
  {#if t.background === "stars"}
    <div class="sky" class:moving={t.starsMove && t.motion === "full"} style:--tile="{TILE}px">
      {#each layers as l, i (i)}<div class="layer" style:background-image={l.image} style:animation-duration="{l.time}s"></div>{/each}
      <div class="comet"></div>
    </div>
  {/if}
  {#if behind?.src}{#key behind.src}<img class="behind" src={behind.src} style:object-position={behind.at} alt="" decoding="async" />{/key}{/if}
</div>

<style>
  .backdrop { position: fixed; inset: 0; z-index: -1; background: var(--bg); overflow: hidden; }
  .gradient, .stars, .character {
    background:
      radial-gradient(ellipse 90% 70% at 85% -10%, var(--bg-2), transparent 70%),
      radial-gradient(ellipse 60% 55% at 10% 110%, color-mix(in srgb, var(--bg-2) 80%, var(--accent) 8%), transparent 70%),
      var(--bg);
  }
  .sky { position: absolute; inset: 0; opacity: 0.42; }
  :global([data-scheme="light"]) .sky { filter: invert(1); opacity: 0.35; }
  .layer { position: absolute; inset: 0 calc(var(--tile) * -1) 0 0; background-size: var(--tile) var(--tile); }
  .moving .layer { animation: drift linear infinite; will-change: transform; }
  /* Le jeu tourne souvent à côté : ciel figé dès que l'app n'est plus au premier plan. */
  :global([data-idle]) .moving > * { animation-play-state: paused; }
  @keyframes drift { to { transform: translateX(calc(var(--tile) * -1)); } }
  .comet {
    position: absolute;
    top: 12%;
    left: 100%;
    width: 180px;
    height: 1.5px;
    background: linear-gradient(90deg, #fff, transparent);
    opacity: 0;
  }
  .moving .comet { animation: comet 23s linear 6s infinite; }
  @keyframes comet {
    0% { opacity: 0; transform: rotate(-18deg) translateX(0); }
    0.6% { opacity: 0.9; }
    4%, 100% { opacity: 0; transform: rotate(-18deg) translateX(-110vw); }
  }
  /* L'illustration sort du bord droit et se fond vers le contenu. */
  .artwork {
    position: absolute;
    right: -6vw;
    top: 50%;
    height: 112%;
    transform: translateY(-50%);
    opacity: var(--bg-opacity);
    mask-image: linear-gradient(90deg, transparent 4%, #000 60%);
    animation: appear calc(var(--speed) * 4) var(--ease) both;
  }
  .behind {
    position: absolute;
    inset: -40px;
    width: calc(100% + 80px);
    height: calc(100% + 80px);
    object-fit: cover;
    filter: blur(22px) saturate(1.15);
    opacity: 0.34;
    animation: fade calc(var(--speed) * 4) both;
  }
  @keyframes fade { from { opacity: 0; } }
  @keyframes appear { from { opacity: 0; transform: translate(24px, -50%); } }
  .image .image {
    position: absolute;
    inset: calc(var(--bg-blur) * -2);
    background-size: cover;
    background-position: center;
    filter: blur(var(--bg-blur));
    opacity: var(--bg-opacity);
  }
</style>
