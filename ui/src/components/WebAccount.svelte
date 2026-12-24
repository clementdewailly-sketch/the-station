<script lang="ts">
  // Version web : reprendre les données du PC, et installer l'app sur l'iPhone.
  import { app } from "../lib/store.svelte";
  import { ask, openFile, saveFile } from "../lib/dialogs";
  import { api } from "../lib/api";
  import { restore } from "../lib/web/core";
  import { installed, isIos } from "../lib/web/update";
  import Icon from "./Icon.svelte";

  let busy = $state(false);

  async function bring() {
    const file = await openFile("Sauvegarde", ["sqlite"], "Sauvegarde de The Station");
    if (!file) return;
    if (app.accounts.length && !(await ask("Remplacer tout ce qui est enregistré ici (comptes, personnages, résultats, réglages) par la sauvegarde choisie ?"))) return;
    busy = true;
    // Rechargement complet : thème, réglages et comptes viennent de la sauvegarde.
    if (await app.run(async () => (await restore(file), true))) setTimeout(() => location.reload(), 400);
    else busy = false;
  }
  async function keep() {
    const name = await saveFile("Sauvegarde", `the-station-${new Date().toISOString().slice(0, 10)}.sqlite`, ["sqlite"], "Sauvegarde");
    if (name) await app.run(() => api.backupSave(name));
  }
</script>

<div class="stack all">
  <section class="panel stack">
    <h2>Mes données du PC</h2>
    <ol>
      <li>Sur ton PC, ouvre The Station, puis Réglages, et enregistre une sauvegarde.</li>
      <li>Envoie-toi le fichier : iCloud Drive, mail, message…</li>
      <li>Ici, choisis ce fichier.</li>
    </ol>
    <div class="row">
      <button class="primary" disabled={busy} onclick={bring}><Icon name="upload" size={17} />{busy ? "Import en cours…" : "Choisir la sauvegarde"}</button>
      <button disabled={busy} onclick={keep}><Icon name="download" size={17} />Sauvegarder ce qui est ici</button>
    </div>
    <p class="small dim">La lecture de la vitrine et la lecture à l'écran n'existent que sur PC. Tes données restent dans ce navigateur : rien n'est envoyé en ligne, et les deux appareils ne se synchronisent pas tout seuls.</p>
  </section>

  {#if !installed()}
    <section class="panel stack">
      <h2>Installer l'app</h2>
      {#if isIos()}
        <p>Dans Safari, touche le bouton Partager <Icon name="upload" size={16} />, puis « Sur l'écran d'accueil ».</p>
        <p class="small dim">Fais-le avant d'importer tes données : l'app installée a son propre espace, et l'iPhone peut effacer celui d'une simple page après quelques jours sans visite.</p>
      {:else}
        <p>Dans le menu du navigateur, choisis « Installer l'application » ou « Ajouter à l'écran d'accueil ».</p>
      {/if}
    </section>
  {/if}
</div>

<style>
  .all { gap: var(--s4); margin-top: var(--s4); }
  ol { margin: 0; padding-left: 1.3em; display: flex; flex-direction: column; gap: var(--s1); }
</style>
