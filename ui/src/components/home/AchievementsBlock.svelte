<script lang="ts">
  import type { HomeData } from "../../lib/home";
  import { catalogue } from "../../lib/store.svelte";
  import { int } from "../../lib/format";
  import AnimatedNumber from "../AnimatedNumber.svelte";
  import Meter from "../Meter.svelte";

  let { data, size }: { data: HomeData; size: number } = $props();
  const total = $derived(catalogue.pack?.achievements.length ?? 0);
  // Les séries commencées les plus proches de la fin.
  const close = $derived.by(() => {
    const done = new Map<number, number>();
    for (const id of data.achieved) {
      const s = catalogue.achievements.get(id)?.series;
      if (s !== undefined) done.set(s, (done.get(s) ?? 0) + 1);
    }
    return (catalogue.pack?.achievement_series ?? [])
      .map((s) => ({ s, n: done.get(s.id) ?? 0 }))
      .filter(({ s, n }) => n > 0 && n < s.count)
      .sort((a, b) => b.n / b.s.count - a.n / a.s.count)
      .slice(0, 4);
  });
</script>

<div class="one">
  <div><span class="big-num"><AnimatedNumber value={data.achieved.length} /></span> <span class="dim num">/ {int(total)}</span></div>
  <Meter value={total ? (data.achieved.length / total) * 100 : 0} label="Succès cochés" />
</div>
{#if close.length}
  <h3 class="caps">Bientôt terminées</h3>
  <ul class:wide={size > 1}>
    {#each close as { s, n } (s.id)}
      <li><span class="row small"><span class="grow">{s.name}</span><span class="num dim">{n} / {s.count}</span></span><Meter value={(n / s.count) * 100} label={s.name} thin /></li>
    {/each}
  </ul>
{/if}

<style>
  .one { display: flex; flex-direction: column; gap: var(--s2); }
  h3 { margin: var(--s4) 0 var(--s2); }
  ul { list-style: none; margin: 0; padding: 0; display: grid; gap: var(--s3) var(--s5); }
  .wide { grid-template-columns: 1fr 1fr; }
</style>
