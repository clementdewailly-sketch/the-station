<script lang="ts">
  // PC : affiche une suite de QR codes que l'iPhone filme pour se mettre à jour.
  import { encode } from "uqr";
  import { api } from "../../lib/api";
  import { WEB } from "../../lib/share/snapshot";
  import { Sender, SIZES, squeeze } from "../../lib/transfer/codes";
  import Modal from "../Modal.svelte";
  import Segmented from "../Segmented.svelte";

  let { onclose }: { onclose: () => void } = $props();

  let step = $state<"send" | "install">("send");
  // Petite fenêtre : les codes rapides y seraient trop fins pour l'iPhone.
  let pace = $state<"fast" | "easy">(innerHeight < 700 ? "easy" : "fast");
  let data = $state.raw<Uint8Array | null>(null);
  let failed = $state("");
  let canvas = $state<HTMLCanvasElement>();

  api.transferPack().then(squeeze).then((d) => (data = d), (e) => (failed = e instanceof Error ? e.message : String(e)));

  /** Marge blanche : le lecteur en a besoin pour repérer le code. */
  const BORDER = 4;
  function draw(at: HTMLCanvasElement, content: string | Uint8Array) {
    const { data: cells, size } = encode(typeof content === "string" ? content : Array.from(content), { ecc: "L", border: BORDER });
    // Un pixel par carré, agrandi d'un nombre entier de pixels de l'écran : un code net.
    const room = at.parentElement!;
    const px = Math.max(1, Math.floor((Math.min(room.clientWidth, room.clientHeight) * devicePixelRatio) / size));
    at.style.width = at.style.height = `${(px * size) / devicePixelRatio}px`;
    if (at.width !== size) at.width = at.height = size;
    const image = new ImageData(size, size);
    const dots = new Uint32Array(image.data.buffer);
    cells.forEach((line, y) => line.forEach((on, x) => (dots[y * size + x] = on ? 0xff000000 : 0xffffffff)));
    at.getContext("2d")!.putImageData(image, 0, 0);
  }

  const perSecond = { fast: 12, easy: 8 };
  const sender = $derived(data && new Sender(data, SIZES[pace]));
  /** Il faut en général deux codes de plus que de blocs, et la caméra en manque quelques-uns. */
  const seconds = $derived(sender ? Math.ceil(((sender.blocks + 2) * 1.3) / perSecond[pace]) : 0);

  $effect(() => {
    if (!canvas) return;
    if (step === "install") return draw(canvas, WEB);
    if (!sender) return;
    const at = canvas;
    const s = sender;
    let seq = 0;
    const next = () => draw(at, s.frame(seq++));
    next();
    const timer = setInterval(next, 1000 / perSecond[pace]);
    return () => clearInterval(timer);
  });
</script>

<Modal title="Envoyer vers l'iPhone" {onclose}>
  <Segmented label="Étape" bind:value={step} options={[{ id: "send", label: "Envoyer mes données" }, { id: "install", label: "Installer l'app" }]} />
  {#if step === "send"}
    <p>Sur ton iPhone, ouvre The Station, touche <strong>Recevoir du PC</strong>, puis vise ce code. Il change sans arrêt : c'est normal, garde l'iPhone devant.</p>
  {:else}
    <p>Vise ce code avec l'app Appareil photo de l'iPhone. Dans Safari, touche Partager, puis « Sur l'écran d'accueil ». Ouvre ensuite The Station depuis l'écran d'accueil.</p>
  {/if}
  {#if failed && step === "send"}
    <p class="notice" role="alert">{failed}</p>
  {:else}
    <div class="code"><canvas bind:this={canvas} aria-label={step === "send" ? "Codes à filmer avec l'iPhone" : "Adresse de l'app pour iPhone"}></canvas></div>
  {/if}
  {#if step === "send"}
    <div class="row">
      <p class="small dim grow">
        {#if data}Environ {seconds} seconde{seconds > 1 ? "s" : ""}, {Math.ceil(data.length / 1024)} Ko. Rien ne passe par Internet : tout est dans l'image. Ta connexion HoYoLAB reste sur ce PC.{:else}Préparation…{/if}
      </p>
      <button onclick={() => (pace = pace === "fast" ? "easy" : "fast")}>{pace === "fast" ? "Lecture difficile ? Codes plus gros" : "Revenir aux codes rapides"}</button>
    </div>
  {/if}
</Modal>

<style>
  .code { display: grid; place-items: center; width: min(100%, 100vh - 350px, 640px); min-width: 300px; aspect-ratio: 1; margin: 0 auto; }
  /* Toujours noir sur blanc, quel que soit le thème. */
  canvas { background: #fff; border-radius: 4px; image-rendering: pixelated; }
</style>
