<script lang="ts">
  import type { HomeData } from "../../lib/home";
  import { catalogue } from "../../lib/store.svelte";
  import { allAchievements, allSeries } from "../../lib/achievements.svelte";
  import { int } from "../../lib/format";
  import AnimatedNumber from "../AnimatedNumber.svelte";
  import Meter from "../Meter.svelte";

  let { data, size }: { data: HomeData; size: number } = $props();
  $effect(() => void catalogue.needSuivi().catch(() => {}));
  const all = $derived.by(() => {
    void catalogue.suivi;
    return allAchievements();
  });
  const total = $derived(all.length);
  // Les séries commencées les plus proches de la fin.
  const close = $derived.by(() => {
    const got = new Set(data.achieved);
    return allSeries(all)
      .map((s) => ({ s, n: s.list.filter((a) => got.has(a.id)).length, of: s.list.length }))
      .filter(({ n, of }) => n > 0 && n < of)
      .sort((a, b) => b.n / b.of - a.n / a.of)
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
    {#each close as { s, n, of } (s.id)}
      <li><span class="row small"><span class="grow">{s.name}</span><span class="num dim">{n} / {of}</span></span><Meter value={(n / of) * 100} label={s.name} thin /></li>
    {/each}
  </ul>
{/if}

<style>
  .one { display: flex; flex-direction: column; gap: var(--s2); }
  h3 { margin: var(--s4) 0 var(--s2); }
  ul { list-style: none; margin: 0; padding: 0; display: grid; gap: var(--s3) var(--s5); }
  .wide { grid-template-columns: 1fr 1fr; }
</style>
