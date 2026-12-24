<script lang="ts">
  import type { HomeData } from "../../lib/home";
  import { actus } from "../../lib/actus.svelte";
  import NewsList from "../NewsList.svelte";

  let {}: { data: HomeData; size: number } = $props();
</script>

{#if actus.pack}<NewsList news={actus.pack.news.slice(0, 4)} compact />
{:else}<p class="dim">{actus.error ? "Actualités indisponibles pour l'instant." : "Chargement…"}</p>{/if}
