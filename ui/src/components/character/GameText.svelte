<script lang="ts">
  // Texte du jeu dont les valeurs sont remplies pour un niveau donné.
  // Les valeurs qui changent avec le niveau sont colorées, les autres en gras.
  import { fill } from "../../lib/sheets";

  let { desc, rows = [], level = 1 }: { desc: string; rows?: number[][]; level?: number } = $props();
  const pieces = $derived(fill(desc, rows, level));
</script>

<p>{#each pieces as p}{#if p.value}<strong class="num {p.value}">{p.text}</strong>{:else}{p.text}{/if}{/each}</p>

<style>
  p { white-space: pre-line; max-width: 78ch; }
  strong { font-weight: 600; }
  .scales { color: var(--accent); }
</style>
