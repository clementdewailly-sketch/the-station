<script lang="ts">
  // Avant l'import automatique : quoi lire, et le risque pour le compte.
  import type { TourChoice } from "../lib/api";
  import Modal from "./Modal.svelte";

  let { choice, accepted = false, onclose, onstart }: {
    choice: TourChoice;
    /** Le risque a déjà été accepté une fois. */
    accepted?: boolean;
    onclose: () => void;
    onstart: (choice: TourChoice) => void;
  } = $props();

  // svelte-ignore state_referenced_locally
  let c = $state({ ...choice });
  // svelte-ignore state_referenced_locally
  let agreed = $state(accepted);
  const nothing = $derived(!c.characters && !c.teams);
</script>

<Modal title="Lire dans le jeu" {onclose}>
  <fieldset class="what">
    <legend>Que veux-tu lire ?</legend>
    <label class:on={c.characters}>
      <input type="checkbox" bind:checked={c.characters} />
      <span><strong>Mes personnages</strong><span class="small dim">Niveau, cône, reliques, traces et eidolons</span></span>
    </label>
    <label class:on={c.teams}>
      <input type="checkbox" bind:checked={c.teams} />
      <span><strong>Mes équipes</strong><span class="small dim">Toutes celles enregistrées en jeu, avec leur nom</span></span>
    </label>
  </fieldset>

  {#if c.characters}
    <label class="field">
      <span>Lire l'équipement complet à partir du niveau</span>
      <select bind:value={c.minLevel}>
        {#each [1, 40, 60, 70, 80] as n}<option value={n}>{n === 1 ? "Tous les niveaux" : `Niveau ${n}`}</option>{/each}
      </select>
    </label>
    <label><input type="checkbox" bind:checked={c.resume} /> Passer les personnages déjà lus en entier depuis moins de 24 heures</label>
  {/if}

  <p>
    Lance la lecture, reviens dans le jeu, en exploration ou sur le téléphone, puis lâche la souris. L'app ouvre les pages elle-même.
    Pour l'arrêter à tout moment, bouge la souris ou quitte le jeu avec Alt+Tab.
  </p>
  <div class="notice">
    <strong>Risque pour ton compte</strong>
    <p>
      L'app déplace ta souris, clique et utilise les touches E et Échap. Elle ne vise jamais les boutons qui améliorent, changent ou retirent un objet, ni ceux qui activent une équipe.
      HoYoverse interdit les outils externes qui nuisent à l'équité du jeu et peut geler un compte. Cette lecture ne donne aucun avantage en jeu, mais elle reste un
      programme qui clique à ta place : le risque n'est pas nul, et personne ne peut garantir le contraire. Sans clics automatiques, tu peux ouvrir les pages toi-même et l'app lit tout pareil.
    </p>
  </div>
  <label><input type="checkbox" bind:checked={agreed} /> J'ai compris le risque et je veux que l'app clique à ma place</label>
  <div class="row">
    <span class="grow"></span>
    <button onclick={onclose}>Annuler</button>
    <button class="primary" disabled={!agreed || nothing} title={nothing ? "Choisis au moins une chose à lire" : undefined} onclick={() => onstart($state.snapshot(c))}>Lancer la lecture</button>
  </div>
</Modal>

<style>
  .what { border: 0; margin: 0; padding: 0; display: grid; grid-template-columns: repeat(auto-fit, minmax(14rem, 1fr)); gap: var(--s2); }
  .what legend { padding: 0; margin-bottom: var(--s2); }
  .what label { display: flex; gap: var(--s3); align-items: center; padding: var(--s3); border: 1px solid var(--line); border-radius: var(--radius-s); cursor: pointer; }
  .what label.on { border-color: var(--accent); }
  .what label > span { display: grid; gap: 2px; }
</style>
