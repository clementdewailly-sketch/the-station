<script lang="ts">
  // Ce qu'il faut faire aujourd'hui, à cocher au fur et à mesure.
  import { app, catalogue } from "../../lib/store.svelte";
  import { ENERGY, isAverage, placeFrom, RELIC_ENERGY, type Task } from "../../lib/farm-plan";
  import { farm, gainText, placeText, runsText } from "../../lib/farm.svelte";
  import { nameOf, setName } from "../../lib/kits";
  import { relics } from "../../lib/relics.svelte";
  import GameImage from "../GameImage.svelte";
  import Icon from "../Icon.svelte";

  let { compact = false }: { compact?: boolean } = $props();

  $effect(() => {
    void app.revision;
    void app.account;
    void relics.load();
  });

  const today = $derived(farm.plan.days[0]);
  const done = $derived(farm.done);
  const finished = $derived(Object.entries(done.runs).flatMap(([key, runs]) => { const place = placeFrom(key); return place ? [{ place, runs }] : []; }));
  const spot = $derived(relics.data?.report.places.find((p) => p.worth >= 1 && p.who.length));
  const relicRuns = $derived(Math.floor((today?.relics ?? 0) / RELIC_ENERGY));

  // Énergie jouée en plusieurs fois : on peut ne cocher qu'une partie.
  let part = $state<Record<string, number>>({});
  const chosen = (t: Task) => Math.min(part[t.place.key] ?? t.runs, t.runs);
  const step = (t: Task, by: number) => (part[t.place.key] = Math.min(t.runs, Math.max(1, chosen(t) + by)));
  function mark(t: Task) {
    farm.mark(t.place, chosen(t));
    delete part[t.place.key];
  }
</script>

<ul>
  {#each today?.tasks ?? [] as t (t.place.key)}
    {@const p = placeText(t.place)}
    <li>
      <span class="icon" style:--rare="var(--r{Math.max(3, p.rarity)})"><GameImage path={p.icon} alt="" size={compact ? 38 : 46} bare /></span>
      <div class="what">
        <strong>{p.name}</strong>
        {#if !compact && p.en}<span class="small dim" lang="en">{p.en}</span>{/if}
        <!-- Plusieurs calices partagent le même nom : le lieu les distingue. -->
        {#if t.place.kind === "trace" && p.where}<span class="small dim">{p.where}</span>{/if}
        <span class="small dim"><b class="num">{runsText(t.place, t.runs)}</b>, {t.energy} d'énergie, pour {t.for.map(nameOf).join(", ")}</span>
        {#if !compact}<span class="small dim">{gainText(t.place, t.runs, farm.balance)} <span class="tag">{isAverage(t.place.kind) ? "moyenne" : "quantité fixe"}</span></span>{/if}
      </div>
      {#if !compact && t.runs > 1}
        <div class="part" role="group" aria-label="Quantité à cocher, {p.name}">
          <button class="ghost icon-only" aria-label="Un de moins" disabled={chosen(t) <= 1} onclick={() => step(t, -1)}><Icon name="minus" size={14} /></button>
          <span class="num">{chosen(t)}</span>
          <button class="ghost icon-only" aria-label="Un de plus" disabled={chosen(t) >= t.runs} onclick={() => step(t, 1)}><Icon name="plus" size={14} /></button>
        </div>
      {/if}
      <button aria-label="Fait : {p.name}, {chosen(t) * ENERGY[t.place.kind]} d'énergie" onclick={() => mark(t)}><Icon name="check" size={16} />Fait</button>
    </li>
  {/each}

  {#if relicRuns > 0}
    <li>
      <span class="icon">{#if spot}<GameImage path={catalogue.relicSets.get(spot.sets[0])?.icon ?? ""} alt="" size={compact ? 38 : 46} bare />{:else}<Icon name="relics" size={28} />{/if}</span>
      <div class="what">
        <strong>{spot ? spot.name || "Extraction d'ornements" : "Reliques, au lieu de ton choix"}</strong>
        {#if !compact && spot?.name_en}<span class="small dim" lang="en">{spot.name_en}</span>{/if}
        <span class="small dim"><b class="num">{relicRuns} combat{relicRuns > 1 ? "s" : ""}</b>, {relicRuns * RELIC_ENERGY} d'énergie{#if spot}, pour {spot.sets.map(setName).join(" et ")}{/if}</span>
      </div>
      <button aria-label="Fait : reliques" onclick={() => farm.markRelics(relicRuns * RELIC_ENERGY)}><Icon name="check" size={16} />Fait</button>
    </li>
  {/if}

  {#if farm.saved.daily && !done.daily}
    <li>
      <span class="icon"><Icon name="target" size={28} /></span>
      <div class="what"><strong>Entraînement quotidien</strong><span class="small dim">500 points{#if !compact}, sans énergie en plus : crédits et EXP comptés dans le planning{/if}</span></div>
      <button aria-label="Fait : entraînement quotidien" onclick={() => farm.markDaily(true)}><Icon name="check" size={16} />Fait</button>
    </li>
  {/if}

  {#each finished as f (f.place.key)}
    {@const p = placeText(f.place)}
    <li class="done">
      <span class="icon"><Icon name="check" size={20} /></span>
      <div class="what"><span>{p.name}</span><span class="small dim">{runsText(f.place, f.runs)}, {f.runs * ENERGY[f.place.kind]} d'énergie</span></div>
      <button class="ghost" aria-label="Annuler : {p.name}" onclick={() => farm.mark(f.place, -f.runs)}>Annuler</button>
    </li>
  {/each}
  {#if done.relics}
    <li class="done">
      <span class="icon"><Icon name="check" size={20} /></span>
      <div class="what"><span>Reliques</span><span class="small dim">{done.relics} d'énergie</span></div>
      <button class="ghost" aria-label="Annuler : reliques" onclick={() => farm.markRelics(-done.relics)}>Annuler</button>
    </li>
  {/if}
  {#if done.daily}
    <li class="done">
      <span class="icon"><Icon name="check" size={20} /></span>
      <div class="what"><span>Entraînement quotidien</span></div>
      <button class="ghost" aria-label="Annuler : entraînement quotidien" onclick={() => farm.markDaily(false)}>Annuler</button>
    </li>
  {/if}
</ul>

<style>
  ul { list-style: none; margin: 0; padding: 0; display: flex; flex-direction: column; }
  li { display: flex; align-items: center; gap: var(--s3); padding: var(--s2) 0; }
  li + li { border-top: 1px solid var(--edge); }
  .icon { flex: none; display: grid; place-items: center; min-width: 46px; min-height: 46px; line-height: 0; border-radius: var(--radius-s); corner-shape: var(--corner); background: color-mix(in srgb, var(--rare, var(--text)) 14%, var(--fill)); }
  .what { flex: 1; display: flex; flex-direction: column; min-width: 0; line-height: 1.35; }
  strong { font-weight: 600; }
  b { font-weight: 600; color: var(--text); }
  .part { display: flex; align-items: center; }
  .part .num { min-width: 1.6em; text-align: center; }
  .part button { width: 1.8rem; min-height: 1.8rem; }
  .done { color: var(--text-dim); }
  .done .icon { min-height: 32px; background: none; color: var(--ok); }
</style>
