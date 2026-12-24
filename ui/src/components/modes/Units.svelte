<script lang="ts">
  // Tous les personnages de la saison, par coût.
  import { matches, type Unit } from "../../lib/modes";
  import { bondName, modes, placeNames, unitName } from "../../lib/modes.svelte";
  import Empty from "../Empty.svelte";
  import Name from "./Name.svelte";
  import SearchBox from "./SearchBox.svelte";
  import UnitFace from "./UnitFace.svelte";
  import UnitModal from "./UnitModal.svelte";

  let { query = "" }: { query?: string } = $props();
  let search = $derived(query);
  let detail = $state.raw<Unit | null>(null);
  const shown = $derived(modes.pack!.currency.units.filter((u) => matches(search, unitName(u), u.en, ...u.bonds.map(bondName), ...u.bonds.map((b) => modes.bonds.get(b)?.en))));
</script>

<div class="stack all">
  <SearchBox bind:value={search} label="Personnage ou synergie" />
  {#each [1, 2, 3, 4, 5] as cost (cost)}
    {@const list = shown.filter((u) => u.cost === cost)}
    {#if list.length}
      <section class="stack">
        <h2>Coût {cost} <span class="dim num">{list.length}</span></h2>
        <div class="grid" style:--min="270px">
          {#each list as u (u.id)}
            <button class="panel unit" onclick={() => (detail = u)}>
              <UnitFace unit={u} size={56} cost={false} />
              <span class="who"><Name name={unitName(u)} en={u.en} /><span class="small dim">{u.bonds.map(bondName).join(", ")}</span><span class="small dim">{u.place ? placeNames[u.place] : "Les deux lignes"}</span></span>
            </button>
          {/each}
        </div>
      </section>
    {/if}
  {/each}
  {#if !shown.length}<Empty icon="search" title="Aucun personnage" text="Essaie un autre mot, en français ou en anglais." />{/if}
</div>
{#if detail}<UnitModal unit={detail} onclose={() => (detail = null)} />{/if}

<style>
  .all { gap: var(--s4); }
  .unit { justify-content: flex-start; text-align: left; font-weight: 400; gap: var(--s3); padding: var(--s3); }
  .who { display: flex; flex-direction: column; min-width: 0; }
</style>
