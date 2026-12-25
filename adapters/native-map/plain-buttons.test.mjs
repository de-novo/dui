import assert from "node:assert/strict";
import test from "node:test";
import { convertWidget } from "../../scripts/platforms/input-proofs.mjs";

const button = (values, calls = []) => convertWidget("ios", { type: "UIKit.UIButton", arguments: { title: "Save", ...values }, calls });
const NAMES = { kind: "plain-button", look: "uikit", variant: "custom" };

test("a button without a configuration is a control of its own, one with a configuration is not", () => {
  assert.deepEqual(button({}).control, NAMES);
  assert.equal(button({ buttonType: "system" }).control.variant, "system");
  const configured = (type) => button({ configuration: { type: `UIKit.UIButton.Configuration${type}`, arguments: {} } });
  assert.equal(configured("").control.kind, "button");
  assert.deepEqual([configured(".filled").control.kind, configured(".filled").control.variant], ["button", "filled"]);
});

test("the insets of a part are numbers of the button, and those of 0 say nothing", () => {
  const { control } = button({ titleEdgeInsets: { top: 0, left: 8, bottom: 0, right: -2 }, imageEdgeInsets: { top: 3 } });
  assert.deepEqual(control.numbers, { "title-left": 8, "title-right": -2, "icon-top": 3 });
  assert.match(button({ titleEdgeInsets: { start: 8 } }).open[0], /titleEdgeInsets/);
});

test("the shadow is the title once more, in its color and at its place", () => {
  const { control, slots } = button({ titleShadowColor: "#ff0000", titleLabel: { type: "UIKit.UILabel", arguments: { shadowOffset: { width: 1, height: 2 } } } });
  assert.deepEqual(control.numbers, { "shadow-x": 1, "shadow-y": 2 });
  assert.deepEqual(slots.shadow, [{ tag: "shadow", style: { color: "#ff0000" }, content: ["Save"] }]);
  assert.equal(button({ titleShadowColor: null }).slots.shadow, undefined);
  assert.match(button({ titleLabel: { type: "UIKit.UILabel", arguments: { numberOfLines: 2 } } }).open[0], /titleLabel/);
});

test("a picture or a shadow for another state is not the one on screen", () => {
  const picture = { type: "UIKit.UIImage", arguments: { named: "Tile" } };
  const set = (state) => button({}, [{ name: "setBackgroundImage(_:for:)", arguments: { _: picture, for: state } }]).slots.background?.length;
  assert.deepEqual([set("normal"), set("highlighted")], [1, undefined]);
});
