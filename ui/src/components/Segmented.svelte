<script lang="ts" generics="T extends string | number | boolean">
  // Choix exclusif entre quelques options, toutes visibles.
  import type { IconName } from "../lib/icons";
  import { glide } from "../lib/glide";
  import Icon from "./Icon.svelte";

  let { value = $bindable(), options, label, onchange }: {
    value: T;
    options: readonly { id: T; label: string; icon?: IconName; iconOnly?: boolean }[];
    /** Nom du choix, lu par les lecteurs d'écran. */
    label: string;
    onchange?: (v: T) => void;
  } = $props();
</script>

<div class="seg" role="group" aria-label={label} {@attach glide([value, options.length])}>
  {#each options as o (o.id)}
    <button
      type="button"
      data-active={value === o.id}
      aria-pressed={value === o.id}
      aria-label={o.iconOnly ? o.label : undefined}
      title={o.iconOnly ? o.label : undefined}
      onclick={() => { value = o.id; onchange?.(o.id); }}
    >
      {#if o.icon}<Icon name={o.icon} size={16} />{/if}{#if !o.iconOnly}{o.label}{/if}
    </button>
  {/each}
</div>

<style>
  .seg {
    position: relative;
    display: inline-flex;
    flex-wrap: wrap;
    max-width: 100%;
    padding: 3px;
    background: var(--fill);
    border: 1px solid var(--edge);
    border-radius: var(--radius-pill);
    corner-shape: var(--corner);
  }
  .seg::before {
    content: "";
    position: absolute;
    left: 0;
    top: 0;
    width: var(--gw, 0);
    height: var(--gh, 0);
    transform: translate(var(--gx, 0), var(--gy, 0));
    background: var(--button);
    border-radius: var(--radius-pill);
    corner-shape: var(--corner);
    transition: transform var(--glide), width var(--glide);
  }
  .seg:global([data-empty])::before { display: none; }
  @media (max-width: 700px) {
    .seg { flex-wrap: nowrap; overflow-x: auto; scrollbar-width: none; }
    .seg button { flex: none; }
  }
  button {
    position: relative;
    background: none;
    border: none;
    color: var(--text-dim);
    padding: calc(var(--s2) * 0.75) var(--s3);
    min-height: 0;
    font-size: 0.92rem;
  }
  button:hover:not(:disabled) { background: none; color: var(--text); }
  button[aria-pressed="true"], button[aria-pressed="true"]:hover { color: var(--button-ink); }
</style>
