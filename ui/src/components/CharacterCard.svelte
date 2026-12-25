<script lang="ts">
  // Un personnage dans une grille : illustration ou ligne compacte, selon le thème.
  import type { OwnedCharacter } from "../lib/api";
  import { app, catalogue } from "../lib/store.svelte";
  import { characterName, eidolonShort } from "../lib/format";
  import GameImage from "./GameImage.svelte";
  import Meter from "./Meter.svelte";

  let { id, owned, progress, note = "", onclick }: {
    id: number;
    owned?: OwnedCharacter;
    /** Progression vers le kit visé, de 0 à 100. */
    progress?: number;
    note?: string;
    onclick?: () => void;
  } = $props();

  const c = $derived(catalogue.characters.get(id));
  const el = $derived(c && catalogue.elements.get(c.element));
  const path = $derived(c && catalogue.paths.get(c.path));
  const name = $derived(characterName(c));
  const open = () => (onclick ? onclick() : void app.go("character", { id: String(id) }));
  let failed = $state(false);
</script>

{#if c}
  {#if app.theme.cards === "portrait"}
    <button class="portrait q{c.rarity}" onclick={open} style:--el="var(--el-{c.element.toLowerCase()})">
      <span class="art" class:vt-hero={app.hero === id}>
        {#if failed}<GameImage path={c.icon} alt="" size={120} />
        {:else}<img src={catalogue.asset(catalogue.preview(c))} alt="" loading="lazy" decoding="async" onerror={() => (failed = true)} />{/if}
      </span>
      <span class="badges">
        <GameImage path={el?.icon ?? ""} alt={el?.name ?? ""} size={24} bare />
        <GameImage path={path?.icon ?? ""} alt={path?.text ?? ""} size={20} bare />
      </span>
      {#if owned}<span class="eidolon num" title="Eidolon {owned.eidolon}{owned.ex_eidolon ? ' et Ex-eidolon' : ''}">{eidolonShort(owned)}</span>{/if}
      <span class="foot">
        <strong>{name}</strong>
        <span class="line small">
          {#if owned}<span class="num">Niv. {owned.level}</span>{:else}<span>{path?.text}</span>{/if}
          {#if progress !== undefined}<span class="num">{Math.floor(progress)} %</span>{/if}
        </span>
        {#if progress !== undefined}<Meter value={progress} label="Progression vers le kit" thin />{/if}
      </span>
    </button>
  {:else}
    <button class="compact" onclick={open}>
      <span class="face q{c.rarity}" class:vt-hero={app.hero === id}><GameImage path={c.icon} alt="" size={52} round bare /></span>
      <span class="who">
        <strong>{name}</strong>
        <span class="line small dim">
          <GameImage path={el?.icon ?? ""} alt={el?.name ?? ""} size={16} bare />
          {#if owned}<span class="num">Niv. {owned.level} · {eidolonShort(owned)}</span>{:else}{path?.text}{/if}
        </span>
        {#if note}<span class="note small dim">{note}</span>{/if}
      </span>
      {#if progress !== undefined}<Meter value={progress} label="Progression vers le kit" ring size={42} />{/if}
    </button>
  {/if}
{/if}

<style>
  button { text-align: left; font-family: var(--font-body); font-weight: 400; border-radius: var(--radius); corner-shape: var(--corner); }
  strong { font-weight: 600; line-height: 1.2; }
  .line { display: flex; align-items: center; gap: var(--s2); }

  .portrait {
    position: relative;
    display: block;
    aspect-ratio: 376 / 512;
    padding: 0;
    overflow: hidden;
    border: 1px solid var(--edge);
    background: linear-gradient(180deg, color-mix(in srgb, var(--el) 14%, var(--panel-strong)), var(--panel-strong));
    contain: layout paint;
  }
  .art { position: absolute; inset: 0; display: grid; place-items: center; }
  .art img { width: 100%; height: 100%; object-fit: cover; transition: transform calc(var(--speed) * 3) var(--ease); }
  .portrait:hover:not(:disabled) { background: var(--panel-strong); border-color: color-mix(in srgb, var(--rare) 70%, transparent); }
  .portrait:hover .art img { transform: scale(1.045); }
  .q5 { --rare: var(--r5); }
  .q4 { --rare: var(--r4); }
  .badges { position: absolute; top: var(--s2); left: var(--s2); display: flex; flex-direction: column; align-items: center; gap: 4px; padding: 4px; border-radius: 99px; background: rgb(10 12 18 / 0.68); }
  .eidolon {
    position: absolute;
    top: var(--s2);
    right: var(--s2);
    padding: 1px 8px;
    border-radius: 99px;
    background: rgb(10 12 18 / 0.72);
    color: #fff;
    font-size: 0.8rem;
    font-weight: 600;
  }
  /* Le texte repose sur un voile sombre : lisible sur toute illustration, dans tous les thèmes. */
  .foot {
    position: absolute;
    inset: auto 0 0;
    display: flex;
    flex-direction: column;
    gap: 3px;
    padding: 2.6rem var(--s3) var(--s3);
    color: #fff;
    background: linear-gradient(transparent, rgb(10 12 18 / 0.78) 45%, rgb(10 12 18 / 0.92));
    border-bottom: 2px solid var(--rare);
  }
  .foot .line { justify-content: space-between; color: #d5d8e0; }
  .foot strong { font-size: 1.02rem; }
  .foot :global(.bar) { background: rgb(255 255 255 / 0.22); }

  .compact { display: flex; align-items: center; gap: var(--s3); padding: var(--s2) var(--s3) var(--s2) var(--s2); background: var(--panel); border: 1px solid var(--edge); }
  .face { border-radius: 50%; line-height: 0; background: var(--fill-strong); box-shadow: 0 0 0 2px var(--rare); }
  .who { flex: 1; min-width: 0; display: flex; flex-direction: column; gap: 2px; }
  .note { white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
</style>
