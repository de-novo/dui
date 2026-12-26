import assert from "node:assert/strict";
import fs from "node:fs";
import { join, resolve } from "node:path";
import { pathToFileURL } from "node:url";
import { different } from "../flutter-focus/measure.mts";
import { ready } from "../metric-lengths/proof.mts";
import { groups, phases, sizes, stem, type Group } from "./controls.mts";
import { context, convert, model, remove, type Inputs, type Doc } from "./model.mts";
import { draw, image, report, retained } from "./draw.mts";

export function controls(inputs: Inputs, w: number, h: number) {
  const docs = new Map<string, Doc>();
  for (const g of groups)
    for (const phase of phases) {
      const name = stem(g, phase),
        doc = model(inputs, name, w, h);
      docs.set(name, doc);
      if (phase === "original") docs.set(name + "-deleted", remove(doc, g));
      if (g.property !== "textFitStep") docs.set(name + "-context", context(doc));
    }
  return docs;
}
function compare(
  g: Group,
  dir: string,
  out: string,
  w: number,
  h: number,
  z: number,
  originals?: string,
) {
  const sdk = phases.map((phase) => image(dir, stem(g, phase)));
  for (const png of sdk) assert.deepEqual([png.width, png.height], [w * z, h * z]);
  if (originals) retained(sdk[0], image(originals, "layout." + g.layout + "-light@" + z + "x"));
  const issues = new Set<string>();
  const delta = (name: string, i: number) => {
    const result = report(out, name);
    try {
      ready(result);
    } catch (error) {
      const reasons = [...result.open, ...result.unrenderable, ...result.unresolved];
      if (!reasons.length) throw error;
      for (const reason of reasons) issues.add(JSON.stringify(reason));
    }
    return different(sdk[i], image(out, name)).count;
  };
  const name = stem(g, "original");
  const direct = phases.map((p, i) => delta(stem(g, p), i));
  const deleted = delta(name + "-deleted", 2);
  const changed = [
    different(sdk[0], sdk[1]),
    different(sdk[0], sdk[2]),
    different(sdk[1], sdk[2]),
  ].map((d) => d.count);
  const measured =
    g.property === "textFitStep" ? [] : phases.map((p, i) => delta(stem(g, p) + "-context", i));
  const counts = { direct, deleted, changed, measured };
  if (issues.size) return { ...counts, error: Array.from(issues).join(", ") };
  return counts;
}
export async function direct(source: string, output: string, originals?: string) {
  const inputs = await convert(join(source, "res"));
  const rows = [];
  for (const [w, h] of sizes)
    for (const z of [1, 2]) {
      const key = w + "x" + h + "/" + z;
      const dir = join(source, "sdk", key),
        out = join(output, key);
      await draw(out, w, h, z, controls(inputs, w, h));
      for (const g of groups) {
        const id = { w, h, z, layout: g.layout, property: g.property };
        try {
          const counts = compare(g, dir, out, w, h, z, originals);
          rows.push({ ...id, ...counts });
        } catch (error) {
          rows.push({ ...id, error: String(error).slice(0, 320) });
        }
      }
      console.log(key, groups.length, "Android groups compared");
    }
  fs.writeFileSync(join(output, "direct.json"), JSON.stringify(rows, null, 2) + "\n");
  return rows;
}
if (process.argv[1] && pathToFileURL(process.argv[1]).href === import.meta.url) {
  await direct(resolve(process.argv[2]), resolve(process.argv[3]), process.argv[4]);
}
