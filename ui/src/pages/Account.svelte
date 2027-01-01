<script lang="ts">
  import { api, inWeb } from "../lib/api";
  import { app } from "../lib/store.svelte";
  import { ago, pageTitle, plural } from "../lib/format";
  import { ask } from "../lib/dialogs";
  import AccountOverview from "../components/AccountOverview.svelte";
  import HoyolabPanel from "../components/HoyolabPanel.svelte";
  import Icon from "../components/Icon.svelte";
  import PageHeader from "../components/PageHeader.svelte";
  import ReceivedLinks from "../components/share/ReceivedLinks.svelte";
  import ScreenReader from "../components/ScreenReader.svelte";
  import Term from "../components/Term.svelte";

  let uid = $state("");
  let busy = $state(false);
  let now = $state(Math.floor(Date.now() / 1000));

  $effect(() => {
    const t = setInterval(() => (now = Math.floor(Date.now() / 1000)), 1000);
    return () => clearInterval(t);
  });

  async function addAccount(e: Event) {
    e.preventDefault();
    busy = true;
    const acc = await app.run(() => api.accountAdd(uid.trim()));
    if (acc) {
      await app.savePrefs({ activeAccount: acc.id });
      await app.refreshAccounts();
      uid = "";
      if (!inWeb) await importShowcase();
    }
    busy = false;
  }

  async function importShowcase() {
    const acc = app.account;
    if (!acc) return;
    busy = true;
    const r = await app.run(() => api.importShowcase(acc.id));
    if (r) {
      const { added, updated, relics, skipped } = r.report;
      let msg = `Vitrine lue : ${plural(added, "personnage")} ajouté${added > 1 ? "s" : ""}, ${updated} mis à jour, ${plural(relics, "relique")}.`;
      if (skipped) msg += skipped > 1 ? ` ${skipped} éléments trop récents pour le catalogue ont été ignorés.` : " Un élément trop récent pour le catalogue a été ignoré.";
      app.toast("ok", msg);
      await app.refreshAccounts();
    }
    busy = false;
  }

  let renaming = $state(false);
  let newName = $state("");

  function startRename() {
    newName = app.account?.nickname ?? "";
    renaming = true;
  }

  async function rename(e: Event) {
    e.preventDefault();
    const acc = app.account;
    if (!acc) return;
    await app.run(() => api.accountRename(acc.id, newName));
    renaming = false;
    await app.refreshAccounts();
  }

  async function remove() {
    const acc = app.account;
    if (!acc) return;
    const ok = await ask(
      `Supprimer le compte ${acc.nickname || acc.uid} et toutes ses données (personnages, vœux, succès) de cet ordinateur ? Cette action est définitive.`,
    );
    if (!ok) return;
    await app.run(() => api.accountDelete(acc.id), "Compte supprimé.");
    await app.savePrefs({ activeAccount: "" });
    await app.refreshAccounts();
  }

  const wait = $derived(app.account?.showcase_next_at ? Math.max(0, app.account.showcase_next_at - now) : 0);
</script>

<PageHeader title={pageTitle("account")}>{#if inWeb}Ton compte, et de quoi y mettre les données de ton PC.{:else}Ton compte, et les façons d'y ajouter tes personnages : ta <Term word="Vitrine" />, HoYoLAB ou la lecture à l'écran.{/if}</PageHeader>

<section class="panel stack accounts">
  {#if app.account}
    {@const acc = app.account}
    <div class="row">
      <div class="grow stack" style="gap: 2px">
        {#if renaming}
          <form class="row" onsubmit={rename}>
            <input aria-label="Nom du compte" bind:value={newName} maxlength="40" />
            <button type="submit" class="primary">Enregistrer</button>
            <button type="button" onclick={() => (renaming = false)}>Annuler</button>
          </form>
        {:else}
          <h2>{acc.nickname || "Compte sans pseudo"}</h2>
        {/if}
        <p class="dim">
          <Term word="UID" /> <span class="num">{acc.uid}</span> · Serveur {acc.server}
          {#if acc.level} · Niveau de pionnier {acc.level} · Équilibre {acc.world_level}{/if}
          {#if acc.achievement_count} · {acc.achievement_count} succès en jeu{/if}
        </p>
        {#if acc.signature}<p class="small dim">« {acc.signature} »</p>{/if}
      </div>
      <div class="row">
        {#if !inWeb}<button class="primary" disabled={busy || wait > 0} onclick={importShowcase}>
          {wait > 0 ? `Relire dans ${wait} s` : acc.showcase_at ? "Relire ma vitrine" : "Lire ma vitrine"}
        </button>{/if}
        <button class="icon-only" title="Renommer" aria-label="Renommer le compte" onclick={startRename}><Icon name="edit" size={16} /></button>
        <button class="danger icon-only" title="Supprimer le compte" aria-label="Supprimer le compte" onclick={remove}><Icon name="delete" size={16} /></button>
      </div>
    </div>
    {#if !inWeb}<p class="small dim">
      {#if acc.showcase_at}Vitrine lue {ago(acc.showcase_at)}.{:else}Vitrine jamais lue.{/if}
      Seuls les personnages affichés dans ton profil en jeu sont lisibles ; pour les autres, connecte HoYoLAB, active la lecture à l'écran ou ajoute-les à la main.
    </p>{/if}
  {/if}
  <form class="row" onsubmit={addAccount}>
    <label class="field grow" style="max-width: 360px">
      <span>{app.accounts.length ? "Ajouter un autre compte" : "Ajoute ton compte"} : <Term word="UID" /> (9 ou 10 chiffres)</span>
      <input inputmode="numeric" pattern="[0-9]{'{'}9,10{'}'}" maxlength="10" placeholder="ex. 700123456" bind:value={uid} required />
    </label>
    <button type="submit" class={app.account ? "" : "primary"} style="align-self: end" disabled={busy || !/^\d{9,10}$/.test(uid.trim())}>{inWeb ? "Ajouter" : "Ajouter et lire la vitrine"}</button>
  </form>
</section>

{#if inWeb}{#await import("../components/WebAccount.svelte") then { default: WebAccount }}<WebAccount />{/await}{:else}<HoyolabPanel /><ScreenReader />{/if}

<AccountOverview />
<div class="received"><ReceivedLinks /></div>

<style>
  .received { margin-top: var(--s4); }
  .accounts { gap: var(--s4); }
</style>
