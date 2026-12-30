<script lang="ts">
  // Ce qu'un effet change vraiment dans le calcul, lu dans les scripts du jeu.
  import type { EffectRow } from "../../lib/effects";

  let { rows }: { rows: EffectRow[] } = $props();
</script>

{#if rows.length}
  <details>
    <summary class="small">Dans le calcul des dégâts ({rows.length})</summary>
    <ul class="small">
      {#each rows as r, i (i)}
        <li><strong>{r.what}</strong><span class="dim">{[r.who, r.when].filter(Boolean).join(" · ")}</span></li>
      {/each}
    </ul>
  </details>
{/if}

<style>
  summary { color: var(--accent); width: fit-content; }
  ul { list-style: none; margin: var(--s2) 0 0; padding: 0; }
  li { display: flex; flex-direction: column; padding: var(--s2) 0; border-top: 1px solid var(--edge); }
  strong { font-weight: 600; }
</style>
