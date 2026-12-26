import assert from "node:assert/strict";
import test from "node:test";
import { convertElement } from "../../scripts/platforms/convert.mjs";
import { themed } from "./theme-arguments.mjs";
import { colorReaders, seedColors, themeColors } from "./theme-colors.mjs";
import { composeModifiers } from "./native-modifiers.mjs";

const node = (type, args) => ({ type, arguments: args });
const from = (line) => ({ syntax: "inline", text: "x", location: { file: "a", line, column: 1, start: 0, end: 1 } });
const fact = (platform, path, value, line, unit) => ({ platform, path, value, from: from(line), unit });

test("theme fallback preserves callback identity, explicit false and zero through a merged part", () => {
  const rules = { roots: { App: { data: "theme" } }, parts: { part: { by: "Scope", gives: ["callback", "n", "flag"] } }, types: { Button: { part: "part" } } };
  const callback = () => assert.fail("a theme must not call its arguments");
  const theme = node("Data", { part: node("Part", { callback, n: 8, flag: true }) });
  const child = node("Scope.merge", { n: 2, child: node("Button", { callback: null, flag: false, n: 0 }) });
  const result = themed(node("App", { theme, child }), rules);
  assert.deepEqual(result.arguments.child.arguments.child.arguments, { callback, n: 0, flag: false });
});

test("unknown seed contrasts stay unread while an independent theme color survives", () => {
  const colorScheme = node("material.ColorScheme.fromSeed", { seedColor: "#aabbcc", contrastLevel: 1 });
  const result = themeColors("flutter", { colorScheme, disabledColor: "#113355ff" }, "material.ThemeData");
  assert.deepEqual(result.colors, { disabledColor: "#113355" });
  assert.deepEqual(result.read, ["brightness", "disabledColor"]);
});

test("ordered and unordered overrides retain the exact source of the displaced write", () => {
  const height = fact("Android", "R.attr.lineHeight", 19, 1, "dp");
  const spacing = fact("Android", "R.attr.lineSpacingExtra", 3, 2, "dp");
  const ordered = convertElement([height, spacing]);
  assert.deepEqual(ordered.unresolvedStyle[0].location, spacing.from.location);
  assert.match(ordered.unresolvedStyle[0].reason, /overrides/);
  const xml = convertElement([height, spacing], undefined, { unordered: true });
  assert.deepEqual(xml.unresolvedStyle, []);
  assert.deepEqual(xml.style.map((s) => s.property), ["lineHeight", "lineHeightMode"]);
});

test("a SwiftUI weight modifier overrides an inherited bold weight in either order", () => {
  const font = { ...fact("iOS", "SwiftUICore.View.font(_:)", { api: "SwiftUICore.Font.body" }, 1), environment: { contentSize: "large" } };
  const weight = fact("iOS", "SwiftUICore.View.fontWeight(_:)", "light", 2);
  const bold = fact("iOS", "SwiftUICore.View.bold(_:)", { isActive: { value: true } }, 3);
  for (const facts of [[font, bold, weight], [weight, bold, font]]) {
    const result = convertElement(facts);
    const winners = result.style.filter((s) => s.property === "fontWeight");
    assert.deepEqual(winners.map((s) => s.value.value), [300]);
    assert.deepEqual(winners[0].from.location, weight.from.location);
  }
});

test("joined modifiers retain the last source and keep separated operations apart", () => {
  const effect = (index) => ({
    input: "iOS/SwiftUICore.View.brightness(_:)", index,
    style: { from: from(index + 1), property: "filter", value: { kind: "filters", operations: [{ kind: "brightness", amount: index + 1 }] } },
  });
  const first = effect(0), second = effect(1), third = effect(3);
  const [joined] = composeModifiers([first, second]);
  assert.equal(joined.style.from, second.style.from);
  assert.deepEqual(joined.style.value.operations.map((op) => op.amount), [1, 2]);
  assert.deepEqual(composeModifiers([first, third]), [first, third]);
});

test("a failed direct theme seed retains its brightness and does not claim the seed", () => {
  const theme = { colorSchemeSeed: "unknown" };
  assert.deepEqual(themeColors("flutter", theme, "material.ThemeData"), { scheme: "light", colors: {}, read: ["brightness"] });
  assert.throws(() => seedColors("flutter", "unknown"), TypeError);
  for (const brightness of [false, 0, NaN, { unknown: true }]) {
    const result = themeColors("flutter", { ...theme, brightness }, "material.ThemeData");
    assert.equal(result.scheme, brightness);
  }
});

test("an incomparable brightness never selects the surrounding scheme's tint", () => {
  const around = [{ scheme: NaN, colors: { primary: "#334455" }, read: ["colorScheme"] }];
  assert.deepEqual(colorReaders("flutter").inside({}, around).looks, [{ scheme: NaN, colors: {} }]);
});
