import assert from "node:assert/strict";
import test from "node:test";
import { convertWidget } from "../../scripts/platforms/input-proofs.mjs";

const image = (named, size) => ({ type: "UIKit.UIImage", arguments: { named, ...(size ? { size } : {}) } });
const control = (name, values, calls = []) => convertWidget("ios", { type: `UIKit.${name}`, arguments: values, calls: calls.map(([call, given]) => ({ name: call, arguments: given })) });
const names = (slots = {}) => Object.fromEntries(Object.entries(slots).map(([slot, [{ image: name }]]) => [slot, name]));

test("a slider takes the pictures of the state on screen", () => {
  const { slots } = control("UISlider", { value: 0.4 }, [
    ["setMinimumTrackImage(_:for:)", { _: image("Start"), for: "normal" }],
    ["setThumbImage(_:for:)", { _: image("Thumb"), for: "normal" }],
    ["setThumbImage(_:for:)", { _: image("Pressed"), for: "highlighted" }],
  ]);
  assert.deepEqual(names(slots), { "start-track": "Start", thumb: "Thumb" });
  assert.equal(slots["start-track"][0].style.width, 100);
});

test("the segments take one picture for each state, and the last one said counts", () => {
  const set = (named, state) => ["setBackgroundImage(_:for:barMetrics:)", { _: named && image(named), for: state, barMetrics: "default" }];
  const shown = (...calls) => names(control("UISegmentedControl", { items: ["A", "B"] }, calls).slots);
  assert.deepEqual(shown(set("Plain", "normal"), set("Chosen", "selected")), { ...shown(), "segment-background": "Plain", "segment-background-selected": "Chosen" });
  assert.deepEqual(shown(set("Plain", "normal"), set("Later", "normal")), { ...shown(), "segment-background": "Later" });
  assert.deepEqual(shown(set("Plain", "normal"), set(null, "normal")), shown());
});

test("a divider is only the room that its picture takes", () => {
  const divided = (size) => control("UISegmentedControl", { items: ["A", "B"] }, [["setDividerImage(_:forLeftSegmentState:rightSegmentState:barMetrics:)", { _: image("Line", size), forLeftSegmentState: "normal", rightSegmentState: "normal", barMetrics: "default" }]]);
  assert.equal(divided({ width: 6, height: 20 }).control.numbers.divider, 6);
  assert.match(divided().open[0], /dividerImage/);
});

test("the setters of a bar say something else on a search bar than on the segments", () => {
  const { slots, unread } = control("UISearchBar", {}, [["setBackgroundImage(_:for:barMetrics:)", { _: image("Bar"), for: "any", barMetrics: "default" }]]);
  assert.deepEqual([names(slots), unread], [{ "bar-background": "Bar" }, undefined]);
});
