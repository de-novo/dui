// Recover the widget's constructor style before applying its authored layer.
// A bare input with neither declaration remains a separate negative control.
import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import fs from "node:fs";
import { join, resolve } from "node:path";
import { drawInDui, repoRoot } from "../chrome-models.mjs";
import { metricTree, model, read, sizes } from "../metric-lengths/flutter.mts";
import { withoutCell } from "../platform-proofs.mjs";
import { different } from "../flutter-focus/measure.mts";
import { readPng } from "../png.mjs";
import { ready, samePicture } from "../metric-lengths/proof.mts";

export function widgetLayer(tree: ReturnType<typeof metricTree>, defaults: unknown[]) {
  const base = metricTree({ tree: { tag: "input", facts: defaults } });
  const layer = base.style.filter((d) => d.property === "caretLayer");
  assert.deepEqual(
    layer.map((d) => d.value),
    [{ kind: "keyword", value: "below-text" }],
  );
  const result = structuredClone(tree);
  const field = result.children[0];
  const own = field.style.filter((d) => d.property === "caretLayer");
  assert.equal(own.length, 1);
  const i = field.style.indexOf(own[0]);
  if (own[0].value.value === "below-text") assert.deepEqual(own[0], layer[0]);
  else {
    assert.deepEqual(own[0].value, { kind: "keyword", value: "above-text" });
    field.style.splice(i, 0, ...layer);
  }
  return result;
}
const names = ["implicit", "under", "over", "removed", "bare"];
const sha256 = createHash("sha256")
  .update(
    fs.readFileSync(join(repoRoot, "scripts/platforms/flutter-host/test/caret_layers_test.dart")),
  )
  .digest("hex");
export async function layers(input: string, output: string) {
  const rows = [];
  for (const [w, h] of sizes)
    for (const z of [1, 2]) {
      const key = w + "x" + h + "/" + z,
        dir = resolve(input, key),
        out = resolve(output, key);
      fs.mkdirSync(out, { recursive: true });
      const defaults = read(join(dir, "defaults.json"));
      const jobs: string[] = [];
      const samples = fs
        .readdirSync(dir)
        .filter((n) => n.endsWith("-implicit.png"))
        .map((n) => n.slice(0, -13))
        .sort();
      assert.equal(samples.length, 8);
      for (const name of samples) {
        const load = (phase: string) => metricTree(read(join(dir, name + "-" + phase + ".json")));
        const original = load("over");
        const raw = withoutCell(original, "style.caretLayer=above-text");
        const [implicit, under, over] = [load("implicit"), load("under"), original].map((tree) =>
          widgetLayer(tree, defaults),
        );
        const removed = withoutCell(over, "style.caretLayer=above-text");
        assert.deepEqual(implicit, under);
        assert.deepEqual(removed, implicit);
        for (const [i, tree] of [implicit, under, over, removed, raw].entries()) {
          const path = join(out, name + "-" + names[i]);
          const doc = model(tree, false);
          doc.files[0].sha256 = sha256;
          fs.writeFileSync(path + ".json", JSON.stringify(doc));
          jobs.push([path + ".json", path + ".png", w, h, z, z].join("\t"));
        }
      }
      const list = join(out, "jobs.tsv");
      fs.writeFileSync(list, jobs.join("\n") + "\n");
      await drawInDui(list);
      for (const name of samples) {
        const get = (folder: string, phase: string) =>
          readPng(join(folder, name + "-" + phase + ".png"));
        const off = get(dir, "implicit"),
          on = get(dir, "over");
        samePicture(off, get(dir, "under"));
        samePicture(get(out, "removed"), get(out, "implicit"));
        const differences = names.map((phase) => {
          ready(read(join(out, name + "-" + phase + ".png.json")));
          return different(phase === "over" ? on : off, get(out, phase)).count;
        });
        rows.push({ w, h, z, name, changed: different(on, off).count, differences });
      }
    }
  fs.writeFileSync(join(output, "layers.json"), JSON.stringify(rows, null, 2) + "\n");
  return rows;
}
