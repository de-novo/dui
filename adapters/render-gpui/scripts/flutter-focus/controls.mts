import assert from "node:assert/strict";
import fs from "node:fs";
import { join } from "node:path";
import { createHash } from "node:crypto";
import { repoRoot } from "../chrome-models.mjs";
import { factTree, factEnvironment } from "../style-cases.mjs";
import { cellUses, withoutCell } from "../platform-proofs.mjs";
import { model, read, sizes } from "../metric-lengths/flutter.mts";
import type { Node } from "../metric-lengths/proof.mts";

export const cases = [
  ["lensFocusOffsetX", "focusRight", "focusZero", "focusLeft", "case.0.1"],
  ["caretCornerRadius", "caretSmall", "caretSmallNone", "caretSmallOther", "case.0"],
  ["caretCornerRadius", "caretRound", "caretRoundNone", "caretRoundOther", "case.0"],
  ["caretWidth", "caret", "caretNoWidth", "caretOtherWidth", "case.0"],
  ["caretHeight", "caret", "caretNoHeight", "caretOtherHeight", "case.0"],
  ["scrollbarThickness", "left", "leftNoWidth", "leftOtherWidth", "case.0"],
] as const;
export type Case = (typeof cases)[number];

export function expanded(root: Node, environment: unknown) {
  const base = model(root, false);
  const source = "scripts/platforms/flutter-host/test/focus_controls_test.dart";
  const sha256 = createHash("sha256")
    .update(fs.readFileSync(join(repoRoot, source)))
    .digest("hex");
  return {
    ...base,
    files: [...base.files, { path: source, language: "dart", sha256 }],
    environment,
  };
}

export function inputs(native: string, [property, given, off, other]: Case) {
  const load = (name: string) => read(join(native, name + ".json"));
  const environment = factEnvironment(load(given));
  const tree = (name: string) => {
    const input = load(name);
    assert.deepEqual(factEnvironment(input), environment);
    const root = factTree("Flutter")(input);
    assert.ok(!JSON.stringify(root).includes('"unresolvedStyle"'), name);
    return root as Node;
  };
  const direct = tree(given),
    changed = tree(other);
  const cell = "style." + property + "=length:dp";
  assert.ok(cellUses(direct).has(cell), cell);
  const omitted = withoutCell(direct, cell);
  assert.deepEqual(withoutCell(changed, cell), omitted);
  assert.notDeepEqual(changed, direct);
  // A null RawScrollbar thickness is an SDK default, not a length of zero.
  // Retain the measured SDK reference and compare deletion with that reference.
  const control = property === "scrollbarThickness" ? undefined : tree(off);
  if (control) assert.deepEqual(withoutCell(control, cell), omitted);
  return { direct, changed, omitted, control, environment };
}

export function originals(out: string) {
  const jobs: string[] = [];
  for (const [w, h] of sizes)
    for (const group of cases) {
      const [property, given] = group;
      const dir = join(out, w + "x" + h),
        draw = join(dir, given + "-" + property);
      fs.mkdirSync(draw, { recursive: true });
      const { environment, ...trees } = inputs(join(dir, "controls"), group);
      for (const [name, tree] of Object.entries(trees)) {
        if (!tree) continue;
        const file = join(draw, name + ".json");
        fs.writeFileSync(file, JSON.stringify(expanded(tree, environment)));
        for (const scale of [1, 2])
          jobs.push([file, join(draw, name + "-" + scale + ".png"), w, h, scale, 1].join("\t"));
      }
    }
  fs.writeFileSync(join(out, "jobs.tsv"), jobs.join("\n") + "\n");
}
