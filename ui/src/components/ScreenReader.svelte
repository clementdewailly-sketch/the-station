<script lang="ts">
  // Panneau de la lecture à l'écran : mise en route, état en direct, aide.
  import { api, inTauri } from "../lib/api";
  import { app, catalogue } from "../lib/store.svelte";
  import { characterName, slotNames } from "../lib/format";

  const s = $derived(app.screen);
  const last = $derived(s?.last_character ? catalogue.characters.get(s.last_character) : undefined);
  const parts = $derived(new Set(s?.parts ?? []));
  const steps = [
    { part: "summary", label: "Niveau et stats" },
    { part: "light_cone", label: "Cône" },
    ...Object.entries(slotNames).map(([slot, label]) => ({ part: `relic:${slot}`, label })),
    { part: "traces", label: "Traces" },
    { part: "eidolon", label: "Eidolons" },
  ];

  const phase = $derived.by(() => {
    switch (s?.phase) {
      case "loading": return "Préparation de la lecture…";
      case "no_game": return "En attente de Star Rail : lance le jeu.";
      case "hidden": return "Star Rail est réduit ou recouvert : reviens dans le jeu pour reprendre.";
      case "black": return "L'image du jeu est noire. Dans les réglages graphiques du jeu, choisis un mode fenêtré.";
      case "watching": return s.character_id ? `Lecture de la fiche de ${characterName(catalogue.characters.get(s.character_id))}…` : "Prêt : ouvre la fiche d'un personnage dans le jeu.";
      case "error": return `Lecture arrêtée : ${s.message ?? "erreur inconnue"}. Nouvel essai automatique.`;
      default: return "";
    }
  });

  async function enable(on: boolean) {
    await app.run(() => api.settingSet("screen.enabled", on ? "1" : "0"));
    if (!inTauri) app.screen = await api.screenStatus();
  }

  async function isTrailblazer(name: string) {
    await app.run(async () => {
      const known: string[] = JSON.parse((await api.settingGet("screen.nicknames")) ?? "[]");
      await api.settingSet("screen.nicknames", JSON.stringify([...known, name]));
    }, `${name} est ton Pionnier.`);
  }

  async function addAccount(uid: string) {
    await app.run(() => api.accountAdd(uid), "Compte ajouté : les lectures en attente vont y être rangées.");
    await app.refreshAccounts();
  }

  async function openSamples() {
    await app.run(async () => {
      const dir = await api.screenSamplesDir();
      if (inTauri) await (await import("@tauri-apps/plugin-opener")).openPath(dir);
    });
  }
</script>

{#if s?.supported}
  <section class="panel stack reader" class:on={s.phase !== "off"}>
    <div class="row">
      <h2 class="grow">Lecture à l'écran</h2>
      {#if s.phase === "off"}
        <button class="primary" onclick={() => enable(true)}>Activer</button>
      {:else}
        <button onclick={() => enable(false)}>Arrêter</button>
      {/if}
    </div>

    {#if s.phase === "off"}
      <p>
        Quand tu regardes la fiche d'un personnage dans Star Rail, The Station lit ses stats, son cône, ses reliques et ses traces,
        puis met à jour son build. Tes équipes et tes résultats de fin de jeu sont notés aussi.
      </p>
      <p class="small dim">
        L'app regarde seulement l'image de la fenêtre du jeu, comme une capture d'écran. Elle ne touche pas au jeu, ne garde aucune image et n'envoie rien.
      </p>
    {:else}
      <p role="status"><strong>{phase}</strong></p>

      {#if s.unknown_uid}
        <div class="row notice">
          <span class="grow">Le jeu affiche le compte <span class="num">{s.unknown_uid}</span>, absent de l'app. Rien n'est enregistré tant qu'il n'est pas ajouté.</span>
          <button class="primary" onclick={() => addAccount(s.unknown_uid!)}>Ajouter ce compte</button>
        </div>
      {:else if !s.account_id && s.last_character}
        <p class="notice">Ajoute ton compte ci-dessus pour enregistrer ce qui est lu.</p>
      {/if}
      {#if s.unknown_name}
        <div class="row notice">
          <span class="grow">« {s.unknown_name.name} » n'est pas un nom de personnage connu. Est-ce le pseudo de ton Pionnier ?</span>
          <button class="primary" onclick={() => isTrailblazer(s.unknown_name!.name)}>Oui, c'est mon Pionnier</button>
        </div>
      {/if}

      {#if last}
        <div class="stack" style="gap: var(--s2)">
          <p>Lu sur <strong>{characterName(last)}</strong> :</p>
          <ul class="parts">
            {#each steps as st (st.part)}
              <li class="tag" class:ok={parts.has(st.part)}>{parts.has(st.part) ? "✓" : "○"} {st.label}</li>
            {/each}
          </ul>
          {#if s.needs_summary}<p class="notice">Personnage nouveau dans l'app : passe par son onglet Détails pour l'ajouter.</p>{/if}
        </div>
      {/if}

      <details>
        <summary>Bien se faire lire</summary>
        <ol>
          <li>Commence par l'onglet Détails du personnage, puis le cône, les reliques, les traces et les eidolons.</li>
          <li>Laisse chaque écran affiché une à deux secondes, sans le recouvrir. Pour les reliques, clique sur chacune.</li>
          <li>Ton équipe est lue pendant l'exploration, grâce aux quatre noms affichés à droite. Pour la relier à un résultat de fin de jeu, attends deux secondes avant d'engager chaque combat.</li>
          <li>Seul ce que le personnage porte est retenu : tu peux parcourir ton inventaire sans rien changer.</li>
        </ol>
      </details>
      <details>
        <summary>Quelque chose est mal lu ?</summary>
        <p class="small">
          Prends des captures de test : l'app enregistre les 12 prochains écrans différents du jeu dans un dossier de cet ordinateur, sans rien envoyer.
          Transmets-les à Claude pour corriger la lecture. Ton UID et ton pseudo peuvent y être visibles.
        </p>
        <div class="row">
          <button disabled={s.samples_left > 0} onclick={() => app.run(() => api.screenSamples())}>
            {s.samples_left > 0 ? `Encore ${s.samples_left} capture(s) à prendre` : "Prendre des captures de test"}
          </button>
          <button onclick={openSamples}>Ouvrir le dossier</button>
        </div>
      </details>
    {/if}
  </section>
{/if}

<style>
  .reader { margin-top: var(--s4); }
  .reader.on { border-color: var(--accent); }
  .parts { list-style: none; margin: 0; padding: 0; display: flex; flex-wrap: wrap; gap: var(--s2); }
  .notice { border-left: 3px solid var(--accent); background: var(--accent-soft); padding: var(--s2) var(--s3); }
  details summary { cursor: pointer; color: var(--text-dim); }
  details ol { margin: var(--s2) 0 0; padding-left: 1.2rem; }
  details p { margin: var(--s2) 0; }
</style>
