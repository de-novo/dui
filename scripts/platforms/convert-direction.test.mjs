// The side on which AppKit writes the words of a field that runs from right to left. Measured on
// macOS 26.5 with an English and a Hebrew word: natural words stay at the left edge, unless the
// field finds their side by its writing direction.
import assert from "node:assert/strict";
import test from "node:test";
import { convertElement } from "../../adapters/native-map/offline-styles.mts";

const from = { syntax: "inline", text: "test", location: { file: "test", line: 1, column: 1, start: 0, end: 4 } };
const DIRECTION = "AppKit.NSControl.baseWritingDirection";
const RESOLVES = "AppKit.NSTextField.resolvesNaturalAlignmentWithBaseWritingDirection";

function side(given) {
  const { style = [], unresolvedStyle = [] } = convertElement(Object.entries(given).map(([path, value]) => ({ platform: "macOS", path, value, from })));
  const last = (name) => style.findLast(({ property }) => property === name)?.value.value;
  return unresolvedStyle.length ? "unresolved" : [last("writingDirection"), last("textAlign")];
}

test("natural words of a field from right to left stay at the left edge", () => {
  assert.deepEqual(side({ [DIRECTION]: "rightToLeft" }), ["rtl", "end"]);
  assert.deepEqual(side({ "AppKit.NSCell.baseWritingDirection": "rightToLeft", [RESOLVES]: false }), ["rtl", "end"]);
  assert.deepEqual(side({ [DIRECTION]: "leftToRight" }), ["ltr", "start"]);
});

test("they follow the direction where the field says so, and an alignment of the app wins", () => {
  assert.deepEqual(side({ [DIRECTION]: "rightToLeft", [RESOLVES]: true }), ["rtl", "start"]);
  assert.deepEqual(side({ [DIRECTION]: "rightToLeft", "AppKit.NSControl.alignment": "center" }), ["rtl", "center"]);
  assert.equal(side({ [RESOLVES]: true }), "unresolved", "the first letter of the words says it, and there are none");
});
