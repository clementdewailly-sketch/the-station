<script module lang="ts">
  // Gardé d'un partage à l'autre.
  const choice = $state({ format: (matchMedia("(max-width: 700px)").matches ? "tall" : "wide") as "wide" | "tall", sign: false });
</script>

<script lang="ts">
  // Aperçu d'un partage : l'image à poster, et le lien qui contient tout.
  import { app } from "../../lib/store.svelte";
  import { drawCard, toBlob } from "../../lib/share/cards";
  import { titleOf } from "../../lib/share/make";
  import { canSend, copyImage, saveImage, send } from "../../lib/share/send";
  import { encode, linkFor, type Snapshot } from "../../lib/share/snapshot";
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

  const say = (e: unknown) => (e instanceof Error ? e.message : String(e));
  // svelte-ignore state_referenced_locally (l'instantané est pris une fois, à l'ouverture)
  Promise.resolve().then(make).then((s) => (snapshot = s), (e) => (error = say(e)));

  // Image et lien sont prêts avant le clic : la copie doit suivre le geste sans attendre.
  $effect(() => {
    const s = signed;
    const format = choice.format;
    if (!s) return;
    let current = true;
    blob = null;
    void drawCard(s, format).then(toBlob).then(
      (b) => {
        if (!current) return;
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
    <span class="grow"></span>
    {#if pseudo}<label class="small"><input type="checkbox" bind:checked={choice.sign} /> Signer « {pseudo} »</label>{/if}
  </div>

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
    Le lien contient tout le détail, sans passer par un serveur, et sans ton UID. Pour l'ouvrir dans The Station : page « Compte et import »{phone ? "." : ", ou Ctrl + V n'importe où dans l'app."}
  </p>
</Modal>

<style>
  .view { display: grid; place-items: center; background: var(--fill); border-radius: var(--radius-s); overflow: hidden; }
  .view.wide { aspect-ratio: 16 / 9; }
  .view.tall { height: min(60vh, 640px); }
  .view img { display: block; max-width: 100%; max-height: 100%; min-height: 0; transition: opacity var(--speed); }
  .view.tall img { height: 100%; }
  .old { opacity: 0.45; }
</style>
