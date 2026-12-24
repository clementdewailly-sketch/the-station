<script lang="ts">
  // Les jours suivants, en bref.
  import { farm, placeText, runsText } from "../../lib/farm.svelte";
  import { catalogue } from "../../lib/store.svelte";
  import { nameOf } from "../../lib/kits";
  import GameImage from "../GameImage.svelte";
  import Icon from "../Icon.svelte";

  let more = $state(false);
  const days = $derived(farm.plan.days.slice(1, more ? 29 : 8));
  const fmt = new Intl.DateTimeFormat("fr-FR", { weekday: "short", day: "numeric", month: "short" });
  const readyOn = (index: number) => [...farm.plan.ready].filter(([, d]) => d === index).map(([id]) => id);
</script>

{#if days.length}
  <section class="panel stack">
    <h2>Les jours suivants</h2>
    <ul>
      {#each days as d (d.index)}
        <li>
          <span class="date">{fmt.format(farm.dateOf(d.index))}</span>
          <div class="tasks">
            {#each d.tasks as t (t.place.key)}
              {@const p = placeText(t.place)}
              <span class="fill task" title="{p.name}{p.en ? ` (${p.en})` : ''}{p.where ? `, ${p.where}` : ''}, pour {t.for.map(nameOf).join(', ')}"><GameImage path={p.icon} alt="" size={26} bare /><span>{p.name.replace(/^.*?\s:\s/, "")}</span><span class="dim num">{runsText(t.place, t.runs)}</span></span>
            {/each}
            {#if d.relics}<span class="fill task"><Icon name="relics" size={18} />Reliques<span class="dim num">{d.relics} d'énergie</span></span>{/if}
            {#each readyOn(d.index) as id (id)}<span class="tag ok"><GameImage path={catalogue.characters.get(id)?.icon ?? ""} alt="" size={22} round />{nameOf(id)} prêt</span>{/each}
          </div>
        </li>
      {/each}
    </ul>
    {#if !more && farm.plan.days.length > 8}<button class="more" onclick={() => (more = true)}>Voir quatre semaines</button>{/if}
  </section>
{/if}

<style>
  ul { list-style: none; margin: 0; padding: 0; }
  li { display: grid; grid-template-columns: 6.2rem minmax(0, 1fr); gap: var(--s3); padding: var(--s2) 0; align-items: center; }
  li + li { border-top: 1px solid var(--edge); }
  .date { font-weight: 500; }
  .tasks { display: flex; flex-wrap: wrap; gap: var(--s2); }
  .task { display: inline-flex; align-items: center; gap: var(--s2); padding: 3px var(--s3); font-size: 0.9rem; min-height: 32px; }
  .more { align-self: center; }
</style>
