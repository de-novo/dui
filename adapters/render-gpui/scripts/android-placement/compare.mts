// Independent static conversion. Geometry, colors and measured SDK pixels
// from these controls are never arguments to the XML reader or renderer.
import assert from "node:assert/strict";
import fs from "node:fs";
import { createHash } from "node:crypto";
import { type Node } from "../metric-lengths/proof.mts";
import { join, resolve } from "node:path";
import { pathToFileURL } from "node:url";
import { repoRoot } from "../chrome-models.mjs";
import { sizes, phases } from "../android-lengths/controls.mts";
import { model, type Inputs } from "../android-lengths/model.mts";
import { draw, image, report } from "../android-lengths/draw.mts";
import { different } from "../flutter-focus/measure.mts";
import { cases, names } from "./controls.mts";

export async function convert(res: string) {
  const load = (name: string) => import(pathToFileURL(join(repoRoot, name + ".mjs")).href);
  const { appResources } = await load("scripts/platforms/android-app");
  const { androidLayout } = await load("scripts/platforms/android");
  const { treeOf } = await load("adapters/render-gpui/scripts/style-cases");
  const resources = appResources(res);
  const inputs: Inputs = new Map();
  const failures = new Map<string, string>();
  for (const one of cases)
    for (const phase of phases) {
      const { id, xml, bitmap } = names(one, phase);
      assert.equal(fs.readFileSync(join(res, "layout", id + ".xml"), "utf8"), xml);
      if (bitmap) {
        assert.equal(fs.readFileSync(join(res, "drawable", id + ".xml"), "utf8"), bitmap);
        if (!resources("@drawable/" + id)) {
          failures.set(
            id,
            "bitmap XML drawable is not resolved by the application resource reader",
          );
          continue;
        }
      }
      const parts = androidLayout("host", Buffer.from(xml), { direction: "ltr", resources });
      const node = treeOf(parts, { scheme: "light", states: [] });
      assert.equal(node.id, "layout.0");
      inputs.set(id, { node, xml });
    }
  return { inputs, failures };
}
const digest = (pixels: Uint8Array | string) => createHash("sha256").update(pixels).digest("hex");
function problems(node: Node): unknown[] {
  return [...(node.unresolvedStyle ?? []), ...node.children.flatMap(problems)];
}
function counts(
  dir: string,
  root: string,
  key: string,
  w: number,
  h: number,
  z: number,
  failures: Map<string, string>,
  inputs: Inputs,
) {
  return cases.map((one) => {
    const files = phases.map((p) => names(one, p).id);
    const sdk = files.map((f) => image(join(root, "sdk", key), f));
    for (const p of sdk) assert.deepEqual([p.width, p.height], [w * z, h * z]);
    const change = [
      [0, 1],
      [0, 2],
      [1, 2],
    ].map(([a, b]) => different(sdk[a], sdk[b]).count);
    const all = files.map((f, i) => {
      const error = failures.get(f);
      if (error) return { error };
      const result = report(dir, f);
      assert.equal(result.error, undefined);
      assert.ok(result.boxes.length && result.fontUnits);
      const source = inputs.get(f);
      assert.ok(source);
      const issues = [
        ...problems(source.node),
        ...result.open,
        ...result.unrenderable,
        ...result.unresolved,
      ];
      const actual = image(dir, f);
      const diff = different(actual, sdk[i]).count;
      const wrong = different(actual, sdk[i === 0 ? 1 : 0]).count;
      return {
        diff,
        wrong,
        issues,
        model: digest(JSON.stringify(source.node)),
        rgba: digest(actual.pixels),
      };
    });
    return { key, id: one.id, change, all, sdk: sdk.map((image) => digest(image.pixels)) };
  });
}
export async function compare(root: string) {
  const { inputs, failures } = await convert(join(root, "res"));
  const rows = [];
  for (const [w, h] of sizes)
    for (const z of [1, 2]) {
      const key = w + "x" + h + "/" + z;
      const dir = join(root, "dui", key);
      const docs = new Map([...inputs.keys()].map((id) => [id, model(inputs, id, w, h)]));
      await draw(dir, w, h, z, docs);
      rows.push(...counts(dir, root, key, w, h, z, failures, inputs));
      console.log(key, docs.size, "models compared");
    }
  assert.equal(rows.length, cases.length * 4);
  fs.writeFileSync(join(root, "results.json"), JSON.stringify(rows, null, 2) + "\n");
}
if (process.argv[1] && pathToFileURL(process.argv[1]).href === import.meta.url)
  await compare(resolve(process.argv[2]));
