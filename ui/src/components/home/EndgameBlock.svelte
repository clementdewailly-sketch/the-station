<script lang="ts">
  import type { HomeData } from "../../lib/home";
  import { app } from "../../lib/store.svelte";
  import { ago, endgameNames, runOutcome } from "../../lib/format";
  import Empty from "../Empty.svelte";

  let { data }: { data: HomeData; size: number } = $props();
  // Le dernier résultat de chaque mode.
  const last = $derived(Object.keys(endgameNames).flatMap((m) => data.runs.find((r) => r.mode === m) ?? []));
</script>

{#if last.length}
  <ul>
    {#each last as r (r.mode)}
      <li>
        <span class="grow"><strong>{endgameNames[r.mode]}</strong><span class="small dim">{r.stage ? `Étage ${r.stage}, ` : ""}{ago(r.at)}</span></span>
        <span class="num">{runOutcome(r)}</span>
      </li>
    {/each}
  </ul>
{:else}
  <Empty icon="endgame" title="Aucun résultat noté"><button onclick={() => app.go("endgame")}>Ajouter un résultat</button></Empty>
{/if}

<style>
  ul { list-style: none; margin: 0; padding: 0; display: flex; flex-direction: column; gap: var(--s3); }
  li { display: flex; align-items: center; gap: var(--s3); }
  li > .grow { display: flex; flex-direction: column; }
  strong { font-weight: 600; }
</style>
