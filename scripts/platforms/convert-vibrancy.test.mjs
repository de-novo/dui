// The effects of a UIVisualEffectView: a material, and content that takes color from the material.
import assert from "node:assert/strict";
import test from "node:test";
import { convertElement } from "./convert.mjs";

const from = { syntax: "inline", text: "sample", location: { file: "a", line: 1, column: 1, start: 0, end: 6 } };
const blur = { api: "UIKit.UIBlurEffect.init(style:)", args: { style: { value: "systemThinMaterial" } } };
const vibrancy = (style) => ({ api: "UIKit.UIVibrancyEffect.init(blurEffect:style:)", args: { blurEffect: { value: blur }, style: { value: style } } });

function converted(value) {
  const { style, unresolvedStyle } = convertElement([{ platform: "iOS", path: "UIKit.UIVisualEffectView.effect", value, from, owner: "UIVisualEffectView", direction: "ltr", environment: { contentSize: "large" } }]);
  assert.deepEqual(unresolvedStyle, []);
  return Object.fromEntries(style.map((one) => [one.property, one.value.value]));
}

test("a blur effect is a material of an iPhone", () => {
  assert.deepEqual(converted(blur), { surfaceMaterial: "thin", surfaceMaterialSystem: "ios" });
});

test("a vibrancy effect says how content takes color, and leaves the material to the view with the blur", () => {
  for (const [style, value] of [["label", "label"], ["secondaryLabel", "secondary-label"], ["tertiaryFill", "tertiary-fill"], ["separator", "separator"]]) {
    assert.deepEqual(converted(vibrancy(style)), { contentVibrancy: value, surfaceMaterialSystem: "ios" });
  }
});

test("a color effect is that color over what lies behind the view, without a blur", () => {
  const color = { api: "UIKit.UIColor.init(red:green:blue:alpha:)", args: { red: { value: 1 }, green: { value: 0 }, blue: { value: 0 }, alpha: { value: 0.5 } } };
  const found = converted({ api: "UIKit.UIColorEffect.init(color:)", args: { color: { value: color } } });
  assert.deepEqual(Object.keys(found), ["background"]);
  assert.match(JSON.stringify(found.background), /ff000080/i);
});
