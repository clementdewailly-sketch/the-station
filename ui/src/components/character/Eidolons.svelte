<script lang="ts">
  // Les six eidolons et l'Ex-eidolon, avec ceux du joueur allumés.
  import type { OwnedCharacter } from "../../lib/api";
  import { gendered } from "../../lib/format";
  import { effectRows } from "../../lib/effects";
  import { topParams, type KitLine } from "../../lib/reference";
  import type { ExEidolon, Review, Variant } from "../../lib/types";
  import GameImage from "../GameImage.svelte";
  import Term from "../Term.svelte";
  import EffectLines from "./EffectLines.svelte";
  import GameText from "./GameText.svelte";

  let { variant, ex, owned, advice, lines }: { variant: Variant; lines?: KitLine[]; ex?: ExEidolon; owned?: OwnedCharacter; advice?: Review["eidolons"] } = $props();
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
        <EffectLines rows={effectRows(lines, `e${e.rank}`, topParams(variant))} />
      </div>
    </li>
  {/each}
  {#if ex}
    <li class="panel" class:has={owned?.ex_eidolon}>
      <span class="icon"><GameImage path={ex.icon} alt="" mark="E x" size={58} bare /></span>
      <div class="stack">
        <div class="row head"><span class="rank"><Term word="Ex-eidolon" /></span><h3>{gendered(ex.name)}</h3>{#if owned?.ex_eidolon}<span class="tag ok">Débloqué</span>{/if}</div>
        {#if owned && owned.ex_eidolon === undefined}<p class="small dim">L'app ne sait pas encore si tu l'as : lis ton compte HoYoLAB, ou indique-le avec « Modifier ».</p>{/if}
        <GameText desc={ex.desc} />
        <EffectLines rows={effectRows(lines, "ex", topParams(variant))} />
      </div>
    </li>
  {/if}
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
