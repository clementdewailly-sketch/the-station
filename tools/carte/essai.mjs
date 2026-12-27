// Contrôle le paquet de la carte et les calculs de l'interface (ui/src/lib/carte.ts).
// Usage : node --test tools/carte/essai.mjs

import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";
import { busiest, byLevel, chestPoints, counted, family, finished, imagePath, imageUrl, opened, tally, unfinished } from "../../ui/src/lib/carte.ts";

const pack = JSON.parse(readFileSync(new URL("../../src-tauri/catalogue/carte.json", import.meta.url), "utf8"));
const labels = new Map(pack.labels.map((l) => [l.id, l]));
const zones = pack.worlds.flatMap((w) => w.zones);

test("la progression d'une zone compte ses salles, sans les textes ni les ennemis", () => {
  const w = pack.worlds.find((x) => x.zones.some((z) => z.parent));
  const room = w.zones.find((z) => z.parent && tally([z], labels, new Set()).total);
  const all = family(w, room.parent);
  assert.ok(all.includes(room));
  const points = all.flatMap((z) => z.floors.flatMap((f) => f.points)).filter((p) => counted(labels.get(p[1]).kind));
  assert.deepEqual(tally(all, labels, new Set([points[0][0]])), { found: 1, total: points.length });
});

test("les étages vont du plus bas au plus haut", () => {
  const f = (name) => ({ name });
  assert.deepEqual(byLevel([f("N2"), f("RdC"), f("N-1"), f("N1")]).map((x) => x.name), ["N-1", "RdC", "N1", "N2"]);
  assert.deepEqual(byLevel([f("Vue 2"), f("Vue 1")]).map((x) => x.name), ["Vue 2", "Vue 1"]);
});

test("les coffres comptés par HoYoLAB, et les zones où il en reste", () => {
  const counted = zones.filter((z) => z.chests);
  assert.ok(counted.length > 60 && counted.every((z) => !z.parent), `${counted.length} zones comptées`);
  const [a, b, c] = counted.filter((z) => z.chests >= 5);
  const reads = { at: 1, zones: { [a.id]: [a.chests - 1, a.chests], [b.id]: [b.chests, b.chests], [c.id]: [c.chests - 4, c.chests] } };
  assert.deepEqual(opened([a, b], reads), { found: a.chests + b.chests - 1, total: a.chests + b.chests });
  assert.deepEqual(unfinished(pack, reads).map((u) => [u.zone.id, u.left]), [[c.id, 4], [a.id, 1]]);
  const w = pack.worlds.find((x) => x.zones.includes(b));
  assert.ok(finished(w, reads).includes(b) && !finished(w, reads).includes(a) && !finished(w, null).length);
  // HoYoLAB compte les coffres visibles, salles comprises : c'est ce qui permet de les cocher.
  const exact = pack.worlds.flatMap((x) => x.zones.filter((z) => z.chests && chestPoints(x, z.id, labels).length === z.chests));
  assert.ok(exact.length > counted.length * 0.6, `${exact.length} zones exactes sur ${counted.length}`);
  // Jamais lu : rien n'est annoncé comme manquant.
  assert.deepEqual([opened(zones, null).total, unfinished(pack, null).length], [0, 0]);
});

test("chaque point est posé sur son plan, et chaque image vient de HoYoverse", () => {
  let out = 0;
  let n = 0;
  for (const z of zones) {
    assert.ok(z.name && busiest(z), `zone ${z.id}`);
    for (const f of z.floors) {
      assert.match(imageUrl(imagePath(pack, f.img, "plan")), /^https:\/\/[\w-]+\.(hoyoverse|mihoyo)\.com\/.+format,webp$/);
      for (const p of f.points) {
        n++;
        const [x, y] = [f.origin[0] + p[2], f.origin[1] + p[3]];
        if (x < 0 || y < 0 || x > f.size[0] || y > f.size[1]) out++;
      }
    }
  }
  assert.ok(out < n * 0.01, `${out} points hors de leur plan sur ${n}`);
});
