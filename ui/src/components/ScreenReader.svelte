<script lang="ts">
  // Panneau de la lecture à l'écran : mise en route, état en direct, aide.
  import { api, inTauri } from "../lib/api";
  import { app, catalogue } from "../lib/store.svelte";
  import { characterName, slotNames } from "../lib/format";
  import Icon from "./Icon.svelte";
  import Modal from "./Modal.svelte";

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
  const partName = (part: string) => (part === "relics" ? "Reliques" : (steps.find((st) => st.part === part)?.label ?? part));
  const nameOf = (id: number) => characterName(catalogue.characters.get(id));
  const count = (n: number, one: string, many: string) => `${n} ${n > 1 ? many : one}`;

  /** « Kafka (Traces, Corde) » ; six reliques manquantes se disent « Reliques ». */
  function missing(m: { character_id: number; parts: string[] }) {
    const relics = m.parts.filter((p) => p.startsWith("relic:"));
    const names = relics.length === 6 ? [...m.parts.filter((p) => !relics.includes(p)), "relics"] : m.parts;
    return `${nameOf(m.character_id)} (${names.map(partName).join(", ").toLowerCase()})`;
  }

  const next = $derived(s?.character_id && s.character_id === s.last_character ? steps.find((st) => !parts.has(st.part)) : undefined);
  const tour = $derived(s?.tour ?? null);
  let asking = $state(false);
  let accepted = $state(false);
  let minLevel = $state(60);
  let resume = $state(true);

  /** Ce qui s'est passé, puis quoi faire. */
  const ends: Record<string, [string, string?]> = {
    finished: ["Import terminé."],
    no_sheet: ["Import annulé : aucune fiche de personnage n'a été ouverte dans le jeu.", "Relance l'import, puis ouvre la fiche d'un personnage dans les deux minutes."],
    no_response: ["Import arrêté : le jeu ne réagit pas aux clics."],
    denied: ["Import arrêté : Windows bloque les clics de The Station."],
    lost: ["Import arrêté : l'écran du jeu n'est plus celui attendu.", "Ferme ce qui recouvre la fiche (message, menu), rouvre la fiche d'un personnage, puis reprends."],
    user: ["Import arrêté : tu as repris la main."],
    not_in_front: ["Import arrêté : le jeu n'est plus au premier plan.", "Une autre fenêtre est passée devant. Reviens dans le jeu, puis reprends."],
    failed: ["Import arrêté : Windows a refusé un clic."],
  };

  /** Seul le 16:9 a été contrôlé sur de vraies captures. */
  const unusual = $derived(!!s?.image && Math.abs(s.image[0] / s.image[1] - 16 / 9) > 0.03);

  /** Import bloqué, très probablement parce que le jeu a plus de droits que l'app. */
  const blocked = $derived(!!tour?.end && ["denied", "failed", "no_response"].includes(tour.end));

  async function copyDiagnostic() {
    await app.run(async () => navigator.clipboard.writeText(await api.screenDiagnostic()), "Diagnostic copié : colle-le dans la conversation avec Claude.");
  }

  async function openTour() {
    accepted = (await api.settingGet("screen.tour_accepted")) === "1";
    asking = true;
  }

  async function startTour() {
    asking = false;
    await app.run(async () => {
      await api.settingSet("screen.tour_accepted", "1");
      await api.screenTourStart(minLevel, resume);
    });
  }

  /** Reprise sans repasser par l'avertissement, déjà accepté au premier lancement. */
  const resumeTour = () => app.run(() => api.screenTourStart(minLevel, true));

  const phase = $derived.by(() => {
    switch (s?.phase) {
      case "loading": return "Préparation de la lecture…";
      case "no_game": return "En attente de Star Rail : lance le jeu.";
      case "hidden": return "Star Rail est réduit ou recouvert : reviens dans le jeu pour reprendre.";
      case "black": return "L'image du jeu est noire. Dans les réglages graphiques du jeu, choisis un mode fenêtré.";
      case "too_small": return `La fenêtre du jeu est trop petite pour être lue${s.image ? ` (${s.image[0]} × ${s.image[1]})` : ""}. Choisis au moins 1280 × 720 dans les réglages graphiques du jeu.`;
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
        L'app regarde seulement l'image de la fenêtre du jeu, comme une capture d'écran. Elle ne garde aucune image, n'envoie rien, et ne clique jamais sans que tu lances un import automatique.
      </p>
    {:else}
      <p role="status"><strong>{phase}</strong></p>
      {#if unusual && s.image}
        <p class="notice">
          Ton jeu s'affiche en {s.image[0]} × {s.image[1]}. La lecture n'a été contrôlée qu'en 16:9 (1920 × 1080, 2560 × 1440, 3840 × 2160). Si une fiche n'est pas reconnue, choisis l'un de ces formats dans le jeu.
        </p>
      {/if}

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
              <li class="tag" class:ok={parts.has(st.part)}>{#if parts.has(st.part)}<Icon name="check" size={13} />{/if}{st.label}</li>
            {/each}
          </ul>
          {#if next && !tour?.running}<p class="small dim">Prochain écran à ouvrir : <strong>{next.label}</strong></p>{/if}
          {#if s.needs_summary}<p class="notice">Personnage nouveau dans l'app : passe par son onglet Détails pour l'ajouter.</p>{/if}
        </div>
      {/if}

      {#if s.achievements || s.bag}
        <p>
          Lu aussi dans le jeu : {[s.achievements ? count(s.achievements, "succès accompli", "succès accomplis") : "", s.bag ? count(s.bag, "relique libre", "reliques libres") : ""].filter(Boolean).join(" et ")}.
        </p>
      {/if}

      <div class="stack" style="gap: var(--s2)">
        {#if tour?.running}
          <div class="row notice" role="status">
            <span class="grow">
              {#if tour.started}Import automatique en cours : {count(tour.characters, "personnage parcouru", "personnages parcourus")}{tour.skipped ? `, dont ${tour.skipped} déjà à jour` : ""}{tour.at ? `. En ce moment : ${nameOf(tour.at[0])}, ${partName(tour.at[1]).toLowerCase()}` : ""}. Bouge la souris pour l'arrêter.
              {:else}Import prêt : passe dans le jeu et ouvre la fiche d'un personnage, puis lâche la souris.{/if}
            </span>
            <button class="danger" onclick={() => app.run(() => api.screenTourStop())}>Arrêter l'import</button>
          </div>
        {:else}
          <div class="row">
            <button onclick={openTour}>Importer mes personnages…</button>
            <span class="small dim grow">L'app ouvre elle-même chaque fiche, ou tu navigues à ton rythme.</span>
          </div>
          {#if tour?.end}
            <div class="notice stack" role="status" style="gap: var(--s2)">
              <p>
                <strong>{ends[tour.end][0]}</strong>
                {#if tour.end !== "finished" && tour.at}C'était sur {nameOf(tour.at[0])}, partie « {partName(tour.at[1])} ».{/if}
                {ends[tour.end][1] ?? ""}
              </p>
              {#if tour.characters}
                <p>
                  {count(tour.characters, "personnage parcouru", "personnages parcourus")} : {count(tour.complete, "lu", "lus")} sans rien manquer{tour.skipped ? `, ${tour.skipped} déjà à jour` : ""}{tour.missed.length ? `, ${count(tour.missed.length, "incomplet", "incomplets")}` : ""}.
                </p>
              {/if}
              {#if tour.missed.length}<p>Pas pu être lu : {tour.missed.map(missing).join(" ; ")}. Ce qui était déjà dans l'app n'a pas changé.</p>{/if}
              {#if tour.characters && (tour.end !== "finished" || tour.missed.length)}
                <div class="row">
                  <button class="primary" onclick={resumeTour}>{tour.end === "finished" ? "Relire ce qui manque" : "Reprendre l'import"}</button>
                  <span class="small dim grow">Les personnages déjà lus en entier depuis moins de 24 heures sont passés.</span>
                </div>
              {/if}
            </div>
          {/if}
          {#if blocked && !s.elevated}
            <div class="notice stack" style="gap: var(--s2)">
              <p>
                <strong>Comment débloquer l'import</strong> : Star Rail tourne sans doute en administrateur. Windows interdit alors à une app ordinaire d'y cliquer.
                Relance The Station en administrateur, accepte la demande de Windows, puis reviens ici lancer l'import. Sinon, ouvre toi-même les fiches : la lecture marche sans ces droits.
              </p>
              <div class="row"><button class="primary" onclick={() => app.run(() => api.restartAsAdmin())}>Relancer en administrateur</button></div>
            </div>
          {:else if blocked}
            <p class="notice">The Station est déjà en administrateur : ce n'est donc pas une question de droits. Ouvre les fiches toi-même et transmets le diagnostic ci-dessous.</p>
          {/if}
        {/if}
      </div>

      <details>
        <summary>Bien se faire lire</summary>
        <ol>
          <li>Commence par l'onglet Détails du personnage, puis le cône, les reliques, les traces et les eidolons.</li>
          <li>Laisse chaque écran affiché une à deux secondes, sans le recouvrir. Pour les reliques, clique sur chacune.</li>
          <li>Ton équipe est lue pendant l'exploration, grâce aux quatre noms affichés à droite. Pour la relier à un résultat de fin de jeu, attends deux secondes avant d'engager chaque combat.</li>
          <li>Sur la fiche d'un personnage, seul ce qu'il porte est retenu : regarder d'autres reliques ne change rien à son build.</li>
          <li>Dans ton Sac, onglet Reliques, clique sur une relique que personne ne porte : elle est ajoutée à tes reliques libres.</li>
          <li>Ouvre la liste de tes succès et fais-la défiler, une seconde ou deux par écran : ceux qui sont accomplis sont cochés dans l'app. Quelques-uns portent le même titre et restent à cocher à la main.</li>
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
        <p class="small">
          Plus rapide : après avoir regardé l'écran mal lu dans le jeu, copie le diagnostic. C'est le texte lu sur les dernières fiches, sans image ni UID.
        </p>
        <div class="row"><button onclick={copyDiagnostic}>Copier le diagnostic</button></div>
      </details>
    {/if}
  </section>
{/if}

{#if asking}
  <Modal title="Importer mes personnages" onclose={() => (asking = false)}>
    <p>
      L'app déplace ta souris et clique dans le jeu pour ouvrir chaque fiche : détails, cône, reliques, traces, eidolons. Elle utilise aussi les touches E
      (relique suivante) et Échap (retour). Elle ne vise jamais les boutons qui améliorent, changent ou retirent un objet.
    </p>
    <div class="notice">
      <strong>Risque pour ton compte</strong>
      <p>
        HoYoverse interdit les outils externes qui nuisent à l'équité du jeu et peut geler un compte. Cet import ne donne aucun avantage en jeu, mais il reste un
        programme qui clique à ta place : le risque n'est pas nul, et personne ne peut garantir le contraire. Sans clics automatiques, tu peux ouvrir les fiches toi-même et l'app lit tout pareil.
      </p>
    </div>
    <label class="field">
      <span>Lire l'équipement complet à partir du niveau</span>
      <select bind:value={minLevel}>
        {#each [1, 40, 60, 70, 80] as n}<option value={n}>{n === 1 ? "Tous les niveaux" : `Niveau ${n}`}</option>{/each}
      </select>
    </label>
    <label><input type="checkbox" bind:checked={resume} /> Passer les personnages déjà lus en entier depuis moins de 24 heures</label>
    <p class="small dim">Compte environ 20 à 30 secondes par personnage. Pour arrêter à tout moment, bouge la souris ou quitte le jeu avec Alt+Tab.</p>
    <label><input type="checkbox" bind:checked={accepted} /> J'ai compris le risque et je veux que l'app clique à ma place</label>
    <div class="row">
      <span class="grow"></span>
      <button onclick={() => (asking = false)}>Je préfère naviguer moi-même</button>
      <button class="primary" disabled={!accepted} onclick={startTour}>Lancer l'import</button>
    </div>
  </Modal>
{/if}

<style>
  .reader { margin-top: var(--s4); }
  .reader.on { border-color: color-mix(in srgb, var(--ok) 45%, transparent); }
  .parts { list-style: none; margin: 0; padding: 0; display: flex; flex-wrap: wrap; gap: var(--s2); }
  details ol { margin: var(--s2) 0 0; padding-left: 1.2rem; }
  details p { margin: var(--s2) 0; }
</style>
