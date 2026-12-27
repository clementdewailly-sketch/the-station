// Vérifie les réglages des pages de personnages et la liste des illustrations.
// Lancer : node tools/artworks/reglages.test.mjs
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import { artPath, artworkUrl, crop, defaultLook, otherForms, readLook, slim, tabIds } from "../../ui/src/lib/art/art.ts";

const lire = (f) => JSON.parse(readFileSync(new URL(f, import.meta.url)));

test("des réglages gardés reviennent à l'identique", () => {
  const look = readLook({ art: "cone:23006", x: 10, y: 90, zoom: 150, banner: "full", tall: true, color: "#c98cf2", backdrop: true, motto: "Boum.", first: "kits", hidden: ["eidolons"], author: "Ana" });
  assert.deepEqual(readLook(JSON.parse(JSON.stringify(slim(look)))), look);
  assert.deepEqual(slim(readLook({})), {});
});

test("des réglages abîmés reprennent les valeurs de départ", () => {
  for (const mauvais of [null, 3, "x", { art: "https://ailleurs/x.png" }, { art: "hoyolab:../../x.png" }, { x: "a", zoom: NaN, color: "red", first: "rien", hidden: 4 }]) {
    assert.deepEqual(readLook(mauvais), { ...defaultLook, hidden: [] });
  }
  assert.equal(readLook({ zoom: 9000 }).zoom, 300);
});

test("il reste toujours un onglet, et le premier est visible", () => {
  assert.deepEqual(readLook({ hidden: [...tabIds] }).hidden, []);
  assert.equal(readLook({ hidden: ["build"] }).first, "kits");
});

test("le cadrage reste dans l'image", () => {
  for (const [x, y] of [[0, 0], [50, 25], [100, 100]]) for (const zoom of [100, 300]) {
    const c = crop(902, 1260, 1080, 660, { x, y, zoom });
    assert.ok(c.sx >= 0 && c.sy >= 0 && c.sx + c.sw <= 902.001 && c.sy + c.sh <= 1260.001);
    assert.ok(Math.abs(c.sw / c.sh - 1080 / 660) < 1e-6, "image déformée");
  }
});

test("adresses et formes", () => {
  assert.match(artworkUrl(artPath("hoyolab:2023/11/a.png", "vignette")), /^https:\/\/upload-os-bbs\.hoyolab\.com\/upload\/2023\/11\/a\.png\?.*w_480/);
  assert.equal(artworkUrl("image/x.png"), "");
  assert.ok(otherForms(1001).includes(1224));
  assert.deepEqual(otherForms(8005), [8002]);
});

test("chaque personnage du catalogue a au moins une illustration de plus", () => {
  const liste = JSON.stringify(lire("../../ui/src/lib/art/artworks.json"));
  const pack = lire("../../src-tauri/catalogue/fr.json");
  const sans = pack.characters.filter((c) => c.id < 8000 && ![c.id, ...otherForms(c.id)].some((id) => liste.includes(String(id))));
  assert.deepEqual(sans.map((c) => c.id), []);
});
