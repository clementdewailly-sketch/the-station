<script lang="ts">
  // Menu du téléphone : quatre pages sous le pouce, le reste derrière « Plus ».
  import { app } from "../lib/store.svelte";
  import { pageTitle } from "../lib/format";
  import { route, type Page } from "../lib/routes";
  import { glide } from "../lib/glide";
  import Icon from "./Icon.svelte";
  import Modal from "./Modal.svelte";

  let { pages, current }: { pages: Page[]; current: Page } = $props();
  const first: Page[] = ["home", "roster", "simulation", "endgame"];
  const short: Partial<Record<Page, string>> = { simulation: "Simulation", roster: "Persos" };
  const main = $derived(first.filter((p) => pages.includes(p)));
  const rest = $derived(pages.filter((p) => !main.includes(p)));
  let more = $state(false);

  function open(p: Page) {
    more = false;
    void app.go(p);
  }
</script>

<nav aria-label="Navigation principale" {@attach glide([current, main.length])}>
  {#each main as p (p)}
    <button class="stop" data-active={current === p} aria-current={current === p ? "page" : undefined} aria-label={pageTitle(p)} onclick={() => open(p)}>
      <Icon name={route(p).icon} size={22} /><span>{short[p] ?? route(p).plain}</span>
    </button>
  {/each}
  <button class="stop" data-active={rest.includes(current)} aria-haspopup="dialog" onclick={() => (more = true)}><Icon name="more" size={22} /><span>Plus</span></button>
</nav>

{#if more}
  <Modal title="Toutes les pages" onclose={() => (more = false)}>
    <div class="list">
      {#each rest as p (p)}
        <button class="ghost" aria-current={current === p ? "page" : undefined} onclick={() => open(p)}><Icon name={route(p).icon} size={22} />{pageTitle(p)}</button>
      {/each}
    </div>
    {#if app.accounts.length > 1}
      <label class="field"><span>Compte affiché</span>
        <select value={app.account?.id ?? ""} onchange={(e) => app.savePrefs({ activeAccount: e.currentTarget.value }).then(() => app.revision++)}>
          {#each app.accounts as a (a.id)}<option value={a.id}>{a.nickname || a.uid}</option>{/each}
        </select>
      </label>
    {/if}
  </Modal>
{/if}

<style>
  nav { position: relative; flex: none; display: flex; padding: 6px 6px calc(6px + env(safe-area-inset-bottom)); background: var(--panel-strong); border-top: 1px solid var(--edge); }
  /* Le même repère que sur le rail du PC, posé en haut de la barre. */
  nav::after { content: ""; position: absolute; left: 0; top: -2px; height: 4px; width: calc(var(--gw, 0px) - 28px); transform: translateX(calc(var(--gx, 0px) + 14px)); background: var(--accent); border-radius: 4px; transition: transform var(--glide), width var(--glide); }
  .stop { flex: 1 1 0; min-width: 0; flex-direction: column; gap: 2px; min-height: 48px; padding: 4px 2px; background: none; color: var(--text-dim); font-size: 0.75rem; border-radius: var(--radius-s); }
  .stop[data-active="true"] { color: var(--text); font-weight: 600; }
  .stop[data-active="true"] :global(svg) { color: var(--accent); }
  .list { display: flex; flex-direction: column; margin: 0 calc(var(--s2) * -1); }
  .list button { justify-content: flex-start; min-height: 3rem; gap: var(--s3); font-size: 1.05rem; }
  .list [aria-current] { color: var(--accent); }
</style>
