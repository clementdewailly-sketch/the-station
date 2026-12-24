<script lang="ts">
  // Énergie du moment, déduite de la dernière lecture de HoYoLAB : elle
  // remonte d'un point toutes les six minutes, sans rien redemander.
  import { api, type LiveNote } from "../lib/api";
  import { app } from "../lib/store.svelte";
  import { ago } from "../lib/format";
  import Meter from "./Meter.svelte";

  /** `full` : aussi l'entraînement, les échos et les expéditions. */
  let { full = false }: { full?: boolean } = $props();

  let note = $state.raw<LiveNote | null>(null);
  let now = $state(Date.now() / 1000);
  $effect(() => {
    void app.revision;
    const id = app.account?.id;
    if (!id || !app.hoyolab?.connected) return void (note = null);
    let stale = false;
    void api.hoyolabNote(id).then((n) => { if (!stale) note = n; }, () => {});
    return () => (stale = true);
  });
  $effect(() => {
    const t = setInterval(() => (now = Date.now() / 1000), 30_000);
    return () => clearInterval(t);
  });

  const energy = $derived(!note ? 0 : note.energy >= note.energy_max ? note.energy : Math.max(note.energy, note.energy_max - Math.ceil(Math.max(0, note.full_at - now) / 360)));
  const clock = new Intl.DateTimeFormat("fr-FR", { weekday: "short", hour: "2-digit", minute: "2-digit" });
  const back = $derived(note ? note.expeditions.filter((t) => t <= now).length : 0);
</script>

{#if note && note.energy_max}
  <div class="stack live">
    <div class="row">
      <span class="grow">Énergie en jeu <strong class="num">{energy}</strong> <span class="dim num">/ {note.energy_max}</span></span>
      <span class="small dim">{energy >= note.energy_max ? "Pleine" : `Pleine ${clock.format(new Date(note.full_at * 1000))}`}, relevée {ago(note.at)}</span>
    </div>
    <Meter value={(energy / note.energy_max) * 100} label="Énergie en jeu" thin />
    {#if full}
      <p class="small dim">
        À la dernière lecture : réserve {note.reserve}, entraînement quotidien {note.daily} / {note.daily_max}{note.echoes_max ? `, échos de guerre restants ${note.echoes} / ${note.echoes_max}` : ""}{note.expeditions.length ? `, expéditions ${back ? `${back} terminée${back > 1 ? "s" : ""} sur ${note.expeditions.length}` : `${note.expeditions.length} en cours`}` : ""}.
      </p>
    {/if}
  </div>
{/if}

<style>
  .live { gap: var(--s2); }
</style>
