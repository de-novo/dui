// Values of Flutter, GTK, Qt, WinUI and React Native whose place in the model came last.
import assert from "node:assert/strict";
import test from "node:test";
import { convertElement } from "./convert.mjs";

const from = { syntax: "inline", text: "x", location: { file: "x", line: 1, column: 1, start: 0, end: 1 } };
const convert = (platform, facts, more = {}) =>
  convertElement(facts.map(([path, value, unit]) => ({ platform, path, value, unit, from, ...more })), undefined, { unordered: true });
const styles = (result) =>
  Object.fromEntries(result.style.map(({ property, value }) => [property, value.unit ? value.value + value.unit : value.value]));

test("a scrollbar keeps its margins on top of its padding, along the edge it stands on", () => {
  const bar = "widgets.RawScrollbar.";
  const facts = [
    [bar + "scrollbarOrientation", "right"],
    [bar + "crossAxisMargin", 3, "dp"],
    [bar + "mainAxisMargin", 4, "dp"],
    [bar + "padding", { top: 10, right: 1, bottom: 20 }],
  ];
  const insets = { scrollbarPlacement: "right", scrollbarInsetTop: "14dp", scrollbarInsetBottom: "24dp" };
  assert.deepEqual(styles(convert("Flutter", facts, { direction: "ltr" })), { ...insets, scrollbarInsetEnd: "4dp" });
  assert.deepEqual(styles(convert("Flutter", facts, { direction: "rtl" })), { ...insets, scrollbarInsetStart: "4dp" });
  // Without a direction the right edge may be either side; without an orientation, any edge.
  assert.match(convert("Flutter", facts).unresolvedStyle[0].reason, /orientation/);
  assert.match(convert("Flutter", facts.slice(1), { direction: "ltr" }).unresolvedStyle[0].reason, /orientation/);
  const bottom = convert("Flutter", [[bar + "scrollbarOrientation", "bottom"], [bar + "mainAxisMargin", 4, "dp"]]);
  assert.deepEqual(styles(bottom), { scrollbarPlacement: "bottom", scrollbarInsetBottom: "0dp", scrollbarInsetStart: "4dp", scrollbarInsetEnd: "4dp" });
});

test("quarter turns count clockwise from none to three", () => {
  const turns = (value) => styles(convert("Flutter", [["widgets.RotatedBox.quarterTurns", value]])).layoutQuarterTurns;
  assert.deepEqual([0, 3, 5, -1].map(turns), [0, 3, 1, 3]);
  assert.equal(turns(0.5), undefined);
});

test("a stock lens looks above itself by the distance its widget adds", () => {
  const lens = (path) => styles(convert("Flutter", [[path, { dx: 0, dy: 0 }]])).lensFocusOffsetY;
  assert.equal(lens("widgets.RawMagnifier.focalPointOffset"), "0dp");
  assert.equal(lens("material.Magnifier.additionalFocalPointOffset"), "40.95dp");
  assert.equal(lens("cupertino.CupertinoMagnifier.additionalFocalPointOffset"), "49.75dp");
});

test("GTK ignores its low-level font settings while it sets the rendering up itself", () => {
  const low = [["Settings.gtk-xft-hintstyle", "hintfull"], ["Settings.gtk-xft-hinting", 1], ["Settings.gtk-hint-font-metrics", true]];
  assert.deepEqual(styles(convert("GTK", low)), {
    glyphHinting: "full",
    glyphPlacement: "pixel",
    glyphAdvanceRounding: "device-pixel",
    fontExtentRounding: "up",
  });
  const winner = (facts, name = "glyphHinting") => convert("GTK", facts).style.findLast(({ property }) => property === name).value.value;
  // Its own way is the picture of slight hinting, with lengths that keep their fractions.
  const automatic = [...low, ["Settings.gtk-font-rendering", "automatic"]];
  assert.deepEqual(
    ["glyphHinting", "glyphPlacement", "glyphAdvanceRounding", "fontExtentRounding"].map((name) => winner(automatic, name)),
    ["slight", "auto", "none", "auto"],
  );
  assert.equal(winner([low[0], ["Settings.gtk-xft-hinting", 0]]), "none");
});

// Measured in GTK 4.24.1 (2026-12-24).
test("a GTK column has no baseline of its own unless it names a child", () => {
  const child = (value, ...more) => convert("GTK", [["Box.baseline-child", value], ...more]).style.find(({ property }) => property === "baselineChild").value.value;
  const vertical = ["Orientable.orientation", "vertical"];
  assert.deepEqual([child(-1), child(-1, vertical), child(2, vertical)], ["auto", "none", 2]);
});

test("GTK text settings that give the same picture give the same style", () => {
  const one = (input, value, property) => styles(convert("GTK", [[input, value]]))[property];
  assert.deepEqual(["hintmedium", "hintfull"].map((value) => one("Settings.gtk-xft-hintstyle", value, "glyphHinting")), ["full", "full"]);
  assert.deepEqual([true, false].map((value) => one("TextTag.background-full-height", value, "textBackgroundHeight")), ["line", "line"]);
});

test("the corner of the content puts the scrollbars on the opposite sides", () => {
  const place = (value) => styles(convert("GTK", [["ScrolledWindow.window-placement", value]])).scrollbarPlacement;
  assert.deepEqual(["top-left", "bottom-left", "top-right", "bottom-right"].map(place), ["right bottom", "right top", "left bottom", "left top"]);
});

test("rounding and text placement of the desktop toolkits and React Native", () => {
  assert.deepEqual(styles(convert("WinUI", [["UIElement.UseLayoutRounding", false]])), { pixelSnapping: "none" });
  assert.deepEqual(styles(convert("Qt", [["Item.layer.enabled", true], ["Item.layer.samples", 4]])), { opacityCompositing: "group", edgeRendering: "auto" });
  assert.deepEqual(styles(convert("ReactNative", [["TextStyle.textAlignVertical", "bottom"]])), { alignContent: "end" });
});

test("what GTK moves of a widget that fills its row on the baseline is its content, but not that of a box", () => {
  const stretch = (align, ...more) =>
    convert("GTK", [["Widget.valign", align], ...more], { parent: "horizontal" }).style.find(({ property }) => property === "baselineStretch")?.value.value;
  assert.equal(stretch("baseline-fill"), "content");
  assert.deepEqual([-1, 0, 2].map((child) => stretch("baseline-fill", ["Box.baseline-child", child])), ["box", "box", "box"]);
  assert.equal(stretch("baseline-center"), undefined);
  assert.equal(stretch("fill", ["Box.baseline-child", 0]), undefined);
});
