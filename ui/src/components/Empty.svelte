<script lang="ts">
  // Écran ou bloc vide : dit quoi faire, avec le bouton pour le faire.
  import type { Snippet } from "svelte";
  import type { IconName } from "../lib/icons";
  import Icon from "./Icon.svelte";

  let { icon, title, text = "", children }: { icon: IconName; title: string; text?: string; children?: Snippet } = $props();
</script>

<div class="empty">
  <span class="disc"><Icon name={icon} size={26} /></span>
  <h3>{title}</h3>
  {#if text}<p class="dim">{text}</p>{/if}
  {#if children}<div class="row">{@render children()}</div>{/if}
</div>

<style>
  .empty { display: flex; flex-direction: column; align-items: center; text-align: center; gap: var(--s2); padding: var(--s6) var(--s4); }
  .disc { display: grid; place-items: center; width: 60px; height: 60px; border-radius: 50%; background: var(--fill); color: var(--accent); margin-bottom: var(--s2); }
  p { max-width: 52ch; }
  .row { justify-content: center; margin-top: var(--s3); }
</style>
