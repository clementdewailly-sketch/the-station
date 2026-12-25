<script lang="ts">
  import { untrack } from "svelte";
  import { api, type OwnedCharacter } from "../lib/api";
  import { app, catalogue } from "../lib/store.svelte";
  import { characterName } from "../lib/format";
  import { matches } from "../lib/names";
  import { ask } from "../lib/dialogs";
  import Modal from "./Modal.svelte";
  import GameImage from "./GameImage.svelte";
  import Term from "./Term.svelte";

  let { owned, existing, onclose, onsaved }: { owned: OwnedCharacter | null; existing: OwnedCharacter[]; onclose: () => void; onsaved: () => void } = $props();

  // Valeurs initiales reprises du personnage modifié (copie volontaire, pas de lien).
  const init = untrack(() => $state.snapshot(owned));
  let characterId = $state(init?.character_id ?? 0);
  let level = $state(init?.level ?? 80);
  let eidolon = $state(init?.eidolon ?? 0);
  // « ? » : pas connu, on ne l'invente pas.
  type Known = "?" | "oui" | "non";
  const known = (v?: boolean): Known => (v === undefined ? "?" : v ? "oui" : "non");
  const told = (v: Known) => (v === "?" ? undefined : v === "oui");
  let ex = $state(known(init?.ex_eidolon));
  let nova = $state(known(init?.novaflare));
  let lcId = $state(init?.light_cone?.id ?? 0);
  let lcLevel = $state(init?.light_cone?.level ?? 80);
  let lcSup = $state(init?.light_cone?.superimposition ?? 1);
  let filter = $state("");
  let saving = $state(false);

  const character = $derived(catalogue.characters.get(characterId));
  const sheet = $derived(catalogue.sheetPack ? catalogue.sheets.get(characterId) : undefined);
  $effect(() => {
    catalogue.needSheets().catch(() => {}); // Sans les fiches, ces deux choix restent cachés.
  });
  const ownedIds = $derived(new Set(existing.map((e) => e.character_id)));
  const choices = $derived.by(() => {
    return (catalogue.pack?.characters ?? [])
      .filter((c) => (owned ? c.id === owned.character_id : !ownedIds.has(c.id)))
      .filter((c) => matches(filter, c.id, characterName(c)))
      .sort((a, b) => characterName(a).localeCompare(characterName(b), "fr"));
  });
  // Cônes de la même voie d'abord : ce sont les seuls dont l'effet s'applique.
  const cones = $derived.by(() => {
    const list = [...(catalogue.pack?.light_cones ?? [])];
    const p = character?.path;
    return list.sort((a, b) => Number(b.path === p) - Number(a.path === p) || b.rarity - a.rarity || a.name.localeCompare(b.name, "fr"));
  });

  async function save(e: Event) {
    e.preventDefault();
    const acc = app.account;
    if (!acc || !characterId) return;
    saving = true;
    const ok = await app.run(
      () =>
        api.characterSave(acc.id, {
          character_id: characterId,
          level,
          eidolon,
          ex_eidolon: sheet?.ex ? told(ex) : undefined,
          novaflare: sheet?.enhanced ? told(nova) : undefined,
          light_cone: lcId ? { id: lcId, level: lcLevel, promotion: 0, superimposition: lcSup } : null,
        }),
      "Personnage enregistré.",
    );
    saving = false;
    if (ok !== undefined) onsaved();
  }

  async function remove() {
    const acc = app.account;
    if (!acc || !owned) return;
    if (!(await ask(`Retirer ${characterName(character)} de ce compte ? Ses reliques connues seront aussi retirées.`))) return;
    await app.run(() => api.characterDelete(acc.id, owned!.character_id), "Personnage retiré.");
    onsaved();
  }
</script>

<Modal title={owned ? `Modifier ${characterName(character)}` : "Ajouter un personnage"} {onclose}>
  <form class="stack" onsubmit={save}>
    {#if !owned}
      <label class="field">
        <span>Personnage</span>
        <input type="search" placeholder="Rechercher par nom" bind:value={filter} aria-label="Rechercher un personnage" />
      </label>
      <div class="picker" role="listbox" aria-label="Choisir un personnage">
        {#each choices as c (c.id)}
          <button type="button" role="option" aria-selected={characterId === c.id} class:selected={characterId === c.id} onclick={() => (characterId = c.id)} title={characterName(c)}>
            <GameImage path={c.icon} alt={characterName(c)} size={48} />
            <span class="small">{characterName(c)}</span>
          </button>
        {/each}
        {#if choices.length === 0}<p class="dim">Aucun personnage disponible.</p>{/if}
      </div>
    {/if}

    {#if character}
      <div class="row">
        <label class="field">
          <span>Niveau (1 à 80)</span>
          <input type="number" min="1" max="80" bind:value={level} required />
        </label>
        <label class="field">
          <span><Term word="Eidolon" /></span>
          <select bind:value={eidolon}>
            {#each [0, 1, 2, 3, 4, 5, 6] as e}<option value={e}>E{e}</option>{/each}
          </select>
        </label>
        {#if sheet?.ex}
          <label class="field">
            <span><Term word="Ex-eidolon" /></span>
            <select bind:value={ex}>
              {#if known(init?.ex_eidolon) === "?"}<option value="?">Je ne sais pas</option>{/if}
              <option value="oui">Débloqué</option>
              <option value="non">Non débloqué</option>
            </select>
          </label>
        {/if}
        {#if sheet?.enhanced}
          <label class="field">
            <span><Term word="Novaflare" /></span>
            <select bind:value={nova}>
              {#if known(init?.novaflare) === "?"}<option value="?">Je ne sais pas</option>{/if}
              <option value="oui">Activé</option>
              <option value="non">Désactivé</option>
            </select>
          </label>
        {/if}
      </div>

      <div class="row">
        <label class="field grow">
          <span><Term word="Cône de lumière" /> (voie {catalogue.paths.get(character.path)?.text} en premier)</span>
          <select bind:value={lcId}>
            <option value={0}>Aucun</option>
            {#each cones as l (l.id)}<option value={l.id}>{l.rarity}★ · {l.name}{l.path === character.path ? "" : " (autre voie)"}</option>{/each}
          </select>
        </label>
        {#if lcId}
          <label class="field">
            <span>Niveau</span>
            <input type="number" min="1" max="80" bind:value={lcLevel} />
          </label>
          <label class="field">
            <span><Term word="Superposition" /></span>
            <select bind:value={lcSup}>
              {#each [1, 2, 3, 4, 5] as s}<option value={s}>S{s}</option>{/each}
            </select>
          </label>
        {/if}
      </div>
    {/if}

    <div class="row">
      {#if owned}<button type="button" class="danger" onclick={remove}>Retirer</button>{/if}
      <span class="grow"></span>
      <button type="button" onclick={onclose}>Annuler</button>
      <button type="submit" class="primary" disabled={!character || saving}>Enregistrer</button>
    </div>
  </form>
</Modal>

<style>
  .picker {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(92px, 1fr));
    gap: var(--s2);
    max-height: 280px;
    overflow-y: auto;
    padding: var(--s1);
  }
  .picker button {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 4px;
    padding: var(--s2);
    font-family: var(--font-body);
    letter-spacing: 0;
    text-align: center;
    line-height: 1.2;
  }
  .picker button.selected { border-color: var(--accent); background: var(--accent-soft); }
</style>
