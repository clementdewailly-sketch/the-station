<script lang="ts">
  // Guerres des monnaies : composer, consulter, suivre.
  import { app } from "../lib/store.svelte";
  import { modes } from "../lib/modes.svelte";
  import { date, pageTitle } from "../lib/format";
  import Empty from "../components/Empty.svelte";
  import PageHeader from "../components/PageHeader.svelte";
  import Tabs from "../components/Tabs.svelte";
  import Bonds from "../components/modes/Bonds.svelte";
  import Choices from "../components/modes/Choices.svelte";
  import Composer from "../components/modes/Composer.svelte";
  import CurrencyRuns from "../components/modes/CurrencyRuns.svelte";
  import Goals from "../components/modes/Goals.svelte";
  import Guide from "../components/modes/Guide.svelte";
  import Items from "../components/modes/Items.svelte";
  import LiveTab from "../components/modes/LiveTab.svelte";
  import Lineups from "../components/modes/Lineups.svelte";
  import Units from "../components/modes/Units.svelte";

  const all = [
    { id: "live", label: "En direct", icon: "scan" },
    { id: "compose", label: "Composer", icon: "suggest" },
    { id: "teams", label: "Équipes de joueurs", icon: "characters" },
    { id: "bonds", label: "Synergies", icon: "link" },
    { id: "units", label: "Personnages", icon: "characters" },
    { id: "items", label: "Équipement", icon: "upgrade" },
    { id: "choices", label: "Stratégies", icon: "curio" },
    { id: "guide", label: "Repères", icon: "guide" },
    { id: "goals", label: "Objectifs", icon: "target" },
    { id: "runs", label: "Mes parties", icon: "list" },
  ] as const;
  type Tab = (typeof all)[number]["id"];
  // L'aide en direct lit l'écran du jeu : sur PC seulement.
  const tabs = $derived(all.filter((t) => t.id !== "live" || app.screen?.supported));
  const tab = $derived<Tab>(tabs.find((t) => t.id === app.params.tab)?.id ?? "compose");
  const target = $derived(app.params.bond ? { bond: Number(app.params.bond), at: Number(app.params.at) } : undefined);

  $effect(() => {
    void modes.load();
  });
  $effect(() => {
    void app.revision;
    void app.account?.id;
    void modes.logs.currency.load();
  });
  $effect(() => modes.keepDraft());
</script>

<PageHeader title={pageTitle("currency")}>
  Compose ton équipe, retrouve les synergies et suis tes objectifs. <span lang="en">(Currency Wars)</span>
</PageHeader>

{#if modes.pack}
  <Tabs label="Guerres des monnaies" value={tab} {tabs} onchange={(t) => app.setParams({ tab: t, q: "", bond: "", at: "" })} />
  <div class="body rise">
    {#if tab === "live"}<LiveTab />
    {:else if tab === "compose"}<Composer {target} />
    {:else if tab === "teams"}<Lineups />
    {:else if tab === "bonds"}<Bonds query={app.params.q} />
    {:else if tab === "units"}<Units query={app.params.q} />
    {:else if tab === "items"}<Items />
    {:else if tab === "choices"}<Choices />
    {:else if tab === "guide"}<Guide />
    {:else if tab === "goals"}<Goals mode="currency" />
    {:else}<CurrencyRuns />{/if}
  </div>
  <p class="small dim foot">Saison {modes.pack.currency.season}, relevée le {date(modes.pack.info.built_at)} dans les données publiques du jeu (DimbreathBot). Les personnages pas encore sortis n'y figurent pas.</p>
{:else if modes.error}
  <Empty icon="currency" title="Données illisibles" text={modes.error}><button onclick={() => modes.load()}>Réessayer</button></Empty>
{/if}

<style>
  .body { margin-top: var(--s4); }
  .foot { margin-top: var(--s5); max-width: 80ch; }
</style>
