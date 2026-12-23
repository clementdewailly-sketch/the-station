<script lang="ts">
  // « En bref » : à quoi sert le personnage, comment le jouer, quoi lui mettre.
  import { catalogue } from "../../lib/store.svelte";
  import { gendered, statName } from "../../lib/format";
  import { setName, targetText } from "../../lib/kits";
  import type { Comparison } from "../../lib/types";
  import Icon from "../Icon.svelte";
  import GameImage from "../GameImage.svelte";
  import Meter from "../Meter.svelte";
  import Partners from "./Partners.svelte";

  let { id, comparisons, open }: { id: number; comparisons: Comparison[]; open: (tab: string) => void } = $props();
  const data = $derived(catalogue.kits.get(id));
  const review = $derived(data?.review);
  // Le meilleur repère disponible : le kit expert, sinon le plus complet.
  const kit = $derived(data?.kits.at(-1));
  const cone = $derived(kit && catalogue.lightCones.get(kit.cones[0]));
  const cmp = $derived(comparisons.find((c) => c.tier === "recommended"));
  const mains = $derived(kit ? ([["Torse", kit.mains.body], ["Pieds", kit.mains.feet], ["Sphère", kit.mains.sphere], ["Corde", kit.mains.rope]] as const) : []);
</script>

<div class="cols">
  <div class="stack main">
    {#if review}
      <section class="panel stack">
        <p class="summary">{review.summary}</p>
        <div class="sides">
          <div>
            <h3>Points forts</h3>
            <ul>{#each review.pros as t}<li class="pro"><Icon name="check" size={17} /><span>{t}</span></li>{/each}</ul>
          </div>
          <div>
            <h3>Points faibles</h3>
            <ul>{#each review.cons as t}<li class="con"><Icon name="close" size={17} /><span>{t}</span></li>{/each}</ul>
          </div>
        </div>
      </section>

      <section class="panel stack">
        <h2>Comment le jouer</h2>
        <ol class="play">{#each review.play as t}<li>{t}</li>{/each}</ol>
      </section>

      <section class="panel stack">
        <h2>Avec qui</h2>
        <p>{review.team}</p>
        <Partners text={review.team} self={id} />
        {#if data?.teams.length}<div><button onclick={() => open("equipes")}>Voir les équipes complètes</button></div>{/if}
      </section>
    {:else}
      <section class="panel"><p class="dim">L'analyse de ce personnage n'est pas encore écrite. Elle arrivera toute seule avec une mise à jour des données ; ses kits, compétences et traces sont déjà là.</p></section>
    {/if}
  </div>

  {#if kit}
    <aside class="stack">
      {#if cmp}
        <section class="panel mine">
          <Meter value={cmp.progress} label="Progression vers le kit recommandé" ring size={58} />
          <div class="grow"><strong>Ton build</strong><p class="small dim">vers le kit recommandé</p></div>
          <button onclick={() => open("kits")}>Améliorer</button>
        </section>
      {/if}
      <section class="panel stack">
        <h2>L'équipement idéal</h2>
        {#if cone}
          <div class="gear"><GameImage path={cone.icon} alt="" size={52} /><div><p class="small dim">Cône de lumière</p><strong>{gendered(cone.name)}</strong></div></div>
        {/if}
        <div class="gear"><GameImage path={catalogue.relicSets.get(kit.sets[0][0])?.icon ?? ""} alt="" size={52} /><div><p class="small dim">Reliques</p><strong>{kit.sets[0].map(setName).join(" + ")}</strong></div></div>
        <div class="gear"><GameImage path={catalogue.relicSets.get(kit.ornaments[0])?.icon ?? ""} alt="" size={52} /><div><p class="small dim">Ornements</p><strong>{setName(kit.ornaments[0])}</strong></div></div>
        <dl>
          {#each mains as [label, list]}<dt>{label}</dt><dd>{list.map(statName).join(" ou ")}</dd>{/each}
        </dl>
        {#if kit.targets?.length}
          <h3>Stats visées</h3>
          <dl>
            {#each kit.targets as t}<dt>{statName(t.property)}</dt><dd class="num">{targetText(t)}</dd>{/each}
          </dl>
        {/if}
        <div><button onclick={() => open("kits")}>Voir les trois kits</button></div>
      </section>
    </aside>
  {/if}
</div>
{#if review}<p class="small dim credit">Analyse écrite pour The Station à partir des textes du jeu. C'est un avis général : ton équipe et tes eidolons peuvent changer la donne.</p>{/if}

<style>
  .cols { display: flex; flex-wrap: wrap; gap: var(--s4); align-items: flex-start; }
  .main { flex: 999 1 min(460px, 100%); gap: var(--s4); min-width: 0; }
  aside { flex: 1 1 290px; gap: var(--s4); min-width: 0; }
  .summary { font-size: 1.14rem; line-height: 1.5; max-width: 62ch; text-wrap: pretty; }
  .sides { display: grid; grid-template-columns: repeat(auto-fit, minmax(240px, 1fr)); gap: var(--s4); margin-top: var(--s2); }
  h3 { margin-bottom: var(--s2); }
  .sides ul { list-style: none; margin: 0; padding: 0; display: flex; flex-direction: column; gap: var(--s2); }
  .sides li { display: flex; gap: var(--s2); }
  .sides li :global(svg) { margin-top: 0.2em; }
  .pro :global(svg) { color: var(--ok); }
  .con :global(svg) { color: var(--danger); }
  .play { margin: 0; padding-left: 1.4rem; display: flex; flex-direction: column; gap: var(--s2); max-width: 74ch; }
  .play li::marker { color: var(--accent); font-weight: 600; }
  .mine { display: flex; flex-wrap: wrap; align-items: center; gap: var(--s3); }
  .mine .grow { min-width: 9em; }
  .gear { display: flex; gap: var(--s3); align-items: center; }
  .gear strong { line-height: 1.25; }
  dl { margin: 0; display: grid; grid-template-columns: auto 1fr; gap: var(--s1) var(--s4); }
  dt { color: var(--text-dim); }
  dd { margin: 0; }
  .credit { margin-top: var(--s4); }
</style>
