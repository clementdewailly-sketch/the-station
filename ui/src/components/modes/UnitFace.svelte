<script lang="ts">
  // Portrait d'un personnage des Guerres des monnaies, bordé selon son coût.
  import type { Unit } from "../../lib/modes";
  import { unitName } from "../../lib/modes.svelte";
  import { catalogue } from "../../lib/store.svelte";
  import GameImage from "../GameImage.svelte";

  let { unit, size = 48, cost = true }: { unit: Unit; size?: number; /** Affiche le coût dans un coin. */ cost?: boolean } = $props();
</script>

<span class="face c{unit.cost}">
  <GameImage path={catalogue.characters.get(unit.character ?? 0)?.icon ?? ""} alt={unitName(unit)} {size} round bare />
  {#if cost}<span class="cost num" title="Coût {unit.cost}">{unit.cost}</span>{/if}
</span>

<style>
  .face { position: relative; display: inline-flex; flex: none; border-radius: 50%; border: 2px solid var(--c); background: color-mix(in srgb, var(--c) 18%, transparent); }
  .c1 { --c: var(--text-dim); }
  .c2 { --c: var(--ok); }
  .c3 { --c: var(--r3); }
  .c4 { --c: var(--r4); }
  .c5 { --c: var(--r5); }
  .cost {
    position: absolute; right: -4px; bottom: -4px; min-width: 18px; padding: 0 4px; text-align: center;
    font-size: 0.75rem; font-weight: 700; line-height: 18px; border-radius: 99px; background: var(--panel-strong); color: var(--c); border: 1px solid var(--c);
  }
</style>
