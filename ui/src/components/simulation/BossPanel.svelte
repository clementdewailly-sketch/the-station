<script lang="ts">
  // Les ennemis d'un combat, vague par vague, et les effets du moment.
  import type { CombatNode } from "../../lib/api";
  import { app, catalogue } from "../../lib/store.svelte";
  import { gendered } from "../../lib/format";
  import { big, elementIds, percent } from "../../lib/simulation.svelte";
  import GameText from "../character/GameText.svelte";
  import GameImage from "../GameImage.svelte";
  import Icon from "../Icon.svelte";
  import FoeArt from "./FoeArt.svelte";

  let { node, chosen = null }: { node: CombatNode; /** Effet au choix retenu par la simulation. */ chosen?: number | null } = $props();
  const element = (i: number) => catalogue.elements.get(elementIds[i]);
  const ranks = ["", "Élite", "Boss"];
</script>

<div class="stack">
  {#each node.waves as wave, i}
    <div class="wave">
      {#if node.waves.length > 1}<h3 class="caps">Vague {i + 1}</h3>{/if}
      <ul>
        {#each wave as foe}
          <li class="fill" class:boss={foe.rank === 2}>
            <div class="row name">
              <FoeArt icon={foe.icon} size={foe.rank === 2 ? 56 : 44} />
              <strong class="grow">{gendered(foe.name)}</strong>
              {#if ranks[foe.rank]}<span class="tag" class:accent={foe.rank === 2}>{ranks[foe.rank]}</span>{/if}
            </div>
            <div class="row weak">
              {#if foe.weak.length}
                <span class="small dim">Faible à</span>
                {#each foe.weak as e (e)}<GameImage path={element(e)?.icon ?? ""} alt={element(e)?.name ?? ""} size={24} bare />{/each}
              {:else}
                <span class="small dim">Aucune faiblesse de départ</span>
              {/if}
            </div>
            <dl class="small num">
              <div><dt>PV</dt><dd>{big(foe.life)}{#if foe.phases > 1}<span class="dim"> en {foe.phases} barres</span>{/if}</dd></div>
              <div><dt>VIT</dt><dd>{Math.round(foe.speed)}</dd></div>
              <div><dt>Robustesse</dt><dd>{foe.toughness > 0 ? Math.round(foe.toughness) : "spéciale"}</dd></div>
            </dl>
            {#if foe.abilities.length}
              <details>
                <summary class="small">Ce qu'il fait</summary>
                {#each foe.abilities as a}<p class="small"><strong>{gendered(a.name)}.</strong> <span class="dim">{gendered(a.desc)}</span></p>{/each}
              </details>
            {/if}
            <button class="ghost small sheet" onclick={() => app.go("enemies", { icon: foe.icon, foe: String(foe.id) })}>Voir sa fiche</button>
            <p class="small dim known">
              {#if foe.gaps === 0}<Icon name="check" size={14} />Comportement repris du jeu en entier
              {:else if foe.gaps === null}Comportement inconnu : l'ennemi frappe comme un ennemi ordinaire
              {:else}Comportement repris du jeu, sauf {foe.gaps} {foe.gaps > 1 ? "détails" : "détail"}{/if}
            </p>
          </li>
        {/each}
      </ul>
    </div>
  {/each}

  {#if node.effects.length || node.choices.length}
    <div class="wave">
      <h3 class="caps">Effets du moment</h3>
      <div class="effects">
        {#each [...node.effects.map((e) => ({ e, choice: false })), ...node.choices.map((e) => ({ e, choice: true }))] as { e, choice } (e.id)}
          <div class="fill" class:chosen={e.id === chosen}>
            <div class="row name">
              <strong class="grow">{gendered(e.name)}</strong>
              {#if e.id === chosen}<span class="tag accent"><Icon name="check" size={13} />Le meilleur pour cette équipe</span>
              {:else if choice}<span class="tag">Au choix</span>{/if}
            </div>
            <div class="small"><GameText desc={e.desc} rows={[e.params]} /></div>
            {#if !e.simulated}<p class="small dim">Pas encore compté dans la simulation.</p>
            {:else if e.note}<p class="small dim">{e.note}</p>{/if}
          </div>
        {/each}
      </div>
    </div>
  {/if}

  <p class="small dim">Niveau {node.level}, {big(node.hp)} de PV au total. Résistance de {percent(0.2)} environ contre les éléments qui ne sont pas des faiblesses.</p>
</div>

<style>
  .wave { display: flex; flex-direction: column; gap: var(--s2); }
  ul { list-style: none; margin: 0; padding: 0; }
  ul, .effects { display: grid; grid-template-columns: repeat(auto-fit, minmax(min(100%, 250px), 1fr)); gap: var(--s3); }
  li, .effects > div { display: flex; flex-direction: column; gap: var(--s2); }
  .name { gap: var(--s2); align-items: center; flex-wrap: nowrap; }
  .sheet { align-self: flex-start; padding-inline: 0; min-height: 0; color: var(--accent); }
  .known { display: flex; align-items: center; gap: 5px; margin-top: auto; }
  .known :global(svg) { color: var(--ok); flex: none; }
  strong { font-weight: 600; }
  .boss strong { font-size: 1.08rem; }
  .weak { gap: var(--s1); min-height: 24px; }
  .weak .small { margin-right: var(--s1); }
  dl { display: flex; flex-wrap: wrap; gap: var(--s1) var(--s4); margin: 0; }
  dl div { display: flex; gap: 6px; }
  dt { color: var(--text-dim); }
  dd { margin: 0; }
  summary { cursor: pointer; color: var(--accent); }
  details p { margin-top: var(--s2); }
  .chosen { box-shadow: inset 0 0 0 1px color-mix(in srgb, var(--accent) 55%, transparent); }
  .tag { white-space: nowrap; }
</style>
