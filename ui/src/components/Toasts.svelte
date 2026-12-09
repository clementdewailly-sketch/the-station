<script lang="ts">
  import { app } from "../lib/store.svelte";
</script>

<div class="toasts" aria-live="polite">
  {#each app.toasts as t (t.id)}
    <div class="toast panel rise {t.kind}" role={t.kind === "error" ? "alert" : "status"}>
      <span class="icon" aria-hidden="true">{t.kind === "ok" ? "✓" : t.kind === "error" ? "!" : "i"}</span>
      <p class="grow">{t.text}</p>
      {#if t.action}
        <button class="primary" onclick={() => { t.action?.run(); app.dismiss(t.id); }}>{t.action.label}</button>
      {/if}
      <button class="ghost" aria-label="Fermer" onclick={() => app.dismiss(t.id)}>✕</button>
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
  }
  .icon {
    flex: none;
    display: grid;
    place-items: center;
    width: 1.6rem;
    height: 1.6rem;
    border: 1px solid currentColor;
    border-radius: 50%;
    font-weight: 700;
  }
  .ok .icon { color: var(--ok); }
  .error .icon { color: var(--danger); }
  .info .icon { color: var(--accent); }
  .ghost { padding: var(--s1) var(--s2); }
</style>
