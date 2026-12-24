<script lang="ts">
  // Historique importé ou lu sur HoYoLAB : compteurs, chance, 5★ obtenus et liste des sauts.
  import type { Pool, PoolStats, Pull } from "../../lib/api";
  import { gameDate, gendered, int, poolNames } from "../../lib/format";
  import { fold, matches } from "../../lib/search";
  import { percent } from "../../lib/simulation.svelte";
  import { catalogue } from "../../lib/store.svelte";
  import { itemInfo } from "../../lib/warps.svelte";
  import AnimatedNumber from "../AnimatedNumber.svelte";
  import GameImage from "../GameImage.svelte";
  import Icon from "../Icon.svelte";
  import Meter from "../Meter.svelte";
  import Segmented from "../Segmented.svelte";
  import Stars from "../Stars.svelte";
  import Term from "../Term.svelte";

  let { stats, pulls }: { stats: PoolStats[]; pulls: Pull[] } = $props();
  let poolFilter = $state<Pool | "">("");
  let rankFilter = $state(0);
  let search = $state("");
  let page = $state(0);
  const PAGE = 50;

  const order: Pool[] = ["character", "light_cone", "collab_character", "collab_light_cone", "standard", "departure", "other"];
  const sortedStats = $derived([...stats].sort((a, b) => order.indexOf(a.pool) - order.indexOf(b.pool)));
  const present = $derived(order.filter((p) => stats.some((s) => s.pool === p)));
  const poolIds: Record<number, Pool> = { 1: "standard", 2: "departure", 11: "character", 12: "light_cone", 21: "collab_character", 22: "collab_light_cone" };
  const poolOf = (t: number): Pool => poolIds[t] ?? "other";

  /** Nom dans la langue de l'app : le fichier peut venir d'un jeu en anglais. */
  const name = (p: { item_id: number; name: string }) =>
    catalogue.characters.has(p.item_id) || catalogue.lightCones.has(p.item_id) ? itemInfo(p.item_id).name : gendered(p.name);

  const filtered = $derived(
    pulls
      .filter((p) => (!poolFilter || poolOf(p.gacha_type) === poolFilter) && (!rankFilter || p.rank === rankFilter) && (!search.trim() || matches(fold(`${name(p)} ${p.name}`), search)))
      .reverse(),
  );
  const pages = $derived(Math.max(1, Math.ceil(filtered.length / PAGE)));
  const visible = $derived(filtered.slice(page * PAGE, page * PAGE + PAGE));
  $effect(() => {
    void poolFilter; void rankFilter; void search; void pulls;
    page = 0;
  });

  const event = (p: Pool) => p !== "standard" && p !== "departure" && p !== "other";
  const average = (n: number) => (n ? n.toFixed(1).replace(".", ",") : "–");
</script>

<section class="grid stagger" style="--min: 320px">
  {#each sortedStats as s (s.pool)}
    <article class="panel stack">
      <div class="row"><h2 class="grow">{poolNames[s.pool]}</h2><span class="dim small num">{int(s.total)} sauts</span></div>
      <div>
        <div class="row" style="align-items: baseline">
          <span class="big-num"><AnimatedNumber value={s.pity5} /></span><span class="dim">/ {s.hard_pity}</span>
          <span class="grow"></span>
          {#if event(s.pool)}
            {#if s.guaranteed}<span class="tag accent"><Term word="Garantie">Garanti</Term></span>{:else}<span class="tag"><Term word="50/50" /></span>{/if}
          {/if}
        </div>
        <div class="caps"><Term word="Pitié" /> 5★</div>
        <div style="margin-top: var(--s2)"><Meter value={(s.pity5 / s.hard_pity) * 100} label="Pitié 5★" /></div>
      </div>
      <dl class="facts">
        {#if s.four_stars_known}<div><dt>Pitié 4★</dt><dd class="num">{s.pity4} / 10</dd></div>{/if}
        <div><dt>5★ obtenus</dt><dd class="num">{s.five_stars.length}</dd></div>
        <div><dt>Moyenne par 5★</dt><dd class="num">{average(s.average_pity)}</dd></div>
        <div><dt><Term word="Chance" /></dt><dd class="num">{s.luck === null ? "–" : percent(s.luck)}</dd></div>
        {#if event(s.pool)}<div class="wide"><dt>50/50 gagnés</dt><dd class="num">{s.fifty_played ? `${s.fifty_won} sur ${s.fifty_played}` : "–"}</dd></div>{/if}
      </dl>
      {#if s.five_stars.length}
        <ul class="fives">
          {#each [...s.five_stars].reverse() as f, i (i)}
            <li title={f.time ? gameDate(f.time) : undefined}>
              <GameImage path={itemInfo(f.item_id).icon} alt="" size={32} />
              <span class="five">
                <span class="row"><span class="grow r5">{name(f)}</span>
                  {#if f.lost_fifty_fifty}<span class="tag danger">Perdu</span>{:else if f.was_guaranteed}<span class="tag">Garanti</span>{/if}
                  <span class="num pity">{f.pity}</span></span>
                <Meter value={(f.pity / s.hard_pity) * 100} label="{f.pity} sauts pour {name(f)}" thin />
              </span>
            </li>
          {/each}
        </ul>
      {/if}
    </article>
  {/each}
</section>
<p class="small dim note">
  Pour chaque 5★, l'app compare l'objet obtenu à la vedette de sa bannière. Le jeu ne garde que quelques mois d'historique : les tout premiers chiffres peuvent donc être incomplets.
  {#if stats.some((s) => !s.four_stars_known)}Les compteurs les plus récents viennent de HoYoLAB, qui ne donne ni les dates, ni les 3★ et 4★.{/if}
</p>

{#if pulls.length}
<section class="panel stack">
  <div class="row">
    <h2 class="grow">Tous les sauts</h2>
    <label class="search"><Icon name="search" /><input type="search" placeholder="Nom de l'objet" aria-label="Rechercher un saut" bind:value={search} /></label>
    <select bind:value={poolFilter} aria-label="Filtrer par bannière">
      <option value="">Toutes les bannières</option>
      {#each present as p}<option value={p}>{poolNames[p]}</option>{/each}
    </select>
    <Segmented label="Filtrer par rareté" bind:value={rankFilter} options={[{ id: 0, label: "Toutes" }, { id: 5, label: "5★" }, { id: 4, label: "4★" }, { id: 3, label: "3★" }]} />
  </div>
  {#if visible.length}
    <table>
      <thead><tr><th>Date</th><th>Objet</th><th>Rareté</th><th>Bannière</th></tr></thead>
      <tbody>
        {#each visible as p (p.id)}
          <tr class:hl={p.rank >= 4}>
            <td class="num dim">{gameDate(p.time)}</td>
            <td class="r{p.rank}">{name(p)}</td>
            <td><Stars n={p.rank} /></td>
            <td class="dim">{poolNames[poolOf(p.gacha_type)]}</td>
          </tr>
        {/each}
      </tbody>
    </table>
  {:else}<p class="dim">Aucun saut ne correspond.</p>{/if}
  <div class="row pager">
    <button disabled={page === 0} onclick={() => page--}><Icon name="left" size={16} />Plus récents</button>
    <span class="dim num">Page {page + 1} / {pages} · {int(filtered.length)} sauts</span>
    <button disabled={page >= pages - 1} onclick={() => page++}>Plus anciens<Icon name="right" size={16} /></button>
  </div>
</section>
{/if}

<style>
  .facts { display: grid; grid-template-columns: 1fr 1fr; gap: var(--s2) var(--s4); margin: 0; }
  .facts dt { font-size: 0.8rem; color: var(--text-dim); }
  .facts dd { margin: 0; font-weight: 600; font-size: 1.05rem; }
  .wide { grid-column: 1 / -1; }
  .fives { list-style: none; margin: 0; padding: var(--s3) var(--s2) 0 0; border-top: 1px solid var(--edge); display: flex; flex-direction: column; gap: var(--s2); max-height: 290px; overflow-y: auto; }
  .fives li { display: flex; gap: var(--s2); align-items: center; }
  .five { flex: 1; min-width: 0; display: flex; flex-direction: column; gap: 3px; }
  .five .row { gap: var(--s2); flex-wrap: nowrap; }
  .pity { min-width: 1.6em; text-align: right; font-weight: 600; }
  .note { margin: var(--s3) 0 var(--s5); }
  tr.hl td:nth-child(2) { font-weight: 600; }
  .pager { justify-content: space-between; }
</style>
