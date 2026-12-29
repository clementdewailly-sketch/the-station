// Construit la version web (iPhone) dans dist-web : cœur en WebAssembly,
// interface, données du jeu et programme de service.
//
//   node tools/web/construire.mjs            tout
//   node tools/web/construire.mjs --coeur-pret   sans recompiler le cœur
//
// Il faut wasm-bindgen à la version de Cargo.lock (variable WASM_BINDGEN pour
// donner son chemin), et clang pour SQLite.

import { execFileSync } from "node:child_process";
import { createHash } from "node:crypto";
import { cpSync, existsSync, mkdirSync, readdirSync, readFileSync, rmSync, statSync, writeFileSync } from "node:fs";
import { join, relative, resolve } from "node:path";

const root = resolve(import.meta.dirname, "../..");
const files = join(root, "target/web/public");
const out = join(root, "dist-web");
const run = (cmd, args) => execFileSync(cmd, args, { cwd: root, stdio: "inherit", shell: process.platform === "win32" });

const heart = join(files, "coeur");
if (!process.argv.includes("--coeur-pret") || !existsSync(join(heart, "station_web.js"))) {
  run("cargo", ["build", "--release", "-p", "station-web", "--target", "wasm32-unknown-unknown"]);
  const wasm = join(process.env.CARGO_TARGET_DIR ?? join(root, "target"), "wasm32-unknown-unknown/release/station_web.wasm");
  rmSync(heart, { recursive: true, force: true });
  run(process.env.WASM_BINDGEN ?? "wasm-bindgen", ["--target", "web", "--no-typescript", "--out-dir", heart, wasm]);
}

// Fichiers servis tels quels.
cpSync(join(root, "ui/public"), files, { recursive: true });
cpSync(join(root, "tools/web/public"), files, { recursive: true });
mkdirSync(join(files, "donnees"), { recursive: true });
for (const f of ["fr.json", "kits.json", "fiches.json", "rotations.json", "comportements.json", "combat.txt", "complement.json", "suivi.json", "modes.json", "carte.json", "reference.json", "ennemis.json", "actus.json"]) cpSync(join(root, "src-tauri/catalogue", f), join(files, "donnees", f));

run("npx", ["vite", "build", "--mode", "web"]);

// Liste de tout ce qu'il faut garder pour s'ouvrir sans connexion.
const walk = (dir) => readdirSync(dir).flatMap((n) => (statSync(join(dir, n)).isDirectory() ? walk(join(dir, n)) : [join(dir, n)]));
const list = walk(out)
  .map((f) => [relative(out, f).replaceAll("\\", "/"), createHash("sha256").update(readFileSync(f)).digest("hex").slice(0, 12)])
  .filter(([f]) => f !== "sw.js" && !f.endsWith(".map"))
  .sort(([a], [b]) => (a < b ? -1 : 1));
const version = createHash("sha256").update(JSON.stringify(list)).digest("hex").slice(0, 12);
const sw = readFileSync(join(root, "tools/web/sw.js"), "utf8").replace("__VERSION__", version).replace("__FICHIERS__", JSON.stringify(list));
writeFileSync(join(out, "sw.js"), sw);
const size = walk(out).reduce((n, f) => n + statSync(f).size, 0);
console.log(`Version web ${version} : ${list.length} fichiers, ${(size / 1e6).toFixed(1)} Mo`);
