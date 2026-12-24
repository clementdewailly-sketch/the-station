<script lang="ts">
  // Où dépenser son énergie, et quoi fabriquer.
  import type { FarmPlace, RelicOverview } from "../../lib/api";
  import { catalogue } from "../../lib/store.svelte";
  import { slotNames, statName } from "../../lib/format";
  import { nameOf, setName } from "../../lib/kits";
  import { inDays, odds, setEnglish } from "../../lib/relics.svelte";
  import Empty from "../Empty.svelte";
  import GameImage from "../GameImage.svelte";
  import Meter from "../Meter.svelte";

  let { data }: { data: RelicOverview } = $props();
  let all = $state(false);
  const useful = $derived(data.report.places.filter((p) => p.worth >= 1 && p.who.length));
  const shown = $derived(all ? useful : useful.slice(0, 6));
  const title = (p: FarmPlace) => p.name || "Extraction d'ornements";
</script>

{#if useful.length}
  <p class="lead">Classement selon ce que chaque lieu peut encore apporter à tes personnages, une fois les échanges conseillés faits.</p>
  <ol class="places">
    {#each shown as p, i (p.id)}
      <li class="panel place">
        <header>
          <span class="big-num rank" class:first={i === 0}>{i + 1}</span>
          <div class="grow">
            <h3>{title(p)}</h3>
            <p class="small dim">{p.name_en || "Planar Ornament Extraction, dans l'Univers parallèle"}</p>
          </div>
        </header>
        <Meter value={p.worth} label="Intérêt comparé au meilleur lieu" />
        <ul class="sets">
          {#each p.sets as s (s)}
            <li><GameImage path={catalogue.relicSets.get(s)?.icon ?? ""} alt="" size={34} /><span><span class="set">{setName(s)}</span><span class="small dim">{setEnglish(s)}</span></span></li>
          {/each}
        </ul>
        <p>Une vraie amélioration en <strong>{inDays(p.days)}</strong>, si tu y mets toute ton énergie.</p>
        <ul class="who">
          {#each p.who.slice(0, 4) as w (w.id)}
            <li title="Pour {nameOf(w.id)} seul : {inDays(w.days)}"><GameImage path={catalogue.characters.get(w.id)?.icon ?? ""} alt="" size={32} round /><span>{nameOf(w.id)}</span><span class="small dim">surtout {slotNames[w.slot].toLowerCase()}</span></li>
          {/each}
        </ul>
      </li>
    {/each}
  </ol>
  {#if useful.length > shown.length}<p class="more"><button onclick={() => (all = true)}>Voir les {useful.length - shown.length} autres lieux</button></p>{/if}
{:else}
  <Empty icon="relics" title="Rien d'urgent à farmer" text="Aucun lieu n'apporterait d'amélioration notable aux personnages dont les reliques sont connues." />
{/if}

{#if data.report.crafts.length}
  <section class="panel stack crafts">
    <h2>Résine auto-modelante</h2>
    <p class="dim">Elle (<span lang="en">Self-Modeling Resin</span>) laisse choisir la stat principale : garde-la pour une pièce longue à obtenir autrement.</p>
    <ul class="grid" style:--min="360px">
      {#each data.report.crafts as c (c.id)}
        <li class="fill craft">
          <GameImage path={catalogue.characters.get(c.id)?.icon ?? ""} alt="" size={42} round />
          <div>
            <strong>{slotNames[c.slot]}, {statName(c.main)}</strong>
            <span class="small">« {setName(c.set)} » pour {nameOf(c.id)}</span>
            <span class="small dim">Vraie amélioration {odds(c.chance)}. En farmant : {inDays(c.days)}.</span>
          </div>
        </li>
      {/each}
    </ul>
  </section>
{/if}

<p class="small dim foot">Calcul pour 240 d'énergie par jour au niveau d'Équilibre maximal, sans compter les reliques recyclées pour en fabriquer d'autres. Le jeu ne publie pas les probabilités des stats : elles viennent de relevés de joueurs repris par Fribbels hsr-optimizer. Ce sont des moyennes : la chance fait beaucoup varier le résultat.</p>

<style>
  .lead { margin: var(--s4) 0; }
  ol, ul { list-style: none; margin: 0; padding: 0; }
  .places { display: grid; grid-template-columns: repeat(auto-fill, minmax(min(380px, 100%), 1fr)); gap: var(--s4); }
  .place { display: flex; flex-direction: column; gap: var(--s3); min-width: 0; }
  header { display: flex; gap: var(--s3); align-items: center; }
  .rank { color: var(--text-dim); min-width: 1em; }
  .rank.first { color: var(--accent); }
  .sets, .who { display: flex; flex-direction: column; gap: var(--s2); }
  .sets li, .who li { display: flex; align-items: center; gap: var(--s2); }
  .sets li > span { display: flex; flex-direction: column; min-width: 0; line-height: 1.3; }
  .who { margin-top: auto; border-top: 1px solid var(--edge); padding-top: var(--s3); }
  strong { font-weight: 600; }
  .more { text-align: center; margin-top: var(--s4); }
  .crafts { margin-top: var(--s4); }
  .craft { display: flex; gap: var(--s3); align-items: center; }
  .craft div { display: flex; flex-direction: column; min-width: 0; }
  .foot { margin-top: var(--s4); max-width: 95ch; }
</style>
