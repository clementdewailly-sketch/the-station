<script module lang="ts">
  const view = $state({ search: "", rank: 0, path: 0, tag: "" });
</script>

<script lang="ts">
  // Équations : lesquelles viser, et combien de bénédictions de chaque Voie réunir.
  import { byproducts, lackingTotal, matches, requirements, teamTags, type Equation } from "../../lib/modes";
  import { modes, rankNames, shortPath, tagNames } from "../../lib/modes.svelte";
  import { app } from "../../lib/store.svelte";
  import { plural } from "../../lib/format";
  import Empty from "../Empty.svelte";
  import Icon from "../Icon.svelte";
  import Segmented from "../Segmented.svelte";
  import Term from "../Term.svelte";
  import Name from "./Name.svelte";
  import PathChip from "./PathChip.svelte";
  import PickTeam from "./PickTeam.svelte";
  import SearchBox from "./SearchBox.svelte";

  const pack = $derived(modes.pack!.universe);
  const plan = $derived(modes.plan);
  const targets = $derived(plan.targets.flatMap((id) => modes.equations.get(id) ?? []));
  const need = $derived(requirements(targets));
  const total = $derived(Object.values(plan.have).reduce((a, b) => a + b, 0));
  const missing = $derived([...need].reduce((n, [p, x]) => n + Math.max(0, x - (plan.have[p] ?? 0)), 0));
  const free = $derived(targets.length ? byproducts(pack.equations, targets, plan.have) : []);
  const team = $derived(teamTags(modes.pack!.currency, plan.team));
  const wanted = $derived(new Set(team.map((t) => t.tag)));
  const fit = (e: Equation) => e.tags.filter((t) => wanted.has(t));
  const weight = (e: Equation) => e.tags.reduce((n, t) => n + (team.find((x) => x.tag === t)?.count ?? 0), 0);

  const shown = $derived(
    pack.equations
      .filter((e) => (!view.rank || e.rank === view.rank) && (!view.path || e.needs.some(([p]) => p === view.path)) && (!view.tag || e.tags.includes(view.tag)))
      .filter((e) => matches(view.search, e.name, e.en, e.desc))
      .sort((a, b) => (total ? lackingTotal(a, plan.have) - lackingTotal(b, plan.have) : 0) || weight(b) - weight(a) || b.rank - a.rank),
  );
  const tags = $derived([...new Set(pack.equations.flatMap((e) => e.tags))].sort((a, b) => (tagNames[a] ?? a).localeCompare(tagNames[b] ?? b, "fr")));

  const toggle = (id: number) => (plan.targets = plan.targets.includes(id) ? plan.targets.filter((x) => x !== id) : [...plan.targets, id]);
  const step = (p: number, n: number) => (plan.have[p] = Math.max(0, Math.min(40, (plan.have[p] ?? 0) + n)));
</script>

<div class="layout">
  <aside class="stack">
    <section class="panel stack">
      <div class="row"><h2 class="grow">Mes bénédictions</h2>{#if total}<button class="ghost" onclick={() => (plan.have = {})}><Icon name="undo" size={16} />Zéro</button>{/if}</div>
      <p class="small dim">Pendant la partie, compte tes bénédictions par Voie : les <Term word="Équation">équations</Term> les plus proches passent en tête.</p>
      <ul>
        {#each pack.paths as p (p.id)}
          {@const n = need.get(p.id)}
          <li>
            <span class="grow"><PathChip path={p.id} name /></span>
            <button class="ghost icon-only" aria-label="Une bénédiction {shortPath(p.name)} de moins" disabled={!plan.have[p.id]} onclick={() => step(p.id, -1)}>−</button>
            <strong class="num" class:ok={n !== undefined && (plan.have[p.id] ?? 0) >= n}>{plan.have[p.id] ?? 0}{#if n}<span class="dim">/{n}</span>{/if}</strong>
            <button class="ghost icon-only" aria-label="Une bénédiction {shortPath(p.name)} de plus" onclick={() => step(p.id, 1)}>+</button>
          </li>
        {/each}
      </ul>
    </section>
    <section class="panel stack">
      <div class="row"><h2 class="grow">Équations visées</h2>{#if targets.length}<button class="ghost" onclick={() => (plan.targets = [])}><Icon name="undo" size={16} />Vider</button>{/if}</div>
      {#if targets.length}
        <p>{missing ? `Encore ${plural(missing, "bénédiction")} à réunir.` : "Tout est réuni."}</p>
        <ul>{#each targets as e (e.id)}<li><span class="grow"><strong>{e.name}</strong><span class="needs small">{#each e.needs as [p, n] (p)}<PathChip path={p} have={plan.have[p]} need={n} />{/each}</span></span><button class="ghost icon-only" aria-label="Ne plus viser {e.name}" onclick={() => toggle(e.id)}><Icon name="close" size={16} /></button></li>{/each}</ul>
        {#if free.length}
          <details open><summary>Résolues en chemin, ou à une bénédiction près ({free.length})</summary>
            <ul class="small free">{#each free.slice(0, 12) as f (f.equation.id)}<li><button class="ghost" onclick={() => toggle(f.equation.id)} title={f.equation.desc}>{f.equation.name}</button><span class="dim">{f.missing ? "il en manque 1" : rankNames[f.equation.rank]}</span></li>{/each}</ul>
          </details>
        {/if}
      {:else}<p class="dim small">Vise une ou plusieurs équations : l'app compte ce qu'il faut réunir, sans compter deux fois une bénédiction qui sert à plusieurs.</p>{/if}
    </section>
  </aside>

  <div class="stack main">
    <section class="panel stack">
      <h2>Ton équipe</h2>
      <PickTeam bind:ids={plan.team} />
      {#if plan.team.length}
        <p class="small dim">
          {#if team.length}Équations mises en avant : {team.map((t) => tagNames[t.tag]).join(", ")}. L'app se fie aux rôles que le jeu donne à tes personnages et aux mots du texte des équations.
          {:else}Le jeu ne donne pas de rôle à ces personnages dans les Guerres des monnaies : l'app ne peut pas trier les équations pour eux.{/if}
        </p>
      {/if}
    </section>
    <div class="row">
      <SearchBox bind:value={view.search} label="Nom ou effet, en français ou en anglais" />
      <Segmented label="Rang" bind:value={view.rank} options={[{ id: 0, label: "Toutes" }, ...[4, 3, 2, 1].map((n) => ({ id: n, label: rankNames[n] }))]} />
      <select aria-label="Voie" bind:value={view.path}><option value={0}>Toutes les Voies</option>{#each pack.paths as p (p.id)}<option value={p.id}>{shortPath(p.name)}</option>{/each}</select>
      <select aria-label="Thème" bind:value={view.tag}><option value="">Tous les thèmes</option>{#each tags as t (t)}<option value={t}>{tagNames[t] ?? t}</option>{/each}</select>
    </div>
    <div class="grid" style:--min="330px">
      {#each shown as e (e.id)}
        {@const lack = lackingTotal(e, plan.have)}
        {@const on = plan.targets.includes(e.id)}
        <article class="panel stack tight" class:accent-edge={on}>
          <div class="row top"><span class="grow"><Name name={e.name} en={e.en} /></span><span class="small rank{e.rank}">{e.rank === 4 ? "Critique" : "★".repeat(e.rank)}</span></div>
          <div class="needs">{#each e.needs as [p, n] (p)}<PathChip path={p} have={plan.have[p]} need={n} name />{/each}</div>
          <p class="small pre">{e.desc}</p>
          <div class="row foot">
            <span class="row chips grow">{#each e.tags as t (t)}<span class="tag" class:accent={fit(e).includes(t)}>{tagNames[t] ?? t}</span>{/each}</span>
            {#if total}<span class="small {lack ? 'dim' : 'okay'}">{lack ? `manque ${lack}` : "Résolue"}</span>{/if}
            <button aria-pressed={on} onclick={() => toggle(e.id)}><Icon name={on ? "check" : "target"} size={15} />{on ? "Visée" : "Viser"}</button>
          </div>
        </article>
      {/each}
    </div>
    {#if !shown.length}<Empty icon="search" title="Aucune équation" text="Change les filtres ou la recherche." />{/if}
    {#if view.rank === 4}<p class="small dim">Une <Term word="Équation critique">équation critique</Term> demande 16 bénédictions de sa Voie.</p>{/if}
  </div>
</div>

<style>
  .layout { display: grid; grid-template-columns: 320px minmax(0, 1fr); gap: var(--s4); align-items: start; }
  aside { gap: var(--s4); position: sticky; top: 0; }
  @media (max-width: 1000px) { .layout { grid-template-columns: minmax(0, 1fr); } aside { position: static; } }
  .main { gap: var(--s4); min-width: 0; }
  ul { list-style: none; margin: 0; padding: 0; display: flex; flex-direction: column; gap: var(--s1); }
  li { display: flex; align-items: center; gap: var(--s1); }
  li > strong { min-width: 2.6em; text-align: center; }
  li > .grow { display: flex; flex-direction: column; min-width: 0; }
  .ok, .okay { color: var(--ok); }
  .needs { display: flex; flex-wrap: wrap; gap: var(--s1) var(--s3); }
  .free { margin-top: var(--s2); }
  .free li { justify-content: space-between; }
  .free button { min-height: 0; padding: 2px 0; text-align: left; justify-content: flex-start; font-weight: 500; }
  .tight { gap: var(--s2); }
  .top { flex-wrap: nowrap; align-items: flex-start; }
  .rank4 { color: var(--accent); font-weight: 600; }
  .rank3 { color: var(--r5); }
  .rank2 { color: var(--r4); }
  .rank1 { color: var(--r3); }
  .pre { white-space: pre-line; }
  .chips { gap: var(--s1); }
  .foot { margin-top: auto; }
  .foot button { min-height: 1.9rem; padding: 2px var(--s3); }
</style>
