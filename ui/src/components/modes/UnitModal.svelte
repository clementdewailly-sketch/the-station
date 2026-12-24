<script lang="ts">
  // Fiche d'un personnage dans les Guerres des monnaies.
  import type { Unit } from "../../lib/modes";
  import { bondName, modes, placeNames, unitName } from "../../lib/modes.svelte";
  import { app } from "../../lib/store.svelte";
  import Icon from "../Icon.svelte";
  import Modal from "../Modal.svelte";
  import Name from "./Name.svelte";
  import UnitFace from "./UnitFace.svelte";

  let { unit, onclose, onadd }: { unit: Unit; onclose: () => void; onadd?: () => void } = $props();
  const armors = $derived(unit.armors.flatMap((id) => modes.pack?.currency.armors.find((a) => a.id === id) ?? []));
  const equips = $derived(unit.equips.flatMap((id) => modes.items.get(id) ?? []));
</script>

<Modal title={unitName(unit)} wide {onclose}>
  <div class="stack">
    <div class="row">
      <UnitFace {unit} size={72} />
      <div class="stack tight grow">
        <span class="dim">{unit.en ? `${unit.en} · ` : ""}Coût {unit.cost} · {unit.place ? `${placeNames[unit.place]} seulement` : "Première ou deuxième ligne"}</span>
        <span class="row chips">
          {#each unit.bonds as b (b)}<button class="tag" onclick={() => { onclose(); void app.go("currency", { tab: "bonds", q: bondName(b) }); }}>{bondName(b)}</button>{/each}
        </span>
      </div>
      {#if unit.character}<button onclick={() => app.go("character", { id: String(unit.character) })}><Icon name="characters" />Sa page</button>{/if}
      {#if onadd}<button class="primary" onclick={onadd}><Icon name="plus" />Ajouter à l'équipe</button>{/if}
    </div>
    <div class="grid" style:--min="280px">
      {#if unit.front}<section class="fill"><h3>{placeNames.front}</h3><p>{unit.front}</p></section>{/if}
      {#if unit.back}<section class="fill"><h3>{placeNames.back}</h3><p>{unit.back}</p></section>{/if}
    </div>
    {#if equips.length}
      <section class="stack">
        <h3>Équipement conseillé par le jeu</h3>
        <ul class="grid" style:--min="280px">
          {#each equips as e (e.id)}
            <li class="fill stack tight">
              <Name name={e.name} en={e.en} />
              {#if e.parts}<span class="small accent">{e.parts.map((p) => modes.items.get(p)?.name).join(" + ")}</span>{/if}
              <span class="small pre">{e.desc}</span>
            </li>
          {/each}
        </ul>
      </section>
    {/if}
    {#if armors.length}
      <section class="stack">
        <h3>Armures en scénarium conseillées par le jeu</h3>
        <ul class="grid" style:--min="280px">
          {#each armors as a (a.id)}<li class="fill stack tight"><Name name={a.name} en={a.en} /><span class="small pre">{a.desc}</span></li>{/each}
        </ul>
      </section>
    {/if}
  </div>
</Modal>

<style>
  ul { list-style: none; margin: 0; padding: 0; }
  .tight { gap: var(--s1); }
  .chips { gap: var(--s1); }
  .chips button { min-height: 0; border: none; }
  .accent { color: var(--accent); }
  .pre { white-space: pre-line; }
</style>
