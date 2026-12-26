// Each control changes a single SDK argument or one edge of a compound argument.
// The external name is also used by the per-cell replay command.
import assert from "node:assert/strict";
import { join } from "node:path";
import { repoRoot } from "../chrome-models.mjs";
import { factTree, factEnvironment } from "../style-cases.mjs";
import { readProofs, withoutCell } from "../platform-proofs.mjs";
import { inputs, read } from "./flutter.mts";
import type { Node } from "./proof.mts";

export type Group = {
  picture: string;
  given: string;
  id: string;
  controls: Record<string, [string, string]>;
};

export const steps: Group = {
  picture: "style.size_steps-material3",
  given: "given",
  id: "case.0",
  controls: { widthStep: ["noWidth", "otherWidth"], heightStep: ["noHeight", "otherHeight"] },
};

export const groups: Group[] = [
  steps,
  {
    picture: "style.scrollbar_insets_left-material3",
    given: "left",
    id: "case.0",
    controls: {
      scrollbarInsetTop: ["leftNoTop", "leftOtherTop"],
      scrollbarInsetBottom: ["leftNoBottom", "leftOtherBottom"],
      scrollbarInsetStart: ["leftNoSide", "leftOtherSide"],
    },
  },
  {
    picture: "style.scrollbar_insets-material3",
    given: "right",
    id: "case.0",
    controls: { scrollbarInsetEnd: ["rightNoSide", "rightOtherSide"] },
  },
  {
    picture: "style.caret_over_text-material3",
    given: "caret",
    id: "case.0",
    controls: {
      caretOffsetX: ["caretNoX", "caretOtherX"],
      caretOffsetY: ["caretNoY", "caretOtherY"],
    },
  },
  {
    picture: "style.lens_focus-material3",
    given: "lens",
    id: "case.0.1",
    controls: { lensFocusOffsetY: ["lensNo", "lensOther"] },
  },
];

// Conversion can emit several declarations for a control (for example,
// the one-line caret default plus an explicit height). Do not pick one.
function amount(tree: Node, property: string, id?: string) {
  const matches: { node: Node; value: Node["style"][number]["value"] }[] = [];
  function collect(node: Node) {
    for (const d of node.style)
      if (d.property === property) {
        assert.ok(!d.when);
        matches.push({ node, value: d.value });
      }
    node.children.forEach(collect);
  }
  collect(tree);
  assert.equal(matches.length, 1, property);
  const [{ node, value }] = matches;
  if (id) assert.equal(node.id, id);
  assert.equal(value.kind, "length");
  assert.equal(value.unit, "dp");
  assert.ok(typeof value.value === "number" && Number.isFinite(value.value));
  return value.value;
}

export function controlInputs(group: Group, native: string) {
  const { given, controls, picture } = group;
  const raw = read(join(native, given + ".json"));
  const environment = factEnvironment(raw);
  const trees: Record<string, Node> = {};
  if (group === steps) return { trees: inputs(native), environment };
  for (const scene of [given, ...Object.values(controls).flat()]) {
    const input = read(join(native, scene + ".json"));
    assert.deepEqual(factEnvironment(input), environment);
    trees[scene] = factTree("Flutter")(input);
  }
  const { cells } = readProofs();
  const measured = read(join(repoRoot, "rules/controls/measured/flutter-styles.v1.json"));
  const original = factTree("Flutter")(measured.cases[picture]);
  for (const [property, [zero, other]] of Object.entries(controls)) {
    const cell = "style." + property + "=length:dp";
    assert.equal(cells["flutter-styles " + cell], "shown in " + picture + " (dark)");
    assert.equal(amount(trees[given], property, group.id), amount(original, property));
    assert.equal(amount(trees[zero], property, group.id), 0);
    assert.notEqual(amount(trees[other], property, group.id), amount(original, property));
    // Flutter still exposes the other members of Offset and EdgeInsets when
    // one is zero. Draw a true omission as well, without changing its peers.
    const omitted = withoutCell(trees[given], cell);
    for (const name of [zero, other])
      assert.deepEqual(withoutCell(trees[name], cell), omitted, name);
    trees["omit-" + property] = omitted;
  }
  return { trees, environment };
}
