// Only the Flutter SDK input tree is converted. Rectangles and captures
// remain outside the model and are read solely to check the finished result.
import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import fs from "node:fs";
import { join } from "node:path";
import { repoRoot } from "../chrome-models.mjs";
import { factTree, type FactElement } from "../style-cases.mjs";
import { readProofs, withoutCell } from "../platform-proofs.mjs";
import type { Node, Report } from "./proof.mts";

export const sizes = [
  [390, 844],
  [1440, 920],
] as const;
export const scenes = ["given", "noWidth", "otherWidth", "noHeight", "otherHeight"];
export const axes = ["Width", "Height"];
export const family = "Droid Sans Fallback";
export const read = (file: string) => JSON.parse(fs.readFileSync(file, "utf8"));

export function model(root: Node, steps = true) {
  const source =
    "scripts/platforms/flutter-host/test/" +
    (steps ? "metric_lengths_test.dart" : "metric_controls_test.dart");
  const sha256 = createHash("sha256")
    .update(fs.readFileSync(join(repoRoot, source)))
    .digest("hex");
  const size = root.style.find((d) => d.property === "fontSize")?.value.value;
  assert.ok(typeof size === "number" && size > 0);
  return {
    schemaVersion: 1,
    extractor: { name: "metric-proof", version: "1" },
    files: [{ path: "host", language: "dart", sha256 }],
    components: [{ id: "host#metrics", name: "metrics", location: root.location, root }],
    documentStyle: { rootFontSize: { value: size, unit: "px" }, colorScheme: "dark" },
  };
}

export function metricTree(input: { tree: unknown }): Node {
  function check(node: FactElement): asserts node is Node {
    for (const child of node.children) {
      assert.equal(child.kind, "element", "unexpected text in length control");
      check(child);
    }
  }
  const root = factTree("Flutter")(input);
  check(root);
  return root;
}

export function inputs(native: string) {
  const trees: Record<string, Node> = {};
  const known = read(join(repoRoot, "rules/controls/measured/flutter-styles.v1.json")).cases[
    "style.size_steps-material3"
  ];
  for (const scene of scenes) {
    const raw = read(join(native, scene + ".json"));
    const item = raw.tree.children[0];
    if (scene === "given") {
      assert.deepEqual(
        {
          ...item,
          facts: item.facts.filter(
            (f: { path: string }) => f.path !== "widgets.DefaultTextStyle.style",
          ),
        },
        known.tree,
      );
    }
    trees[scene] = metricTree(raw);
  }
  const { cells } = readProofs();
  for (const axis of axes) {
    const direct = "style." + axis.toLowerCase() + "Step=length:dp";
    assert.match(cells["flutter-styles " + direct], /^shown in style\.size_steps-material3 /);
    for (const name of ["given", "other" + axis]) {
      assert.deepEqual(withoutCell(trees[name], direct), trees["no" + axis]);
    }
  }
  return trees;
}

export function compareBoxes(report: Report, native: string, scene: string, target?: string) {
  const expected = read(join(native, scene + ".boxes.json"));
  const ids = target ? ["case", target] : ["case", "case.0", "case.0.0"];
  assert.equal(expected.length, ids.length);
  if (!target) assert.equal(report.boxes.length, expected.length);
  const actual = ids.map((id) => {
    const box = report.boxes.find((b) => b.id === id);
    assert.ok(box, id);
    return [box.x, box.y, box.width, box.height];
  });
  assert.deepEqual(actual, expected, scene);
}

export function wrongFace(root: Node, face: string, id = "case.0") {
  const changed = structuredClone(root);
  const node = id
    .split(".")
    .slice(1)
    .reduce((parent, pos) => parent.children[Number(pos)], changed);
  assert.equal(node.id, id);
  const name = node.style.find((d) => d.property === "fontFamily");
  assert.ok(name);
  name.value.value = face;
  return changed;
}
