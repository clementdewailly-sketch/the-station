<script lang="ts">
  // Choix d'une illustration : celle du jeu, celles publiées par le compte
  // officiel, les cônes où le personnage apparaît, ou une image du joueur.
  import type { ArtRef } from "../../lib/art/art";
  import { api } from "../../lib/api";
  import { artPath } from "../../lib/art/art";
  import { galleryOf, type Artwork } from "../../lib/art/gallery";
  import { looks, readImage, shareable } from "../../lib/art/looks.svelte";
  import { characterName, gendered } from "../../lib/format";
  import { app, catalogue } from "../../lib/store.svelte";
  import Icon from "../Icon.svelte";

  let { id, value, onpick, sharing = false }: {
    id: number;
    value: ArtRef;
    onpick: (ref: ArtRef) => void;
    /** Pour une image à partager : seulement ce qu'on peut y redessiner. */
    sharing?: boolean;
  } = $props();

  const c = $derived(catalogue.characters.get(id));
  const gallery = $derived(galleryOf(id));
  const usable = (list: Artwork[]) => (sharing ? list.filter((a) => shareable(a.ref)) : list);
  const own = $derived(looks.ownImage(id));
  $effect(() => void app.run(() => looks.needOwn(id)));

  const nameOf = (a: Artwork) => a.title || `Cône « ${gendered(catalogue.lightCones.get(Number(a.ref.slice(5)))?.name ?? "")} »`;
  const picked = $derived([...gallery.own, ...gallery.forms].find((a) => a.ref === value));

  let reading = $state(false);
  async function add(e: Event) {
    const input = e.currentTarget as HTMLInputElement;
    const file = input.files?.[0];
    input.value = "";
    if (!file) return;
    reading = true;
    const done = await app.run(async () => (await looks.setOwn(id, await readImage(file)), true));
    reading = false;
    if (done) onpick("own");
  }
</script>

{#snippet tile(ref: ArtRef, label: string, src: string, ratio: number)}
  <button type="button" class="tile" aria-pressed={value === ref} aria-label={label} title={label} style:aspect-ratio={ratio} onclick={() => onpick(ref)}>
    <img {src} alt="" loading="lazy" decoding="async" />
  </button>
{/snippet}

{#if c}
  <div class="tiles">
    {@render tile("", "Illustration du jeu", catalogue.asset(catalogue.preview(c)), 376 / 512)}
    {#if own}{@render tile("own", "Mon image", own, 1)}{/if}
    {#each usable(gallery.own) as a (a.ref)}{@render tile(a.ref, nameOf(a), catalogue.asset(artPath(a.ref, "vignette")), a.w / a.h)}{/each}
    {#each usable(gallery.forms) as a (a.ref)}{@render tile(a.ref, `Autre forme : ${nameOf(a)}`, catalogue.asset(artPath(a.ref, "vignette")), a.w / a.h)}{/each}
  </div>
  <div class="row small">
    <label class="btn"><Icon name="image" size={16} />{reading ? "Lecture…" : own ? "Changer mon image" : "Ajouter mon image"}<input type="file" accept="image/*" class="sr-only" disabled={reading} onchange={add} /></label>
    <p class="dim grow">
      {#if picked?.url}« {picked.title} », publié par Honkai: Star Rail sur HoYoLAB.
      {:else if picked}{nameOf(picked)}, illustration du jeu.
      {:else if value === "own"}Ton image reste sur cet appareil.
      {:else}Illustration du jeu pour {characterName(c)}.{/if}
    </p>
    {#if picked?.url}<button class="ghost" onclick={() => api.openLink(picked.url)}>Voir la publication<Icon name="external" size={14} /></button>{/if}
  </div>
{/if}

<style>
  .tiles { display: flex; flex-wrap: wrap; gap: var(--s2); max-height: 292px; overflow-y: auto; padding: 4px; margin: -4px; }
  .tile { flex: none; height: 132px; min-height: 0; padding: 0; overflow: hidden; border: 2px solid transparent; border-radius: var(--radius-s); background: var(--fill); }
  .tile img { display: block; width: 100%; height: 100%; object-fit: cover; }
  .tile[aria-pressed="true"] { border-color: var(--accent); box-shadow: 0 0 0 1px var(--accent); }
  @media (max-width: 700px) { .tile { height: 104px; } .tiles { max-height: 236px; } .row p { flex-basis: 100%; } }
</style>
