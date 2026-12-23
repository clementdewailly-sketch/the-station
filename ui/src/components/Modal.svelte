<script lang="ts">
  import type { Snippet } from "svelte";
  import Icon from "./Icon.svelte";

  let { title, wide = false, onclose, children }: { title: string; wide?: boolean; onclose: () => void; children: Snippet } = $props();
  let dialog: HTMLDialogElement;
  $effect(() => {
    dialog.showModal();
    return () => dialog.close();
  });
</script>

<dialog bind:this={dialog} class:wide onclose={onclose} aria-label={title} onpointerdown={(e) => e.target === dialog && onclose()}>
  <div class="panel inner rise">
    <header class="row">
      <h2 class="grow">{title}</h2>
      <button class="ghost icon-only" aria-label="Fermer" onclick={onclose}><Icon name="close" /></button>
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
    /* Ouverte depuis un tableau, la fenêtre hériterait de son alignement. */
    text-align: start;
    white-space: normal;
    width: min(720px, calc(100vw - 48px));
    max-height: calc(100vh - 48px);
    overflow-y: auto;
  }
  dialog.wide { width: min(1080px, calc(100vw - 48px)); }
  dialog::backdrop { background: rgb(4 6 12 / 0.66); animation: veil var(--speed) both; }
  @keyframes veil { from { opacity: 0; } }
  .inner {
    background: var(--panel-strong);
    box-shadow: var(--shadow);
    display: flex;
    flex-direction: column;
    gap: var(--s4);
    padding: var(--s5);
  }
</style>
