import assert from "node:assert/strict";
import { test } from "node:test";
import { convertElement } from "../../scripts/platforms/convert.mjs";

const from = { syntax: "inline", text: "app", location: { file: "app", line: 1, column: 1, start: 0, end: 1 } };
const FOREGROUND = "SwiftUICore.View.foregroundStyle(_:)";
const PROMINENCE = "SwiftUICore.EnvironmentValues.backgroundProminence";
const style = (name, self) => ({ api: `SwiftUICore.ShapeStyle.${name}`, ...(self ? { args: { self: { value: self } } } : {}) });

/** The color of a background in this style, or why it is not known. */
function painted(value, around = {}, path = "SwiftUICore.View.background(_:ignoresSafeAreaEdges:)") {
  const fact = (at, held) => ({ platform: "macOS", path: at, value: held, from, environment: { colorScheme: "light" } });
  const { style: [color], unresolvedStyle: [open] } = convertElement([fact(path, { style: { value } })], undefined, { around: Object.entries(around).map(([at, held]) => fact(at, held)) });
  return color?.value.value ?? open.reason;
}

test("a level counts from the nearest foreground style that names a color", () => {
  assert.equal(painted(style("secondary"), { [FOREGROUND]: [255, 0, 0, 255] }), "#ff000080");
  assert.equal(painted(style("quinary"), { [FOREGROUND]: [[255, 0, 0, 255], [0, 255, 0, 255]] }), "#00ff00ff");
  assert.equal(painted(style("primary"), { [FOREGROUND]: style("secondary"), [PROMINENCE]: "standard" }), "#000000d8");
});

test("the labels of a prominent background are white, those of a color stay open", () => {
  assert.equal(painted({ api: "SwiftUICore.Color.secondary" }, { [PROMINENCE]: "increased" }), "#ffffffb3");
  assert.equal(painted({ api: "SwiftUICore.Color.secondary" }), "#0000007f");
  assert.match(painted(style("secondary"), { [FOREGROUND]: [255, 0, 0, 255], [PROMINENCE]: "increased" }), /prominent background is not measured/);
});

test("a style that depends on what is around the view names what is missing", () => {
  assert.match(painted(style("secondary")), /do not include SwiftUICore\.View\.foregroundStyle/);
  assert.match(painted(style("tint")), /do not include SwiftUICore\.View\.tint/);
  assert.match(painted(style("secondary", style("secondary", { api: "SwiftUICore.Color.green" }))), /is one itself/);
  assert.match(painted(style("tertiary", style("windowBackground"))), /tertiary level of windowBackground is not measured/);
});
