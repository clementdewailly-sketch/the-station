<script lang="ts">
  // Connexion au compte HoYoLAB : avertissement, lecture, déconnexion.
  import { api } from "../lib/api";
  import { app } from "../lib/store.svelte";
  import { ago } from "../lib/format";
  import { ask } from "../lib/dialogs";
  import LiveNote from "./LiveNote.svelte";
  import Modal from "./Modal.svelte";

  const s = $derived(app.hoyolab);
  let asking = $state(false);
  let accepted = $state(false);
  let renew = $state(false);
  let now = $state(Date.now() / 1000);
  $effect(() => {
    const t = setInterval(() => (now = Date.now() / 1000), 15_000);
    return () => clearInterval(t);
  });
  const wait = $derived(s ? Math.max(0, Math.ceil((s.next_at - now) / 60)) : 0);

  const pages: Record<string, string> = {
    note: "énergie", index: "nombre de succès", "avatar/info": "personnages", challenge: "Mémoire du chaos", challenge_story: "Pure fiction",
    challenge_boss: "Ombre de l'apocalypse", challenge_peak: "Arbitrage d'anomalie",
    achievements: "succès", warps: "vœux", tools: "succès et vœux", chests: "coffres de la carte",
  };
  /** Ce qui a arrêté la lecture, puis quoi faire. */
  const problems: Record<string, string> = {
    expired: "HoYoLAB a mis fin à la connexion. Connecte-toi de nouveau pour continuer.",
    check: "HoYoLAB demande un contrôle. L'app ne le passe pas à ta place : ouvre la page, réponds au contrôle, puis ferme la fenêtre. Plus rien n'est lu d'ici là.",
    too_many: "HoYoLAB trouve qu'il y a eu trop de demandes aujourd'hui. Attends demain avant de relire.",
    network: "HoYoLAB n'a pas répondu. Vérifie ta connexion internet et réessaie plus tard.",
    no_role: "Aucun compte Star Rail n'est lié à ce compte HoYoLAB.",
    refused: "HoYoLAB a refusé la demande.",
    hidden: "HoYoLAB ne montre pas ces données.",
    failed: "La lecture s'est arrêtée sur une erreur inattendue. Copie le diagnostic ci-dessous et transmets-le à Claude.",
  };
  const problem = $derived(s?.problem ? (problems[s.problem] ?? problems.failed) : "");
  /** Succès et vœux ont leur propre accès, que HoYoLAB referme après deux jours. */
  const tools = ["achievements", "warps", "tools"];
  const closed = $derived(!!s?.connected && !s.tools && !s.reading);
  const missing = $derived((s?.report?.missing ?? []).filter(([page, code]) => code !== s?.problem && !(closed && tools.includes(page))));
  const energyHidden = $derived(missing.some(([page, code]) => page === "note" && code === "hidden"));

  const steps = {
    "": "Connexion à HoYoLAB…",
    tools: "Lecture de tes succès et de tes vœux…",
    account: "Lecture de tes personnages et de tes résultats de fin de jeu : environ une minute.",
    retry: "HoYoLAB n'a pas encore donné tes succès ou tes vœux : nouvel essai automatique dans quelques secondes.",
    chests: "Lecture de tes coffres, zone par zone : deux ou trois minutes. Le reste est déjà à jour.",
  };

  const read = $derived.by(() => {
    const r = s?.report;
    if (!r) return "";
    const some = (n: number, one: string, many: string) => (n ? [`${n} ${n > 1 ? many : one}`] : []);
    return [
      ...some(r.added, "personnage ajouté", "personnages ajoutés"),
      ...some(r.updated, "personnage mis à jour", "personnages mis à jour"),
      ...some(r.runs, "résultat de fin de jeu", "résultats de fin de jeu"),
      ...some(r.achievements, "succès coché", "succès cochés"),
      ...some(r.chests, "coffre de plus sur la carte", "coffres de plus sur la carte"),
      ...(r.warps ? ["vœux à jour"] : []),
    ].join(", ") || "rien de nouveau";
  });

  const connect = (check: boolean) => app.run(() => api.hoyolabOpen(check, renew));
  const propose = () => ((accepted = false), (renew = s?.renew ?? false), (asking = true));
  function accept() {
    asking = false;
    void connect(false);
  }
  async function disconnect() {
    if (!(await ask("Se déconnecter de HoYoLAB ? La connexion gardée sur ce PC est effacée. Les personnages et les résultats déjà lus restent dans l'app."))) return;
    await app.run(() => api.hoyolabDisconnect(), "Déconnecté : la connexion à HoYoLAB est effacée de ce PC.");
  }
  const copyDiagnostic = () =>
    app.run(async () => navigator.clipboard.writeText(await api.hoyolabDiagnostic()), "Diagnostic copié : colle-le dans la conversation avec Claude.");
</script>

{#if s?.supported}
  <section class="panel stack hoyolab" class:on={s.connected}>
    <div class="row">
      <h2 class="grow">Compte HoYoLAB</h2>
      {#if s.connected}
        {#if s.problem === "check"}<button class="primary" disabled={s.waiting} onclick={() => connect(true)}>Ouvrir HoYoLAB</button>
        {:else}<button class="primary" disabled={s.reading || s.waiting || wait > 0} onclick={() => app.run(() => api.hoyolabRead(false))}>
          {s.reading ? "Lecture en cours…" : wait > 0 ? `Relire dans ${wait} min` : "Relire maintenant"}
        </button>{/if}
        <button onclick={disconnect}>Se déconnecter</button>
      {:else}
        <button class="primary" disabled={s.waiting} onclick={propose}>{s.problem === "expired" ? "Se reconnecter…" : "Se connecter…"}</button>
      {/if}
    </div>

    <div class="stack" role="status">
      {#if s.waiting}
        <p class="notice">{s.problem === "check" ? "Réponds au contrôle dans la fenêtre HoYoLAB, puis ferme-la : la lecture reprendra." : "Connecte-toi dans la fenêtre HoYoLAB : elle se ferme seule ensuite, et la lecture commence."}</p>
      {:else if problem}
        <p class="notice">{problem}</p>
      {/if}
      {#if s.reading}<p class="small">{steps[s.step]}</p>{/if}
      {#if s.connected && !s.reading && s.read_at}<p class="small dim">Dernière lecture {ago(s.read_at)}{read ? ` : ${read}` : ""}.</p>{/if}
    </div>

    {#if s.connected}
      <LiveNote full />
      {#if closed && s.read_at && !s.waiting}
        <div class="notice row">
          <p class="grow">Pour lire tes succès et tes vœux, HoYoLAB demande une nouvelle connexion. Le reste continue de se mettre à jour.</p>
          <button onclick={propose}>Se reconnecter…</button>
        </div>
      {/if}
      {#if energyHidden}
        <p class="notice small">Ton énergie n'est pas visible : dans HoYoLAB, page « Chroniques de combat », réglages, active les notes en temps réel. L'app ne change pas ce réglage à ta place.</p>
      {/if}
      {#if missing.length && !energyHidden}
        <p class="small dim">Pas pu être lu : {missing.map(([page]) => pages[page] ?? page).join(", ")}. Ce qui était déjà dans l'app n'a pas changé.</p>
      {/if}
      <label><input type="checkbox" checked={s.auto} onchange={(e) => app.run(() => api.hoyolabAuto(e.currentTarget.checked))} /> Relire à l'ouverture de l'app, au plus deux fois par jour</label>
      <details>
        <summary>Quelque chose manque ou est faux ?</summary>
        <p class="small">Le diagnostic décrit la forme des dernières réponses de HoYoLAB, sans ta connexion, ton UID ni ton pseudo.</p>
        <button onclick={copyDiagnostic}>Copier le diagnostic</button>
      </details>
    {:else if !s.waiting}
      <p>Tous tes personnages avec leur équipement, tes résultats de fin de jeu avec les équipes jouées, tes succès, tes 5★ et ta pitié, tes coffres ouverts dans chaque zone, ton énergie : sans ouvrir chaque fiche dans le jeu.</p>
      <p class="small dim">Accès non officiel : lis l'avertissement avant de te connecter.</p>
    {/if}
  </section>
{/if}

{#if asking}
  <Modal title="Se connecter à HoYoLAB" onclose={() => (asking = false)}>
    <p>Une fenêtre ouvre le vrai site de HoYoLAB, où tu te connectes toi-même. The Station ne lit pas ton mot de passe.</p>
    <div class="notice">
      <strong>Risque pour ton compte</strong>
      <p>
        HoYoverse ne propose pas d'accès officiel à ces données pour les autres apps. The Station les demande comme le ferait la page de HoYoLAB. Beaucoup d'outils de
        joueurs procèdent ainsi, mais le risque pour ton compte n'est pas nul et personne ne peut garantir le contraire.
      </p>
    </div>
    <ul>
      <li>Lecture seule : aucun pointage quotidien, aucun code, aucun réglage modifié.</li>
      <li>Peu de demandes : au plus deux lectures automatiques par jour, et une pause au premier contrôle demandé.</li>
      <li>Ta connexion reste sur ce PC, chiffrée par Windows. Elle ne part ni dans tes sauvegardes, ni dans la synchro, ni dans un partage.</li>
      <li>Tu peux te déconnecter à tout moment, ce qui l'efface. Changer ton mot de passe HoYoverse la rend aussi inutilisable.</li>
    </ul>
    <label class="renew">
      <input type="checkbox" bind:checked={renew} />
      <span>Garder l'accès à mes succès et à mes vœux
        <span class="small dim">Sans cette case, il faut te reconnecter tous les deux jours environ pour les relire. Avec elle, The Station garde aussi, chiffré sur ce PC, un jeton qui donne plus de droits sur ton compte HoYoLAB. L'app ne s'en sert que pour lire ces succès et ces vœux, et tes coffres si HoYoLAB l'exige, mais un logiciel malveillant sur ton PC pourrait en faire plus.</span>
      </span>
    </label>
    <label><input type="checkbox" bind:checked={accepted} /> J'ai compris le risque et je veux connecter mon compte</label>
    <div class="row">
      <span class="grow"></span>
      <button onclick={() => (asking = false)}>Annuler</button>
      <button class="primary" disabled={!accepted} onclick={accept}>Ouvrir HoYoLAB</button>
    </div>
  </Modal>
{/if}

<style>
  .hoyolab { margin-top: var(--s4); }
  .hoyolab.on { border-color: color-mix(in srgb, var(--ok) 45%, transparent); }
  ul { margin: 0; padding-left: 1.2rem; display: flex; flex-direction: column; gap: var(--s2); }
  .renew { align-items: flex-start; }
  .renew input { flex: none; margin-top: 0.2rem; }
  .renew .small { display: block; margin-top: var(--s1); }
  details p { margin: var(--s2) 0; }
</style>
