// Use the actual TextField author style and the inherited SDK font context.
// No measurements or screenshots are inputs to conversion.
import assert from "node:assert/strict";
import { join } from "node:path";
import { controls, material } from "../flutter-caret/material.mts";
import { factTree } from "../style-cases.mjs";
import { withoutCell } from "../platform-proofs.mjs";
import { family, read } from "../metric-lengths/flutter.mts";
import { alternatives, measuredBasis, type Node, type Report } from "../metric-lengths/proof.mts";

export const property = "caretWidth",
  cell = "style.caretWidth=length:dp";
export const examples = ["empty-default", "empty-6", "empty-10"];
export type Doc = ReturnType<typeof material>;
export function treeOf(doc: Doc): Node {
  const root = doc.components[0].root;
  assert.equal(root.children.length, 1);
  assert.deepEqual(root.children[0].children, []);
  return root as Node;
}
export function replace(doc: Doc, tree: Node) {
  const copy = structuredClone(doc);
  Object.assign(copy.components[0].root, tree);
  return copy;
}
export function fields(dir: string, w: number, h: number) {
  const inputs = examples.map((n) => read(join(dir, n + ".json")));
  controls(inputs);
  const docs = inputs.map((input) => {
    const doc = material(input, w, h);
    doc.components[0].root.children[0].children ??= [];
    const ambient = factTree("Flutter")({
      tree: {
        tag: "Column",
        facts: [{ path: "widgets.DefaultTextStyle.style", value: input.ambient }],
      },
    });
    assert.ok(!ambient.unresolvedStyle?.length);
    const font = ambient.style.filter(
      (d) => d.property === "fontFamily" || d.property === "fontSize",
    );
    assert.equal(font.length, 2);
    treeOf(doc).style.push(...font);
    doc.documentStyle.rootFontSize.value = input.ambient.fontSize.value;
    return doc;
  });
  const [off, ...given] = docs;
  for (const doc of given) assert.deepEqual(replace(doc, withoutCell(treeOf(doc), cell)), off);
  return docs;
}
export function versions(doc: Doc, off: Doc, report: Report) {
  const tree = treeOf(doc);
  const { node, own } = measuredBasis(tree, property, report, family);
  assert.equal(node.id, "case");
  const bars = report.boxes.filter((b) => b.id.endsWith("-caret"));
  assert.equal(bars.length, 1);
  assert.deepEqual(
    report.fontUnits[bars[0].id],
    own,
    "the expanded bar uses a different font context",
  );
  return alternatives(tree, property, report, family).map(({ tree, unit, value, basis, cell }) => {
    const removed = replace(doc, withoutCell(tree, cell));
    assert.deepEqual(removed, off);
    return { rewritten: replace(doc, tree), removed, unit, value, basis };
  });
}
export function negative(doc: Doc, id: string, face: string) {
  const copy = structuredClone(doc);
  const root = treeOf(copy);
  const node = id === "case" ? root.children[0] : root;
  assert.equal(node.id, id);
  const font = node.style.find((d) => d.property === "fontFamily");
  assert.ok(font);
  font.value.value = face;
  return copy;
}
