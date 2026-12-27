import assert from "node:assert/strict";
import fs from "node:fs";
import { join } from "node:path";
import { pathToFileURL } from "node:url";
import { repoRoot } from "../chrome-models.mjs";
import { sizes } from "../android-lengths/controls.mts";
import { draw, image, report } from "../android-lengths/draw.mts";
import { context, model, type Doc, type Inputs } from "../android-lengths/model.mts";
import { different } from "../flutter-focus/measure.mts";
import { ready } from "../metric-lengths/proof.mts";

import { baseline } from "./baseline.mts";
import { cases } from "./controls.mts";

export async function inputs(dir: string, density: number) {
  const script = (file: string) =>
    import(pathToFileURL(join(repoRoot, "scripts/platforms", file + ".mjs")).href);
  const { androidLayout } = await script("android"),
    { appResources } = await script("android-app");
  const { treeOf } = await import(new URL("../style-cases.mjs", import.meta.url).href);
  const res = join(dir, "res"),
    resources = appResources(res),
    result: Inputs = new Map();
  for (const [name, xml] of cases().layouts) {
    assert.equal(fs.readFileSync(join(res, "layout", name + ".xml"), "utf8"), xml);
    const element = androidLayout("host", Buffer.from(xml), {
      direction: "ltr",
      resources,
      density,
    });
    const node = treeOf(element, { scheme: "light", states: [] });
    assert.equal(node.id, "layout.0");
    result.set(name, { node, xml });
  }
  return result;
}

type Line = { style: { font: { size: number } }; text: string; baseline: number; width: number };
export function details(out: string, name: string, z: number) {
  const record = report(out, name);
  ready(record);
  const box = record.boxes.find((b) => b.id === "layout.0") as
    | { width: number; height: number; textLines?: Line[] }
    | undefined;
  assert.ok(box);
  const lines = (box.textLines ?? []).map((l) => ({
    text: l.text,
    size: l.style.font.size * z,
    advance: l.width * z,
    baseline: l.baseline * z,
  }));
  return { width: box.width, height: box.height, lines };
}
export async function compare(dir: string) {
  const before = baseline(join(dir, "res"));
  const results = [];
  for (const z of [1, 2]) {
    const actual = await inputs(dir, z);
    for (const [w, h] of sizes) {
      const screen = w + "x" + h,
        key = screen + "/" + z,
        sdk = join(dir, "sdk", key),
        out = join(dir, "dui", key);
      const docs = new Map<string, Doc>();
      for (const [name, value] of actual) {
        if (name.startsWith("invalid_")) continue;
        const doc = model(actual, name, w, h);
        docs.set(name, doc);
        if (/^(?:turn_)?(dash|gap)_/.test(name)) docs.set(name + "_context", context(doc));
        if (JSON.stringify(value) !== JSON.stringify(before.get(name)))
          docs.set(name + "_before", model(before, name, w, h));
      }
      await draw(out, w, h, z, docs);
      for (const name of actual.keys()) {
        const file = join(sdk, name + ".txt");
        const metrics = fs.existsSync(file) ? fs.readFileSync(file, "utf8").trim() : "";
        if (name.startsWith("invalid_")) {
          assert.match(metrics, /^java.lang.IllegalArgumentException:/);
          results.push({ screen, z, name, metrics });
          continue;
        }
        const ref = image(sdk, name);
        assert.deepEqual([ref.width, ref.height], [w * z, h * z]);
        const read = (id: string) => ({
          ...details(out, id, z),
          pixels: different(ref, image(out, id)).count,
        });
        const after = read(name);
        const prior = docs.has(name + "_before") ? read(name + "_before") : after;
        const omitted = name.replace(/_[^_]+$/, "_omitted");
        const changed = different(ref, image(sdk, omitted)).count;
        const effect = different(image(out, name), image(out, omitted)).count;
        results.push({ screen, z, name, metrics, prior, after, changed, effect });
      }
      fs.writeFileSync(join(dir, "results.json"), JSON.stringify(results, null, 2) + "\n");
      console.log(key, docs.size, "models", results.length, "measurements");
    }
  }
}
if (process.argv[1] && pathToFileURL(process.argv[1]).href === import.meta.url)
  await compare(process.argv[2]);
