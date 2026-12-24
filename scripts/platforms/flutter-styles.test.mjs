import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";
import { factTree } from "../../adapters/render-gpui/scripts/style-cases.mjs";

const { cases } = JSON.parse(readFileSync(new URL("../../rules/controls/measured/flutter-styles.v1.json", import.meta.url), "utf8"));
const model = (name) => factTree("Flutter")(cases[`style.${name}-material3`]);
const every = (node) => [node, ...(node.children ?? []).flatMap(every)];
/// The last value of a property on the first element that declares it.
const valueOf = (name, property) =>
  every(model(name)).map(({ style = [] }) => style.findLast((one) => one.property === property)?.value).find(Boolean);

test("every fact of the style cases is converted", () => {
  const open = Object.keys(cases).flatMap((name) => every(factTree("Flutter")(cases[name])).flatMap(({ unresolvedStyle = [] }) => unresolvedStyle.map(({ text }) => `${name}: ${text}`)));
  assert.deepEqual(open, []);
});

test("a text scaler multiplies the size of the text", () => {
  assert.equal(valueOf("text_scale", "textScale").kind, "number");
});

test("the heights of a selection are Flutter's box heights", () => {
  const heights = ["tight", "max", "includeLineSpacingMiddle", "includeLineSpacingTop", "includeLineSpacingBottom", "strut"];
  assert.deepEqual(heights.map((name) => valueOf(`selection_height_${name}`, "selectionHighlightHeight").value), ["glyphs", "auto", "line", "line-from-top", "line-to-bottom", "strut"]);
});

test("the cursor is painted over or under the text", () => {
  assert.notEqual(valueOf("caret_over_text", "caretLayer").value, valueOf("caret_under_text", "caretLayer").value);
});
