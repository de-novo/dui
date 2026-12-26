import assert from "node:assert/strict";
import fs from "node:fs";
import { join, resolve } from "node:path";
import { pathToFileURL } from "node:url";
import { read } from "../metric-lengths/flutter.mts";
import { effect, restored, samePicture } from "../metric-lengths/proof.mts";
import { groups, sizes, stem, type Group } from "./controls.mts";
import { draw, image, report } from "./draw.mts";
import { context, convert, model, type Doc, type Inputs } from "./model.mts";
import { failingFace, negatives, versions } from "./variants.mts";
import type { direct } from "./direct.mts";

export type Direct = Awaited<ReturnType<typeof direct>>;
export function exact(rows: Direct, g: Group) {
  const matches = rows.filter((r) => r.layout === g.layout && r.property === g.property);
  if (matches.length !== 4) return false;
  return sizes.every(([w, h]) =>
    [1, 2].every((z) => {
      const set = matches.filter((r) => r.w === w && r.h === h && r.z === z);
      if (set.length !== 1) return false;
      const [one] = set;
      return (
        !("error" in one) &&
        one.deleted === 0 &&
        one.measured.length === 3 &&
        one.direct.length === 3 &&
        [...one.direct, ...one.measured].every((n) => n === 0) &&
        one.changed.length === 3 &&
        one.changed.every((n) => n > 8)
      );
    }),
  );
}
const ids = ["root", "layout.0"];
async function trial(inputs: Inputs, dir: string, g: Group, w: number, h: number, z: number) {
  const phase = (p: string) => stem(g, p) + "-context";
  const name = phase("original");
  const output = join(dir, "redraw", name);
  const docs = new Map<string, Doc>();
  const off = phase("omitted");
  const original = image(dir, name),
    alternate = image(dir, phase("alternate")),
    omitted = image(dir, off);
  const changed = [
    effect(original, alternate),
    effect(original, omitted),
    effect(alternate, omitted),
  ];
  const batches = ["original", "alternate"].map((p) => {
    const doc = context(model(inputs, stem(g, p), w, h));
    const base = phase(p);
    const changes = versions(doc, g, report(dir, base));
    for (const { copy, off, unit } of changes) {
      docs.set(p + "-" + unit, copy);
      docs.set(p + "-" + unit + "-removed", off);
    }
    return { p, base, changes };
  });
  for (const id of ids)
    for (const [tag, family] of negatives)
      docs.set(
        id + tag,
        failingFace(context(model(inputs, stem(g, "original"), w, h)), id, family),
      );
  await draw(output, w, h, z, docs);
  for (const id of ids)
    for (const [tag, , reason] of negatives) {
      const result = report(output, id + tag);
      assert.deepEqual(result.fontUnits[id], { unavailable: reason });
      const doc = docs.get(id + tag);
      assert.ok(doc);
      assert.throws(() => versions(doc, g, result), /unverified face or glyphs/);
    }
  const scores = [];
  for (const { p, base, changes } of batches) {
    for (const { unit, basis, value } of changes) {
      const key = p + "-" + unit;
      try {
        for (const [reference, test] of [
          [base, key],
          [off, key + "-removed"],
        ]) {
          restored(report(dir, reference), report(output, test));
          samePicture(image(dir, reference), image(output, test));
        }
        scores.push({ p, unit, basis, value });
      } catch (err) {
        scores.push({ p, unit, error: String(err).slice(0, 200) });
      }
    }
  }
  return { changed, scores };
}
export async function replay(source: string, output: string, rows: Direct) {
  const inputs = await convert(join(source, "res"));
  const scores = [];
  const selected = groups.filter((g) => exact(rows, g));
  for (const [w, h] of sizes)
    for (const z of [1, 2]) {
      const dir = join(output, w + "x" + h, String(z));
      for (const g of selected) {
        const id = { w, h, z, layout: g.layout, property: g.property };
        try {
          const result = await trial(inputs, dir, g, w, h, z);
          scores.push({ ...id, ...result });
          console.log(
            w,
            z,
            g.property,
            result.scores.filter((s) => "error" in s).length,
            "failed variants",
          );
        } catch (err) {
          console.error(g.property, String(err).slice(0, 150));
          scores.push({ ...id, error: String(err).slice(0, 300) });
        }
      }
    }
  fs.writeFileSync(join(output, "scores.json"), JSON.stringify(scores, null, 2) + "\n");
  return scores;
}
if (process.argv[1] && pathToFileURL(process.argv[1]).href === import.meta.url) {
  const output = resolve(process.argv[3]);
  await replay(resolve(process.argv[2]), output, read(join(output, "direct.json")));
}
