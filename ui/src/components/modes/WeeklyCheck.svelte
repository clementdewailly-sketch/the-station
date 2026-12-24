<script lang="ts">
  // Une case qui se décoche toute seule chaque lundi : défi terminé, points récupérés.
  import { mondayOf } from "../../lib/modes";
  import { modes, offset } from "../../lib/modes.svelte";
  import { app } from "../../lib/store.svelte";

  let { what, label, title = "" }: { what: "challenge" | "points"; label: string; title?: string } = $props();
  const log = modes.logs.universe;
  const monday = $derived.by(() => {
    void app.revision;
    return mondayOf(Date.now() / 1000, offset());
  });
  const id = $derived(log.of<{ weekly?: string; week?: string }>("goal").find((e) => e.data.weekly === what && e.data.week === monday)?.id);
  let busy = $state(false);
  async function toggle() {
    busy = true;
    if (id) await log.remove(id);
    else await log.save("goal", { weekly: what, week: monday });
    busy = false;
  }
</script>

{#if app.account}<label {title}><input type="checkbox" checked={!!id} disabled={busy} onchange={toggle} /> {label}</label>{/if}

<style>
  label { cursor: pointer; font-weight: 500; }
</style>
