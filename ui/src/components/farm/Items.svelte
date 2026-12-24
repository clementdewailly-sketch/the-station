<script lang="ts">
  // Tout ce qu'il faut réunir, et ce que le joueur a déjà.
  import { catalogue } from "../../lib/store.svelte";
  import { ago } from "../../lib/format";
  import { amount, farm, itemText, placeText } from "../../lib/farm.svelte";
  import { CONE_EXP, CREDITS, EXP, kindOf, placeOf } from "../../lib/farm-plan";
  import Empty from "../Empty.svelte";
  import GameImage from "../GameImage.svelte";

  let all = $state(false);
  const groups = $derived.by(() => {
    const of = (id: number) => {
      const k = kindOf(id);
      if (id === CREDITS || id === EXP || id === CONE_EXP) return 0;
      return k === "shadow" ? 1 : k === "trace" ? 2 : k === "boss" ? 3 : 4;
    };
    const titles = ["Crédits et EXP", "Ascension des personnages", "Calices pourpres", "Boss de la semaine", "Sans énergie"];
    const ids = Object.keys(farm.total).map(Number).filter((id) => all || (farm.missing[id] ?? 0) > 0);
    return titles.map((title, i) => ({ title, items: ids.filter((id) => of(id) === i).sort((a, b) => (i ? Math.floor(a / 10) - Math.floor(b / 10) || b - a : a - b)) })).filter((g) => g.items.length);
  });
  const where = (id: number) => {
    const p = placeOf(id);
    if (p) return placeText(p).name;
    return catalogue.items.get(id)?.from?.filter((f) => !/échange|synth/i.test(f)).slice(0, 2).join(", ") ?? "";
  };
  const set = (id: number, e: Event) => farm.setStock(id, Math.max(0, Number((e.currentTarget as HTMLInputElement).value) || 0) * itemText(id).unit);
</script>

<div class="row top">
  <p class="dim grow">Indique ce que tu possèdes : le planning se recalcule. Une journée cochée ajoute son gain moyen, et un personnage monté retire ce qu'il a coûté. Corrige de temps en temps avec les vraies quantités.{#if farm.saved.stockAt}{" "}Dernière saisie {ago(farm.saved.stockAt)}.{/if}</p>
  <label><input type="checkbox" bind:checked={all} />Montrer aussi ce qui est réuni</label>
</div>

{#each groups as g (g.title)}
  <section class="panel stack">
    <h2>{g.title}</h2>
    {#if g.title === "Sans énergie"}<p class="small dim">Butin d'ennemis, affectations, événements et boutiques. Ils ne comptent pas dans la date estimée.</p>{/if}
    <ul class="grid" style:--min="330px">
      {#each g.items as id (id)}
        {@const it = itemText(id)}
        {@const miss = farm.missing[id] ?? 0}
        <li>
          <span class="icon" style:--rare="var(--r{Math.max(3, it.rarity)})"><GameImage path={it.icon} alt="" size={44} bare /></span>
          <div class="what">
            <strong>{it.name}</strong>
            <span class="small dim">{where(id)}</span>
            <span class="small">{#if miss}il manque <b class="num">{amount(id, miss)}</b>{:else}<span class="ok">réuni</span>{/if} <span class="dim num">sur {amount(id, farm.total[id])}</span></span>
          </div>
          <label class="field"><span>En stock</span><input type="number" min="0" inputmode="numeric" value={Math.floor((farm.saved.stock[id] ?? 0) / it.unit + 1e-6)} aria-label="En stock : {it.name}" onchange={(e) => set(id, e)} /></label>
        </li>
      {/each}
    </ul>
  </section>
{:else}
  <section class="panel"><Empty icon="check" title="Tout est réuni" text="Il ne manque rien pour les objectifs du planning." /></section>
{/each}
<p class="small dim foot">Les livres d'EXP sont comptés en équivalents du plus gros (20 000 d'EXP de personnage, 6 000 de cône). Trois objets d'une rareté en font un de la suivante : le surplus est compté.</p>

<style>
  .top { margin: var(--s4) 0; }
  .top p { min-width: 300px; max-width: 80ch; }
  section { margin-bottom: var(--s4); }
  ul { list-style: none; margin: 0; padding: 0; gap: var(--s4); }
  li { display: flex; align-items: center; gap: var(--s3); min-width: 0; }
  .icon { flex: none; line-height: 0; padding: 4px; border-radius: var(--radius-s); corner-shape: var(--corner); background: color-mix(in srgb, var(--rare) 20%, var(--fill)); }
  .what { flex: 1; display: flex; flex-direction: column; min-width: 0; line-height: 1.35; }
  strong { font-weight: 600; }
  .ok { color: var(--ok); }
  .field input { width: 6.2rem; }
  .foot { max-width: 95ch; }
</style>
