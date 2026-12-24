<script lang="ts">
  // Le meilleur échange à faire et le lieu à farmer en premier.
  import { app, catalogue } from "../../lib/store.svelte";
  import { nameOf, setName } from "../../lib/kits";
  import { relics, score } from "../../lib/relics.svelte";
  import type { HomeData } from "../../lib/home";
  import GameImage from "../GameImage.svelte";
  import Icon from "../Icon.svelte";

  let {}: { data: HomeData; size: number } = $props();
  $effect(() => {
    void app.revision;
    void app.account;
    void relics.load();
  });
  const first = $derived(relics.data?.report.characters.find((c) => c.changes.length));
  const place = $derived(relics.data?.report.places.find((p) => p.worth >= 1 && p.who.length));
</script>

{#if first || place}
  <div class="list">
    {#if first}
      <button class="ghost" onclick={() => app.go("relics", { tab: "partage" })}>
        <GameImage path={catalogue.characters.get(first.id)?.icon ?? ""} alt="" size={42} round />
        <span class="what"><strong>{nameOf(first.id)} : {first.changes.length} échange{first.changes.length > 1 ? "s" : ""}</strong><span class="small dim num gain">Équipement {score(first.now)}<Icon name="to" size={13} />{score(first.after)}</span></span>
      </button>
    {/if}
    {#if place}
      <button class="ghost" onclick={() => app.go("relics", { tab: "farmer" })}>
        <GameImage path={catalogue.relicSets.get(place.sets[0])?.icon ?? ""} alt="" size={42} />
        <span class="what"><strong>À farmer en premier</strong><span class="small dim">{place.sets.map(setName).join(" et ")}</span></span>
      </button>
    {/if}
  </div>
{:else if relics.working}
  <p class="dim">Analyse de tes reliques…</p>
{:else}
  <p class="dim">Les échanges et les lieux à farmer apparaissent dès que tes reliques sont connues.</p>
{/if}

<style>
  .list { margin: 0 calc(var(--s2) * -1); display: flex; flex-direction: column; }
  button { width: 100%; justify-content: flex-start; text-align: left; gap: var(--s3); padding: var(--s2); border-radius: var(--radius-s); font-weight: 400; }
  .what { display: flex; flex-direction: column; min-width: 0; }
  .gain { display: inline-flex; align-items: center; gap: 4px; }
  strong { font-weight: 600; }
</style>
