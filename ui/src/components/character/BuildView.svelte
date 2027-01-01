<script lang="ts">
  // Le build du joueur : cône, reliques, traces, stats, équipes, historique.
  import { api, type OwnedCharacter, type RelicFit } from "../../lib/api";
  import { app, catalogue } from "../../lib/store.svelte";
  import { gendered, slotNames, statName, statValue, plural } from "../../lib/format";
  import GameImage from "../GameImage.svelte";
  import Stars from "../Stars.svelte";
  import Term from "../Term.svelte";
  import BuildExtras from "./BuildExtras.svelte";

  let { owned, foreign = false }: { owned: OwnedCharacter; /** Build d'un autre joueur : sans mon historique. */ foreign?: boolean } = $props();
  const lc = $derived(owned.light_cone ? catalogue.lightCones.get(owned.light_cone.id) : undefined);

  // Note de chaque relique pour ce personnage ; sans elle, la fiche reste complète.
  let notes = $state.raw(new Map<string, RelicFit>());
  $effect(() => {
    const account = app.account;
    if (!account || foreign || !owned.relics.length) return;
    let current = true;
    api.relicNotes(account.id, owned.character_id).then((n) => { if (current) notes = new Map(n); }, () => {});
    return () => (current = false);
  });

  // Ensembles actifs : nombre de pièces portées par ensemble.
  const sets = $derived.by(() => {
    const count = new Map<number, number>();
    for (const r of owned.relics) count.set(r.set_id, (count.get(r.set_id) ?? 0) + 1);
    return [...count.entries()]
      .map(([id, n]) => ({ set: catalogue.relicSets.get(id), n }))
      .filter((x) => x.set && x.n >= 2);
  });
</script>

<div class="stack build">
  <section class="panel stack">
    <h2><Term word="Cône de lumière" /></h2>
    {#if lc && owned.light_cone}
      <div class="row">
        <GameImage path={lc.icon} alt="" size={48} />
        <div class="grow"><strong>{gendered(lc.name)}</strong> <Stars n={lc.rarity} /></div>
        <span class="num">S{owned.light_cone.superimposition} · Niv. {owned.light_cone.level}</span>
      </div>
    {:else}
      <p class="dim">Aucun cône équipé.</p>
    {/if}
  </section>

  <section class="panel stack">
    <h2>Reliques</h2>
    {#if sets.length}
      <ul class="sets">
        {#each sets as s}
          <li><strong>{gendered(s.set!.name)}</strong> <span class="tag">{s.n} pièces</span>
            <span class="small dim">{s.set!.desc.slice(0, s.n >= 4 ? 2 : 1).join(" ")}</span></li>
        {/each}
      </ul>
    {/if}
    {#if owned.relics.length === 0}
      <p class="dim">Aucune relique connue. Les reliques sont lues depuis la vitrine ou à l'écran.</p>
    {:else}
      <div class="relics">
        {#each owned.relics as r (r.id)}
          {@const piece = catalogue.relics.get(r.piece_id)}
          <article class="relic fill">
            <div class="row" style="flex-wrap: nowrap">
              <GameImage path={piece?.icon ?? ""} alt="" size={40} />
              <div class="grow">
                <div class="small dim">{slotNames[r.slot] ?? r.slot}</div>
                <div class="small"><Stars n={r.rarity} /> +{r.level}</div>
              </div>
              {#if notes.has(r.id)}
                {@const n = notes.get(r.id)!}
                <b class="note num" title="Note sur 100 pour ce personnage{n.main_ok ? '' : ', stat principale à revoir'}{n.set_ok ? '' : ', hors de ses ensembles'}">{Math.round(n.note)}</b>
              {/if}
            </div>
            <div class="main row"><span class="grow">{statName(r.main.property)}</span><strong class="num">{statValue(r.main.property, r.main.value)}</strong></div>
            <ul class="subs">
              {#each r.subs as s}
                <li class="row">
                  <span class="grow">{statName(s.property)}</span>
                  <span class="num">{statValue(s.property, s.value)}</span>
                  <span class="rolls dim small" title={plural(s.rolls, "jet")}>{"▮".repeat(s.rolls)}</span>
                </li>
              {/each}
            </ul>
          </article>
        {/each}
      </div>
      <p class="small dim">▮ = un <Term word="Jet">jet</Term> sur la sous-stat.{#if notes.size} Le grand chiffre est la <Term word="Note de relique">note</Term> de la relique pour ce personnage. <button class="ghost link" onclick={() => app.go("relics")}>Voir les échanges possibles</button>{/if}</p>
    {/if}
  </section>

  <BuildExtras {owned} {foreign} />
</div>

<style>
  .build { gap: var(--s4); }
  .sets { margin: 0; padding: 0; list-style: none; display: flex; flex-direction: column; gap: var(--s2); }
  .sets li { display: flex; flex-wrap: wrap; gap: var(--s2); align-items: baseline; }
  .relics { display: grid; grid-template-columns: repeat(auto-fill, minmax(200px, 1fr)); gap: var(--s3); }
  .relic { display: flex; flex-direction: column; gap: var(--s2); }
  .main { border-bottom: 1px solid var(--line); padding-bottom: var(--s1); color: var(--accent); flex-wrap: nowrap; }
  .subs { list-style: none; margin: 0; padding: 0; display: flex; flex-direction: column; gap: 2px; font-size: 0.9rem; }
  .subs li { flex-wrap: nowrap; gap: var(--s2); }
  .note { font-family: var(--font-figures); font-size: 1.45rem; font-weight: 600; }
  .link { min-height: 0; padding: 0 var(--s1); font-size: inherit; color: var(--accent); }
  .rolls { width: 3.2em; text-align: right; letter-spacing: -1px; color: var(--accent); }
  @media (max-width: 700px) { .link { min-height: 2.2rem; } }
</style>
