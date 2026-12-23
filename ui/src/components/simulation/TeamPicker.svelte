<script lang="ts">
  // Composition d'une équipe : quatre places, les personnages du compte d'abord.
  import type { OwnedCharacter } from "../../lib/api";
  import { app, catalogue } from "../../lib/store.svelte";
  import { characterName } from "../../lib/format";
  import GameImage from "../GameImage.svelte";
  import Icon from "../Icon.svelte";
  import Modal from "../Modal.svelte";

  let { team, owned, covered, onpick, onclose }: {
    team: number[];
    owned: OwnedCharacter[];
    covered: Set<number>;
    onpick: (team: number[]) => void;
    onclose: () => void;
  } = $props();

  // svelte-ignore state_referenced_locally (l'équipe de départ, modifiée ensuite ici)
  let picked = $state([...team]);
  let search = $state("");

  const levels = $derived(new Map(owned.map((o) => [o.character_id, o.level])));
  // Les Pionniers et Mars doubles ne vont pas dans la même équipe.
  const person = (id: number) => (id >= 8000 ? 8000 : id === 1224 ? 1001 : id === 1414 || id === 1213 ? 1213 : id);
  const flat = (s: string) => s.normalize("NFD").replace(/\p{M}/gu, "").toLowerCase();

  const list = $derived(
    [...catalogue.characters.values()]
      .filter((c) => covered.has(c.id) && flat(characterName(c)).includes(flat(search.trim())))
      // Le Pionnier existe en deux versions identiques : on garde celle choisie dans les réglages.
      .filter((c) => c.id < 8000 || levels.has(c.id) || (c.id % 2 === 1) === (app.prefs.trailblazer === "M"))
      .sort((a, b) => (levels.get(b.id) ?? 0) - (levels.get(a.id) ?? 0) || b.rarity - a.rarity || characterName(a).localeCompare(characterName(b))),
  );

  function toggle(id: number) {
    if (picked.includes(id)) picked = picked.filter((x) => x !== id);
    else if (picked.length < 4) picked = [...picked.filter((x) => person(x) !== person(id)), id];
  }
</script>

<Modal title="Composer une équipe" wide {onclose}>
  <div class="row">
    <div class="slots">
      {#each [0, 1, 2, 3] as i (i)}
        {@const c = catalogue.characters.get(picked[i])}
        {#if c}
          <button class="slot" title="Retirer {characterName(c)}" aria-label="Retirer {characterName(c)}" onclick={() => toggle(c.id)}><GameImage path={c.icon} alt="" size={56} round bare /></button>
        {:else}<span class="slot empty"></span>{/if}
      {/each}
    </div>
    <span class="grow"></span>
    <button class="primary" disabled={picked.length === 0} onclick={() => onpick(picked)}><Icon name="play" size={16} />Simuler</button>
  </div>
  <label class="search"><Icon name="search" size={17} /><input type="search" placeholder="Chercher un personnage" aria-label="Chercher un personnage" bind:value={search} /></label>
  <div class="grid">
    {#each list as c (c.id)}
      <button class="one" aria-pressed={picked.includes(c.id)} disabled={picked.length === 4 && !picked.includes(c.id)} onclick={() => toggle(c.id)}>
        <GameImage path={c.icon} alt="" size={48} round bare />
        <span class="who"><span class="n">{characterName(c)}</span><span class="small dim num">{levels.has(c.id) ? `Niv. ${levels.get(c.id)}` : "Pas dans l'app"}</span></span>
      </button>
    {/each}
  </div>
  <p class="small dim">Un personnage absent de ton compte dans l'app est simulé avec le build recommandé.</p>
</Modal>

<style>
  .slots { display: flex; gap: var(--s2); }
  .slot { width: 60px; height: 60px; padding: 2px; border-radius: 50%; background: var(--fill); display: grid; place-items: center; }
  .empty { border: 1px dashed var(--line); background: none; }
  .search { max-width: none; flex: none; display: flex; align-items: center; }
  .grid { display: grid; grid-template-columns: repeat(auto-fill, minmax(200px, 1fr)); gap: var(--s2); max-height: 46vh; overflow-y: auto; align-content: start; }
  .one { justify-content: flex-start; text-align: left; gap: var(--s3); padding: var(--s2); border-radius: var(--radius-s); font-weight: 400; }
  .one[aria-pressed="true"] { box-shadow: inset 0 0 0 2px var(--accent); }
  .who { display: flex; flex-direction: column; min-width: 0; }
  .n { font-weight: 600; overflow: hidden; text-overflow: ellipsis; }
</style>
