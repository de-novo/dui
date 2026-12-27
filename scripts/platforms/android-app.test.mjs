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

// Follow the measured fit comparison's application path. The resource
// resolver supplies dimensions, and the screen supplies the scale.
const label = (name) => readFileSync(path.join(RES, "layout", name + ".xml"), "utf8");
function mappedLabel(xml, density) {
  const file = "res/layout/label.xml";
  const [view] = androidLayout(file, xml, { direction: "ltr", resources, density });
  const bytes = Buffer.from(xml);
  for (const { location, text } of [...view.style.map((d) => d.from), ...view.unresolvedStyle]) {
    assert.equal(location.file, file);
    assert.equal(bytes.subarray(location.start, location.end).toString(), text);
  }
  const last = (property) => view.style.findLast((d) => d.property === property);
  return { last, ...view };
}

test("the app passes device density through XML fitting without changing SP defaults", () => {
  const xml = "<!-- π -->\n" + label("auto_size_step");
  const explicit = 'android:autoSizeStepGranularity="7sp"';
  const omitted = xml.replace(explicit, "");
  for (const density of [1, 2, 2.625]) {
    const view = mappedLabel(omitted, density);
    const mode = view.last("textFit");
    assert.equal(mode.from.text, 'android:autoSizeTextType="uniform"');
    assert.equal(view.last("glyphPlacement").value.value, "pixel");
    assert.equal(view.last("glyphPlacement").from, mode.from);
    assert.equal(view.last("textFitStep").from, mode.from);
    assert.deepEqual(view.last("textFitStep").value, { kind: "length", value: 1 / density, unit: "px" });
    assert.deepEqual(view.last("textFitMinimumSize").value, { kind: "length", value: 10, unit: "sp" });
    assert.deepEqual(view.last("textFitMaximumSize").value, { kind: "length", value: 60, unit: "sp" });
    const step = mappedLabel(xml, density).last("textFitStep");
    assert.deepEqual(step.value, { kind: "length", value: 7, unit: "sp" });
    assert.equal(step.from.text, explicit);
    const pixels = mappedLabel(xml.replace("7sp", "2px"), density).last("textFitStep");
    assert.equal(pixels.value.value, 2 / density);
    assert.equal(pixels.from.text, explicit.replace("7sp", "2px"));
  }
  const without = mappedLabel(omitted);
  assert.equal(without.last("textFitStep"), undefined);
  assert.equal(without.last("glyphPlacement"), undefined);
  assert.ok(without.unresolvedStyle.some((d) => d.text === without.last("textFit").from.text && /density/.test(d.reason)));
});

test("resolved, omitted and unavailable preset arrays have distinct app results", () => {
  const xml = label("auto_size_presets");
  const preset = 'android:autoSizePresetSizes="@array/sizes"';
  const full = mappedLabel(xml, 2);
  assert.deepEqual(full.unresolvedStyle, []);
  assert.equal(full.last("textFitSizes").value.value, '"12 17 40"');
  assert.equal(full.last("textFitSizes").from.text, preset);
  assert.equal(full.last("textFitStep"), undefined);
  const omitted = mappedLabel(xml.replace(preset, ""), 2);
  assert.equal(omitted.last("textFitSizes"), undefined);
  assert.equal(omitted.last("textFitStep").value.value, 0.5);
  assert.deepEqual(omitted.last("textFitMinimumSize").value, { kind: "length", value: 12, unit: "sp" });
  assert.deepEqual(omitted.last("textFitMaximumSize").value, { kind: "length", value: 112, unit: "sp" });
  for (const bad of ['android:autoSizePresetSizes="@array/missing"', 'android:autoSizeStepGranularity="@dimen/missing"']) {
    const open = mappedLabel(xml.replace(preset, bad), 2);
    assert.ok(open.unresolvedStyle.some((entry) => entry.text === bad));
    assert.equal(open.last("textFitStep"), undefined);
  }
});

test("fixed labels retain the chosen unit and acquire no fit declarations", () => {
  const xml = '<TextView xmlns:android="http://schemas.android.com/apk/res/android" android:textSize="20.5sp" android:text="Fixed"/>';
  for (const [raw, value, unit] of [["20.5sp", 20.5, "sp"], ["41px", 20.5, "px"], ["21dp", 21, "dp"]]) {
    const fixed = mappedLabel(xml.replace("20.5sp", raw), 2);
    assert.deepEqual(fixed.last("fontSize").value, { kind: "length", value, unit });
    assert.equal(fixed.last("fontSize").from.text, 'android:textSize="' + raw + '"');
    assert.equal(fixed.last("textFit"), undefined);
    assert.equal(fixed.last("textFitStep"), undefined);
    assert.equal(fixed.last("glyphPlacement"), undefined);
  }
  const missing = mappedLabel(xml.replace("20.5sp", "41px"));
  assert.ok(missing.unresolvedStyle.some((d) => d.text === 'android:textSize="41px"' && /density/.test(d.reason)));
});

test("invalid uniform values keep their XML locations and do not acquire an omitted stride", () => {
  const base = label("auto_size_step");
  for (const [old, bad] of [["7sp","0sp"],["7sp","-2sp"],["60sp","10sp"],["10sp","0sp"]]) {
    const view = mappedLabel(base.replace(old, bad), 2);
    assert.ok(view.unresolvedStyle.some((d) => d.text.endsWith('="' + bad + '"')), bad);
    assert.ok(!view.style.some((d) => d.property === "textFitStep" && d.from === view.last("textFit").from));
  }
});

const dimensions = appResources(fileURLToPath(new URL("../../fixtures/android-dimensions/res", import.meta.url)));
const fitMode = 'android:autoSizeTextType="uniform"';
function dimensionViews(attrs, density) {
  const file = "res/layout/dimensions.xml";
  const children = attrs.map((a) => '<TextView android:text="π" ' + a + "/>").join("\n");
  const xml = Buffer.from('<FrameLayout xmlns:android="http://schemas.android.com/apk/res/android">\n' + children + "</FrameLayout>");
  const [, ...rows] = androidLayout(file, xml, { direction: "ltr", resources: dimensions, density });
  assert.equal(rows.length, attrs.length);
  for (const row of rows)
    for (const { location, text } of [...row.style.map((d) => d.from), ...row.unresolvedStyle]) {
      assert.equal(location.file, file);
      assert.equal(xml.subarray(location.start, location.end).toString(), text);
    }
  return rows;
}

test("the same 42 device pixels reach each TextView property through literal and resource XML", () => {
  const pairs = [
    ["textSize", "fontSize"],
    ["autoSizeMinTextSize", "textFitMinimumSize"],
    ["autoSizeMaxTextSize", "textFitMaximumSize"],
    ["autoSizeStepGranularity", "textFitStep"],
  ];
  const sources = ["42px", "@dimen/device", "@dimen/alternate", "@dimen/logical", "@dimen/scaled", "@dimen/missing", null];
  const attrs = pairs.flatMap(([key]) => sources.map((raw) =>
    (key === "textSize" ? "" : fitMode + " ") + (raw ? 'android:' + key + '="' + raw + '"' : "")));
  for (const density of [1, 2, 2.625, undefined]) {
    const rows = dimensionViews(attrs, density);
    for (const [index, [key, property]] of pairs.entries()) {
      const offset = index * sources.length;
      const [direct, reference, other, logical, scaled, missing, omitted] = rows.slice(offset, offset + sources.length);
      const last = (view) => view.style.findLast((d) => d.property === property);
      const source = (name) => 'android:' + key + '="@dimen/' + name + '"';
      assert.equal(last(reference).from.text, source("device"));
      assert.deepEqual(last(reference).value, last(direct).value);
      assert.deepEqual(last(logical).value, { kind: "length", unit: "dp", value: 42 });
      assert.deepEqual(last(scaled).value, { kind: "length", unit: "sp", value: 42 });
      assert.ok(missing.unresolvedStyle.some((d) => d.text === source("missing")));
      assert.ok(!missing.style.some((d) => d.property === property && d.value.kind === "length"));
      if (property === "textFitStep") assert.equal(last(missing), undefined);
      if (density === undefined) {
        assert.ok(reference.unresolvedStyle.some((d) => d.text === source("device") && /density/.test(d.reason)));
        continue;
      }
      assert.deepEqual(reference.unresolvedStyle, []);
      assert.deepEqual(last(reference).value, { kind: "length", unit: "px", value: 42 / density });
      assert.equal(last(other).value.value, 36 / density);
      assert.notDeepEqual(last(omitted)?.value, last(reference).value);
      if (property === "textFitStep") assert.equal(last(omitted).value.value, 1 / density);
    }
  }
});

test("resolved step and range errors retain the resource declaration and cannot create a stride", () => {
  const maximum = 'android:autoSizeMaxTextSize="@dimen/device"';
  const bad = [
    'android:autoSizeStepGranularity="@dimen/zero"',
    'android:autoSizeStepGranularity="@dimen/negative"',
    'android:autoSizeMinTextSize="@dimen/zero"',
    'android:autoSizeMinTextSize="21dp" ' + maximum,
    'android:autoSizeMinTextSize="@dimen/device" ' + maximum,
  ];
  const views = dimensionViews(bad.map((attrs) => fitMode + " " + attrs), 2);
  for (const [index, row] of views.entries()) {
    assert.ok(row.unresolvedStyle.some((d) => d.text === (index < 3 ? bad[index] : maximum)));
    assert.ok(!row.style.some((d) => d.property === "textFitStep" && d.from.text === fitMode));
  }
  const [valid] = dimensionViews([fitMode + " " + bad[3]], 1);
  assert.deepEqual(valid.unresolvedStyle, []);
  assert.equal(styleOf(valid).textFitStep, 1);
});
