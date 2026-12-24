<script lang="ts">
  // iPhone : filme les codes affichés par le PC, puis remplace les données d'ici.
  import { api } from "../../lib/api";
  import { app } from "../../lib/store.svelte";
  import { receive } from "../../lib/web/core";
  import { film } from "../../lib/transfer/camera";
  import { expand } from "../../lib/transfer/codes";
  import Modal from "../Modal.svelte";

  let { onclose }: { onclose: () => void } = $props();

  let video = $state<HTMLVideoElement>();
  let part = $state(0);
  let phase = $state<"aim" | "read" | "apply" | "failed">("aim");
  let strange = $state(false);
  let failed = $state("");
  let touched = $state(false);
  let attempt = $state(0);

  if (app.accounts.length) void api.transferTouched().then((t) => (touched = t), () => {});

  $effect(() => {
    void attempt;
    if (!video) return;
    const stop = new AbortController();
    void go(video, stop.signal);
    return () => stop.abort();
  });

  async function go(at: HTMLVideoElement, stop: AbortSignal) {
    part = 0;
    phase = "aim";
    try {
      const data = await film(at, stop, (r, other) => {
        strange = other;
        part = r.part;
        if (r.blocks) phase = "read";
      });
      if (!data) return;
      phase = "apply";
      await receive(await expand(data));
      // Rechargement complet : comptes et réglages viennent de l'envoi.
      sessionStorage.setItem("recu", "1");
      location.reload();
    } catch (e) {
      if (stop.aborted) return;
      failed = e instanceof Error ? e.message : String(e);
      phase = "failed";
    }
  }
</script>

<Modal title="Recevoir du PC" {onclose}>
  {#if phase === "failed"}
    <p class="notice" role="alert">{failed}</p>
    <div class="row"><button class="primary" onclick={() => attempt++}>Réessayer</button><button onclick={onclose}>Fermer</button></div>
  {:else}
    <p>Sur l'accueil de l'app du PC, clique sur <strong>Envoyer vers l'iPhone</strong>. Garde le code entier dans le cadre.</p>
  {/if}
  <div class="view" class:off={phase === "failed"} class:on={phase !== "aim"} style:--part={phase === "apply" ? 1 : part}>
    <!-- svelte-ignore a11y_media_has_caption -->
    <video bind:this={video} playsinline muted></video>
  </div>
  {#if phase !== "failed"}
    <div class="bar" role="progressbar" aria-label="Réception" aria-valuemin="0" aria-valuemax="100" aria-valuenow={Math.round(part * 100)}><span style:width="{part * 100}%"></span></div>
    <p class="status" role="status">
      {#if phase === "apply"}Tout est reçu, mise à jour…{:else if strange}Ce code ne vient pas de The Station.{:else if phase === "read"}{Math.floor(part * 100)} %, ne bouge pas…{:else}Vise le code affiché sur le PC.{/if}
    </p>
    {#if touched}<p class="small dim">Ce que tu as ajouté sur cet iPhone depuis la dernière mise à jour sera remplacé par les données du PC. Tu pourras revenir en arrière.</p>{/if}
  {/if}
</Modal>

<style>
  .view { position: relative; aspect-ratio: 1; width: min(100%, 100dvh - 330px); min-width: 220px; margin: 0 auto; border-radius: 14px; overflow: hidden; background: #000; border: 3px solid var(--line); transition: border-color var(--speed); }
  .view.on { border-color: var(--accent); }
  .view.off { display: none; }
  video { width: 100%; height: 100%; object-fit: cover; display: block; }
  .bar { height: 8px; border-radius: 4px; background: var(--line); overflow: hidden; }
  .bar span { display: block; height: 100%; background: var(--accent); transition: width 0.15s linear; }
  .status { text-align: center; }
</style>
