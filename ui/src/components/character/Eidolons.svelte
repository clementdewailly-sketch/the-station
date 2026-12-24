<script lang="ts">
  // Les six eidolons, avec ceux du joueur allumés.
  import type { OwnedCharacter } from "../../lib/api";
  import { gendered } from "../../lib/format";
  import type { Review, Variant } from "../../lib/types";
  import GameImage from "../GameImage.svelte";
  import GameText from "./GameText.svelte";

  let { variant, owned, advice }: { variant: Variant; owned?: OwnedCharacter; advice?: Review["eidolons"] } = $props();
</script>

<ol class="stagger">
  {#each variant.eidolons as e (e.rank)}
    {@const has = !!owned && owned.eidolon >= e.rank}
    {@const why = advice?.find((a) => a.rank === e.rank)?.why}
    <li class="panel" class:has>
      <span class="icon"><GameImage path={e.icon} alt="" mark={`E ${e.rank}`} size={58} bare /></span>
      <div class="stack">
        <div class="row head"><span class="num rank">E{e.rank}</span><h3>{gendered(e.name)}</h3>{#if has}<span class="tag ok">Débloqué</span>{/if}{#if why}<span class="tag accent">Conseillé</span>{/if}</div>
        {#if why}<p class="notice small">{why}</p>{/if}
        <GameText desc={e.desc} />
      </div>
    </li>
  {/each}
</ol>

<style>
  ol { list-style: none; margin: 0; padding: 0; display: grid; grid-template-columns: repeat(auto-fit, minmax(min(100%, 420px), 1fr)); gap: var(--s4); }
  li { display: flex; gap: var(--s4); align-items: flex-start; }
  .icon { flex: none; line-height: 0; padding: 5px; border-radius: 50%; background: color-mix(in srgb, #10131c 78%, var(--accent)); }
  .has .icon { box-shadow: 0 0 0 2px var(--ok); }
  .head { gap: var(--s1) var(--s3); }
  .rank { color: var(--accent); font-weight: 700; font-family: var(--font-display); }
  .stack { gap: var(--s2); min-width: 0; }
</style>
