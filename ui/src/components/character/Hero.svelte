<script lang="ts">
  // Bandeau d'un personnage : nom, rôle, élément, voie, illustration.
  // Teinté par l'élément si le thème le demande.
  import type { Snippet } from "svelte";
  import { app, catalogue } from "../../lib/store.svelte";
  import { characterName } from "../../lib/format";
  import ElementBadge from "../ElementBadge.svelte";
  import Icon from "../Icon.svelte";
  import Stars from "../Stars.svelte";

  let { id, children, actions, onstep }: {
    id: number;
    children?: Snippet;
    actions?: Snippet;
    /** Personnage précédent (-1) ou suivant (1). */
    onstep?: (by: 1 | -1) => void;
  } = $props();
  const c = $derived(catalogue.characters.get(id));
  const review = $derived(catalogue.kits.get(id)?.review);
  // L'illustration légère s'affiche tout de suite ; la grande la remplace une fois chargée.
  let splash = $state(false);
  let missing = $state(false);
</script>

{#if c}
  <header class="hero" class:tint={app.theme.elementTint} style:--el="var(--el-{c.element.toLowerCase()})">
    <div class="splash" class:ready={splash} aria-hidden="true">
      <img src={catalogue.asset(c.portrait)} alt="" decoding="async" onload={() => (splash = true)} />
    </div>
    <div class="art vt-hero" class:gone={splash}>
      {#if !missing}<img src={catalogue.asset(catalogue.preview(c))} alt="" decoding="async" onerror={() => (missing = true)} />{/if}
    </div>
    <div class="text">
      <div class="row nav">
        <button class="icon-only" aria-label="Retour" title="Retour" onclick={() => app.back()}><Icon name="back" size={20} /></button>
        {#if onstep}
          <span class="grow"></span>
          <button class="icon-only" aria-label="Personnage précédent" title="Personnage précédent" onclick={() => onstep(-1)}><Icon name="left" size={20} /></button>
          <button class="icon-only" aria-label="Personnage suivant" title="Personnage suivant" onclick={() => onstep(1)}><Icon name="right" size={20} /></button>
        {/if}
      </div>
      <div class="id">
        {#if review}<p class="role">{review.role}</p>{/if}
        <h1>{characterName(c)}</h1>
        <div class="row"><Stars n={c.rarity} /><ElementBadge element={c.element} path={c.path} /></div>
        {#if review}<ul class="row tags">{#each review.tags as t}<li class="tag">{t}</li>{/each}</ul>{/if}
      </div>
      {#if children}<div class="more">{@render children()}</div>{/if}
      {#if actions}<div class="row">{@render actions()}</div>{/if}
    </div>
  </header>
{/if}

<style>
  .hero {
    --glow: var(--fill);
    position: relative;
    isolation: isolate;
    container: hero / inline-size;
    min-height: 340px;
    margin-bottom: var(--s4);
    padding: var(--s4) var(--s5) var(--s5);
    overflow: hidden;
    border-radius: var(--radius);
    corner-shape: var(--corner);
    border: 1px solid var(--edge);
    background: radial-gradient(ellipse 60% 130% at 78% 40%, var(--glow), transparent), var(--panel);
  }
  .tint { --glow: color-mix(in srgb, var(--el) 30%, transparent); }
  .text { min-height: 290px; display: flex; flex-direction: column; gap: var(--s3); }
  .nav { gap: var(--s2); }
  .nav button { background: color-mix(in srgb, var(--panel-strong) 70%, transparent); }
  .nav button:hover:not(:disabled) { background: var(--panel-strong); }
  .id { margin-top: auto; display: flex; flex-direction: column; gap: var(--s2); max-width: 58%; }
  .more { max-width: 58%; }
  .role { font-weight: 600; color: var(--accent); }
  h1 { font-size: clamp(2rem, 4.2vw, 3.3rem); line-height: 1.05; }
  .tags { list-style: none; margin: 0; padding: 0; gap: var(--s1) var(--s2); }
  .art { position: absolute; z-index: -1; top: 0; bottom: 0; right: 7%; width: 330px; overflow: hidden; transition: opacity calc(var(--speed) * 3); }
  .art.gone { opacity: 0; }
  .art img { display: block; margin-top: -14px; width: 100%; aspect-ratio: 376 / 512; object-fit: cover; mask: linear-gradient(#000 50%, transparent 76%), linear-gradient(90deg, transparent, #000 12% 86%, transparent); mask-composite: intersect; }
  .splash { position: absolute; z-index: -1; inset: 0; opacity: 0; transition: opacity calc(var(--speed) * 4); mask: linear-gradient(90deg, transparent 34%, #000 62%); }
  .splash.ready { opacity: 1; }
  .splash img { position: absolute; right: -4%; top: 50%; width: min(66%, 760px); translate: 0 -40%; }

  @container hero (max-width: 720px) {
    .id, .more { max-width: 100%; }
    .art, .splash { filter: opacity(0.35); }
  }
</style>
