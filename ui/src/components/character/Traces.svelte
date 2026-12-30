<script lang="ts">
  // Stats de base au niveau choisi, bonus majeurs et total des petits bonus.
  import type { OwnedCharacter } from "../../lib/api";
  import { catalogue } from "../../lib/store.svelte";
  import { gendered, int, statName, statValue } from "../../lib/format";
  import { majors, minorTotals, minors, statsAt, unlockText } from "../../lib/sheets";
  import { effectRows } from "../../lib/effects";
  import { topParams, type KitLine } from "../../lib/reference";
  import type { Sheet, Variant } from "../../lib/types";
  import GameImage from "../GameImage.svelte";
  import Term from "../Term.svelte";
  import EffectLines from "./EffectLines.svelte";
  import GameText from "./GameText.svelte";

  let { sheet, variant, owned, lines }: { lines?: KitLine[]; sheet: Sheet; variant: Variant; owned?: OwnedCharacter } = $props();
  let chosen = $state<number | null>(null);
  const level = $derived(chosen ?? owned?.level ?? 80);
  const stats = $derived(statsAt(sheet.promotions, level));
  const top = $derived(statsAt(sheet.promotions, 80));
  const rows = $derived([
    { id: "HPDelta", label: "PV", v: stats.hp, max: top.hp },
    { id: "AttackDelta", label: "ATQ", v: stats.atk, max: top.atk },
    { id: "DefenceDelta", label: "DÉF", v: stats.def, max: top.def },
  ]);
  const pct = (n: number) => `${int(n * 100)} %`;
  const totals = $derived(minorTotals(variant));
</script>

<div class="stack all">
  <section class="panel stack">
    <div class="row">
      <h2 class="grow">Stats de base</h2>
      <label class="level"><span class="num">Niveau {level}</span><input type="range" min="1" max="80" value={level} aria-label="Niveau du personnage" oninput={(e) => (chosen = Number(e.currentTarget.value))} /></label>
    </div>
    <div class="base">
      <ul>
        {#each rows as r (r.id)}
          <li><span class="dim">{r.label}</span><span class="bar"><i style:width="{(r.v / r.max) * 100}%"></i></span><strong class="num">{int(r.v)}</strong></li>
        {/each}
      </ul>
      <dl>
        <div><dt>VIT</dt><dd class="num">{sheet.speed}</dd></div>
        <div><dt>Taux CRIT</dt><dd class="num">{pct(sheet.crit_rate)}</dd></div>
        <div><dt>DGT CRIT</dt><dd class="num">{pct(sheet.crit_dmg)}</dd></div>
        <div><dt>Énergie max</dt><dd class="num">{sheet.energy ?? "Aucune"}</dd></div>
        <div><dt title="Plus la valeur est haute, plus les ennemis visent ce personnage.">Attire les coups</dt><dd class="num">{sheet.taunt}</dd></div>
      </dl>
    </div>
    <p class="small dim">Sans cône, reliques ni traces.</p>
  </section>

  <div class="majors">
    {#each majors(variant) as p (p.id)}
      <section class="panel stack">
        <div class="row head"><span class="icon"><GameImage path={p.icon} alt="" mark={gendered(p.name ?? "")} size={40} bare /></span><div class="grow"><h3>{gendered(p.name ?? "")}</h3><p class="small dim">{unlockText(p)}</p></div></div>
        <GameText desc={p.desc!} rows={p.params ? [p.params] : []} />
        <EffectLines rows={effectRows(lines, `t${p.id % 10}`, topParams(variant))} />
      </section>
    {/each}
  </div>

  {#if totals.length}
    <section class="panel stack">
      <h2>Petits bonus des <Term word="Traces">traces</Term></h2>
      <div class="totals">
        {#each totals as [property, value] (property)}
          <div class="fill"><GameImage path={catalogue.properties.get(property)?.icon ?? ""} alt="" size={30} bare /><div><p class="small dim">{statName(property)}</p><strong class="num">+{statValue(property, value)}</strong></div></div>
        {/each}
      </div>
      <details>
        <summary>Détail, dans l'ordre où ils se débloquent</summary>
        <ul class="list">
          {#each minors(variant) as p (p.id)}
            {@const [property, value] = p.levels[0].stats![0]}
            <li><span class="dim small">{unlockText(p)}</span><span>{statName(property)}</span><strong class="num">+{statValue(property, value)}</strong></li>
          {/each}
        </ul>
      </details>
    </section>
  {/if}
</div>

<style>
  .all { gap: var(--s4); }
  .level { gap: var(--s3); font-weight: 600; }
  .level input { width: 200px; }
  .base { display: grid; grid-template-columns: repeat(auto-fit, minmax(min(100%, 300px), 1fr)); gap: var(--s4) var(--s6); }
  .base ul { list-style: none; margin: 0; padding: 0; display: flex; flex-direction: column; gap: var(--s3); justify-content: center; }
  .base li { display: grid; grid-template-columns: 2.6em 1fr 3.4em; gap: var(--s3); align-items: center; }
  .base li strong { text-align: right; font-size: 1.1rem; }
  .base .bar > i { transition: none; }
  dl { margin: 0; display: flex; flex-direction: column; gap: var(--s1); }
  dl > div { display: flex; justify-content: space-between; }
  dt { color: var(--text-dim); }
  dd { margin: 0; font-weight: 600; }
  .majors { display: flex; flex-wrap: wrap; gap: var(--s4); }
  .majors > section { flex: 1 1 290px; }
  .head { flex-wrap: nowrap; }
  .icon { flex: none; line-height: 0; padding: 4px; border-radius: 50%; background: color-mix(in srgb, #10131c 78%, var(--accent)); }
  .totals { display: grid; grid-template-columns: repeat(auto-fit, minmax(190px, 1fr)); gap: var(--s3); }
  .totals > div { display: flex; gap: var(--s3); align-items: center; }
  :global([data-scheme="light"]) .totals :global(img) { filter: invert(0.8); }
  .totals strong { font-size: 1.15rem; }
  .list { list-style: none; margin: var(--s3) 0 0; padding: 0; max-width: 460px; }
  .list li { display: grid; grid-template-columns: 7.5em 1fr auto; gap: var(--s3); padding: var(--s1) 0; }
</style>
