<script lang="ts">
  // Conseils de joueurs, chacun avec sa source.
  import { api } from "../../lib/api";
  import { tipSources, type Tip } from "../../lib/modes-tips";
  import Icon from "../Icon.svelte";

  let { tips }: { tips: Tip[] } = $props();
  const sources = $derived([...new Set(tips.map((t) => t.source))]);
</script>

<section class="panel stack">
  <h2>Conseils de joueurs</h2>
  <ul>{#each tips as t (t.text)}<li>{t.text}</li>{/each}</ul>
  <p class="small dim">
    Résumé de
    {#each sources as s, i (s)}{i ? ", " : ""}<button class="ghost" onclick={() => api.openLink(tipSources[s].url)}>{tipSources[s].name}<Icon name="external" size={13} /></button> ({tipSources[s].about}){/each}.
    Ce sont des avis, pas des données du jeu.
  </p>
</section>

<style>
  ul { margin: 0; padding-left: 1.2em; display: flex; flex-direction: column; gap: var(--s2); }
  button { display: inline-flex; min-height: 0; padding: 0; gap: 4px; color: var(--accent); font-size: inherit; vertical-align: baseline; }
</style>
