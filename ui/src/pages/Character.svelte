<script lang="ts">
  // Page d'un personnage : app.go("character", { id, tab? }).
  import { api, type OwnedCharacter } from "../lib/api";
  import { app, catalogue } from "../lib/store.svelte";
  import { characterName, dateTime, sourceName } from "../lib/format";
  import BuildView from "../components/BuildView.svelte";
  import CharacterEditor from "../components/CharacterEditor.svelte";
  import CharacterHero from "../components/CharacterHero.svelte";
  import Empty from "../components/Empty.svelte";
  import Icon from "../components/Icon.svelte";
  import KitPanel from "../components/KitPanel.svelte";
  import Tabs from "../components/Tabs.svelte";

  const id = $derived(Number(app.params.id));
  const c = $derived(catalogue.characters.get(id));
  let characters = $state.raw<OwnedCharacter[]>([]);
  let editing = $state(false);
  const owned = $derived(characters.find((o) => o.character_id === id));

  $effect(() => {
    void app.revision;
    const acc = app.account;
    let stale = false;
    if (acc) void app.run(() => api.characters(acc.id)).then((r) => !stale && r && (characters = r));
    return () => (stale = true);
  });

  const tabs = [
    { id: "kits", label: "Kits conseillés", icon: "target" },
    { id: "moi", label: "Mon build", icon: "upgrade" },
  ] as const;
  type Tab = (typeof tabs)[number]["id"];
  const tab = $derived<Tab>(tabs.find((t) => t.id === app.params.tab)?.id ?? "kits");
</script>

{#if c}
  <CharacterHero {id}>
    {#if owned}
      <p>Niveau <strong class="num">{owned.level}</strong> · Eidolon <strong class="num">{owned.eidolon}</strong></p>
      <p class="small dim">{sourceName(owned.source).long}, modifié le {dateTime(owned.updated_at)}</p>
    {/if}
    {#snippet actions()}
      {#if owned}<button onclick={() => (editing = true)}><Icon name="edit" size={16} />Modifier</button>{/if}
    {/snippet}
  </CharacterHero>

  <Tabs label="Fiche de {characterName(c)}" {tabs} value={tab} onchange={(t) => app.setParams({ tab: t })} />
  {#key tab}
    <div class="body rise">
      {#if tab === "moi"}
        {#if owned}<BuildView {owned} />
        {:else}<Empty icon="scan" title="Pas encore de build connu" text="Lis ta vitrine ou ouvre la fiche de ce personnage en jeu avec la lecture à l'écran."><button class="primary" onclick={() => app.go("account")}>Importer mes personnages</button></Empty>{/if}
      {:else}
        <div class="stack"><KitPanel characterId={id} /></div>
      {/if}
    </div>
  {/key}
{:else}
  <Empty icon="characters" title="Personnage inconnu" text="Il n'est pas encore dans le catalogue de l'app."><button class="primary" onclick={() => app.go("roster")}>Voir tous les personnages</button></Empty>
{/if}

{#if editing && owned}
  <CharacterEditor {owned} existing={characters} onclose={() => (editing = false)} onsaved={() => { editing = false; app.revision++; }} />
{/if}

<style>
  .body { margin-top: var(--s4); }
</style>
