<script lang="ts">
  import { app } from "../lib/store.svelte";
  import { pageTitle } from "../lib/format";
  import { relics } from "../lib/relics.svelte";
  import Collection from "../components/relics/Collection.svelte";
  import Farming from "../components/relics/Farming.svelte";
  import RelicForm from "../components/relics/RelicForm.svelte";
  import Sharing from "../components/relics/Sharing.svelte";
  import Empty from "../components/Empty.svelte";
  import Icon from "../components/Icon.svelte";
  import PageHeader from "../components/PageHeader.svelte";
  import Tabs from "../components/Tabs.svelte";

  type Tab = "partage" | "liste" | "farmer";
  let adding = $state(false);
  const data = $derived(relics.data);
  const tab = $derived((app.params.tab as Tab) || "partage");
  const swaps = $derived(data?.report.characters.reduce((n, c) => n + c.changes.length, 0) ?? 0);

  $effect(() => {
    void app.revision;
    void app.account;
    void relics.load();
  });
</script>

<PageHeader title={pageTitle("relics")}>
  Qui doit porter quoi, quelles reliques garder, monter ou recycler, et où farmer en premier.
  {#snippet actions()}
    {#if app.account}<button onclick={() => (adding = true)}><Icon name="plus" />Noter une relique</button>{/if}
  {/snippet}
</PageHeader>

{#if !app.account}
  <section class="panel"><Empty icon="relics" title="Ajoute ton compte pour analyser tes reliques" text="L'app compare tes reliques aux besoins de chaque personnage et propose les meilleurs échanges.">
    <button class="primary" onclick={() => app.go("account")}>Ajouter mon compte</button>
  </Empty></section>
{:else if relics.error}
  <section class="panel"><Empty icon="relics" title="Analyse impossible" text={relics.error}><button onclick={() => relics.load(true)}><Icon name="refresh" size={16} />Réessayer</button></Empty></section>
{:else if !data}
  <p class="dim" aria-live="polite">Analyse de tes reliques…</p>
{:else if !data.relics.length}
  <section class="panel"><Empty icon="relics" title="Aucune relique connue pour l'instant" text="Importe ta vitrine, ou laisse l'app lire tes personnages à l'écran. Plus elle connaît de reliques, plus les échanges proposés sont utiles.">
    <button class="primary" onclick={() => app.go("account")}>Importer mes personnages</button>
  </Empty></section>
{:else}
  <Tabs
    label="Reliques"
    value={tab}
    tabs={[
      { id: "partage", label: "Répartition", icon: "characters", note: swaps ? String(swaps) : undefined },
      { id: "liste", label: "Mes reliques", icon: "relics" },
      { id: "farmer", label: "Où farmer", icon: "energy" },
    ]}
    onchange={(t) => app.setParams({ tab: t })}
  />
  <div class="body" class:busy={relics.working} aria-busy={relics.working}>
    {#if tab === "liste"}<Collection {data} />{:else if tab === "farmer"}<Farming {data} />{:else}<Sharing {data} />{/if}
  </div>
{/if}

{#if adding}<RelicForm onclose={() => (adding = false)} />{/if}

<style>
  .body { transition: opacity var(--speed); }
  .busy { opacity: 0.55; }
</style>
