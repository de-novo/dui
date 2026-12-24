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

test("the images on the track of a slider keep their height, and those of a progress bar fill it", () => {
  const slider = tree("UISlider", [normal("setMinimumTrackImage(_:for:)", image("filled")), normal("setMaximumTrackImage(_:for:)", image("rest", 6))]);
  assert.deepEqual([inSlot(slider, "filled-image"), inSlot(slider, "track-image")], [[["filled", "100%", 10]], [["rest", "100%", 6]]]);
  const bar = tree("UIProgressView", [], { progress: 0.4, progressImage: image("filled"), trackImage: image("rest", 6) });
  assert.deepEqual([inSlot(bar, "filled-image"), inSlot(bar, "track-image")], [[["filled", "100%", "100%"]], [["rest", "100%", "100%"]]]);
});

test("a stepper shows no image of the application", () => {
  const between = { forLeftSegmentState: ".normal", rightSegmentState: ".normal" };
  const calls = [normal("setBackgroundImage(_:for:)", image("ground")), set("setDividerImage(_:forLeftSegmentState:rightSegmentState:)", image("line", 32), between), normal("setIncrementImage(_:for:)", image("more")), normal("setDecrementImage(_:for:)", image("less"))];
  const { control, unresolvedStyle } = tree("UIStepper", calls);
  assert.deepEqual([control, unresolvedStyle], [{ kind: "stepper", look: "uikit" }, undefined]);
});

test("each segment has the image for its state behind it, and the divider only takes room", () => {
  const behind = (name, state) => set("setBackgroundImage(_:for:barMetrics:)", image(name), { for: state, barMetrics: ".default" });
  const line = (size) => set("setDividerImage(_:forLeftSegmentState:rightSegmentState:barMetrics:)", { type: "UIKit.UIImage", arguments: { named: "line", size } }, { forLeftSegmentState: ".normal", rightSegmentState: ".normal", barMetrics: ".default" });
  const segments = (...calls) => tree("UISegmentedControl", calls, { items: ["Day", "Week"], selectedSegmentIndex: 0 });
  const { control, children } = segments(behind("all", ".normal"), behind("one", ".selected"), line({ width: 4, height: 32 }));
  assert.deepEqual(children.map((segment) => inSlot(segment, "background-image")[0][0]), ["one", "all"]);
  assert.deepEqual(control.numbers, { "own-grounds": 1, divider: 4 });
  assert.deepEqual(segments(behind("all", ".normal")).children.map((segment) => inSlot(segment, "background-image")[0][0]), ["all", "all"]);
  // The room is not known without the size of the image.
  assert.equal(segments(line(undefined)).unresolvedStyle.length, 1);
});

test("fields and buttons have an image behind them", () => {
  assert.deepEqual(inSlot(tree("UITextField", [], { text: "a", background: image("ground") }), "background-image"), [["ground", "100%", "100%"]]);
  assert.deepEqual(inSlot(tree("UITextField", [], { text: "a", disabledBackground: image("ground") }), "disabled-background-image"), [["ground", "100%", "100%"]]);
  assert.deepEqual(inSlot(tree("UIButton", [normal("setBackgroundImage(_:for:)", image("ground"))]), "background-image"), [["ground", "100%", "100%"]]);
  const bar = tree("UISearchBar", [normal("setSearchFieldBackgroundImage(_:for:)", image("field")), set("setBackgroundImage(_:for:barMetrics:)", image("ground"), { for: ".any", barMetrics: ".default" })]);
  assert.deepEqual([inSlot(bar, "field-image"), inSlot(bar, "background-image")], [[["field", "100%", "100%"]], [["ground", "100%", "100%"]]]);
});
