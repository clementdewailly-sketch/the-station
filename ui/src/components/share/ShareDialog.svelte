<script module lang="ts">
  import type { ArtRef, Focus } from "../../lib/art/art";

  // Gardé d'un partage à l'autre.
  const choice = $state({ format: (matchMedia("(max-width: 700px)").matches ? "tall" : "wide") as "wide" | "tall", sign: false });
  /** Illustrations changées dans une fenêtre de partage : gardées jusqu'à la fermeture de l'app. */
  const changed = $state<Record<number, { art: ArtRef } & Focus>>({});
</script>

<script lang="ts">
  // Aperçu d'un partage : l'image à poster, et le lien qui contient tout.
  import { defaultFocus } from "../../lib/art/art";
  import { inTauri } from "../../lib/api";
  import { looks, shareable } from "../../lib/art/looks.svelte";
  import { characterName } from "../../lib/format";
  import { app, catalogue } from "../../lib/store.svelte";
  import { drawCard, toBlob, type CardArt } from "../../lib/share/cards";
  import { titleOf } from "../../lib/share/make";
  import { canSend, copyImage, saveImage, send } from "../../lib/share/send";
  import { encode, linkFor, type Snapshot } from "../../lib/share/snapshot";
  import ArtPicker from "../character/ArtPicker.svelte";
  import Framing from "../character/Framing.svelte";
  import Icon from "../Icon.svelte";
  import Modal from "../Modal.svelte";
  import Segmented from "../Segmented.svelte";

  let { make, onclose }: { make: () => Snapshot | Promise<Snapshot>; onclose: () => void } = $props();

  let snapshot = $state.raw<Snapshot | null>(null);
  let preview = $state("");
  let blob = $state.raw<Blob | null>(null);
  let link = $state("");
  let error = $state("");
  const pseudo = $derived(app.account?.nickname.trim().slice(0, 24) ?? "");
  const signed = $derived(snapshot && { ...snapshot, by: choice.sign ? pseudo : "" });
  const phone = canSend();

  // Personnages dont l'illustration se voit en grand sur l'image.
  const people = $derived.by(() => {
    if (snapshot?.kind === "build") return [snapshot.build.character];
    if (snapshot?.kind === "team") return snapshot.builds.map((b) => b.character);
    return snapshot?.kind === "sim" ? [...snapshot.team] : [];
  });
  let choosing = $state(false);
  let person = $state(0);
  const who = $derived(people.includes(person) ? person : people[0]);

  /** Illustration et cadrage choisis ici, sinon ceux de la page du personnage. */
  const choiceOf = (id: number) => changed[id] ?? looks.of(id);
  const refOf = (id: number): ArtRef => (shareable(choiceOf(id).art) ? choiceOf(id).art : "");
  function change(id: number, to: Partial<{ art: ArtRef } & Focus>) {
    const { x, y, zoom } = choiceOf(id);
    changed[id] = { art: refOf(id), x, y, zoom, ...to };
  }
  $effect(() => {
    void looks.need();
    for (const id of people) if (refOf(id) === "own") void app.run(() => looks.needOwn(id));
  });
  const arts = $derived(new Map(people.flatMap((id): [number, CardArt][] => {
    const ref = refOf(id);
    const path = looks.path(id, ref);
    if (!path) return [];
    const { x, y, zoom } = choiceOf(id);
    return [[id, { path, x, y, zoom, author: looks.of(id).author, own: ref === "own" }]];
  })));
  const hidden = $derived(people.some((id) => !shareable(choiceOf(id).art)));

  const say = (e: unknown) => (e instanceof Error ? e.message : String(e));
  // svelte-ignore state_referenced_locally (l'instantané est pris une fois, à l'ouverture)
  Promise.resolve().then(make).then((s) => (snapshot = s), (e) => (error = say(e)));

  // Image et lien sont prêts avant le clic : la copie doit suivre le geste sans attendre.
  $effect(() => {
    const s = signed;
    const format = choice.format;
    const art = arts;
    if (!s || !looks.ready) return;
    let current = true;
    blob = null;
    error = "";
    // Un court répit : les curseurs du cadrage changent vite.
    void new Promise((r) => setTimeout(r, 80)).then(() => (current ? drawCard(s, format, art).then(toBlob) : null)).then(
      (b) => {
        if (!current || !b) return;
        blob = b;
        const old = preview;
        preview = URL.createObjectURL(b);
        if (old) URL.revokeObjectURL(old);
      },
      (e) => current && (error = `L'image n'a pas pu être dessinée : ${say(e)}`),
    );
    void encode(s).then((c) => current && (link = linkFor(c)));
    return () => (current = false);
  });
  $effect(() => () => URL.revokeObjectURL(preview));

  const title = $derived(snapshot ? titleOf(snapshot) : "Partager");
</script>

<Modal {title} wide {onclose}>
  {#if error}<p class="notice" role="alert">{error}</p>{/if}
  <div class="row">
    <Segmented label="Format de l'image" bind:value={choice.format} options={[{ id: "wide", label: "Paysage" }, { id: "tall", label: "Portrait" }]} />
    {#if people.length}<button aria-expanded={choosing} onclick={() => (choosing = !choosing)}><Icon name="palette" size={16} />{people.length > 1 ? "Changer les illustrations" : "Changer l'illustration"}</button>{/if}
    <span class="grow"></span>
    {#if pseudo}<label class="small"><input type="checkbox" bind:checked={choice.sign} /> Signer « {pseudo} »</label>{/if}
  </div>

  {#if choosing && who}
    <div class="fill stack">
      {#if people.length > 1}<div><Segmented label="Personnage" value={who} options={people.map((id) => ({ id, label: characterName(catalogue.characters.get(id)) }))} onchange={(id) => (person = id)} /></div>{/if}
      {#key who}<ArtPicker id={who} value={refOf(who)} sharing onpick={(art) => change(who, { art, ...defaultFocus })} />{/key}
      {#if refOf(who)}<div class="framing"><Framing value={choiceOf(who)} onchange={(to) => change(who, to)} /></div>{/if}
      {#if refOf(who) === "own"}<label class="field author"><span>Auteur de l'image, écrit en bas</span><input value={looks.of(who).author} maxlength="60" placeholder="Nom ou pseudo de l'artiste" oninput={(e) => looks.set(who, { author: e.currentTarget.value })} /></label>{/if}
    </div>
  {/if}
  {#if hidden || (choosing && !inTauri)}<p class="small dim">Dans un navigateur, HoYoLAB ne laisse pas reprendre ses illustrations dans une image à partager. Elles le sont dans l'app PC.</p>{/if}

  <div class="view {choice.format}" aria-busy={!blob}>
    {#if preview}<img src={preview} alt="Aperçu : {title}" class:old={!blob} />{:else if !error}<p class="dim">Dessin de l'image…</p>{/if}
  </div>

  <div class="row">
    {#if phone}
      <button class="primary" disabled={!blob} onclick={() => app.run(() => send({ image: blob!, title }))}><Icon name="share" size={17} />Envoyer l'image</button>
      <button disabled={!link} onclick={() => app.run(() => send({ url: link, title }))}><Icon name="link" size={17} />Envoyer le lien</button>
    {:else}
      <button class="primary" disabled={!blob} onclick={() => app.run(() => copyImage(blob!), "Image copiée. Colle-la dans Discord ou ailleurs avec Ctrl + V.")}><Icon name="image" size={17} />Copier l'image</button>
      <button disabled={!blob} onclick={() => app.run(async () => { if (await saveImage(blob!, title)) app.toast("ok", "Image enregistrée."); })}><Icon name="download" size={17} />Enregistrer</button>
    {/if}
    <button disabled={!link} onclick={() => app.run(() => navigator.clipboard.writeText(link), "Lien copié.")}><Icon name="copy" size={17} />Copier le lien</button>
  </div>
  <p class="small dim">
    Le lien contient tout le détail (sauf l'illustration), sans passer par un serveur, et sans ton UID. Pour l'ouvrir dans The Station : page « Compte et import »{phone ? "." : ", ou Ctrl + V n'importe où dans l'app."}
  </p>
</Modal>

<style>
  .view { display: grid; place-items: center; background: var(--fill); border-radius: var(--radius-s); overflow: hidden; }
  .view.wide { aspect-ratio: 16 / 9; }
  .view.tall { height: min(60vh, 640px); }
  .view img { display: block; max-width: 100%; max-height: 100%; min-height: 0; transition: opacity var(--speed); }
  .view.tall img { height: 100%; }
  .framing { display: grid; grid-template-columns: repeat(auto-fit, minmax(170px, 1fr)); gap: var(--s2) var(--s4); }
  .author { max-width: 460px; }
  .old { opacity: 0.45; }
</style>
