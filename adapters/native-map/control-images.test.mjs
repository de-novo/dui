import assert from "node:assert/strict";
import test from "node:test";
import { controlTree } from "./controls.mjs";

const location = { file: "app", line: 1, column: 1 };
const convert = () => ({ style: [], unresolvedStyle: [] });
const image = (name, height = 10) => ({ type: "UIKit.UIImage", arguments: { named: name, size: { width: 4, height } } });
const set = (name, value, states) => ({ name, arguments: { _: value, ...states } });
const tree = (type, calls, given = {}) => controlTree({ location, platform: "ios", type: `UIKit.${type}`, arguments: given, calls }, convert);
/** The pictures in a place of the control: the name of each, its width and its height. */
function inSlot(node, slot) {
  const ids = node.control.slots?.[slot] ?? [];
  const sizeOf = (style, property) => style?.find((one) => one.property === property)?.value;
  const show = (value) => (value?.unit === "percent" ? `${value.value}%` : value?.value);
  return node.children.filter(({ id }) => ids.includes(id)).map(({ props, style }) => [props.src.value, show(sizeOf(style, "width")), show(sizeOf(style, "height"))]);
}
const normal = (name, value) => set(name, value, { for: ".normal" });

test("an image for the state that shows counts, or the one for normal", () => {
  const calls = [set("setThumbImage(_:for:)", image("off"), { for: ".disabled" }), normal("setThumbImage(_:for:)", image("on"))];
  assert.deepEqual(inSlot(tree("UISlider", calls), "thumb-image"), [["on", 4, 10]]);
  assert.deepEqual(inSlot(tree("UISlider", calls, { isEnabled: false }), "thumb-image"), [["off", 4, 10]]);
  assert.deepEqual(inSlot(tree("UISlider", calls, { isSelected: true }), "thumb-image"), [["on", 4, 10]]);
});

test("the images of a track are as wide as it and keep their height", () => {
  const slider = tree("UISlider", [normal("setMinimumTrackImage(_:for:)", image("filled")), normal("setMaximumTrackImage(_:for:)", image("rest", 6))]);
  assert.deepEqual([inSlot(slider, "filled-image"), inSlot(slider, "track-image")], [[["filled", "100%", 10]], [["rest", "100%", 6]]]);
  const bar = tree("UIProgressView", [], { progress: 0.4, progressImage: image("filled"), trackImage: image("rest", 6) });
  assert.deepEqual([inSlot(bar, "filled-image"), inSlot(bar, "track-image")], [[["filled", "100%", 10]], [["rest", "100%", 6]]]);
});

test("a stepper has images for its ground, its line and its marks", () => {
  const between = { forLeftSegmentState: ".normal", rightSegmentState: ".normal" };
  const calls = [normal("setBackgroundImage(_:for:)", image("ground")), set("setDividerImage(_:forLeftSegmentState:rightSegmentState:)", image("line", 32), between), normal("setIncrementImage(_:for:)", image("more")), normal("setDecrementImage(_:for:)", image("less"))];
  const stepper = tree("UIStepper", calls);
  const found = ["background-image", "divider-image", "increment-image", "decrement-image"].map((slot) => inSlot(stepper, slot)[0]);
  assert.deepEqual(found, [["ground", "100%", "100%"], ["line", 4, 32], ["more", 4, 10], ["less", 4, 10]]);
});

test("a segmented control has an image behind its segments and one behind the selected one", () => {
  const behind = (name, state) => set("setBackgroundImage(_:for:barMetrics:)", image(name), { for: state, barMetrics: ".default" });
  const line = set("setDividerImage(_:forLeftSegmentState:rightSegmentState:barMetrics:)", image("line", 32), { forLeftSegmentState: ".normal", rightSegmentState: ".normal", barMetrics: ".default" });
  const control = tree("UISegmentedControl", [behind("all", ".normal"), behind("one", ".selected"), line], { items: ["Day", "Week"], selectedSegmentIndex: 0 });
  assert.deepEqual(["background-image", "selected-image", "divider-image"].map((slot) => inSlot(control, slot)[0]), [["all", "100%", "100%"], ["one", "100%", "100%"], ["line", 4, 32]]);
});

test("fields and buttons have an image behind them", () => {
  assert.deepEqual(inSlot(tree("UITextField", [], { text: "a", background: image("ground") }), "background-image"), [["ground", "100%", "100%"]]);
  assert.deepEqual(inSlot(tree("UITextField", [], { text: "a", disabledBackground: image("ground") }), "disabled-background-image"), [["ground", "100%", "100%"]]);
  assert.deepEqual(inSlot(tree("UIButton", [normal("setBackgroundImage(_:for:)", image("ground"))]), "background-image"), [["ground", "100%", "100%"]]);
  const bar = tree("UISearchBar", [normal("setSearchFieldBackgroundImage(_:for:)", image("field")), set("setBackgroundImage(_:for:barMetrics:)", image("ground"), { for: ".any", barMetrics: ".default" })]);
  assert.deepEqual([inSlot(bar, "field-image"), inSlot(bar, "background-image")], [[["field", "100%", "100%"]], [["ground", "100%", "100%"]]]);
});
