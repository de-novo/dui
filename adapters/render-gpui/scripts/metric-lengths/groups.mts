// Each control changes a single SDK argument or one edge of a compound argument.
// The external name is also used by the per-cell replay command.
import assert from "node:assert/strict";
import { join } from "node:path";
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
  for (const [property, [zero, other]] of Object.entries(controls)) {
    const cell = "style." + property + "=length:dp";
    assert.equal(cells["flutter-styles " + cell], "shown in " + picture + " (dark)");
    // Flutter still exposes the other members of Offset and EdgeInsets when
    // one is zero. Draw a true omission as well, without changing its peers.
    const omitted = withoutCell(trees[given], cell);
    for (const name of [zero, other])
      assert.deepEqual(withoutCell(trees[name], cell), omitted, name);
    trees["omit-" + property] = omitted;
  }
  return { trees, environment };
}
