<script lang="ts">
  // Page d'un personnage : app.go("character", { id, tab? }).
  import { api, type OwnedCharacter } from "../lib/api";
  import { app, catalogue } from "../lib/store.svelte";
  import { characterName, dateTime, sourceName } from "../lib/format";
  import type { Comparison } from "../lib/types";
  import BuildView from "../components/character/BuildView.svelte";
  import Term from "../components/Term.svelte";
  import Eidolons from "../components/character/Eidolons.svelte";
  import Hero from "../components/character/Hero.svelte";
  import KitPanel from "../components/character/KitPanel.svelte";
  import Materials from "../components/character/Materials.svelte";
  import Overview from "../components/character/Overview.svelte";
  import Skills from "../components/character/Skills.svelte";
  import Teams from "../components/character/Teams.svelte";
  import Traces from "../components/character/Traces.svelte";
  import ShareButton from "../components/share/ShareButton.svelte";
  import { reference } from "../lib/reference.svelte";
  import { looks } from "../lib/art/looks.svelte";
  import type { CharacterTab } from "../lib/art/art";
  import { accentVars } from "../lib/theme";
  import Customize from "../components/character/Customize.svelte";
  import { fromBuild } from "../lib/share/make";
  import CharacterEditor from "../components/CharacterEditor.svelte";
  import Empty from "../components/Empty.svelte";
  import Icon from "../components/Icon.svelte";
  import Segmented from "../components/Segmented.svelte";
  import Tabs from "../components/Tabs.svelte";

  const id = $derived(Number(app.params.id));
  const c = $derived(catalogue.characters.get(id));
  let characters = $state.raw<OwnedCharacter[]>([]);
  let compared = $state.raw(new Map<number, Comparison[]>());
  let editing = $state(false);
  let unreadable = $state("");
  const owned = $derived(characters.find((o) => o.character_id === id));
  const comparisons = $derived(compared.get(id) ?? []);

  $effect(() => {
    void app.revision;
    const acc = app.account;
    let stale = false;
    if (acc) {
      void app.run(() => Promise.all([api.characters(acc.id), api.kitsCompare(acc.id)])).then((r) => {
        if (stale || !r) return;
        characters = r[0];
        compared = new Map(r[1]);
      });
    }
    return () => (stale = true);
  });
  $effect(() => {
    catalogue.needSheets().catch((e) => (unreadable = e instanceof Error ? e.message : String(e)));
  });

  const tabs = [
    { id: "build", label: "En bref" },
    { id: "kits", label: "Kits" },
    { id: "equipes", label: "Équipes" },
    { id: "competences", label: "Compétences" },
    { id: "eidolons", label: "Eidolons" },
    { id: "traces", label: "Stats et traces" },
    { id: "materiaux", label: "Matériaux" },
    { id: "moi", label: "Mon build" },
  ] as const satisfies readonly { id: CharacterTab; label: string }[];
  // Réglages de cette page : illustration, couleur, onglets…
  const look = $derived(looks.of(id));
  let customizing = $state(false);
  const color = $derived(looks.color(id));
  const paint = $derived(color ? Object.entries(accentVars(color, app.theme)).map(([k, v]) => `${k}:${v}`).join(";") : "");
  $effect(() => {
    if (look.art === "own") void app.run(() => looks.needOwn(id));
  });
  const tab = $derived<CharacterTab>(tabs.find((t) => t.id === app.params.tab)?.id ?? look.first);
  // Un onglet retiré reste visible si un lien de la page vient de l'ouvrir.
  const shown = $derived(tabs.filter((t) => t.id === tab || !look.hidden.includes(t.id)));
  const open = (t: string) => app.setParams({ tab: t });

  const sheet = $derived(catalogue.sheetPack ? catalogue.sheets.get(id) : undefined);
  // Les personnages remis à niveau par le jeu ont deux versions ; d'abord celle qu'il joue, ou la nouvelle.
  let original = $derived(owned?.novaflare === false);
  const variant = $derived(sheet && ((!original && sheet.enhanced) || sheet.base));
  // Effets lus dans les scripts du jeu ; la version renforcée a sa propre liste.
  const lines = $derived(reference.kits?.persos[variant === sheet?.enhanced ? `1${id}` : String(id)]);
  $effect(() => {
    if (versioned) void reference.loadKits();
  });
  const versioned = $derived(tab === "competences" || tab === "eidolons" || tab === "traces" || tab === "materiaux");

  // Précédent et suivant : par ordre alphabétique, sans remplir l'historique de retour.
  const order = $derived([...(catalogue.pack?.characters ?? [])].sort((a, b) => characterName(a).localeCompare(characterName(b), "fr") || a.id - b.id));
  function step(by: 1 | -1) {
    const i = order.findIndex((x) => x.id === id);
    app.setParams({ id: String(order[(i + by + order.length) % order.length].id) });
  }
</script>

{#if c && looks.ready}
  <div style={paint}>
  {#key id}
    <Hero {id} onstep={step}>
      {#if owned}
        <p>Niveau <strong class="num">{owned.level}</strong> · Eidolon <strong class="num">{owned.eidolon}</strong>{#if owned.ex_eidolon}{" + "}<strong><Term word="Ex-eidolon" /></strong>{/if}</p>
        <p class="small dim">{sourceName(owned.source).long}, modifié le {dateTime(owned.updated_at)}</p>
      {/if}
      {#snippet actions()}
        {#if owned}<button onclick={() => (editing = true)}><Icon name="edit" size={16} />Modifier</button><ShareButton make={() => fromBuild(owned)} />{/if}
        <button aria-expanded={customizing} onclick={() => (customizing = !customizing)}><Icon name="palette" size={16} />Personnaliser</button>
      {/snippet}
    </Hero>
  {/key}

  {#if customizing}{#key id}<Customize {id} {tabs} onclose={() => (customizing = false)} />{/key}{/if}

  <Tabs label="Fiche de {characterName(c)}" tabs={shown} value={tab} onchange={open} />
  {#key `${id} ${tab}`}
    <div class="body rise">
      {#if versioned && sheet?.enhanced}
        <div class="row version">
          <Segmented label="Version du personnage" bind:value={original} options={[{ id: false, label: "Version renforcée" }, { id: true, label: "Version d'origine" }]} />
          {#if owned?.novaflare === false}<p class="notice small"><Term word="Novaflare" /> désactivé dans ton jeu : ton personnage joue sa version d'origine. La simulation la joue telle quelle. Réactive-le en jeu : les kits et l'analyse visent la version renforcée.</p>
          {:else}<p class="small dim"><Term word="Novaflare" />{owned?.novaflare ? " activé dans ton jeu" : ""} : le jeu a renforcé ce personnage. Les kits et l'analyse visent cette version.</p>{/if}
        </div>
      {/if}

      {#if tab === "build"}
        <Overview {id} {comparisons} {characters} {open} />
      {:else if tab === "kits"}
        <KitPanel characterId={id} {comparisons} {owned} />
      {:else if tab === "equipes"}
        <Teams {id} {characters} />
      {:else if tab === "moi"}
        {#if owned}<BuildView {owned} />
        {:else}<Empty icon="scan" title="Pas encore de build connu" text="Lis ta vitrine ou ouvre la fiche de ce personnage en jeu avec la lecture à l'écran."><button class="primary" onclick={() => app.go("account")}>Importer mes personnages</button></Empty>{/if}
      {:else if sheet && variant}
        {#key original}
          {#if tab === "competences"}<Skills {variant} {owned} {lines} />
          {:else if tab === "eidolons"}<Eidolons {lines} {variant} ex={sheet.ex} {owned} advice={!original || !sheet.enhanced ? catalogue.kits.get(id)?.review?.eidolons : undefined} />
          {:else if tab === "traces"}<Traces {lines} {sheet} {variant} {owned} />
          {:else}<Materials {sheet} {variant} {owned} />{/if}
        {/key}
      {:else if unreadable}
        <Empty icon="data" title="Fiches illisibles" text={unreadable} />
      {:else if catalogue.sheetPack}
        <Empty icon="data" title="Fiche pas encore disponible" text="Ce personnage est trop récent. Sa fiche arrivera avec la prochaine mise à jour des données." />
      {/if}
    </div>
  {/key}
  {#if versioned && catalogue.sheetPack}
    <p class="small dim source">Données du jeu{#if sheet?.source}{" "}via {sheet.source}{:else}, version {catalogue.sheetPack.info.game_version}, via {catalogue.sheetPack.info.source}{/if}. © HoYoverse.</p>
  {/if}
  </div>
{:else if !c}
  <Empty icon="characters" title="Personnage inconnu" text="Il n'est pas encore dans le catalogue de l'app."><button class="primary" onclick={() => app.go("roster")}>Voir tous les personnages</button></Empty>
{/if}

{#if editing && owned}
  <CharacterEditor {owned} existing={characters} onclose={() => (editing = false)} onsaved={() => { editing = false; app.revision++; }} />
{/if}

<style>
  .body { margin-top: var(--s4); }
  .version { margin-bottom: var(--s4); }
  .source { margin-top: var(--s4); }
</style>
