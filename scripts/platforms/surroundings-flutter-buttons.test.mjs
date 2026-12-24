// The options of Material widgets of Flutter that take a color or a room from their theme.
import assert from "node:assert/strict";
import { test } from "node:test";
import { convertCase } from "./surroundings-proofs.mjs";

const m = "material.";
const convert = (facts, around = []) => convertCase({ platform: "Flutter", facts: facts.map(([path, ...rest]) => [m + path, ...rest]), around: around.map(([path, ...rest]) => [m + path, ...rest]) });
const styleOf = (results, on) => Object.fromEntries(results.find((result) => result.on === on)?.style ?? []);
const reason = (results) => results.flatMap(({ open = [] }) => open)[0];
const dp = (value) => ({ value, unit: "dp" });

test("the text theme of a button decides its text, its padding and its corners", () => {
  const look = (facts, brightness = "light") => {
    const { color, paddingStart, borderTopLeftRadius } = styleOf(convert(facts, [["ColorScheme.brightness", brightness], ["ColorScheme.secondary", [98, 91, 113, 255]]]));
    return [color?.value, paddingStart?.value, borderTopLeftRadius?.value];
  };
  assert.deepEqual(look([["MaterialButton.textTheme", "normal"]]), ["#000000dd", 16, 2]);
  assert.deepEqual(look([["MaterialButton.textTheme", "normal"]], "dark"), ["#ffffffff", 16, 2]);
  assert.deepEqual(look([["MaterialButton.textTheme", "accent"]]), ["#625b71ff", 16, 2]);
  assert.deepEqual(look([["MaterialButton.textTheme", "primary"]]), ["#000000ff", 24, 4]);
  // The fill of the button is stronger than the scheme, and its own text theme than the bar's.
  assert.equal(look([["MaterialButton.textTheme", "primary"], ["MaterialButton.color", [10, 20, 60, 255]]])[0], "#ffffffff");
  assert.deepEqual(look([["ButtonThemeData.textTheme", "accent"], ["ButtonBar.buttonTextTheme", "primary"]]), ["#000000ff", 24, 4]);
  assert.equal(look([["MaterialButton.colorBrightness", "dark"], ["MaterialButton.textColor", [1, 2, 3, 255]]])[0], "#010203ff");
  assert.match(reason(convert([["MaterialButton.textTheme", "normal"]])), /ColorScheme\.brightness/);
});

test("a row of buttons has padding or a least height", () => {
  const room = (behavior, more = []) => {
    const { paddingTop, paddingStart, minHeight } = styleOf(convert([["ButtonBar.layoutBehavior", behavior], ...more]));
    return [paddingTop?.value, paddingStart.value, minHeight?.value];
  };
  assert.deepEqual(room("padded"), [8, 4, undefined]);
  assert.deepEqual(room("constrained"), [undefined, 4, 52]);
  assert.deepEqual(room("padded", [["ButtonBar.buttonPadding", { left: dp(16), right: dp(16) }]]), [16, 8, undefined]);
});

test("a menu has the shadows of its height, and a height without any is reported", () => {
  const shadow = (height) => convert([["DropdownButton.elevation", height]]);
  assert.equal(styleOf(shadow(1), "menu").boxShadow.value, "0px 2px 1px -1px #00000033, 0px 1px 1px 0px #00000024, 0px 1px 3px 0px #0000001f");
  assert.equal(styleOf(shadow(0), "menu").boxShadow.value, "none");
  assert.match(reason(shadow(5)), /height 5/);
});

test("the check of a chip without a color of its own is dark or light", () => {
  const check = (brightness, more = []) => styleOf(convert([["ChipThemeData.brightness", brightness], ...more]), "checkmark").color?.value;
  assert.deepEqual([check("light"), check("dark")], ["#000000de", "#ffffffde"]);
  assert.equal(check("dark", [["ChipThemeData.checkmarkColor", [1, 2, 3, 255]]]), "#010203ff");
});

test("a tab line in the color under it is white", () => {
  const line = (color, isAdjusted) => styleOf(convert([["TabBar.automaticIndicatorColorAdjustment", isAdjusted], ["TabBar.indicatorColor", color]], [["Material.color", [10, 20, 30, 255]]]), "indicator").background.value;
  assert.equal(line([10, 20, 30, 255], true), "#ffffffff");
  assert.equal(line([10, 20, 30, 255], false), "#0a141eff");
  assert.equal(line([200, 20, 30, 255], true), "#c8141eff");
});

test("a forced elevation shows an app bar as over content", () => {
  const bar = (facts, around = [["ColorScheme.surfaceContainer", [243, 237, 247, 255]]]) => styleOf(convert([["SliverAppBar.forceElevated", true], ...facts], around));
  assert.deepEqual([bar([]).elevation.value, bar([]).background.value], [3, "#f3edf7ff"]);
  assert.equal(bar([["SliverAppBar.elevation", 8, { unit: "dp" }]]).elevation.value, 8);
  assert.equal(bar([["SliverAppBar.elevation", 8, { unit: "dp" }], ["SliverAppBar.scrolledUnderElevation", 6, { unit: "dp" }]]).elevation.value, 6);
  assert.equal(bar([["SliverAppBar.backgroundColor", [1, 2, 3, 255]]], []).background.value, "#010203ff");
});
