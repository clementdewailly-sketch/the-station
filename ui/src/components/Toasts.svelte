<script lang="ts">
  import { flip } from "svelte/animate";
  import { app } from "../lib/store.svelte";
  import Icon from "./Icon.svelte";
</script>

<div class="toasts" aria-live="polite">
  {#each app.toasts as t (t.id)}
    <div class="toast panel rise {t.kind}" animate:flip={{ duration: app.theme.motion === "full" ? 200 : 0 }} role={t.kind === "error" ? "alert" : "status"}>
      <span class="mark"><Icon name={t.kind === "ok" ? "check" : "info"} size={16} /></span>
      <p class="grow">{t.text}</p>
      {#if t.action}
        <button class="primary" onclick={() => { t.action?.run(); app.dismiss(t.id); }}>{t.action.label}</button>
      {/if}
      <button class="ghost icon-only" aria-label="Fermer" onclick={() => app.dismiss(t.id)}><Icon name="close" size={16} /></button>
    </div>
  {/each}
</div>

<style>
  .toasts {
    position: fixed;
    right: var(--s5);
    bottom: var(--s5);
    z-index: 100;
    display: flex;
    flex-direction: column;
    gap: var(--s2);
    width: min(440px, calc(100vw - 48px));
  }
  .toast {
    display: flex;
    gap: var(--s3);
    align-items: center;
    background: var(--panel-strong);
    padding: var(--s3);
    box-shadow: var(--shadow);
  }
  .mark { flex: none; display: grid; place-items: center; width: 1.8rem; height: 1.8rem; border-radius: 50%; background: var(--fill); }
  .ok .mark { color: var(--ok); }
  .error .mark { color: var(--danger); }
  .info .mark { color: var(--accent); }
  @media (max-width: 700px) { .toasts { left: var(--s3); right: var(--s3); bottom: calc(76px + env(safe-area-inset-bottom)); width: auto; } }
</style>
