// Sortie d'un partage : presse-papiers, fichier, ou menu de partage du téléphone.

import { api, inTauri } from "../api";
import { saveFile } from "../dialogs";

/** Nom de fichier lisible et accepté partout : « build-de-kafka.png ». */
export const fileName = (title: string) =>
  `${title.normalize("NFD").replace(/\p{M}/gu, "").toLowerCase().replace(/[^a-z0-9]+/g, "-").replace(/^-+|-+$/g, "").slice(0, 60) || "the-station"}.png`;

export async function copyImage(image: Blob) {
  await navigator.clipboard.write([new ClipboardItem({ "image/png": image })]);
}

/** Enregistre l'image. Renvoie faux si le joueur a annulé. */
export async function saveImage(image: Blob, title: string): Promise<boolean> {
  const name = fileName(title);
  if (inTauri) {
    const path = await saveFile("Enregistrer l'image", name, ["png"], "Image");
    if (!path) return false;
    await api.imageWrite(path, new Uint8Array(await image.arrayBuffer()));
    return true;
  }
  const a = document.createElement("a");
  a.href = URL.createObjectURL(image);
  a.download = name;
  a.click();
  setTimeout(() => URL.revokeObjectURL(a.href), 60_000);
  return true;
}

/** Menu de partage du téléphone (Messages, WhatsApp, Discord…), s'il existe. */
export const canSend = () => !inTauri && typeof navigator.canShare === "function" && matchMedia("(pointer: coarse)").matches;

export async function send(data: { image?: Blob; title: string; url?: string }) {
  const files = data.image ? [new File([data.image], fileName(data.title), { type: "image/png" })] : undefined;
  try {
    // Avec un fichier, plusieurs apps ignorent le lien : on envoie l'un ou l'autre.
    await navigator.share(files ? { files } : { title: data.title, url: data.url });
  } catch (e) {
    // Menu refermé sans rien choisir.
    if (!(e instanceof DOMException && e.name === "AbortError")) throw e;
  }
}
