<script lang="ts">
  // Chances de victoire : le même combat rejoué des centaines de fois.
  import type { CombatNode, Live, ModeView } from "../../lib/api";
  import { catalogue } from "../../lib/store.svelte";
  import { gendered } from "../../lib/format";
  import { duration, inCycles, percent, who } from "../../lib/simulation.svelte";
  import { whole } from "../../lib/replay";
  import GameImage from "../GameImage.svelte";
  import FoeArt from "./FoeArt.svelte";

  let { live, mode, node }: { live: Live; mode: ModeView["mode"]; node: CombatNode } = $props();

  const rate = $derived(live.wins / live.fights);
  const tone = $derived(live.score !== null ? (live.score >= 30_000 ? "ok" : live.score >= 20_000 ? "accent" : "danger") : rate >= 0.8 ? "ok" : rate >= 0.4 ? "accent" : "danger");
  const title = $derived(live.score !== null ? (live.score >= 39_000 ? "Score maximal" : live.score >= 30_000 ? "Bon score" : live.score >= 20_000 ? "Tout juste" : "Trop faible") : rate >= 0.95 ? "Presque toujours gagné" : rate >= 0.8 ? "Souvent gagné" : rate >= 0.4 ? "Incertain" : rate > 0.02 ? "Rarement gagné" : "Pas encore à portée");
  /** Fiction pure : ce qui compte est le score, pas de tout vaincre. */
  const fiction = $derived(live.score !== null);
  const score = $derived(live.score ?? 0);
  const time = (av: number) => duration(mode, av, live.first);
  const top = $derived(Math.max(1, ...(live.bars?.[2] ?? [])));
  const goalAt = $derived(live.bars ? (node.goal - live.bars[0]) / (live.bars[1] * live.bars[2].length) : -1);
  const met = $derived(live.times ? live.times[1] <= node.goal : false);
  const fallen = $derived(live.team.filter((t) => t.falls >= 0.03).sort((a, b) => b.falls - a.falls));
  let over = $state<number | null>(null);
  const tip = $derived.by(() => {
    if (!live.bars) return "";
    const [from, width, n] = live.bars;
    if (over === null) return `Temps des victoires, en valeur d'action${inCycles(mode) ? "" : " (VA)"}`;
    return `De ${whole(from + over * width)} à ${whole(from + (over + 1) * width)} VA : ${n[over]} victoire${n[over] > 1 ? "s" : ""}`;
  });
  const cause = (k: Live["team"][number]["killers"][number]) =>
    k.foe ? (k.attack ? `« ${gendered(k.attack)} »` : `les coups de ${gendered(live.foes[k.foe]?.name ?? "l'ennemi")}`) : "un effet sur la durée ou un coût en PV";
</script>

<section class="panel stack odds">
  <div class="row top">
    <div class="stack lead">
      <span class="tag {tone}">{title}</span>
      <p class="big-num">{fiction ? whole(score) : percent(rate)}</p>
      <p>{fiction ? `points sur 40 000 : le score médian de ${live.fights} combats joués` : `de victoires sur ${live.fights} combats joués`} contre le vrai comportement des ennemis.</p>
      <p class="small dim">
        {#if fiction}
          {rate > 0 ? `L'équipe marque tous les points dans ${percent(rate)} des combats.` : "Le temps s'arrête avant la fin de la dernière vague."} Trois étoiles demandent environ 30 000 points par équipe.
        {:else if live.times}
          Victoire typique : {time(live.times[1])}{#if time(live.times[0]) !== time(live.times[2])}, de {time(live.times[0])} à {time(live.times[2])} selon la chance{/if}. {met ? "C'est dans le rythme demandé." : "C'est plus lent que le rythme demandé."}
        {:else if live.done !== null}
          Dans une défaite typique, l'équipe retire {percent(live.done)} des PV adverses.
        {/if}
      </p>
      {#if live.shadow !== null}
        <p>Score typique : <strong>{whole(live.shadow)}</strong> sur 4 000. <span class="small dim">Trois étoiles demandent environ 3 300 points par équipe.</span></p>
      {/if}
    </div>
    {#if live.bars && live.wins >= 10}
      <figure class="grow">
        <div class="hist" role="img" aria-label="Répartition des temps de victoire, le plus souvent autour de {whole(live.times![1])} VA">
          {#each live.bars[2] as n, i (i)}
            <!-- svelte-ignore a11y_no_static_element_interactions -->
            <span class="col" onpointerenter={() => (over = i)} onpointerleave={() => (over = null)}><i style:height="{(100 * n) / top}%"></i></span>
          {/each}
          {#if goalAt > 0 && goalAt < 1}<span class="goal small" style:left="{goalAt * 100}%"><span>repère</span></span>{/if}
        </div>
        <div class="axis small dim num"><span>{whole(live.bars[0])}</span><span>{whole(live.bars[0] + live.bars[1] * live.bars[2].length)}</span></div>
        <figcaption class="small dim">{tip}</figcaption>
      </figure>
    {/if}
  </div>

  {#if fallen.length}
    <h3>Ce qui fait tomber l'équipe</h3>
    <ul>
      {#each fallen as t (t.id)}
        <li class="row">
          <GameImage path={catalogue.characters.get(t.id)?.icon ?? ""} alt="" size={40} round />
          <div class="grow">
            <strong>{who(t.id)}</strong> tombe dans {percent(t.falls)} des combats
            <p class="small dim">Surtout à cause de {cause(t.killers[0])}{#if t.killers[1] && t.killers[1].share > 0.25 * t.killers[0].share}, puis de {cause(t.killers[1])}{/if}</p>
          </div>
          {#if t.killers[0].foe}<FoeArt icon={live.foes[t.killers[0].foe]?.icon ?? ""} alt={gendered(live.foes[t.killers[0].foe]?.name ?? "")} size={40} />{/if}
        </li>
      {/each}
    </ul>
  {:else}
    <p class="small dim">Personne ne tombe : la survie de l'équipe est solide ici.</p>
  {/if}
</section>

<style>
  .top { align-items: stretch; gap: var(--s5); }
  .lead { flex: 1 1 260px; gap: var(--s1); align-items: flex-start; }
  figure { margin: 0; flex: 1.2 1 300px; display: flex; flex-direction: column; justify-content: flex-end; gap: 4px; }
  .hist { position: relative; display: flex; align-items: flex-end; height: 112px; border-bottom: 1px solid var(--line); }
  .col { flex: 1; height: 100%; display: flex; align-items: flex-end; padding: 0 1px; }
  .col i { width: 100%; border-radius: 4px 4px 0 0; background: color-mix(in srgb, var(--text) 45%, transparent); transition: background var(--speed); }
  .col:hover i { background: var(--accent); }
  .goal { position: absolute; top: 0; bottom: 0; border-left: 1px dashed var(--accent); pointer-events: none; }
  .goal span { position: absolute; left: 5px; top: -2px; color: var(--accent); }
  .axis { display: flex; justify-content: space-between; }
  ul { list-style: none; margin: 0; padding: 0; display: grid; grid-template-columns: repeat(auto-fit, minmax(min(100%, 330px), 1fr)); gap: var(--s3) var(--s5); }
  li { flex-wrap: nowrap; }
  strong { font-weight: 600; }
</style>
