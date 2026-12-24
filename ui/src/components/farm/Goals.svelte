<script lang="ts">
  // Personnages à monter, par ordre de priorité, avec leur date estimée.
  import { app, catalogue } from "../../lib/store.svelte";
  import { characterName, int } from "../../lib/format";
  import { farm, inDays, type FarmGoal, type GoalView } from "../../lib/farm.svelte";
  import { tierName } from "../../lib/kits";
  import { HORIZON } from "../../lib/farm-plan";
  import GameImage from "../GameImage.svelte";
  import Icon from "../Icon.svelte";
  import Meter from "../Meter.svelte";

  let { onedit }: { onedit: (g: FarmGoal) => void } = $props();
  const dayName = new Intl.DateTimeFormat("fr-FR", { weekday: "short", day: "numeric", month: "short" });

  function target(v: GoalView): string {
    const g = v.goal;
    const cone = g.cone ? `, cône ${v.to.cone?.level}` : "";
    return `${g.tier === "custom" ? "Sur mesure" : `Kit ${tierName(g.tier)}`} : niveau ${v.to.level}, traces ${g.basic}/${g.skills}${cone}`;
  }
</script>

<ol>
  {#each farm.views as v, i (v.goal.id)}
    {@const c = catalogue.characters.get(v.goal.id)}
    {@const name = characterName(c)}
    {@const ready = farm.plan.ready.get(v.goal.id)}
    {@const left = farm.plan.energy.get(v.goal.id) ?? 0}
    {@const over = !Object.keys(v.need).length}
    <li class="panel goal">
      <div class="moves">
        <button class="ghost icon-only" disabled={i === 0} aria-label="{name} plus tôt" title="Plus tôt" onclick={() => farm.move(i, -1)}><Icon name="up" size={16} /></button>
        <b class="num dim">{i + 1}</b>
        <button class="ghost icon-only" disabled={i === farm.views.length - 1} aria-label="{name} plus tard" title="Plus tard" onclick={() => farm.move(i, 1)}><Icon name="down" size={16} /></button>
      </div>
      <button class="ghost who" onclick={() => app.go("character", { id: String(v.goal.id), tab: "materiaux" })} aria-label="Ouvrir la fiche de {name}"><GameImage path={c?.icon ?? ""} alt="" size={56} round mark={name} /></button>
      <div class="what">
        <h3>{name}</h3>
        <span class="small dim">{target(v)}</span>
        {#if v.unknown}<span class="small dim">{v.unknown === "traces" ? "Traces jamais lues : comptées depuis le niveau 1." : "Bonus de traces jamais lus : comptés comme restants."}</span>
        {:else if !v.owned}<span class="small dim">Pas encore obtenu : compté depuis le niveau 1.</span>{/if}
      </div>
      <div class="when">
        {#if over}<strong class="ok">Objectif atteint</strong><span class="small dim">Tu peux le retirer du planning.</span>
        {:else if ready === undefined}
          <strong>{farm.plan.locked.length ? "Date inconnue" : `Plus de ${HORIZON} jours`}</strong>
          <span class="small dim">{farm.plan.locked.length ? "Un lieu demande un niveau d'Équilibre plus haut." : "Augmente l'énergie par jour ou réduis l'objectif."}</span>
        {:else if ready === 0 && !left}<strong class="ok">Matériaux réunis</strong><span class="small dim">Il reste à le monter en jeu.</span>
        {:else}<strong>{ready > 1 ? `Vers le ${dayName.format(farm.dateOf(ready))}` : `Prêt ${inDays(ready)}`}</strong><span class="small dim num">encore {int(left)} d'énergie{ready > 1 ? `, ${inDays(ready)}` : ""}</span>{/if}
        <Meter value={farm.gathered.get(v.goal.id) ?? 0} label="Part déjà réunie pour {name}" thin />
      </div>
      <div class="tools">
        <button class="ghost icon-only" aria-label="Régler l'objectif de {name}" title="Régler" onclick={() => onedit(v.goal)}><Icon name="edit" size={16} /></button>
        <button class="ghost icon-only" aria-label="Retirer {name}" title="Retirer" onclick={() => farm.remove(v.goal.id)}><Icon name="close" size={16} /></button>
      </div>
    </li>
  {/each}
</ol>
{#if farm.saved.goals.length > farm.views.length}<p class="small dim">Un personnage n'a pas encore de fiche dans les données : il reviendra dans le planning dès qu'elle arrive.</p>{/if}
{#if farm.plan.locked.length}<p class="notice">Ton niveau d'Équilibre ({farm.balance}) ne donne pas encore tous les matériaux demandés.</p>{/if}

<style>
  ol { list-style: none; margin: 0; padding: 0; display: flex; flex-direction: column; gap: var(--s3); }
  .goal { display: grid; grid-template-columns: auto auto minmax(0, 1.2fr) minmax(170px, 1fr) auto; gap: var(--s3); align-items: center; padding: var(--s3); }
  .moves { display: flex; flex-direction: column; align-items: center; }
  .moves button { min-height: 1.6rem; width: 1.9rem; }
  .who { padding: 0; border-radius: 50%; }
  .what, .when { display: flex; flex-direction: column; gap: 2px; min-width: 0; line-height: 1.35; }
  .when strong { font-weight: 600; }
  .when :global(.bar) { margin-top: var(--s1); }
  .ok { color: var(--ok); }
  .tools { display: flex; flex-direction: column; }
</style>
