<script lang="ts">
  // Terme du jeu avec sa définition en info-bulle (survol ou focus clavier).
  import type { Snippet } from "svelte";
  import { glossary } from "../lib/format";

  let { word, children }: { word: string; children?: Snippet } = $props();
  const def = $derived(glossary[word] ?? "");
</script>

<!-- svelte-ignore a11y_no_noninteractive_tabindex (info-bulle accessible au clavier) -->
<span class="term" tabindex="0" role="note" aria-label="{word} : {def}">
  {#if children}{@render children()}{:else}{word}{/if}
  <span class="tip" role="tooltip">{def}</span>
</span>

<style>
  .term {
    position: relative;
    text-decoration: underline dotted color-mix(in srgb, var(--text) 45%, transparent);
    text-underline-offset: 3px;
    cursor: help;
  }
  .tip {
    visibility: hidden;
    opacity: 0;
    position: absolute;
    z-index: 50;
    left: 0;
    top: calc(100% + 6px);
    width: max-content;
    max-width: 320px;
    padding: var(--s2) var(--s3);
    background: var(--panel-strong);
    border: 1px solid var(--accent);
    border-radius: var(--radius);
    color: var(--text);
    font-family: var(--font-body);
    font-size: 0.85rem;
    font-weight: 400;
    letter-spacing: 0;
    text-transform: none;
    line-height: 1.4;
    box-shadow: 0 8px 24px rgba(0, 0, 0, 0.35);
    transition: opacity var(--speed);
    pointer-events: none;
  }
  .term:hover .tip, .term:focus .tip { visibility: visible; opacity: 1; }
</style>
