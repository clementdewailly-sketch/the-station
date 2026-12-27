<script lang="ts">
  // Aide en direct : l'ouvrir, et en suivre les conseils depuis l'app.
  import { live } from "../../lib/live.svelte";
  import { app } from "../../lib/store.svelte";
  import LiveAdvice from "./LiveAdvice.svelte";

  $effect(() => void live.follow());
</script>

<div class="grid" style:--min="360px">
  <section class="panel stack">
    <h2>Aide en direct</h2>
    <p>
      Pendant la phase de préparation, une petite fenêtre au-dessus du jeu te dit quelles cartes prendre, quand monter de niveau, actualiser ou garder ton or, et quelle synergie viser.
    </p>
    <div class="row">
      {#if live.state.open}<button onclick={() => live.close()}>Fermer l'aide</button>
      {:else}<button class="primary" onclick={() => live.open()}>Ouvrir l'aide</button>{/if}
      {#if !live.state.open && app.screen?.phase === "off"}<span class="small dim grow">La lecture à l'écran s'activera aussi.</span>{/if}
    </div>
    <ul class="small">
      <li>Déplace la fenêtre par son titre, et agrandis-la par ses bords : elle s'en souvient.</li>
      <li>Elle n'apparaît pas dans tes captures ni dans tes vidéos : c'est ce qui permet de lire le jeu à travers elle.</li>
      <li>L'app regarde seulement l'écran et ne clique jamais ici. Les conseils viennent des règles du mode, pas d'un classement des meilleures équipes.</li>
      <li>Les emblèmes, l'équipement et les effets de tes stratégies ne sont pas encore lus.</li>
    </ul>
    <p class="notice small">HoYoverse interdit les outils qui nuisent à l'équilibre du jeu. Celui-ci ne fait que lire l'écran : le risque est faible, mais pas nul.</p>
  </section>
  {#if live.state.open}<section class="panel"><LiveAdvice /></section>{/if}
</div>

<style>
  .grid { align-items: start; }
  ul { margin: 0; padding-left: 1.2em; display: flex; flex-direction: column; gap: var(--s2); color: var(--text-dim); }
</style>
