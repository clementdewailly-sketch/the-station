// Fichiers dans une page web : ceux que le joueur choisit sont désignés par un
// jeton, à la place du chemin que donnerait l'ordinateur.

const chosen = new Map<string, File>();

export function pickFile(): Promise<string | null> {
  return new Promise((ok) => {
    // Sans filtre d'extension : l'iPhone grise les types qu'il ne connaît pas.
    const input = Object.assign(document.createElement("input"), { type: "file" });
    input.onchange = () => {
      const f = input.files?.[0];
      if (!f) return ok(null);
      const token = `fichier:${chosen.size + 1}`;
      chosen.set(token, f);
      ok(token);
    };
    input.oncancel = () => ok(null);
    input.click();
  });
}

export async function readFile(token: string): Promise<Uint8Array<ArrayBuffer>> {
  const f = chosen.get(token);
  if (!f) throw new Error("Choisis le fichier à nouveau.");
  if (f.size > 64 * 1024 * 1024) throw new Error("Ce fichier est trop gros pour être une sauvegarde de The Station.");
  return new Uint8Array(await f.arrayBuffer());
}

/** Propose un fichier à enregistrer (Téléchargements, ou l'app Fichiers sur iPhone). */
export function download(data: Blob, name: string) {
  const a = Object.assign(document.createElement("a"), { href: URL.createObjectURL(data), download: name });
  a.click();
  setTimeout(() => URL.revokeObjectURL(a.href), 60_000);
}
