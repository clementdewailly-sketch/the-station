<script lang="ts">
  // Version web : reprendre les données du PC, et installer l'app sur l'iPhone.
  import { app } from "../lib/store.svelte";
  import { ask, openFile, saveFile } from "../lib/dialogs";
  import { api } from "../lib/api";
  import { receivedAt, restore, undoReceive } from "../lib/web/core";
  import { ago } from "../lib/format";
  import { installed, isIos } from "../lib/web/update";
  import Icon from "./Icon.svelte";
  import PhoneLink from "./transfer/PhoneLink.svelte";

  let busy = $state(false);
  let last = $state<number | null>(null);
  receivedAt().then((at) => (last = at), () => {});

  async function undo() {
    busy = true;
    if (await app.run(async () => (await undoReceive(), true))) location.reload();
    else busy = false;
  }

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
    <p>Sur l'accueil de l'app du PC, clique sur « Envoyer vers l'iPhone ». Ici, touche « Recevoir du PC » et vise le code affiché. Refais-le quand tu veux : les données d'ici sont remplacées par celles du PC, et ton thème et ton accueil restent.</p>
    <div class="row">
      <PhoneLink kind="primary" />
      {#if last}<button disabled={busy} onclick={undo}><Icon name="undo" size={17} />Revenir aux données d'avant ({ago(Math.floor(last / 1000))})</button>{/if}
    </div>
    <details>
      <summary>Avec un fichier de sauvegarde</summary>
      <p class="small">Sur ton PC, dans Réglages, enregistre une sauvegarde, envoie-toi le fichier (iCloud Drive, mail…), puis choisis-le ici.</p>
      <div class="row">
        <button disabled={busy} onclick={bring}><Icon name="upload" size={17} />{busy ? "Import en cours…" : "Choisir la sauvegarde"}</button>
        <button disabled={busy} onclick={keep}><Icon name="download" size={17} />Sauvegarder ce qui est ici</button>
      </div>
    </details>
    <p class="small dim">La lecture de la vitrine et la lecture à l'écran n'existent que sur PC. Tes données restent dans ce navigateur : rien n'est envoyé en ligne.</p>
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
  details > :global(* + *) { margin-top: var(--s2); }
</style>
