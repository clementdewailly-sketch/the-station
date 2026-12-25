<script lang="ts">
  // Comment obtenir un succès : les étapes, puis une vidéo.
  import { api } from "../../lib/api";
  import { pieces, searchUrl, videoUrl, type AchGuide } from "../../lib/achievement-guides";
  import type { Ach } from "../../lib/achievements.svelte";
  import { gendered } from "../../lib/format";
  import Icon from "../Icon.svelte";

  let { ach, guide }: { ach: Ach; guide?: AchGuide } = $props();
</script>

<div class="guide fill">
  {#if ach.enDesc}<p class="small dim en-desc">{gendered(ach.enDesc)}</p>{/if}
  {#if guide}
    <ol>
      {#each guide.s as step, i (i)}
        <li>{#each pieces(step) as p, k (k)}{#if p.term}<b>{p.text}</b>{#if p.en}&nbsp;<span class="dim small">({p.en})</span>{/if}{:else}{p.text}{/if}{/each}</li>
      {/each}
    </ol>
    {#if guide.x}<p class="small dim">Étapes tirées de l'objectif affiché par le jeu, pas encore vérifiées en jeu.</p>{/if}
  {:else}
    <p>Ce succès est tout récent : ses étapes ne sont pas encore écrites.</p>
  {/if}
  <div class="video">
    {#if guide?.v}
      {@const v = guide.v}
      <button onclick={() => api.openLink(videoUrl(v))}><Icon name="play" size={16} />Voir la vidéo</button>
      <span class="small dim">{v[1]}{#if v[2]}, par {v[2]}{/if}</span>
    {:else}
      <button onclick={() => api.openLink(searchUrl(ach))}><Icon name="search" size={16} />Chercher sur YouTube</button>
      <span class="small dim">Pas de vidéo choisie pour ce succès : la recherche est déjà remplie.</span>
    {/if}
  </div>
</div>

<style>
  .guide { flex-basis: 100%; display: flex; flex-direction: column; gap: var(--s3); padding: var(--s3) var(--s4); }
  .guide p { margin: 0; max-width: 75ch; }
  ol { margin: 0; padding-left: 1.4em; display: flex; flex-direction: column; gap: var(--s2); max-width: 75ch; }
  li::marker { color: var(--accent); font-weight: 600; }
  .en-desc { white-space: pre-line; }
  .video { display: flex; flex-wrap: wrap; align-items: center; gap: var(--s2) var(--s3); }
</style>
