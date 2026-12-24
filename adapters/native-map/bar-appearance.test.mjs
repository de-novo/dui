import assert from "node:assert/strict";
import test from "node:test";
import { appearancesOf, barGround, tabItemNumbers } from "./bar-appearance.mjs";

const appearance = (values) => ({ type: "UIKit.UINavigationBarAppearance", arguments: values });
const atTop = (values) => barGround({ scrollEdgeAppearance: appearance(values) });
const declared = ([view], name) => new Map(view.declares).get(name);

test("a color fills the ground of the bar, and a picture hides the color", () => {
  assert.deepEqual(declared(atTop({ backgroundColor: "#3366ff" }).slots.background, "background"), { kind: "color", value: "#3366ff" });
  const { background } = atTop({ backgroundColor: "#3366ff", backgroundImage: "sky.png" }).slots;
  assert.equal(background[0].arguments.image, "sky.png");
  assert.equal(declared(background, "replacedContentFit"), "fill");
});

test("a picture that does not fill the bar is reported", () => {
  const { slots, unread } = atTop({ backgroundImage: "sky.png", backgroundImageContentMode: ".topLeft" });
  assert.equal(slots.background, undefined);
  assert.deepEqual(unread, ["backgroundImageContentMode"]);
});

test("a picture under the bar takes the place of the line", () => {
  assert.deepEqual(Object.keys(atTop({ shadowColor: "#ff0000" }).slots), ["line"]);
  const edge = { type: "UIKit.UIImage", arguments: { named: "edge.png", size: { width: 40, height: 6 } } };
  const { slots } = atTop({ shadowColor: "#ff0000", shadowImage: edge });
  assert.deepEqual([Object.keys(slots), declared(slots.shadow, "height")], [["shadow"], 6]);
  assert.deepEqual(atTop({ shadowImage: "edge.png" }).unread, ["shadowImage"]);
});

test("an opaque bar has a line of its own unless the application changes it", () => {
  assert.deepEqual(atTop({ isOpaque: true }).numbers, { opaque: 1, line: 1 });
  assert.deepEqual(atTop({ isOpaque: true, shadowColor: null }).numbers, { opaque: 1 });
  assert.deepEqual(atTop({ isOpaque: true, shadowColor: "#ff0000" }).numbers, { opaque: 1 });
  assert.deepEqual(atTop({}).numbers, {});
});

test("a page at its top leaves the ground of the standard appearance out", () => {
  const values = { standardAppearance: appearance({ backgroundColor: "#3366ff", backIndicatorImage: "back.png" }) };
  assert.deepEqual(barGround(values).slots, {});
  assert.equal(barGround(values).arrow.arguments.image, "back.png");
  assert.deepEqual(Object.keys(appearancesOf({ ...values, prefersLargeTitles: true })), ["standardAppearance"]);
});

test("what the look has no place for is reported", () => {
  assert.deepEqual(atTop({ backgroundEffect: "blur" }).unread, ["backgroundEffect"]);
});

test("a tab bar takes the style of its items from its appearance", () => {
  const styled = (style) => tabItemNumbers({ standardAppearance: appearance({ stackedLayoutAppearance: { type: "UIKit.UITabBarItemAppearance", arguments: { style } } }) });
  assert.deepEqual([".inline", ".compactInline", ".stacked"].map(styled), [{ "inline-items": 1 }, { "compact-items": 1 }, {}]);
  assert.deepEqual(tabItemNumbers(), {});
});

test("the image behind the buttons comes with the appearance", () => {
  const buttonAppearance = { type: "UIKit.UIBarButtonItemAppearance", arguments: { normal: { type: "UIKit.UIBarButtonItemStateAppearance", arguments: { backgroundImage: "key.png" } } } };
  assert.equal(barGround({ standardAppearance: appearance({ buttonAppearance }) }).behindButtons, "key.png");
});
