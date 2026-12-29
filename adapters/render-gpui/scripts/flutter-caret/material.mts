// Send the public widget facts through the control adapter before expanding
// the Flutter look. The SDK rectangles and pixels are comparison outputs only.
import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import { repoRoot } from "../chrome-models.mjs";
import { factTree } from "../style-cases.mjs";
import { cellUses, withoutCell } from "../platform-proofs.mjs";

type Input = {
  type: string;
  arguments: object;
  facts: { path: string; value: unknown; unit?: string }[];
  surface: number[];
};
const cell = "style.caretWidth=length:dp";
export function widget({ type, arguments: args, facts }: Input) {
  assert.equal(type, "material.TextField");
  const control = factTree("Flutter")({ tree: { type, arguments: args, facts } });
  assert.ok(!control.unresolvedStyle?.length, JSON.stringify(control.unresolvedStyle));
  return control;
}
export function controls(inputs: Input[]) {
  const [base, other, wide] = inputs.map(widget);
  assert.ok(!cellUses(base).has(cell));
  for (const [i, tree] of [other, wide].entries()) {
    assert.ok(cellUses(tree).has(cell));
    assert.deepEqual(
      tree.style.filter((d) => d.property === "caretWidth").map((d) => d.value),
      [{ kind: "length", value: i === 0 ? 6 : 10, unit: "dp" }],
    );
    assert.deepEqual(withoutCell(tree, cell), base);
  }
  return [base, other, wide];
}
export function material(input: Input, width: number, height: number) {
  const child = widget(input);
  const location = child.location;
  const say = (property: string, value: object) => ({
    property,
    value,
    from: { syntax: "inline", text: "host", location },
  });
  const px = (property: string, value: number) =>
    say(property, { kind: "length", value, unit: "px" });
  const word = (property: string, value: string) => say(property, { kind: "keyword", value });
  const color = "#" + input.surface.map((c) => c.toString(16).padStart(2, "0")).join("");
  const root = {
    kind: "element",
    tag: "div",
    id: "root",
    location,
    style: [
      word("boxSizing", "border-box"),
      px("width", width),
      px("height", height),
      say("background", { kind: "color", value: color }),
      word("direction", "column"),
      word("alignItems", "start"),
      ...["Top", "Bottom", "Start", "End"].map((edge) => px("padding" + edge, 32)),
    ],
    children: [child],
  };
  const source = "scripts/platforms/flutter-host/test/material_caret_test.dart";
  const sha256 = createHash("sha256")
    .update(readFileSync(join(repoRoot, source)))
    .digest("hex");
  return {
    schemaVersion: 1,
    extractor: { name: "flutter-caret", version: "1" },
    files: [{ path: "host", language: "dart", sha256 }],
    components: [{ id: "host#field", name: "field", location, root }],
    documentStyle: { rootFontSize: { value: 13, unit: "px" }, colorScheme: "light" },
  };
}
