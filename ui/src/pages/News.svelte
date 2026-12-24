<script lang="ts">
  // Actualités officielles du jeu, en français, relevées sur HoYoLAB.
  import { actus, newsKinds, type News } from "../lib/actus.svelte";
  import { ago, pageTitle } from "../lib/format";
  import Empty from "../components/Empty.svelte";
  import NewsList from "../components/NewsList.svelte";
  import PageHeader from "../components/PageHeader.svelte";
  import Segmented from "../components/Segmented.svelte";

  let kind = $state<News["kind"] | "">("");
  const shown = $derived((actus.pack?.news ?? []).filter((n) => !kind || n.kind === kind));
</script>

<PageHeader title={pageTitle("news")} back>Les dernières publications officielles de Star Rail. Un titre ouvre l'article sur HoYoLAB.</PageHeader>

{#if actus.pack}
  <section class="panel stack">
    <div class="row"><Segmented label="Filtrer les actualités" bind:value={kind} options={[{ id: "", label: "Toutes" }, ...(Object.entries(newsKinds) as [News["kind"], string][]).map(([id, label]) => ({ id, label }))]} /></div>
    <NewsList news={shown} />
  </section>
  <p class="small dim foot">Dernier changement relevé {ago(actus.pack.built_at)}. Textes © HoYoverse.</p>
{:else if actus.error}
  <Empty icon="news" title="Actualités indisponibles" text={actus.error}><button onclick={() => actus.load()}>Réessayer</button></Empty>
{/if}

<style>
  .foot { margin-top: var(--s4); }
</style>
