// The defaults of Flutter that calculate a place, a size, an outline or a layer.
import assert from "node:assert/strict";
import { test } from "node:test";
import { convertCase } from "./surroundings-proofs.mjs";

const convert = (facts, around = []) => convertCase({ platform: "Flutter", facts, around });
const styleOf = (results, on) => Object.fromEntries(results.find((result) => result.on === on)?.style ?? []);
const reason = (results) => results.flatMap(({ open = [] }) => open)[0];
const dp = (value) => ({ value, unit: "dp" });
const size = (width, height) => ({ width: dp(width), height: dp(height) });

test("a tooltip lies where it fits, and where the app prefers it when both sides do", () => {
  const facts = (target, more = {}) => Object.entries({ target, tooltipSize: size(80, 32), overlaySize: size(400, 800), verticalOffset: dp(24), ...more }).map(([name, value]) => [`widgets.TooltipPositionContext.${name}`, value]);
  const place = (dx, dy, more) => {
    const { left, top } = styleOf(convert(facts({ dx, dy }, more)));
    return [left.value, top.value];
  };
  assert.deepEqual(place(200, 300), [160, 324]);
  assert.deepEqual(place(200, 300, { preferBelow: false }), [160, 244]);
  assert.deepEqual(place(20, 780), [10, 724]);
  assert.deepEqual(place(390, 20, { preferBelow: false }), [310, 44]);
  assert.deepEqual(place(200, 300, { tooltipSize: size(396, 32) }), [2, 324]);
  assert.match(reason(convert(facts({ dx: 1, dy: 1 }).slice(1))), /target/);
});

test("a magnifier stays inside the sides of the screen", () => {
  const left = (dx) => styleOf(convert([["cupertino.CupertinoTextMagnifier.horizontalScreenEdgePadding", dp(16)]], [["widgets.MagnifierInfo.globalGesturePosition", { dx, dy: 1 }], ["widgets.MediaQueryData.size", size(390, 844)]])).left.value;
  assert.deepEqual([20, 200, 380].map(left), [16, 160, 294]);
});

test("the middle of an accessory follows the text direction and stays in its room", () => {
  const left = (start, direction) => {
    const around = [["rendering.RenderBox.size@leading", size(40, 44)], ["rendering.RenderBox.size@leading/content", size(16, 16)]];
    return styleOf(convert([["cupertino.CupertinoMenuItem.leadingMidpointAlignment", { start, y: 0 }, { direction }]], around), "leading/content").left.value;
  };
  assert.deepEqual([left(0.5, "ltr"), left(0.5, "rtl"), left(1, "ltr")], [22, 2, 24]);
});

test("a step of density is four pixels of the least size and of the padding", () => {
  const button = (horizontal, vertical, name = "RawMaterialButton") => {
    const padding = Object.fromEntries(["left", "right", "top", "bottom"].map((side) => [side, dp(6)]));
    const style = styleOf(convert([[`material.${name}.padding`, padding], [`material.${name}.visualDensity`, { horizontal, vertical }]]));
    return ["minWidth", "minHeight", "paddingStart", "paddingTop"].map((property) => style[property].value);
  };
  assert.deepEqual(button(0, 0), [88, 36, 6, 6]);
  assert.deepEqual(button(1, -2), [92, 28, 10, 0]);
  assert.deepEqual(button(-2, -2, "MenuStyle"), [0, 0, 6, 6]);
  assert.match(reason(convert([["material.RawMaterialButton.visualDensity", { horizontal: 1 }]])), /padding/);
});

test("a blended backdrop is a layer under the child, and a mode without a name is reported", () => {
  const filter = ["widgets.BackdropFilter.filter", { sigmaX: dp(4), sigmaY: dp(4) }];
  const blended = convert([filter, ["widgets.BackdropFilter.blendMode", "colorDodge"]]);
  assert.equal(styleOf(blended, "filter").blendMode.value, "color-dodge");
  assert.equal(styleOf(blended).backdropBlur, undefined);
  assert.equal(styleOf(convert([filter, ["widgets.BackdropFilter.blendMode", "srcOver"]])).backdropBlur.value, 4);
  assert.match(reason(convert([filter, ["widgets.BackdropFilter.blendMode", "other"]])), /No blend mode/);
});

test("a tween is what lies between its ends", () => {
  const opacity = (share) => styleOf(convert([["widgets.Opacity.opacity", { api: "animation.Tween", args: { begin: 0.2, end: 1 } }]], share === undefined ? [] : [["animation.Animation.value", share]]));
  assert.deepEqual([0, 0.5, 1].map((share) => opacity(share).opacity.value), [0.2, 0.6, 1]);
  assert.match(reason(convert([["widgets.Opacity.opacity", { api: "animation.Tween", args: { begin: 0, end: 1 } }]])), /Animation\.value/);
  const color = convert([["painting.BoxDecoration.color", { api: "animation.Tween", args: { begin: [0, 0, 0, 255], end: [200, 100, 0, 255] } }]], [["animation.Animation.value", 0.5]]);
  assert.equal(styleOf(color).background.value, "#643200ff");
});

test("the strut takes the first family that the device has", () => {
  const family = (installed) => styleOf(convert([["widgets.Text.strutStyle", { fontFamily: "Lato", fontFamilyFallback: ["Roboto", "Noto Sans"] }]], [["font.families", installed]])).lineStrutFontFamily.value;
  assert.deepEqual([["Noto Sans", "Roboto"], ["Lato"], []].map(family), ['"Roboto"', '"Lato"', "system-ui"]);
});
