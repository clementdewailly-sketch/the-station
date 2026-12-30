<script lang="ts">
  // Recherche rapide (Ctrl + K) : aller n'importe où en quelques lettres.
  import { app, catalogue, type Params } from "../lib/store.svelte";
  import { characterName, pageTitle } from "../lib/format";
  import { flat, matches } from "../lib/names";
  import { menu, route, type Page } from "../lib/routes";
  import type { IconName } from "../lib/icons";
  import { enemyName, rankNames } from "../lib/effects";
  import { reference } from "../lib/reference.svelte";
  import { modeNames, type Mode } from "../lib/simulation.svelte";
  import { settingsTabs } from "../lib/settings";
  import GameImage from "./GameImage.svelte";
  import Icon from "./Icon.svelte";

  let { onclose }: { onclose: () => void } = $props();

  interface Hit { key: string; title: string; hint: string; page: Page; params: Params; icon?: IconName; image?: string }

  let query = $state("");
  let at = $state(0);
  let dialog: HTMLDialogElement;
  let list = $state<HTMLElement>();

  $effect(() => {
    dialog.showModal();
    void reference.loadEnemies();
    return () => dialog.close();
  });

  const pages: Hit[] = (["account", "endgame", "collection", "system"] as const).flatMap((g) =>
    menu(g).map((p) => ({ key: p, title: pageTitle(p), hint: app.prefs.plainNames ? "Page" : route(p).plain, page: p, params: {}, icon: route(p).icon })),
  );
  const places: Hit[] = [
    ...(Object.entries(modeNames) as [Mode, string][]).map(([mode, title]) => ({ key: mode, title, hint: "Boss et simulation", page: "simulation" as Page, params: { mode }, icon: "boss" as IconName })),
    ...settingsTabs.map((t) => ({ key: `r-${t.id}`, title: t.label, hint: "Réglages", page: "settings" as Page, params: { tab: t.id }, icon: t.icon as IconName })),
  ];

  const hits = $derived.by((): Hit[] => {
    const q = flat(query);
    if (!q) return pages;
    const characters = [...catalogue.characters.values()]
      .filter((c) => (c.id < 8000 || (c.id % 2 === 1) === (app.prefs.trailblazer === "M")) && matches(q, c.id, characterName(c)))
      // Les noms qui commencent par la recherche d'abord.
      .sort((a, b) => Number(flat(characterName(b)).startsWith(q)) - Number(flat(characterName(a)).startsWith(q)) || b.rarity - a.rarity || b.id - a.id)
      .slice(0, 8)
      .map((c): Hit => ({ key: `c${c.id}`, title: characterName(c), hint: `${catalogue.elements.get(c.element)?.name}, ${catalogue.paths.get(c.path)?.text}`, page: "character", params: { id: String(c.id) }, image: c.icon }));
    const found = [...pages, ...places].filter((p) => flat(`${p.title} ${route(p.page).plain}`).includes(q));
    const foes = (reference.enemies?.ennemis ?? [])
      .filter((e) => flat(`${enemyName(e)} ${e.en}`).includes(q))
      .sort((a, b) => b.rang - a.rang)
      .slice(0, 5)
      .map((e): Hit => ({ key: `e${e.id}`, title: enemyName(e), hint: rankNames[e.rang], page: "enemies", params: { foe: String(e.id) }, icon: "boss" }));
    return [...characters, ...found, ...foes].slice(0, 14);
  });

  function open(h: Hit | undefined) {
    if (!h) return;
    onclose();
    void app.go(h.page, h.params);
  }

  function onkeydown(e: KeyboardEvent) {
    const step = e.key === "ArrowDown" ? 1 : e.key === "ArrowUp" ? -1 : 0;
    if (step && hits.length) {
      e.preventDefault();
      at = (at + step + hits.length) % hits.length;
      list?.children[at]?.scrollIntoView({ block: "nearest" });
    } else if (e.key === "Enter") {
      e.preventDefault();
      open(hits[at]);
    }
  }
</script>

<dialog bind:this={dialog} {onclose} aria-label="Recherche rapide" onpointerdown={(e) => e.target === dialog && onclose()}>
  <div class="box">
    <label class="field-row">
      <Icon name="search" size={20} />
      <!-- svelte-ignore a11y_autofocus (la fenêtre ne sert qu'à écrire ici) -->
      <input autofocus role="combobox" aria-expanded="true" aria-controls="quick-hits" aria-activedescendant={hits[at] ? `quick-${at}` : undefined}
        placeholder="Un personnage, un ennemi, une page…" aria-label="Rechercher partout" spellcheck="false" bind:value={query} oninput={() => (at = 0)} {onkeydown} />
    </label>
    {#if hits.length}
      <ul id="quick-hits" role="listbox" aria-label="Résultats" bind:this={list}>
        {#each hits as h, i (h.key)}
          <!-- svelte-ignore a11y_click_events_have_key_events (les flèches et Entrée sont gérées par le champ) -->
          <li id="quick-{i}" role="option" aria-selected={i === at} onpointermove={() => (at = i)} onclick={() => open(h)}>
            <span class="pic">{#if h.image}<GameImage path={h.image} alt="" size={34} round bare />{:else}<Icon name={h.icon ?? "right"} size={19} />{/if}</span>
            <span class="grow">{h.title}</span>
            <span class="small dim">{h.hint}</span>
          </li>
        {/each}
      </ul>
    {:else}
      <p class="none dim">Rien ne correspond à « {query.trim()} ».</p>
    {/if}
    <p class="keys small dim"><span><kbd>↑</kbd> <kbd>↓</kbd> choisir</span><span><kbd>Entrée</kbd> ouvrir</span><span><kbd>Échap</kbd> fermer</span></p>
  </div>
</dialog>

<style>
  dialog { margin: 12vh auto auto; padding: 0; border: none; background: none; color: var(--text); width: min(620px, calc(100vw - 48px)); overflow: visible; }
  dialog::backdrop { background: rgb(4 6 12 / 0.55); animation: veil var(--speed) both; }
  @keyframes veil { from { opacity: 0; } }
  .box {
    background: var(--panel-strong);
    border: 1px solid var(--line);
    border-radius: var(--radius);
    corner-shape: var(--corner);
    box-shadow: var(--shadow);
    overflow: hidden;
    animation: drop calc(var(--speed) * 1.4) var(--ease) both;
  }
  @keyframes drop { from { opacity: 0; transform: translateY(-10px) scale(0.985); } }
  .field-row { display: flex; gap: var(--s3); padding: var(--s3) var(--s4); border-bottom: 1px solid var(--edge); color: var(--text-dim); }
  input, input:hover, input:focus { flex: 1; background: none; border: none; outline: none; padding: 0; font-size: 1.15rem; min-height: 2.4rem; }
  ul { list-style: none; margin: 0; padding: var(--s2); max-height: 52vh; overflow-y: auto; }
  li { display: flex; align-items: center; gap: var(--s3); padding: var(--s2) var(--s3); min-height: 2.9rem; border-radius: var(--radius-s); corner-shape: var(--corner); cursor: pointer; }
  li[aria-selected="true"] { background: var(--fill-strong); }
  li[aria-selected="true"] .pic { color: var(--accent); }
  .pic { width: 34px; display: grid; place-items: center; line-height: 0; }
  .none { padding: var(--s5) var(--s4); text-align: center; }
  .keys { display: flex; gap: var(--s4); padding: var(--s2) var(--s4) var(--s3); border-top: 1px solid var(--edge); }
</style>
