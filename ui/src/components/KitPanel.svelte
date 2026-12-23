<script lang="ts">
  // Kits d'un personnage : progression du build du joueur, puis contenu du kit.
  import { api } from "../lib/api";
  import { app, catalogue } from "../lib/store.svelte";
  import { finalStatKey, statName, statValue } from "../lib/format";
  import { effortNames, either, improvementText, isAccessible, nameOf, setChoices, setName, sourceNames, subPriority, targetText, tiers, traceGroup } from "../lib/kits";
  import type { Comparison, Tier } from "../lib/types";
  import GameImage from "./GameImage.svelte";
  import Stars from "./Stars.svelte";
  import Term from "./Term.svelte";

  let { characterId, tier = "recommended", collapsed = false }: { characterId: number; tier?: Tier; collapsed?: boolean } = $props();
  // svelte-ignore state_referenced_locally (valeurs de départ, ensuite réglées par l'utilisateur)
  let current = $state<Tier>(tier);
  // svelte-ignore state_referenced_locally
  let open = $state(!collapsed);
  let showAll = $state(false);
  let comparisons = $state.raw<Comparison[]>([]);
  /** Stats finales du joueur, connues par la lecture à l'écran. */
  let stats = $state.raw<Record<string, number>>({});
  let ownedIds = $state.raw(new Set<number>());

  $effect(() => {
    void app.revision;
    const acc = app.account;
    const id = characterId;
    let stale = false;
    if (acc) {
      void app.run(() => api.kitsCompare(acc.id)).then((r) => {
        if (stale || !r) return;
        comparisons = r.find(([c]) => c === id)?.[1] ?? [];
        ownedIds = new Set(r.map(([c]) => c));
      });
    }
    if (acc) {
      void app.run(() => api.characters(acc.id)).then((r) => {
        if (!stale) stats = r?.find((c) => c.character_id === id)?.stats ?? {};
      });
    }
    return () => (stale = true);
  });

  const data = $derived(catalogue.kits.get(characterId));
  const kit = $derived(data?.kits.find((k) => k.tier === current) ?? data?.kits[0]);
  const cmp = $derived(comparisons.find((c) => c.tier === kit?.tier));
  const shown = $derived(showAll ? (cmp?.improvements ?? []) : (cmp?.improvements ?? []).slice(0, 5));
  function openGuide(e: MouseEvent) {
    e.preventDefault();
    if (kit?.guide) void app.run(() => api.openLink(kit.guide!.url));
  }
  const slots = [
    ["body", "Torse"],
    ["feet", "Pieds"],
    ["sphere", "Sphère"],
    ["rope", "Corde"],
  ] as const;
</script>

{#if data && kit}
  <div class="tabs" role="group" aria-label="Niveau d'investissement">
    {#each tiers.filter((t) => data.kits.some((k) => k.tier === t.id)) as t (t.id)}
      {@const c = comparisons.find((x) => x.tier === t.id)}
      <button aria-pressed={kit.tier === t.id} class:selected={kit.tier === t.id} onclick={() => (current = t.id)}>
        <span class="tname">{t.name}{#if c}{" · "}<span class="num">{Math.floor(c.progress)} %</span>{/if}</span>
        <span class="thint">{t.hint}</span>
      </button>
    {/each}
  </div>

  {#if cmp}
    <div class="stack compare">
      <div class="bar" role="progressbar" aria-label="Progression vers le kit" aria-valuemin="0" aria-valuemax="100" aria-valuenow={Math.floor(cmp.progress)}>
        <i style:width="{cmp.progress}%"></i>
      </div>
      {#if cmp.improvements.length === 0}
        <p>{cmp.relics_known ? "Ton build atteint tous les objectifs de ce kit." : "Rien à améliorer dans ce qui est connu de ce build."}</p>
      {:else}
        <ol class="steps">
          {#each shown as i}
            <li>
              <div class="step">
                <span class="grow">{improvementText(i)}</span>
                <span class="tag">{effortNames[i.effort]}</span>
                <span class="num gain">{i.points < 1 ? "moins de 1" : `+${Math.round(i.points)}`} %</span>
              </div>
            </li>
          {/each}
        </ol>
        {#if cmp.improvements.length > 5}
          <div><button onclick={() => (showAll = !showAll)}>{showAll ? "Réduire la liste" : `Voir les ${cmp.improvements.length} améliorations`}</button></div>
        {/if}
      {/if}
      {#if !cmp.relics_known || !cmp.traces_known}
        <p class="small dim">
          Non comptés, car inconnus : {[!cmp.relics_known && "reliques", !cmp.traces_known && "traces"].filter(Boolean).join(" et ")}.
          Ils sont lus depuis ta vitrine ou à l'écran.
        </p>
      {/if}
      <p class="small dim">
        Les gains sont des points de progression vers le kit, pas une hausse de dégâts. L'ordre favorise ce qui rapporte le plus pour le moins d'effort.
      </p>
    </div>
  {/if}

  {#if collapsed}
    <div><button aria-expanded={open} onclick={() => (open = !open)}>{open ? "Masquer le kit" : "Voir le kit complet"}</button></div>
  {/if}

  {#if open}
    <div class="sheet">
      <section class="stack">
        <h4>Cônes de lumière</h4>
        <ul class="plain">
          {#each kit.cones as id, i (id)}
            {@const lc = catalogue.lightCones.get(id)}
            {@const fx = catalogue.coneEffects.get(id)}
            {#if lc}
              <li class="item">
                <GameImage path={lc.icon} alt="" size={44} />
                <div class="grow">
                  <div class="row tight">
                    <strong>{lc.name}</strong><Stars n={lc.rarity} />
                    {#if i === 0}<span class="tag accent">1er choix</span>{/if}
                    {#if isAccessible(lc)}<span class="tag ok">Sans vœux limités</span>{/if}
                  </div>
                  {#if fx?.desc}<details class="small"><summary>Effet (S1 à S5)</summary><p class="dim">{fx.desc}</p></details>{/if}
                </div>
              </li>
            {/if}
          {/each}
        </ul>
        <h4>Objectifs</h4>
        <dl>
          <dt>Personnage</dt><dd>niveau {kit.goals.level}</dd>
          <dt>Cône</dt><dd>niveau {kit.goals.cone_level}</dd>
          <dt>Traces</dt><dd>attaque normale {kit.goals.basic}, autres {kit.goals.skills}</dd>
          <dt>Reliques</dt><dd>{kit.goals.relic_rarity}★{kit.goals.relic_rarity < 5 ? " ou mieux" : ""}, +{kit.goals.relic_level}</dd>
          <dt><Term word="Jet utile">Jets utiles</Term></dt><dd>{String(kit.goals.rolls).replace(".", ",")} par relique</dd>
        </dl>
      </section>

      <section class="stack">
        <h4>Reliques</h4>
        <ul class="plain">
          {#each setChoices(kit.sets) as s, i}
            <li class="item">
              {#if !s.free}
                <GameImage path={catalogue.relicSets.get(s.base)?.icon ?? ""} alt="" size={36} />
              {/if}
              <div class="grow">
                <div class="row tight">
                  <Term word={s.with.length ? "2 + 2 pièces" : "4 pièces"} />
                  <strong>{!s.with.length
                    ? setName(s.base)
                    : s.free
                      ? `au choix parmi ${[s.base, ...s.with].map(setName).join(", ")}`
                      : `${setName(s.base)}, avec ${either(s.with.map(setName))}`}</strong>
                  {#if i === 0}<span class="tag accent">1er choix</span>{/if}
                </div>
                {#if !s.with.length}
                  <details class="small"><summary>Effets</summary>{#each catalogue.relicSets.get(s.base)?.desc ?? [] as d, n}<p class="dim">{n === 0 ? "2 pièces" : "4 pièces"} : {d}</p>{/each}</details>
                {/if}
              </div>
            </li>
          {/each}
        </ul>
        <h4>Ornements</h4>
        <ul class="plain">
          {#each kit.ornaments as id, i (id)}
            <li class="item">
              <GameImage path={catalogue.relicSets.get(id)?.icon ?? ""} alt="" size={36} />
              <div class="grow">
                <div class="row tight"><strong>{setName(id)}</strong>{#if i === 0}<span class="tag accent">1er choix</span>{/if}</div>
                <details class="small"><summary>Effet</summary>{#each catalogue.relicSets.get(id)?.desc ?? [] as d}<p class="dim">{d}</p>{/each}</details>
              </div>
            </li>
          {/each}
        </ul>
      </section>

      <section class="stack">
        {#if kit.targets?.length}
          <h4>Stats visées en fin de jeu</h4>
          <dl>
            {#each kit.targets as t}
              {@const mine = stats[finalStatKey(t.property)]}
              <dt>{statName(t.property)}</dt>
              <dd><strong class="num">{targetText(t)}</strong>{t.combat ? " en combat" : ""}{#if t.note}<span class="small dim">{" "}({t.note})</span>{/if}
                {#if !t.combat && mine !== undefined}<span class="small {mine >= (t.min ?? 0) - 1e-6 ? "have" : "dim"}">{" "}· toi : <span class="num">{statValue(t.property, mine)}</span></span>{/if}</dd>
            {/each}
          </dl>
        {/if}
        <h4>Stats principales</h4>
        <dl>
          {#each slots as [slot, label]}
            <dt>{label}</dt>
            <dd>{kit.mains[slot].map(statName).join(" ou ")}</dd>
          {/each}
        </dl>
        <h4>Sous-stats, de la plus utile à la moins utile</h4>
        <ul class="subs">
          {#each subPriority(kit) as s (s.property)}
            <li><span>{statName(s.property)}</span><span class="bar"><i style:width="{Math.min(1, s.weight) * 100}%"></i></span><span class="num small dim">{Math.round(s.weight * 100)} %</span></li>
          {/each}
        </ul>
        {#if kit.traces?.length}
          <h4>Traces à monter dans l'ordre</h4>
          <ol>{#each kit.traces as g}<li>{traceGroup(g)}</li>{/each}</ol>
        {/if}
        {#if kit.thresholds.length}
          <h4>Seuils de stats visés par Fribbels</h4>
          <ul>
            {#each kit.thresholds as t}
              <li>{statName(t.property)} : <strong class="num">{t.property === "SpeedDelta" ? t.value : statValue(t.property, t.value)}</strong> {t.hard ? "(indispensable)" : "(conseillé)"}</li>
            {/each}
          </ul>
        {/if}
      </section>
    </div>

    {#if data.teams.length}
      <section class="stack">
        <h4>Équipes de référence</h4>
        <div class="teams">
          {#each data.teams as team}
            <ul class="team">
              {#each team as m}
                {@const c = catalogue.characters.get(m.id)}
                {@const has = ownedIds.has(m.id)}
                <li>
                  <GameImage path={c?.icon ?? ""} alt="" size={48} />
                  <span class="small mname">{nameOf(m.id)}</span>
                  {#if ownedIds.size}<span class="small {has ? 'have' : 'dim'}">{has ? "✓ Sur ton compte" : "Pas enregistré"}</span>{/if}
                </li>
              {/each}
            </ul>
          {/each}
        </div>
        <p class="small dim">Équipes utilisées par Fribbels pour ses calculs : souvent très investies, à voir comme un idéal.</p>
      </section>
    {/if}

    <p class="small dim">
      Source : {sourceNames[kit.source]}.
      {#if kit.guide}<a href={kit.guide.url} onclick={openGuide}>Lire le guide sur Prydwen</a> (relevé le {new Date(kit.guide.checked).toLocaleDateString("fr-FR")}).{/if}
      Les objectifs de niveau et de jets sont des repères de The Station.
      {#if data.enhanced && kit.tier === "expert"}Ce kit vise la version renforcée du personnage.{/if}
    </p>
  {/if}
{:else}
  <p class="dim">Pas encore de kit pour ce personnage.</p>
{/if}

<style>
  .tabs { display: grid; grid-template-columns: repeat(auto-fit, minmax(150px, 1fr)); gap: var(--s2); }
  .tabs button { align-items: flex-start; justify-content: flex-start; border-radius: var(--radius-s); display: flex; flex-direction: column; gap: 2px; text-align: left; padding: var(--s2) var(--s3); }
  .tabs button.selected { box-shadow: inset 0 0 0 1.5px var(--accent); background: var(--fill-strong); }
  .tabs button.selected .tname { color: var(--accent); }
  .tname { font-size: 1.05rem; }
  .thint { font-family: var(--font-body); font-weight: 400; letter-spacing: 0; font-size: 0.8rem; color: var(--text-dim); line-height: 1.25; }
  .steps { margin: 0; padding-left: 1.6rem; display: flex; flex-direction: column; }
  .steps li { padding: var(--s2) 0; border-bottom: 1px solid var(--line); }
  .steps li::marker { font-family: var(--font-display); font-weight: 600; color: var(--accent); }
  .step { display: flex; gap: var(--s3); align-items: center; }
  .gain { min-width: 3.2em; text-align: right; color: var(--accent); font-weight: 600; white-space: nowrap; }
  .sheet { display: grid; grid-template-columns: repeat(auto-fit, minmax(300px, 1fr)); gap: var(--s5); }
  .sheet section { min-width: 0; }
  h4 { font-size: 1.02rem; }
  * + h4 { margin-top: var(--s3); }
  ul, .sheet ol { margin: 0; padding-left: 1.2rem; }
  .plain, .subs, .team { list-style: none; padding: 0; }
  .plain { display: flex; flex-direction: column; gap: var(--s3); }
  .item { display: flex; gap: var(--s3); align-items: flex-start; }
  .item > .grow { min-width: 0; }
  .tight { gap: 2px var(--s2); }
  summary { cursor: pointer; color: var(--text-dim); }
  dl { margin: 0; display: grid; grid-template-columns: auto 1fr; gap: var(--s1) var(--s4); }
  dt { color: var(--text-dim); }
  dd { margin: 0; }
  .subs { display: flex; flex-direction: column; gap: var(--s1); }
  .subs li { display: grid; grid-template-columns: 1fr 90px 3.2em; gap: var(--s3); align-items: center; }
  .subs .num { text-align: right; }
  .teams { display: grid; grid-template-columns: repeat(auto-fit, minmax(300px, 1fr)); gap: var(--s3); }
  .team { display: grid; grid-template-columns: repeat(4, 1fr); gap: var(--s2); background: var(--fill); border-radius: var(--radius-s); padding: var(--s3); }
  .team li { display: flex; flex-direction: column; align-items: center; text-align: center; gap: 2px; min-width: 0; }
  .mname { line-height: 1.2; overflow-wrap: anywhere; }
  .have { color: var(--ok); }
</style>
