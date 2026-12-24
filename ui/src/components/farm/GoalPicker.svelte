<script lang="ts">
  // Choix des personnages à monter : ceux du compte d'abord, puis tous les autres.
  import { app, catalogue } from "../../lib/store.svelte";
  import { characterName } from "../../lib/format";
  import { matches } from "../../lib/names";
  import { farm } from "../../lib/farm.svelte";
  import GameImage from "../GameImage.svelte";
  import Icon from "../Icon.svelte";
  import Modal from "../Modal.svelte";

  let { onclose }: { onclose: () => void } = $props();
  let search = $state("");
  const list = $derived(
    [...catalogue.characters.values()]
      .filter((c) => (c.id < 8000 || farm.owned(c.id) || (c.id % 2 === 1) === (app.prefs.trailblazer === "M")) && catalogue.sheets.has(c.id) && matches(search, c.id, characterName(c)))
      .map((c) => ({ c, name: characterName(c), level: farm.owned(c.id)?.level ?? 0 }))
      .sort((a, b) => Number(b.level > 0) - Number(a.level > 0) || b.c.rarity - a.c.rarity || a.name.localeCompare(b.name, "fr")),
  );
</script>

<Modal title="Personnages à monter" wide {onclose}>
  <label class="search"><Icon name="search" /><input type="search" placeholder="Nom français ou anglais" aria-label="Rechercher un personnage" bind:value={search} /></label>
  <div class="grid list" style="--min: 210px">
    {#each list as { c, name, level } (c.id)}
      {@const on = farm.has(c.id)}
      <button class="item" aria-pressed={on} onclick={() => (on ? farm.remove(c.id) : farm.add(c.id))}>
        <GameImage path={c.icon} alt="" size={44} round mark={name} />
        <span class="grow name"><strong>{name}</strong><span class="small dim">{level ? `Niveau ${level}` : "Pas encore obtenu"}</span></span>
        <Icon name={on ? "check" : "plus"} size={16} />
      </button>
    {:else}<p class="dim">Aucun résultat.</p>{/each}
  </div>
  <div class="row"><p class="small dim grow">L'objectif de départ est le kit recommandé. Tu pourras le changer ensuite.</p><button class="primary" onclick={onclose}>Terminé</button></div>
</Modal>

<style>
  .list { max-height: 55vh; overflow-y: auto; }
  .item { justify-content: flex-start; text-align: left; border-radius: var(--radius-s); padding: var(--s2) var(--s3); }
  .item[aria-pressed="true"] { border-color: var(--accent); background: color-mix(in srgb, var(--accent) 12%, transparent); }
  .name { display: flex; flex-direction: column; min-width: 0; }
  strong { font-weight: 600; }
</style>
