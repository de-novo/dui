// Android attributes whose meaning comes from the other views, the window or a file.
import assert from "node:assert/strict";
import { test } from "node:test";
import { convertCase, problemOf, readSurroundings } from "./surroundings-proofs.mjs";
import { androidPartRules } from "../../adapters/native-map/android-context.mts";
import { surroundingRule } from "../../adapters/native-map/surroundings.mts";

const named = ([path, ...more]) => [path.includes(".") ? path : `R.attr.${path}`, ...more];
const convert = (facts, around = []) => convertCase({ platform: "Android", facts: facts.map(named), around: around.map(named) });
const styleOf = (results, on, state) => Object.fromEntries(results.find((result) => result.on === on && result.state === state)?.style ?? []);
const reason = (results) => results.flatMap(({ open = [] }) => open)[0];
const dp = { unit: "dp" };

const tableWidths = (facts, columns, width) => {
  const results = convert(facts, [["android.widget.TableLayout.columnWidths", columns], ["android.view.View.width", width]]);
  return columns.map((_, column) => styleOf(results, `column-${column + 1}`).width?.value);
};

test("a table stretches or shrinks the named columns by the same part", () => {
  assert.deepEqual(tableWidths([["stretchColumns", "1"]], [80, 60, 40], 300), [80, 180, 40]);
  assert.deepEqual(tableWidths([["shrinkColumns", "0,1"]], [80, 60, 40], 150), [65, 45, 40]);
  // Only the attribute for the room at hand counts, and a column that is gone needs none.
  assert.deepEqual(tableWidths([["stretchColumns", "*"], ["shrinkColumns", "0"]], [80, 60, 40], 150), [50, 60, 40]);
  assert.deepEqual(tableWidths([["collapseColumns", "1"], ["stretchColumns", "2"]], [80, 60, 40], 300), [80, undefined, 220]);
  // A part for a column that does not exist goes to the others.
  assert.deepEqual(tableWidths([["stretchColumns", "0,7"]], [80, 60, 40], 300), [200, 60, 40]);
});

test("the children of a grid share its room by their weights", () => {
  const children = [{ column: 0, row: 0, width: 50, height: 30 }, { column: 1, row: 0, width: 80, height: 44 }];
  const results = convert(
    [["layout_columnWeight", 1, { on: "child-1" }], ["layout_columnWeight", 3, { on: "child-2" }]],
    [["android.widget.GridLayout.children", children], ["android.view.View.width", 330]],
  );
  const places = ["child-1", "child-2"].map((on) => [styleOf(results, on).left.value, styleOf(results, on).width.value]);
  assert.deepEqual(places, [[0, 100], [100, 230]]);
});

test("a window takes a share of the display and keeps clear of a cutout no bar covers", () => {
  const display = ["android.util.DisplayMetrics.size", { width: 400, height: 800 }];
  assert.equal(styleOf(convert([["windowMinWidthMinor", 80, { unit: "percent" }]], [display]), "window").minWidth.value, 320);
  assert.deepEqual(convert([["windowMinWidthMajor", 65, { unit: "percent" }]], [display]), []);
  const clear = (mode, bar) => {
    const around = [["android.view.WindowInsets.displayCutout", { top: 32 }], ["android.view.WindowInsets.systemBars", { top: bar }], display];
    return styleOf(convert([["windowLayoutInDisplayCutoutMode", mode]], around), "behindWindow").paddingTop?.value;
  };
  assert.deepEqual([clear("default", 24), clear("default", 40), clear("never", 40), clear("shortEdges", 24), clear("always", 24)], [32, undefined, 32, undefined, undefined]);
});

test("a clear bar gets a scrim for contrast, and a colored one keeps its color", () => {
  const bar = (color, light) => {
    const facts = [["enforceNavigationBarContrast", true], ["windowLightNavigationBar", light], ["navigationBarColor", color]];
    return styleOf(convert(facts, [["android.R.color.system_neutral2_900", [27, 27, 31, 255]]]), "navigationBar").background?.value;
  };
  assert.deepEqual([bar([0, 0, 0, 0], true), bar([0, 0, 0, 0], false), bar([200, 30, 40, 255], false)], ["#ffffffe6", "#1b1b1f80", "#c81e28ff"]);
});

test("the font file with the nearest weight and slant is used", () => {
  const file = (on, font, weight, style) => [["font", font, { on }], ["fontWeight", weight, { on }], ["fontStyle", style, { on }]];
  const files = [...file("file-1", "@font/a", 400, "normal"), ...file("file-2", "@font/b", 600, "normal"), ...file("file-3", "@font/c", 700, "italic")];
  const around = ["a", "b", "c"].map((name) => ["font.familyName", name.toUpperCase(), { on: `@font/${name}` }]);
  const family = (more) => styleOf(convert([...files, ...more], around)).fontFamily.value;
  assert.deepEqual([family([]), family([["textStyle", "bold"]]), family([["textStyle", "bold|italic"]]), family([["textFontWeight", 500]])], ["A", "B", "C", "A"]);
});

test("a theme for a part changes the colors of that part only", () => {
  const color = { api: "R.attr.colorPrimary" };
  const results = convert(
    [["popupTheme", "@style/Dark"], ["background", color, { on: "popup" }], ["background", [1, 2, 3, 255], { on: "bar" }]],
    [["R.style.Dark", { colorPrimary: [10, 20, 30, 255] }]],
  );
  assert.deepEqual(["popup", "bar"].map((on) => styleOf(results, on).background.value), ["#0a141eff", "#010203ff"]);
  assert.match(reason(convert([["popupTheme", "@style/Dark"], ["background", color, { on: "popup" }]])), /R\.style\.Dark/);
});

test("an animator of states gives each state its own height", () => {
  const file = [{ state: "pressed", sets: { translationZ: 6 } }, { sets: { translationZ: 0 } }];
  const results = convert([["elevation", 2, dp], ["stateListAnimator", file]]);
  assert.equal(styleOf(results, undefined, "pressed").elevation.value, 6);
});

test("a line reaches up and down as far as the font of the user's language", () => {
  const strut = (locale, own = { size: 10, ascent: 9, descent: 3 }) =>
    convert([["useLocalePreferredLineHeightForMinimum", true]], [...(locale ? [["font.localeMetrics", locale]] : []), ...(own ? [["font.metrics", own]] : [])]);
  const values = (results) => Object.values(styleOf(results)).map(({ value }) => value);
  assert.deepEqual(values(strut({ ascent: 12, descent: 4 })), [1.6, 0.75, 0]);
  // A side that the font of the view already reaches keeps its length.
  assert.deepEqual(values(strut({ ascent: 8, descent: 5 })), [1.4, 0, 0]);
  assert.deepEqual(values(strut({ ascent: 8, descent: 3 })), []);
  assert.match(reason(strut()), /do not include font\.localeMetrics$/);
  assert.match(reason(strut({ ascent: 12, descent: 4 }, null)), /do not include font\.metrics$/);
});

// Replay the existing recorded SDK results, including omitted input and
// measurement controls. The same bar rule also serves Flutter overlays.
test("Android part replay matches every recorded declaration and omission", () => {
  const operations = new Set([...Object.keys(androidPartRules), "barBackground", "barDivider", "behindWindow", "splitBar", "rightToLeft"]);
  const seen = new Set();
  for (const file of ["android.json", "flutter.json"]) {
    const { platform, cases } = readSurroundings(file);
    for (const entry of cases) {
      const inputs = Object.entries(entry.proves).filter(([, input]) => operations.has(surroundingRule(platform, input)?.by));
      if (!inputs.length) continue;
      const sdk = { platform, ...entry };
      assert.deepEqual(convertCase(sdk), entry.gives, JSON.stringify(entry.facts));
      for (const [place, input] of inputs) {
        assert.equal(problemOf(sdk, place), undefined, input);
        seen.add(surroundingRule(platform, input).by);
      }
    }
  }
  assert.deepEqual(seen, operations);
});
