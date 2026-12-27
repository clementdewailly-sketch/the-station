<script lang="ts">
  // Réglages de la page d'un personnage. Tout se voit aussitôt, juste au-dessus.
  import { api } from "../../lib/api";
  import { defaultFocus, defaultLook, type ArtRef, type CharacterTab, type Look } from "../../lib/art/art";
  import { looks } from "../../lib/art/looks.svelte";
  import { characterName } from "../../lib/format";
  import { englishName } from "../../lib/names";
  import { app, catalogue } from "../../lib/store.svelte";
  import Icon from "../Icon.svelte";
  import Segmented from "../Segmented.svelte";
  import Switch from "../Switch.svelte";
  import ArtPicker from "./ArtPicker.svelte";
  import Framing from "./Framing.svelte";

  let { id, tabs, onclose }: { id: number; tabs: readonly { id: CharacterTab; label: string }[]; onclose: () => void } = $props();
  const c = $derived(catalogue.characters.get(id));
  const look = $derived(looks.of(id));
  const set = (change: Partial<Look>) => looks.set(id, change);

  /** Une nouvelle image repart d'un cadrage neutre. */
  const pick = (art: ArtRef) => set({ art, ...defaultFocus, ...(art ? {} : { banner: "side" }) });

  const colorMode = $derived(look.color === "" ? "theme" : look.color === "element" ? "element" : "free");
  function setColor(mode: "theme" | "element" | "free") {
    set({ color: mode === "theme" ? "" : mode === "element" ? "element" : looks.color(id) || (/^#[0-9a-f]{6}$/i.test(app.theme.accent) ? app.theme.accent : "#c98cf2") });
  }

  function toggleTab(t: CharacterTab, on: boolean) {
    const hidden = on ? look.hidden.filter((x) => x !== t) : [...look.hidden, t];
    if (hidden.length < tabs.length) set({ hidden });
  }

  // Le nom anglais donne bien plus de résultats.
  const query = $derived(encodeURIComponent(`${englishName(id) || (c ? characterName(c) : "")} Honkai Star Rail`));
</script>

<section class="panel box rise" aria-label="Personnaliser cette page">
  <header class="row">
    <h2 class="grow">Personnaliser cette page</h2>
    {#if looks.customized(id)}<button class="ghost" onclick={() => set({ ...defaultLook, hidden: [], author: look.author })}><Icon name="undo" size={16} />Tout remettre</button>{/if}
    <button class="ghost icon-only" aria-label="Fermer la personnalisation" title="Fermer" onclick={onclose}><Icon name="close" size={18} /></button>
  </header>

  <div class="stack">
    <h3>Illustration</h3>
    <ArtPicker {id} value={look.art} onpick={pick} />
    {#if look.art === "own"}
      <label class="field author"><span>Auteur de l'image (écrit sur la page et sur tes partages)</span><input value={look.author} maxlength="60" placeholder="Nom ou pseudo de l'artiste" oninput={(e) => set({ author: e.currentTarget.value })} /></label>
    {/if}
    <p class="small dim">
      Envie d'autre chose ? Cherche un fan art sur
      <button class="link" onclick={() => api.openLink(`https://www.hoyolab.com/search?keyword=${query}`)}>HoYoLAB</button> ou
      <button class="link" onclick={() => api.openLink(`https://www.pixiv.net/en/tags/${encodeURIComponent(englishName(id))}/illustrations`)}>Pixiv</button>,
      enregistre-le, puis ajoute-le ici. Avant de le publier, vérifie que l'artiste l'autorise et note son nom.
    </p>
  </div>

  <div class="columns">
    {#if look.art}
      <div class="stack">
        <h3>Cadrage</h3>
        <Framing value={look} onchange={set} />
      </div>
    {/if}
    <div class="stack">
      <h3>Bandeau</h3>
      {#if look.art}<div><Segmented label="Place de l'illustration" value={look.banner} options={[{ id: "side", label: "À droite" }, { id: "full", label: "Toute la largeur" }]} onchange={(banner) => set({ banner })} /></div>{/if}
      <Switch checked={look.tall} label="Grand bandeau" onchange={(tall) => set({ tall })} />
      <Switch checked={look.backdrop} label="Illustration derrière la page" hint="Floutée, sous tout le contenu" onchange={(backdrop) => set({ backdrop })} />
      <label class="field"><span>Phrase sous le nom</span><input value={look.motto} maxlength="120" placeholder="Une réplique, un objectif, une note…" oninput={(e) => set({ motto: e.currentTarget.value })} /></label>
    </div>
    <div class="stack">
      <h3>Couleur</h3>
      <div class="row">
        <Segmented label="Couleur de la page" value={colorMode} options={[{ id: "theme", label: "Thème" }, { id: "element", label: "Élément" }, { id: "free", label: "Au choix" }]} onchange={setColor} />
        {#if colorMode === "free"}<input type="color" aria-label="Couleur choisie" value={look.color} oninput={(e) => set({ color: e.currentTarget.value })} />{/if}
      </div>
      <p class="small dim">L'app l'éclaircit ou l'assombrit au besoin, pour que tout reste lisible.</p>
    </div>
    <div class="stack">
      <h3>Onglets</h3>
      <label class="field"><span>Ouvrir d'abord</span>
        <select value={look.first} onchange={(e) => set({ first: e.currentTarget.value as CharacterTab })}>
          {#each tabs.filter((t) => !look.hidden.includes(t.id)) as t (t.id)}<option value={t.id}>{t.label}</option>{/each}
        </select>
      </label>
      <div class="row checks">
        {#each tabs as t (t.id)}
          {@const on = !look.hidden.includes(t.id)}
          <label class="small"><input type="checkbox" checked={on} disabled={on && look.hidden.length === tabs.length - 1} onchange={(e) => toggleTab(t.id, e.currentTarget.checked)} />{t.label}</label>
        {/each}
      </div>
    </div>
  </div>
</section>

<style>
  .box { display: flex; flex-direction: column; gap: var(--s4); margin-bottom: var(--s4); }
  .columns { display: grid; gap: var(--s5); grid-template-columns: repeat(auto-fit, minmax(min(250px, 100%), 1fr)); border-top: 1px solid var(--edge); padding-top: var(--s4); }
  .author { max-width: 460px; }
  .checks { gap: var(--s2) var(--s4); }
  .link { display: inline; min-height: 0; padding: 0; background: none; border: none; border-radius: 0; color: var(--accent); font-size: inherit; text-decoration: underline; }
  .link:hover:not(:disabled) { background: none; }
</style>
