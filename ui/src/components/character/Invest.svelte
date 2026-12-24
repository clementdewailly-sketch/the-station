<script lang="ts">
  // « Où investir » : traces, cône et eidolons, dans l'ordre d'intérêt.
  import type { OwnedCharacter } from "../../lib/api";
  import { catalogue } from "../../lib/store.svelte";
  import { gendered } from "../../lib/format";
  import { isAccessible, traceGroup } from "../../lib/kits";
  import type { Kit, Review } from "../../lib/types";
  import GameImage from "../GameImage.svelte";

  let { kit, review, owned, open }: { kit: Kit; review: Review; owned?: OwnedCharacter; open: (tab: string) => void } = $props();
  const cones = $derived(kit.cones.flatMap((id) => catalogue.lightCones.get(id) ?? []));
  const best = $derived(cones[0]);
  // Le meilleur cône qu'on obtient sans tirer sur une bannière limitée.
  const easy = $derived(best && !isAccessible(best) ? cones.find(isAccessible) : undefined);
  const low = (s: string) => s[0].toLowerCase() + s.slice(1);
  const traces = $derived(kit.traces?.map(traceGroup).map((t, i) => (i ? low(t) : t)).join(", puis "));
</script>

<section class="panel stack">
  <h2>Où investir en premier</h2>
  <dl>
    {#if traces}<dt>Traces</dt><dd>{traces}.</dd>{/if}
    {#if best}
      <dt>Cône</dt>
      <dd class="cones">
        <span class="cone"><GameImage path={best.icon} alt="" size={40} /><span><strong>{gendered(best.name)}</strong><span class="small dim">{easy ? "Le meilleur" : "Le meilleur, sans vœux limités"}</span></span></span>
        {#if easy}<span class="cone"><GameImage path={easy.icon} alt="" size={40} /><span><strong>{gendered(easy.name)}</strong><span class="small dim">Le meilleur sans vœux limités</span></span></span>{/if}
      </dd>
    {/if}
    {#if review.eidolons?.length}
      <dt>Eidolons</dt>
      <dd>
        <ul>
          {#each review.eidolons as e}
            <li><span class="num rank">E{e.rank}</span><span>{e.why}{#if owned && owned.eidolon >= e.rank}{" "}<span class="tag ok">Débloqué</span>{/if}</span></li>
          {/each}
        </ul>
        <button class="ghost link" onclick={() => open("eidolons")}>Voir les six eidolons</button>
      </dd>
    {/if}
  </dl>
</section>

<style>
  dl { margin: 0; display: grid; grid-template-columns: minmax(5.5em, auto) 1fr; gap: var(--s3) var(--s4); }
  dt { color: var(--text-dim); }
  dd { margin: 0; min-width: 0; }
  .cones { display: flex; flex-wrap: wrap; gap: var(--s3) var(--s5); }
  .cone { display: flex; gap: var(--s3); align-items: center; }
  .cone > span { display: flex; flex-direction: column; line-height: 1.3; }
  ul { list-style: none; margin: 0; padding: 0; display: flex; flex-direction: column; gap: var(--s2); max-width: 74ch; }
  li { display: flex; gap: var(--s3); }
  .rank { color: var(--accent); font-weight: 700; font-family: var(--font-display); }
  .link { margin: var(--s1) 0 0 calc(var(--s4) * -1); color: var(--text-dim); }
</style>
