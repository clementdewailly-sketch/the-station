<script lang="ts">
  import { api, type PoolStats, type Pull } from "../lib/api";
  import { app } from "../lib/store.svelte";
  import { pageTitle, plural } from "../lib/format";
  import { openFile, saveFile } from "../lib/dialogs";
  import { jadesLeft, loadDone } from "../lib/achievements.svelte";
  import { warps } from "../lib/warps.svelte";
  import Banners from "../components/warps/Banners.svelte";
  import History from "../components/warps/History.svelte";
  import Plan from "../components/warps/Plan.svelte";
  import Icon from "../components/Icon.svelte";
  import PageHeader from "../components/PageHeader.svelte";
  import Tabs from "../components/Tabs.svelte";
  import Term from "../components/Term.svelte";

  type Tab = "plan" | "who" | "history";
  let stats = $state.raw<PoolStats[]>([]);
  let pulls = $state.raw<Pull[]>([]);
  let left = $state(0);
  let busy = $state(false);
  let loaded = $state(false);
  const tab = $derived((app.params.tab as Tab) || "plan");

  $effect(() => {
    void app.revision;
    const acc = app.account?.id;
    let current = true;
    void app
      .run(() => Promise.all([warps.load(), acc ? api.warps(acc) : { stats: [], pulls: [] }, loadDone(acc)]))
      .then((r) => {
        if (!r || !current) return;
        ({ stats, pulls } = r[1]);
        left = acc ? jadesLeft(r[2]) : 0;
        loaded = true;
      });
    return () => (current = false);
  });

  async function importFile() {
    const path = await openFile("Choisir un fichier d'historique de vœux", ["json"], "Historique SRGF / UIGF");
    if (!path) return;
    busy = true;
    const r = await app.run(() => api.warpsImport(path));
    busy = false;
    if (!r) return;
    for (const f of r) {
      app.toast("ok", `${f.format}, UID ${f.uid} : ${plural(f.report.added, "saut")} ajouté${f.report.added > 1 ? "s" : ""}, ${f.report.already_known} déjà connu${f.report.already_known > 1 ? "s" : ""}.`);
    }
    if (r[0]) await app.savePrefs({ activeAccount: r[0].account.id });
    await app.refreshAccounts();
    app.setParams({ tab: "history" });
  }

  async function exportFile() {
    const acc = app.account;
    if (!acc) return;
    const path = await saveFile("Enregistrer l'historique de vœux", `voeux-${acc.uid}.json`, ["json"], "Historique UIGF v4");
    if (path) await app.run(() => api.warpsExport(acc.id, path), "Historique enregistré, au format UIGF v4.");
  }
</script>

<PageHeader title={pageTitle("warps")}>
  Qui viser, avec quelles chances, et tout ce que tu as déjà tiré.
  {#snippet actions()}
    {#if pulls.length}<button onclick={exportFile}><Icon name="download" />Exporter</button>{/if}
    <button disabled={busy} onclick={importFile}><Icon name="upload" />Importer un historique</button>
  {/snippet}
</PageHeader>

<div class="tabs">
  <Tabs label="Vœux" value={tab} onchange={(t) => app.setParams({ tab: t })} tabs={[
    { id: "plan", label: "Mon plan", icon: "target", note: warps.plan.goals.length ? String(warps.plan.goals.length) : undefined },
    { id: "who", label: "Qui tirer", icon: "warps" },
    { id: "history", label: "Historique", icon: "list" },
  ]} />
</div>

{#if loaded}
  {#if tab === "plan"}<Plan jadesLeft={left} />
  {:else if tab === "who"}<Banners />
  {:else if stats.length}<History {stats} {pulls} />
  {:else}
    <section class="panel stack how">
      <h2>Comment importer ton historique</h2>
      <ol>
        <li>Exporte ton historique de vœux depuis un outil d'export communautaire, au format <Term word="SRGF" /> ou UIGF v4 (un fichier <code>.json</code>).</li>
        <li>Clique sur « Importer un historique » et choisis ce fichier. Le compte correspondant est créé s'il n'existe pas.</li>
        <li>Tu peux réimporter un fichier plus récent à tout moment : les sauts déjà connus ne sont jamais comptés deux fois.</li>
      </ol>
      {#if app.hoyolab?.supported}<p>Plus simple : connecte ton compte HoYoLAB dans « Compte et import ». L'app y lit tes 5★ et ta pitié. Les 3★, les 4★ et les dates ne se trouvent que dans un fichier.</p>{/if}
      <p class="dim">Pas d'historique sous la main ? Saisis simplement ta pitié dans « Mon plan » : les chances se calculent aussi bien.</p>
      <p class="small dim">Dans les deux cas, The Station ne touche jamais au jeu.</p>
    </section>
  {/if}
{/if}

<style>
  .tabs { margin-bottom: var(--s5); }
  .how { max-width: 760px; }
  .how ol { margin: 0; padding-left: 1.2rem; display: flex; flex-direction: column; gap: var(--s2); }
</style>
