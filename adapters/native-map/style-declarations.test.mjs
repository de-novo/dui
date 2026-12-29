import assert from "node:assert/strict";
import test from "node:test";
import { convertElement } from "../../scripts/platforms/convert.mjs";
import { convertNativeStyles, inputWrites } from "./style-facts.mjs";
import { resolveValues, factProblem } from "./native-values.mts";

const from = { syntax: "inline", text: "source", location: { file: "test", line: 2, column: 1, start: 1, end: 3 } };
const fact = (path, value, unit) => ({ platform: "Android", path, value, unit, from });

test("accepted declarations retain source identity and failures keep their own location", () => {
  assert.deepEqual(inputWrites(undefined), []);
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

const dp = (value) => ({ value, unit: "dp" });
const color = [1, 2, 3, 255];
const styles = (target) => Object.fromEntries(target.style.map(({ property, value }) => [property, value]));

test("a dashed drawable keeps the stroke on the element or the alias target", () => {
  const stroke = { width: dp(2), color, dashWidth: dp(5), dashGap: dp(3) };
  const drawable = { drawable: "shape", stroke };
  const direct = convertElement([fact("R.attr.background", drawable)]);
  const split = convertElement([fact("R.attr.backgroundSplit", drawable)]);
  assert.deepEqual(split.style, []);
  assert.equal(split.parts[0].on, "splitBar");
  assert.deepEqual(styles(direct), styles(split.parts[0]));
  const actual = styles(direct);
  assert.deepEqual(actual.borderStyle, { kind: "keyword", value: "dashed" });
  assert.equal(actual.borderColor.value, "#010203ff");
  assert.deepEqual(actual.borderWidth, { kind: "length", ...dp(2) });
  assert.deepEqual(actual.borderDashLength, { kind: "length", ...dp(5) });
  assert.deepEqual(actual.borderDashGap, { kind: "length", ...dp(3) });
  const invalid = { ...drawable, stroke: { ...stroke, dashGap: dp(-1) } };
  const rejected = convertElement([fact("R.attr.background", invalid)]);
  assert.ok(rejected.unresolvedStyle.length);
  assert.equal(styles(rejected).borderDashGap, undefined);
});

test("a percentage shape on a fill and an inner border shares a radius basis", () => {
  const api = "androidx.compose.foundation.shape.RoundedCornerShapeKt.RoundedCornerShape";
  const shape = { value: { api, args: { size: { value: 25, unit: "percent" } } } };
  for (const [name, extra] of [["BackgroundKt.background", {}], ["BorderKt.border", { width: dp(2) }]]) {
    const path = "androidx.compose.foundation." + name;
    const value = { color: { value: color }, shape, ...extra };
    const target = convertElement([{ platform: "Compose", path, from, value }]);
    assert.deepEqual(target.unresolvedStyle, []);
    const actual = styles(target);
    for (const side of ["TopLeft", "TopRight", "BottomRight", "BottomLeft"])
      assert.deepEqual(actual["border" + side + "Radius"], { kind: "length", value: 25, unit: "percent" });
    assert.deepEqual(actual.cornerRadiusBasis, { kind: "keyword", value: "short-side" });
    if (extra.width) assert.deepEqual(actual.outlineOffset, { kind: "length", ...dp(-2) });
    else assert.equal(actual.background.value, "#010203ff");
  }
});

test("a rejected origin keeps both axes and the SDK problem before its placeholders", () => {
  const input = { platform: "Qt", path: "Item.transformOrigin", from, problem: "unknown pivot" };
  const [gap, ...writes] = convertNativeStyles([input]);
  assert.equal(gap.unresolvedStyle.reason, input.problem);
  assert.equal(gap.unresolvedStyle.location, from.location);
  assert.deepEqual(writes.map((row) => row.style.property), ["transformOriginX", "transformOriginY"]);
  for (const { style, precedence, placeholder } of writes) {
    assert.equal(style.from, from);
    assert.deepEqual(style.value, { kind: "unresolved", text: from.text, reason: input.problem });
    assert.equal(precedence, 0);
    assert.equal(placeholder, true);
  }
});

test("automatic grid spacing preserves separate writes and one shared diagnostic", () => {
  const path = "SwiftUI.Grid.init(alignment:horizontalSpacing:verticalSpacing:content:)";
  const value = { horizontalSpacing: { value: null }, verticalSpacing: { value: null } };
  const [column, row, gap] = convertNativeStyles([{ platform: "iOS", path, value, from }]);
  assert.deepEqual(gap.properties, ["columnGap", "rowGap"]);
  assert.equal(gap.unresolvedStyle.location, from.location);
  assert.equal(gap.unresolvedStyle.reason, "The value names the platform's own spacing, which the SDK does not state");
  for (const [index, write] of [column, row].entries()) {
    assert.equal(write.style.property, gap.properties[index]);
    assert.equal(write.style.from, from);
    assert.equal(write.style.value.reason, gap.unresolvedStyle.reason);
    assert.equal(write.placeholder, true);
  }
  assert.deepEqual(inputWrites("iOS/" + path)[0], {
    property: "display", precedence: 0, constant: { kind: "keyword", value: "grid" },
  });
});
