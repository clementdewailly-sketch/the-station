// Appareil photo de l'iPhone : lit les codes affichés par le PC.

import { Receiver } from "./codes";

/** Côté de l'image analysée, en pixels : assez pour les codes les plus fins. */
const SIDE = 1080;

function explain(e: unknown): Error {
  const name = e instanceof DOMException ? e.name : "";
  if (name === "NotAllowedError") return new Error("L'app n'a pas le droit d'utiliser l'appareil photo. Autorise-le quand l'iPhone le demande, ou dans Réglages > Apps > Safari > Appareil photo, puis réessaie.");
  if (name === "NotFoundError" || name === "OverconstrainedError") return new Error("Aucun appareil photo trouvé sur cet appareil.");
  if (name === "NotReadableError") return new Error("L'appareil photo est déjà utilisé par une autre app. Ferme-la, puis réessaie.");
  return e instanceof Error ? e : new Error(String(e));
}

/** Filme jusqu'à avoir tout reçu, ou jusqu'à `stop`. */
export async function film(video: HTMLVideoElement, stop: AbortSignal, progress: (r: Receiver, strange: boolean) => void): Promise<Uint8Array<ArrayBuffer> | null> {
  if (!navigator.mediaDevices?.getUserMedia) throw new Error("Ce navigateur ne donne pas accès à l'appareil photo.");
  const stream = await navigator.mediaDevices
    .getUserMedia({ audio: false, video: { facingMode: "environment", width: { ideal: 1920 }, height: { ideal: 1080 }, frameRate: { ideal: 30 } } })
    .catch((e) => Promise.reject(explain(e)));
  const worker = new Worker(new URL("./scan.ts", import.meta.url), { type: "module" });
  try {
    if (stop.aborted) return null;
    video.srcObject = stream;
    await video.play();
    const canvas = document.createElement("canvas");
    const ctx = canvas.getContext("2d", { willReadFrequently: true })!;
    const receiver = new Receiver();
    let failed = 0;
    return await new Promise((ok, no) => {
      let busy = false;
      let last = -1;
      let frame = 0;
      const end = (f: () => void) => {
        cancelAnimationFrame(frame);
        f();
      };
      stop.addEventListener("abort", () => end(() => ok(null)));
      stream.getVideoTracks()[0].addEventListener("ended", () => end(() => no(new Error("L'appareil photo s'est arrêté. Réessaie."))));
      worker.onerror = (e) => end(() => no(new Error(`La lecture des codes n'a pas pu démarrer (${e.message || "fichier manquant"}). Recharge l'app.`)));
      worker.onmessage = ({ data }: MessageEvent<{ bytes: Uint8Array | null; error?: string }>) => {
        busy = false;
        if (data.error && ++failed > 20) return end(() => no(new Error(`La lecture des codes ne marche pas : ${data.error}`)));
        if (!data.bytes) return;
        const ours = receiver.add(data.bytes);
        progress(receiver, !ours);
        const all = receiver.done();
        if (all) end(() => ok(all));
      };
      const look = () => {
        frame = requestAnimationFrame(look);
        if (busy || video.currentTime === last || !video.videoWidth) return;
        last = video.currentTime;
        busy = true;
        // Le carré du milieu, celui que montre l'écran.
        const from = Math.min(video.videoWidth, video.videoHeight);
        const side = Math.min(from, SIDE);
        if (canvas.width !== side) canvas.width = canvas.height = side;
        ctx.drawImage(video, (video.videoWidth - from) / 2, (video.videoHeight - from) / 2, from, from, 0, 0, side, side);
        const image = ctx.getImageData(0, 0, side, side);
        worker.postMessage(image, [image.data.buffer]);
      };
      look();
    });
  } finally {
    worker.terminate();
    for (const t of stream.getTracks()) t.stop();
    video.srcObject = null;
  }
}
