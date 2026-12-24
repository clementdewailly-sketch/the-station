<script lang="ts">
  // Ouvrir un lien reçu, et retrouver les précédents.
  import { app } from "../../lib/store.svelte";
  import { date } from "../../lib/format";
  import { forget, received, type Received } from "../../lib/share/make";
  import { findCode } from "../../lib/share/snapshot";
  import Icon from "../Icon.svelte";

  let pasted = $state("");
  let list = $state.raw<Received[]>([]);
  const code = $derived(findCode(pasted));
  void received().then((r) => (list = r));

  function submit(e: Event) {
    e.preventDefault();
    if (code) void app.go("shared", { code });
  }
  async function remove(r: Received) {
    await app.run(() => forget(r.code));
    list = await received();
  }
</script>

<section class="panel stack">
  <h2>Partages reçus</h2>
  <form class="row" onsubmit={submit}>
    <label class="field grow">
      <span>Lien reçu d'un ami (build, équipe, résultat, simulation ou personnages)</span>
      <input placeholder="Colle le lien ici" bind:value={pasted} autocomplete="off" spellcheck="false" />
    </label>
    <button type="submit" style="align-self: end" disabled={!code}>Ouvrir</button>
  </form>
  {#if pasted.trim() && !code}<p class="small dim">Ce texte ne contient pas de lien de The Station.</p>{/if}
  {#if list.length}
    <ul>
      {#each list as r (r.code)}
        <li class="row">
          <button class="ghost grow one" onclick={() => app.go("shared", { code: r.code })}><span class="grow">{r.title}</span><span class="small dim">{r.by ? `${r.by}, ` : ""}{date(r.at)}</span></button>
          <button class="ghost icon-only" title="Retirer de la liste" aria-label="Retirer {r.title} de la liste" onclick={() => remove(r)}><Icon name="delete" size={16} /></button>
        </li>
      {/each}
    </ul>
  {/if}
</section>

<style>
  ul { list-style: none; margin: 0; padding: 0; }
  li { flex-wrap: nowrap; gap: var(--s1); }
  .one { justify-content: flex-start; text-align: left; gap: var(--s2); border-radius: var(--radius-s); font-weight: 400; flex-wrap: wrap; }
</style>
