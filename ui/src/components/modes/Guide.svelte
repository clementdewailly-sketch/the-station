<script lang="ts">
  // Repères des Guerres des monnaies : économie et chances de la boutique.
  import { interest, oddsOfCost } from "../../lib/modes";
  import { modes } from "../../lib/modes.svelte";
  import { currencyTips } from "../../lib/modes-tips";
  import Tips from "./Tips.svelte";

  const levels = $derived(modes.pack!.currency.levels.slice(0, 10));
  let refreshes = $state(5);
  let gold = $state(50);
  const pct = (x: number) => (x > 0.995 ? "> 99 %" : x && x < 0.005 ? "< 1 %" : `${Math.round(x * 100)} %`);
</script>

<div class="stack all">
  <div class="grid" style:--min="380px">
    <section class="panel stack">
      <h2>Pièces d'or</h2>
      <ul>
        <li>1 pièce d'intérêt par tranche de 10 gardées, 5 au plus : inutile d'épargner au-delà de 50.</li>
        <li>Réinitialiser la boutique coûte 2 pièces et montre 5 cartes.</li>
        <li>4 points d'EXP coûtent 4 pièces.</li>
        <li>Trois exemplaires identiques donnent l'étoile suivante : 3 pour 2 étoiles, 9 pour 3 étoiles.</li>
        <li>En Jeu surcadencé, il n'y a pas d'intérêts.</li>
      </ul>
      <label class="calc">Avec <input type="number" min="0" max="200" bind:value={gold} aria-label="Pièces gardées" /> pièces gardées : <strong class="num">+{interest(gold || 0)}</strong> au prochain nœud</label>
    </section>
    <Tips tips={currencyTips} />
  </div>
  <section class="panel stack">
    <div class="row"><h2 class="grow">Que montre la boutique ?</h2><label>Réinitialisations : <strong class="num">{refreshes}</strong><input type="range" min="1" max="20" bind:value={refreshes} aria-label="Nombre de réinitialisations" /></label></div>
    <p class="dim">Chance qu'une carte ait ce coût, puis chance d'en voir au moins une en {refreshes} boutique{refreshes > 1 ? "s" : ""}.</p>
    <div class="scroll"><table>
      <thead><tr><th>Niveau</th><th>EXP pour le suivant</th>{#each [1, 2, 3, 4, 5] as c (c)}<th>Coût {c}</th>{/each}</tr></thead>
      <tbody>
        {#each levels as l (l.size)}
          <tr><td class="num"><strong>{l.size}</strong></td><td class="num dim">{l.exp || "–"}</td>
            {#each l.odds as o, i (i)}<td class="num" class:best={o === Math.max(...l.odds)}>{#if o}{o} % <span class="small dim">{pct(oddsOfCost(l, i + 1, refreshes))}</span>{:else}<span class="dim">–</span>{/if}</td>{/each}
          </tr>
        {/each}
      </tbody>
    </table></div>
    <p class="small dim">Pour un personnage précis, la chance est plus faible : elle dépend du nombre d'exemplaires encore dans la réserve, que les données ne donnent pas.</p>
  </section>
</div>

<style>
  .all { gap: var(--s4); }
  .grid { align-items: start; }
  ul { margin: 0; padding-left: 1.2em; display: flex; flex-direction: column; gap: var(--s2); }
  .calc { flex-wrap: wrap; }
  .calc input { width: 5.5em; }
  .scroll { overflow-x: auto; }
  .best { color: var(--accent); font-weight: 600; }
</style>
