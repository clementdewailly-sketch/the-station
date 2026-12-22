// Vérifie que la clé privée de signature (TAURI_SIGNING_PRIVATE_KEY) correspond
// à la clé publique inscrite dans l'app : on signe un fichier d'essai, puis on
// contrôle la signature. Sans cela, une version publiée avec une autre clé
// serait refusée par toutes les apps installées.
// Usage : node tools/verifier-signature.mjs [clé publique]

import { execSync } from "node:child_process";
import { createHash, createPublicKey, verify } from "node:crypto";
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";

const conf = JSON.parse(readFileSync("src-tauri/tauri.conf.json", "utf8"));
const pubkey = process.argv[2] ?? conf.plugins.updater.pubkey;

// Format minisign : ligne de commentaire, puis algorithme (2 octets),
// identifiant de clé (8 octets) et contenu, le tout en base64.
const decode = (text) => {
  const line = Buffer.from(text.trim(), "base64").toString("utf8").split(/\r?\n/)[1];
  const raw = Buffer.from(line, "base64");
  return { algo: raw.toString("latin1", 0, 2), id: raw.subarray(2, 10), body: raw.subarray(10) };
};

const dir = mkdtempSync(join(tmpdir(), "signature-"));
try {
  const file = join(dir, "essai.txt");
  writeFileSync(file, "The Station");
  try {
    execSync(`npx tauri signer sign "${file}"`, { stdio: ["ignore", "ignore", "pipe"] });
  } catch {
    // La sortie de l'outil n'est pas recopiée : elle pourrait citer la clé.
    throw new Error("la clé TAURI_SIGNING_PRIVATE_KEY est illisible (copie incomplète ?)");
  }

  const key = decode(pubkey);
  const sig = decode(readFileSync(`${file}.sig`, "utf8"));
  if (!key.id.equals(sig.id)) throw new Error("la clé privée ne correspond pas à la clé publique de l'app");

  const content = readFileSync(file);
  const signed = sig.algo === "ED" ? createHash("blake2b512").update(content).digest() : content;
  const der = Buffer.concat([Buffer.from("302a300506032b6570032100", "hex"), key.body]);
  const publicKey = createPublicKey({ key: der, format: "der", type: "spki" });
  if (!verify(null, signed, publicKey, sig.body)) throw new Error("signature invalide");

  console.log("Clé de signature valide : elle correspond à la clé publique de l'app.");
} catch (error) {
  console.log(`::error::Signature des mises à jour : ${error.message}`);
  process.exitCode = 1;
} finally {
  rmSync(dir, { recursive: true, force: true });
}
