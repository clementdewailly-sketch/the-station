<script lang="ts">
  // Bilan d'un journal de parties.
  import { plural } from "../../lib/format";

  let { runs, title, rows }: { runs: { won: boolean }[]; title: string; rows: { name: string; played: number; won: number }[] } = $props();
  const won = $derived(runs.filter((r) => r.won).length);
  // Le journal est du plus récent au plus ancien.
  const streak = $derived.by(() => {
    const i = runs.findIndex((r) => !r.won);
    return i < 0 ? runs.length : i;
  });
</script>

<section class="panel stats">
  <div><span class="big-num">{Math.round((won / runs.length) * 100)}<small> %</small></span><span class="caps">de victoires, sur {plural(runs.length, "partie")}</span></div>
  <div><span class="big-num">{streak}</span><span class="caps">de suite en ce moment</span></div>
  {#if rows.length}
    <div class="rows"><span class="caps">{title}</span>
      <ul class="small">{#each rows as r (r.name)}<li><span>{r.name}</span><span class="num dim">{r.won} sur {r.played}</span></li>{/each}</ul>
    </div>
  {/if}
</section>

<style>
  .stats { display: flex; flex-wrap: wrap; gap: var(--s4) var(--s6); }
  .stats > div { display: flex; flex-direction: column; gap: var(--s2); }
  small { font-size: 0.5em; }
  .rows { flex: 1; min-width: 220px; max-width: 420px; }
  ul { list-style: none; margin: 0; padding: 0; }
  li { display: flex; justify-content: space-between; gap: var(--s3); }
</style>
