<script lang="ts">
  // Univers parallèle : défi de la semaine, équations, consultation et suivi.
  import { app } from "../lib/store.svelte";
  import { modes } from "../lib/modes.svelte";
  import { date, pageTitle } from "../lib/format";
  import Empty from "../components/Empty.svelte";
  import PageHeader from "../components/PageHeader.svelte";
  import Tabs from "../components/Tabs.svelte";
  import Blessings from "../components/modes/Blessings.svelte";
  import Curios from "../components/modes/Curios.svelte";
  import Goals from "../components/modes/Goals.svelte";
  import Masks from "../components/modes/Masks.svelte";
  import Planner from "../components/modes/Planner.svelte";
  import UniverseRuns from "../components/modes/UniverseRuns.svelte";
  import Weekly from "../components/modes/Weekly.svelte";

  const tabs = [
    { id: "week", label: "Cette semaine", icon: "calendar" },
    { id: "planner", label: "Équations", icon: "equation" },
    { id: "blessings", label: "Bénédictions", icon: "warps" },
    { id: "curios", label: "Bizarreries", icon: "curio" },
    { id: "masks", label: "Masques et protocoles", icon: "shield" },
    { id: "goals", label: "Objectifs", icon: "target" },
    { id: "runs", label: "Mes parties", icon: "list" },
  ] as const;
  type Tab = (typeof tabs)[number]["id"];
  const tab = $derived<Tab>(tabs.find((t) => t.id === app.params.tab)?.id ?? "week");

  $effect(() => {
    void modes.load();
  });
  $effect(() => {
    void app.revision;
    void app.account?.id;
    void modes.logs.universe.load();
  });
  $effect(() => modes.keepDraft());
</script>

<PageHeader title={pageTitle("universe")}>
  Le boss de la semaine, les équations à viser et tes objectifs. <span lang="en">(Divergent Universe)</span>
</PageHeader>

{#if modes.pack}
  <Tabs label="Univers parallèle" value={tab} {tabs} onchange={(t) => app.setParams({ tab: t, q: "" })} />
  <div class="body rise">
    {#if tab === "week"}<Weekly />
    {:else if tab === "planner"}<Planner />
    {:else if tab === "blessings"}<Blessings />
    {:else if tab === "curios"}<Curios />
    {:else if tab === "masks"}<Masks query={app.params.q} />
    {:else if tab === "goals"}<Goals mode="universe" />
    {:else}<UniverseRuns />{/if}
  </div>
  <p class="small dim foot">Saison {modes.pack.universe.season}, relevée le {date(modes.pack.info.built_at)} dans les données publiques du jeu (DimbreathBot).</p>
{:else if modes.error}
  <Empty icon="universe" title="Données illisibles" text={modes.error}><button onclick={() => modes.load()}>Réessayer</button></Empty>
{/if}

<style>
  .body { margin-top: var(--s4); }
  .foot { margin-top: var(--s5); max-width: 80ch; }
</style>
