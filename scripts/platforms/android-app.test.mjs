import assert from "node:assert/strict";
import { readdirSync, readFileSync } from "node:fs";
import path from "node:path";
import { test } from "node:test";
import { fileURLToPath } from "node:url";
import { appResources, literal } from "./android-app.mjs";
import { androidLayout } from "./android.mjs";

const RES = fileURLToPath(new URL("android-host/app/res", import.meta.url));
const MEASURED = new URL("../../rules/controls/measured/android-layouts.v1.json", import.meta.url);
const resources = appResources(RES);

const views = (name) =>
  androidLayout("host", readFileSync(path.join(RES, "layout", `${name}.xml`), "utf8"), { direction: "ltr", resources });
/// The last value of each property of a view, lengths in dp or px as numbers.
const styleOf = ({ style }) => Object.fromEntries(style.map(({ property, value }) => [property, value.value ?? value]));

test("the resources of the application are read as its layouts name them", () => {
  assert.deepEqual(literal("7dp"), { value: 7, unit: "dp" });
  assert.deepEqual(literal("#80112233"), [17, 34, 51, 128]);
  assert.equal(literal("0.5"), 0.5);
  assert.deepEqual(resources("@array/sizes").value.map(({ value }) => value), [12, 17, 40]);
  assert.equal(resources("@drawable/missing"), undefined);
  assert.equal(resources(undefined), undefined);
});

test("each layout of the application is measured in both schemes", () => {
  const { cases } = JSON.parse(readFileSync(MEASURED, "utf8"));
  const files = readdirSync(path.join(RES, "layout")).sort();
  assert.deepEqual(Object.values(cases).map(({ source }) => source).sort(), files);
  for (const { scenes } of Object.values(cases)) assert.deepEqual(Object.keys(scenes).sort(), ["dark", "light"]);
});

test("a dashed stroke keeps its dashes, and its fill ends in the middle of the line", () => {
  const { borderStyle, borderWidth, borderDashLength, borderDashGap, fillLayers } = styleOf(views("dashed_stroke")[0]);
  assert.deepEqual([borderStyle, borderWidth, borderDashLength, borderDashGap], ["dashed", 2, 7, 3]);
  assert.deepEqual(fillLayers.layers[0].position.x.offset, { value: -1, unit: "dp" });
});

test("optical bounds make a view larger than its layout says, and move all views alike", () => {
  const [group, first, second] = views("optical_insets").map(styleOf);
  assert.deepEqual([first.width, first.height, second.width, second.height], [64, 28, 44, 24]);
  assert.deepEqual([group.paddingStart, group.paddingTop, group.paddingEnd, group.paddingBottom], [16, 14, 8, 10]);
});

test("the children of a row stand on its baseline unless the layout says otherwise", () => {
  const aligned = views("baseline_child").map((view) => styleOf(view).alignSelf);
  assert.deepEqual(aligned, [undefined, "baseline", "baseline", undefined, undefined]);
});

test("scroll indicators are flags", () => {
  const lines = ["scroll_indicators", "scroll_indicator_end", "scroll_indicators_sides"].map((name) => styleOf(views(name)[0]).scrollEdgeLine);
  assert.deepEqual(lines, ["top bottom", "end", "start end"]);
});
