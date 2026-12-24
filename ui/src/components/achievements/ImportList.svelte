<script lang="ts">
  // Coche d'un coup les succès trouvés dans un fichier ou une liste collée.
  import { api } from "../../lib/api";
  import { recognise, type Ach } from "../../lib/achievements.svelte";
  import { openFile } from "../../lib/dialogs";
  import { app } from "../../lib/store.svelte";
  import Icon from "../Icon.svelte";
  import Modal from "../Modal.svelte";

  let { list, done, onadd, onclose }: { list: Ach[]; done: Map<number, number>; onadd: (ids: number[]) => void; onclose: () => void } = $props();
  let text = $state("");
  const found = $derived(text.trim() ? recognise(text, list) : null);
  const fresh = $derived(found?.ids.filter((id) => !done.has(id)) ?? []);

  async function pick() {
    const path = await openFile("Choisir une liste de succès", ["json", "txt"], "Liste de succès");
    if (path) text = (await app.run(() => api.textRead(path))) ?? text;
  }
</script>

<Modal title="Importer des succès" {onclose}>
  <p class="dim">Choisis le fichier <code>.json</code> d'un autre outil de suivi, ou colle les titres des succès obtenus, un par ligne, en français ou en anglais.</p>
  <div class="row"><button onclick={pick}><Icon name="upload" size={16} />Choisir un fichier</button></div>
  <textarea rows="9" bind:value={text} aria-label="Liste de succès" placeholder="Ever-Burning Amber&#10;Appels du destin (I)"></textarea>
  {#if found}
    <p><strong class="num">{found.ids.length}</strong> succès reconnus, dont <strong class="num">{fresh.length}</strong> pas encore cochés.</p>
    {#if found.unknown.length}<p class="small dim">Lignes ignorées ({found.unknown.length}), titre inconnu ou porté par plusieurs succès : {found.unknown.slice(0, 4).join(" ; ")}{found.unknown.length > 4 ? "…" : ""}</p>{/if}
  {/if}
  <div class="row end">
    <button onclick={onclose}>Annuler</button>
    <button class="primary" disabled={!fresh.length} onclick={() => { onadd(fresh); onclose(); }}>Cocher {fresh.length || ""}</button>
  </div>
</Modal>

<style>
  textarea { width: 100%; resize: vertical; }
  .end { justify-content: flex-end; }
</style>
