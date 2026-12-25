<script lang="ts">
  // Créer ou modifier une équipe. Les membres d'une équipe du jeu ne changent
  // que dans le jeu : ici, seuls son nom et sa note se modifient.
  import type { OwnedCharacter, SavedTeam } from "../../lib/api";
  import { teamName } from "../../lib/my-teams";
  import Modal from "../Modal.svelte";
  import TeamPicker from "../simulation/TeamPicker.svelte";
  import Team from "../Team.svelte";

  let { team, owned, onsave, onclose }: {
    team: SavedTeam;
    owned: OwnedCharacter[];
    onsave: (team: SavedTeam) => void;
    onclose: () => void;
  } = $props();
  // svelte-ignore state_referenced_locally (valeurs de départ, modifiées ensuite ici)
  let name = $state(team.name);
  // svelte-ignore state_referenced_locally
  let note = $state(team.note);
  const save = (characters: number[]) => onsave({ ...team, name: name.trim(), note: note.trim(), characters });
</script>

{#snippet fields()}
  <div class="fields">
    <label class="field"><span>Nom</span><input maxlength="40" placeholder={team.game_slot ? teamName({ ...team, name: "" }) : "Par exemple : Rupture"} bind:value={name} /></label>
    <label class="field"><span>Note</span><input maxlength="500" placeholder="Ordre des ultimes, réglages de vitesse…" bind:value={note} /></label>
  </div>
{/snippet}

{#if team.game_slot}
  <Modal title="Modifier l'équipe" {onclose}>
    <form class="stack" onsubmit={(e) => { e.preventDefault(); save(team.characters); }}>
      <Team ids={team.characters} size={48} names />
      {@render fields()}
      <p class="small dim">Les membres suivent l'emplacement {team.game_slot} du jeu. Pour en essayer d'autres ici, duplique l'équipe.</p>
      <div class="row"><span class="grow"></span><button type="button" onclick={onclose}>Annuler</button><button type="submit" class="primary">Enregistrer</button></div>
    </form>
  </Modal>
{:else}
  <TeamPicker team={team.characters} {owned} title={team.id ? "Modifier l'équipe" : "Nouvelle équipe"} action={{ label: "Enregistrer", icon: "save" }} onpick={save} {onclose}>
    {@render fields()}
  </TeamPicker>
{/if}

<style>
  .fields { display: grid; grid-template-columns: minmax(0, 1fr) minmax(0, 2fr); gap: var(--s3); }
  @media (max-width: 700px) { .fields { grid-template-columns: 1fr; } }
</style>
