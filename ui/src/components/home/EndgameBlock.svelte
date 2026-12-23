<script lang="ts">
  import type { HomeData } from "../../lib/home";
  import { app } from "../../lib/store.svelte";
  import { ago, endgameNames, runOutcome } from "../../lib/format";
  import { remaining, simulation } from "../../lib/simulation.svelte";
  import { summary } from "../../lib/endgame";

  let { data }: { data: HomeData; size: number } = $props();
  $effect(() => {
    void app.revision;
    void simulation.load();
  });
  const modes = $derived(summary(data.runs));
</script>

<ul>
  {#each modes as { mode, last, trend, end, done } (mode)}
    <li>
      <span class="grow"><strong>{endgameNames[mode]}</strong><span class="small dim">{end && !done ? `À faire, encore ${remaining(end)}` : last ? `${last.stage ? `Étage ${last.stage}, ` : ""}${ago(last.at)}` : "Pas encore de résultat"}</span></span>
      {#if last && (done || !end)}<span class="num" class:better={trend?.better} title={trend?.text}>{runOutcome(last)}</span>{/if}
    </li>
  {/each}
</ul>
{#if !data.runs.length}<button class="add" onclick={() => app.go("endgame")}>Ajouter un résultat</button>{/if}

<style>
  ul { list-style: none; margin: 0; padding: 0; display: flex; flex-direction: column; gap: var(--s4); }
  li { display: flex; align-items: center; gap: var(--s3); }
  li > .grow { display: flex; flex-direction: column; }
  strong { font-weight: 600; }
  .better { color: var(--ok); }
  .add { align-self: flex-start; margin-top: var(--s4); }
</style>
