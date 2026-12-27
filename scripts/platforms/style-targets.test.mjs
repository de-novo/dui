import assert from "node:assert/strict";
import test from "node:test";
import { convertElement } from "./convert.mjs";
import { foldSelection } from "./selection-highlight.mjs";

function android(path, value, options = {}) {
  const text = `android:${path}="${value}"`;
  const file = options.styled ? "res/values/styles.xml" : "res/layout/a.xml";
  const start = options.state ? 80 : options.on ? 40 : 0;
  const from = { syntax: "inline", text, location: { file, start, end: start + text.length, line: 1, column: 1 + start } };
  return { platform: "Android", path: "R.attr." + path, value, from, ...options };
}

test("direct values replace resource values on the same target only", () => {
  const direct = android("alpha", 0.4);
  const child = android("alpha", 0.7, { styled: true, on: "header/label" });
  const disabled = android("alpha", 0.3, { styled: true, on: "header/label", state: "disabled" });
  const old = android("alpha", 0.9, { styled: true });
  for (const rows of [[old, child, disabled, direct], [direct, child, old, disabled]]) {
    const result = convertElement(rows);
    assert.deepEqual(result.style.map((d) => d.value.value), [0.4]);
    // The WASM boundary serializes the facts. Match the complete winning source range.
    assert.deepEqual(result.style[0].from, direct.from);
    assert.deepEqual(result.parts.map((p) => [p.on, p.state, p.style[0].value.value]), [
      ["header/label", undefined, 0.7],
      ["header/label", "disabled", 0.3],
    ]);
    assert.deepEqual(result.parts.map((p) => p.style[0].from), [child.from, disabled.from]);
  }
});

test("folding selected text preserves source identity, conditions and unrelated parts", () => {
  const { from } = android("textColor", [100, 90, 0, 255]);
  const when = { colorScheme: "dark" };
  const color = { property: "color", value: { kind: "color", value: "#645a00ff" }, from, when };
  const width = { property: "width", value: { kind: "length", value: 22, unit: "dp" }, from };
  const reason = { ...from, reason: "Unresolved native style value or unit" };
  const part = { on: "indicator", style: [width], unresolvedStyle: [] };
  const output = { style: [], unresolvedStyle: [], parts: [
    part, { on: "selectedText", style: [color, width], unresolvedStyle: [reason] },
  ] };
  const result = foldSelection(output);
  assert.deepEqual(result.style, [{ ...color, when: { ...when, highlight: "selection" } }]);
  assert.equal(result.style[0].from, from);
  assert.deepEqual(result.unresolvedStyle, [{ ...from, reason: "width does not apply to the highlight of selected text" }, reason]);
  assert.equal(result.unresolvedStyle[1], reason);
  assert.equal(result.parts[0], part);
  assert.equal(result.parts.length, 1);
  assert.deepEqual(when, { colorScheme: "dark" });
});
