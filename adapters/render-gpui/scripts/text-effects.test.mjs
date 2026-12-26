import assert from "node:assert/strict";
import test from "node:test";
import { rect } from "../../../scripts/platforms/value-cases/given.mjs";
import { cellUses, withoutCell } from "./platform-proofs.mjs";
import { factTree } from "./style-cases.mjs";
import { valueCases, valueModel } from "./value-models.mjs";

function keywords(node, property) {
  assert.deepEqual(node.unresolvedStyle ?? [], []);
  return node.style.filter((item) => item.property === property).map((item) => item.value.value);
}

test("EditableText uses the requested mark in either argument order, only while obscured", () => {
  const field = (...facts) => factTree("Flutter")({ tree: { tag: "input", value: "Lantern42", facts } }, "light");
  const hidden = (value) => ({ path: "widgets.EditableText.obscureText", value });
  const sign = { path: "widgets.EditableText.obscuringCharacter", value: "*" };
  const mask = (node) => keywords(node, "textMask").at(-1);
  assert.equal(mask(field(hidden(true))), '"•"');
  assert.equal(mask(field(hidden(false), sign)), undefined);
  for (const node of [field(hidden(true), sign), field(sign, hidden(true))]) {
    assert.equal(mask(node), '"*"');
    const cell = "style.textMask=text";
    assert.ok(cellUses(node).has(cell));
    const plain = withoutCell(node, cell);
    assert.equal(mask(plain), undefined);
    assert.equal(plain.props.value.value, "Lantern42");
  }
});

test("the CATextLayer end reset has an effect only with an earlier mode", () => {
  const position = "truncationPosition";
  const model = (...modes) => {
    const facts = [["QuartzCore.CALayer.frame", rect(0, 0, 220, 52)], ...modes.map((mode) => ["QuartzCore.CATextLayer.truncationMode", mode])];
    const root = { view: "CATextLayer", text: "Archive-2026-incoming-documents.pdf", facts };
    const { cases } = valueCases("appkit", { cases: { sample: { size: [220, 52], root } } });
    const result = valueModel("appkit", 0, () => "#ffffff")("sample", cases.sample, "light", 220, 52);
    return result.components[0].root.children[0].children[0];
  };
  const reset = model("middle", "end");
  const cell = "style.truncationPosition=end";
  assert.deepEqual(keywords(reset, position), ["middle", "end"]);
  assert.deepEqual(keywords(withoutCell(reset, cell), position), ["middle"]);
  assert.deepEqual(keywords(withoutCell(model("end"), cell), position), []);
  assert.deepEqual(keywords(withoutCell(reset, cell), "inlineTruncation"), ["ellipsis", "ellipsis"]);
});
