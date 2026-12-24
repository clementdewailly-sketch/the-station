<script lang="ts" generics="T extends string">
  // Onglets d'une page ou d'une fiche.
  import type { IconName } from "../lib/icons";
  import { glide } from "../lib/glide";
  import Icon from "./Icon.svelte";

  let { value = $bindable(), tabs, label, onchange }: {
    value: T;
    tabs: readonly { id: T; label: string; icon?: IconName; note?: string }[];
    label: string;
    onchange?: (v: T) => void;
  } = $props();

  let row: HTMLElement;
  // Écran étroit : l'onglet ouvert reste visible, sans faire bouger la page.
  $effect(() => {
    void value;
    const on = row.querySelector<HTMLElement>("[data-active=true]");
    if (on && row.scrollWidth > row.clientWidth) row.scrollTo({ left: on.offsetLeft - (row.clientWidth - on.offsetWidth) / 2, behavior: "smooth" });
  });

  function pick(id: T) {
    value = id;
    onchange?.(id);
  }

  function arrows(e: KeyboardEvent) {
    const step = e.key === "ArrowRight" ? 1 : e.key === "ArrowLeft" ? -1 : 0;
    if (!step) return;
    e.preventDefault();
    const i = (tabs.findIndex((t) => t.id === value) + step + tabs.length) % tabs.length;
    pick(tabs[i].id);
    (e.currentTarget as HTMLElement).querySelectorAll<HTMLElement>("[role=tab]")[i]?.focus();
  }
</script>

<div bind:this={row} class="tabs" role="tablist" tabindex="-1" aria-label={label} onkeydown={arrows} {@attach glide([value, tabs.length])}>
  {#each tabs as t (t.id)}
    <button type="button" role="tab" data-active={value === t.id} aria-selected={value === t.id} tabindex={value === t.id ? 0 : -1} onclick={() => pick(t.id)}>
      {#if t.icon}<Icon name={t.icon} size={17} />{/if}{t.label}
      {#if t.note}<span class="note num">{t.note}</span>{/if}
    </button>
  {/each}
</div>

<style>
  .tabs { position: relative; display: flex; gap: var(--s1); overflow-x: auto; border-bottom: 1px solid var(--line); scrollbar-width: none; }
  .tabs::after {
    content: "";
    position: absolute;
    left: 0;
    bottom: 0;
    width: var(--gw, 0);
    height: 2px;
    background: var(--accent);
    transform: translateX(var(--gx, 0));
    transition: transform var(--glide), width var(--glide);
  }
  button { flex: none; background: none; border: none; border-radius: 0; color: var(--text-dim); padding: var(--s3) var(--s3); }
  button:hover:not(:disabled) { background: none; color: var(--text); }
  button[aria-selected="true"] { color: var(--text); }
  .note { color: var(--accent); }
</style>
