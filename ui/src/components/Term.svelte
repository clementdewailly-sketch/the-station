<script lang="ts">
  // Terme du jeu avec sa définition en info-bulle (survol ou focus clavier).
  import type { Snippet } from "svelte";
  import { glossary } from "../lib/format";

  let { word, children }: { word: string; children?: Snippet } = $props();
  const def = $derived(glossary[word] ?? "");

  // La bulle passe au-dessus de tout et se retourne près des bords de la fenêtre.
  let term: HTMLElement;
  let tip: HTMLElement;
  const show = () => def && !tip.matches(":popover-open") && (tip as HTMLElement & { showPopover(o: { source: HTMLElement }): void }).showPopover({ source: term });
  const hide = () => tip.matches(":popover-open") && tip.hidePopover();
</script>

<!-- svelte-ignore a11y_no_noninteractive_tabindex (info-bulle accessible au clavier) -->
<span class="term" tabindex="0" role="note" aria-label="{word} : {def}" bind:this={term} onpointerenter={show} onpointerleave={hide} onfocus={show} onblur={hide}>
  {#if children}{@render children()}{:else}{word}{/if}<span class="tip" role="tooltip" popover="manual" bind:this={tip}>{def}</span>
</span>

<style>
  .term {
    text-decoration: underline dotted color-mix(in srgb, var(--text) 45%, transparent);
    text-underline-offset: 3px;
    cursor: help;
  }
  .tip {
    position: fixed;
    inset: auto;
    margin: 6px 0;
    position-area: bottom span-right;
    position-try-fallbacks: flip-inline, flip-block, flip-block flip-inline;
    width: max-content;
    max-width: 320px;
    padding: var(--s2) var(--s3);
    background: var(--panel-strong);
    border: 1px solid var(--line);
    border-radius: var(--radius-s);
    color: var(--text);
    font-family: var(--font-body);
    font-size: 0.85rem;
    font-weight: 400;
    line-height: 1.4;
    box-shadow: var(--shadow);
    text-align: left;
    white-space: normal;
    pointer-events: none;
  }
  .tip:popover-open { animation: tip var(--speed) var(--ease); }
  @keyframes tip { from { opacity: 0; } }
</style>
