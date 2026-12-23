<script lang="ts">
  import type { HomeData } from "../../lib/home";
  import { catalogue } from "../../lib/store.svelte";
  import { int } from "../../lib/format";
  import AnimatedNumber from "../AnimatedNumber.svelte";
  import Meter from "../Meter.svelte";

  let { data }: { data: HomeData; size: number } = $props();
  const total = $derived(catalogue.pack?.achievements.length ?? 0);
</script>

<div class="one">
  <div><span class="big-num"><AnimatedNumber value={data.achieved} /></span> <span class="dim num">/ {int(total)}</span></div>
  <Meter value={total ? (data.achieved / total) * 100 : 0} label="Succès cochés" />
  <p class="small dim">{int(total - data.achieved)} succès restants</p>
</div>

<style>
  .one { display: flex; flex-direction: column; gap: var(--s2); }
</style>
