<script lang="ts">
  // Les boss en cours dans chaque mode, et le temps qui reste.
  import type { HomeData } from "../../lib/home";
  import { app, catalogue } from "../../lib/store.svelte";
  import { gendered } from "../../lib/format";
  import { elementIds, modeNames, remaining, simulation } from "../../lib/simulation.svelte";
  import GameImage from "../GameImage.svelte";

  let { size }: { data: HomeData; size: number } = $props();
  $effect(() => {
    void app.revision;
    void simulation.load();
  });
  // Le plus gros ennemi de chaque combat.
  const list = $derived(
    (simulation.now?.modes ?? []).map((m) => ({
      m,
      bosses: m.nodes.slice(0, 4).map((n) => ({ n, foe: n.waves.flat().reduce((a, b) => (b.hp * b.phases > a.hp * a.phases ? b : a)) })),
    })),
  );
</script>

{#if simulation.error}
  <p class="dim">{simulation.error}</p>
{:else}
  <ul class:wide={size > 1}>
    {#each list as { m, bosses } (m.mode)}
      <li>
        <button class="ghost" onclick={() => app.go("simulation", { mode: m.mode })}>
          <span class="row head"><strong class="grow">{modeNames[m.mode]}</strong>{#if m.end}<span class="small dim">encore {remaining(m.end)}</span>{/if}</span>
          {#each bosses as { n, foe }, i (i)}
            <span class="row foe small">
              <span class="grow name dim">{gendered(foe.name)}</span>
              {#each n.advised as e (e)}<GameImage path={catalogue.elements.get(elementIds[e])?.icon ?? ""} alt={catalogue.elements.get(elementIds[e])?.name ?? ""} size={18} bare />{/each}
            </span>
          {/each}
        </button>
      </li>
    {/each}
  </ul>
{/if}

<style>
  ul { list-style: none; margin: 0 calc(var(--s2) * -1); padding: 0; display: grid; grid-template-columns: minmax(0, 1fr); gap: var(--s2); }
  .wide { grid-template-columns: repeat(2, minmax(0, 1fr)); }
  button { width: 100%; height: 100%; flex-direction: column; align-items: stretch; justify-content: flex-start; text-align: left; gap: 4px; padding: var(--s2); border-radius: var(--radius-s); font-weight: 400; }
  .row { gap: var(--s1); flex-wrap: nowrap; }
  .head { gap: var(--s2); }
  .name { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  strong { font-weight: 600; }
  @media (max-width: 760px) { .wide { grid-template-columns: minmax(0, 1fr); } }
</style>
