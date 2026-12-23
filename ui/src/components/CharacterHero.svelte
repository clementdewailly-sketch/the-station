<script lang="ts">
  // Bandeau d'un personnage : nom, élément, voie, illustration.
  // Teinté par l'élément si le thème le demande.
  import type { Snippet } from "svelte";
  import { app, catalogue } from "../lib/store.svelte";
  import { characterName } from "../lib/format";
  import ElementBadge from "./ElementBadge.svelte";
  import Icon from "./Icon.svelte";
  import Stars from "./Stars.svelte";

  let { id, children, actions }: { id: number; children?: Snippet; actions?: Snippet } = $props();
  const c = $derived(catalogue.characters.get(id));
</script>

{#if c}
  <header class="hero" class:tint={app.theme.elementTint} style:--el="var(--el-{c.element.toLowerCase()})">
    <div class="text">
      <button class="icon-only back" aria-label="Retour" title="Retour" onclick={() => app.back()}><Icon name="back" size={20} /></button>
      <h1>{characterName(c)}</h1>
      <div class="row"><Stars n={c.rarity} /><ElementBadge element={c.element} path={c.path} /></div>
      {#if children}<div class="more">{@render children()}</div>{/if}
      {#if actions}<div class="row actions">{@render actions()}</div>{/if}
    </div>
    <div class="art vt-hero">{#key id}<img src={catalogue.asset(catalogue.preview(c))} alt="" decoding="async" />{/key}</div>
  </header>
{/if}

<style>
  .hero {
    --glow: var(--fill);
    position: relative;
    display: flex;
    align-items: stretch;
    gap: var(--s4);
    min-height: 290px;
    margin-bottom: var(--s4);
    padding: var(--s5);
    overflow: hidden;
    border-radius: var(--radius);
    corner-shape: var(--corner);
    border: 1px solid var(--edge);
    background: radial-gradient(ellipse 60% 130% at 78% 40%, var(--glow), transparent), var(--panel);
  }
  .tint { --glow: color-mix(in srgb, var(--el) 30%, transparent); }
  .back { margin-bottom: auto; }
  .text { flex: 1; display: flex; flex-direction: column; gap: var(--s3); max-width: 56%; z-index: 1; }
  h1 { font-size: clamp(2rem, 4.2vw, 3.3rem); line-height: 1.05; }
  .actions { margin-top: var(--s2); }
  .art { position: absolute; top: 0; bottom: 0; right: 7%; width: 330px; overflow: hidden; }
  img { display: block; margin-top: -14px; width: 100%; aspect-ratio: 376 / 512; object-fit: cover; mask: linear-gradient(#000 50%, transparent 76%), linear-gradient(90deg, transparent, #000 12% 86%, transparent); mask-composite: intersect; }
</style>
