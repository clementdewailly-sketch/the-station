<script lang="ts">
  import type { Snippet } from "svelte";

  let { title, onclose, children }: { title: string; onclose: () => void; children: Snippet } = $props();
  let dialog: HTMLDialogElement;
  $effect(() => {
    dialog.showModal();
    return () => dialog.close();
  });
</script>

<dialog bind:this={dialog} onclose={onclose} aria-label={title}>
  <div class="panel inner rise">
    <header class="row">
      <h2 class="grow">{title}</h2>
      <button class="ghost" aria-label="Fermer" onclick={onclose}>✕</button>
    </header>
    {@render children()}
  </div>
</dialog>

<style>
  dialog {
    padding: 0;
    border: none;
    background: transparent;
    color: var(--text);
    width: min(720px, calc(100vw - 48px));
    max-height: calc(100vh - 48px);
    overflow-y: auto;
  }
  dialog::backdrop { background: rgba(0, 0, 0, 0.55); backdrop-filter: blur(3px); }
  .inner {
    background: var(--panel-strong);
    display: flex;
    flex-direction: column;
    gap: var(--s4);
    padding: var(--s5);
  }
</style>
