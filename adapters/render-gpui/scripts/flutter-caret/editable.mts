// A focused EditableText mapped to an input. The renderer has no controller
// position for this route. The selection is only recorded in the results.
import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import fs from "node:fs";
import { join, resolve } from "node:path";
import { drawInDui, repoRoot } from "../chrome-models.mjs";
import { observations } from "./observations.mts";
import { metricTree, model, read, sizes } from "../metric-lengths/flutter.mts";
import { type Node } from "../metric-lengths/proof.mts";
import { withoutCell } from "../platform-proofs.mjs";

const [input, output] = process.argv.slice(2);
assert.ok(input && output, "expected SDK output and comparison folder");
const sdk = resolve(input),
  out = resolve(output);
const source = "scripts/platforms/flutter-host/test/caret_controls_test.dart";
const sha256 = createHash("sha256")
  .update(fs.readFileSync(join(repoRoot, source)))
  .digest("hex");
const jobs: string[] = [];

function render(w: number, h: number, z: number) {
  const key = w + "x" + h + "/" + z,
    dir = join(sdk, key),
    draw = join(out, key);
  fs.mkdirSync(draw, { recursive: true });
  const names = fs
    .readdirSync(dir)
    .filter((f) => f.endsWith(".png"))
    .map((f) => f.slice(0, -4))
    .sort();
  assert.equal(names.length, 58);
  function add(name: string, tree: Node) {
    const file = join(draw, name + ".json");
    const doc = model(tree, false);
    doc.files[0].sha256 = sha256;
    fs.writeFileSync(file, JSON.stringify(doc));
    jobs.push([file, join(draw, name + ".png"), w, h, z, z].join("\t"));
  }
  for (const name of names) {
    const root = metricTree(read(join(dir, name + ".json")));
    add(name, root);
    if (name.endsWith("-wide"))
      add(name + "-delete", withoutCell(root, "style.caretWidth=length:dp"));
    if (name.endsWith("-over"))
      add(name + "-delete", withoutCell(root, "style.caretLayer=above-text"));
  }
}

for (const [w, h] of sizes) for (const z of [1, 2]) render(w, h, z);
const list = join(out, "jobs.tsv");
fs.writeFileSync(list, jobs.join("\n") + "\n");
await drawInDui(list);
const { tsv, rows } = observations(sdk, out);
fs.writeFileSync(join(out, "editable.tsv"), tsv);
const square = rows.filter((r) => r.name.endsWith("-square"));
assert.equal(square.length, 8);
for (const row of square) assert.equal(row.delta.count, 0, row.name);
