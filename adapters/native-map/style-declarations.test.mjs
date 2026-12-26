import assert from "node:assert/strict";
import test from "node:test";
import { convertNativeStyles, inputWrites } from "./style-facts.mjs";
import { resolveValues, factProblem } from "./native-values.mjs";

const from = { syntax: "inline", text: "source", location: { file: "test", line: 2, column: 1, start: 1, end: 3 } };
const fact = (path, value, unit) => ({ platform: "Android", path, value, unit, from });

test("accepted declarations retain source identity and failures keep their own location", () => {
  const bad = fact("R.attr.transformPivotX", "missing");
  const next = fact("R.attr.alpha", 0.5);
  next.from = { ...from, text: "second" };
  const [gap, placeholder, style] = convertNativeStyles([bad, next]);
  assert.equal(gap.unresolvedStyle.location, from.location);
  assert.equal(placeholder.style.value.reason, gap.unresolvedStyle.reason);
  assert.equal(placeholder.style.from, from);
  assert.equal(placeholder.placeholder, true);
  assert.equal(style.style.from, next.from);
  assert.equal(style.style.property, "opacity");
  assert.equal(style.style.value.value, 0.5);
  assert.equal(style.index, 1);
});

test("declared sides include both possibilities and a missing direction stays unresolved", () => {
  const row = fact("R.attr.childIndicatorStart", 4, "dp");
  assert.deepEqual(inputWrites("Android/" + row.path).map((item) => item.property), ["position", "left", "right"]);
  assert.match(convertNativeStyles([row])[0].unresolvedStyle.reason, /direction/);
  const output = convertNativeStyles([{ ...row, direction: "rtl" }]);
  assert.deepEqual(output.map(({ style }) => style.property), ["position", "right"]);
  assert.ok(output.every(({ style }) => style.from === from));
});

test("an earlier unknown SDK argument wins over malformed following fields", () => {
  const color = (args) => resolveValues([{ platform: "iOS", value: { api: "UIKit.UIColor.init(white:alpha:)", args } }])[0];
  const bad = { value: { api: "notAColor" } };
  assert.equal(factProblem(color({ white: bad, alpha: null })), "Unknown SDK value notAColor");
  assert.match(factProblem(color({ alpha: null, white: bad })), /Unreadable arguments/);
});
