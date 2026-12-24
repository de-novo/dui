import assert from "node:assert/strict";
import test from "node:test";
import { controlTree } from "./controls.mjs";

const location = { file: "app", line: 1, column: 1 };
const convert = () => ({ style: [], unresolvedStyle: [] });
const parts = (widget) => controlTree({ location, ...widget }, convert).children.filter(({ control }) => control?.kind === "segment");
const areSelected = (widget) => parts(widget).map(({ control }) => (control.state ?? []).includes("selected"));

const tagged = (text, tag) => ({ type: "SwiftUICore.Text", arguments: { _: text }, modifiers: [{ name: "tag", arguments: { _: tag } }] });
const picker = (selection) => ({ type: "SwiftUI.Picker", arguments: { selection, content: [tagged("Tea", "tea"), tagged("Milk", "milk")], pickerStyle: "segmented" } });

for (const platform of ["ios", "macos"]) {
  test(`a segmented picker of ${platform} selects the segment whose content has the tag`, () => {
    assert.deepEqual(areSelected({ platform, ...picker("milk") }), [false, true]);
    assert.deepEqual(areSelected({ platform, ...picker("water") }), [false, false]);
  });
}

test("a segmented control has as many segments as its count says", () => {
  const control = (more) => ({ platform: "macos", type: "AppKit.NSSegmentedControl", arguments: { labels: ["Day", "Week"], selectedSegment: 1, ...more } });
  assert.deepEqual(areSelected(control({})), [false, true]);
  assert.deepEqual(areSelected(control({ segmentCount: 3 })), [false, true, false]);
  assert.deepEqual(areSelected(control({ segmentCount: 1 })), [false]);
});

test("the title of a segment keeps its offset under a new title, until the offset is none", () => {
  const call = (name, value) => ({ name: `${name}(_:forSegmentAt:)`, arguments: { _: value, forSegmentAt: 1 } });
  const move = (width, height) => call("setContentOffset", { width, height });
  const week = (...calls) => {
    const { children } = controlTree({ location, platform: "ios", type: "UIKit.UISegmentedControl", arguments: { items: ["Day", "Week"], selectedSegmentIndex: 0 }, calls }, convert);
    const [inner] = children[1].children;
    const by = inner.style?.find(({ property }) => property === "transform").value.operations[0].translate;
    return { by: by && [by.x.value, by.y.value], text: (by ? inner.children[0] : inner).parts[0].value, off: children[1].control.numbers?.off };
  };
  assert.deepEqual(week(move(10, 4), call("setTitle", "Month")), { by: [10, 4], text: "Month", off: undefined });
  assert.deepEqual(week(call("setEnabled", false), move(10, 4), move(3, 0)), { by: [3, 0], text: "Week", off: 1 });
  assert.deepEqual(week(move(10, 4), call("setEnabled", false), call("setEnabled", true)), { by: [10, 4], text: "Week", off: undefined });
  assert.deepEqual(week(move(10, 4), move(0, 0)), { by: undefined, text: "Week", off: undefined });
});

test("a segment that is off keeps being so under a new title, until it is on again", () => {
  const set = (isOn, at) => ({ name: "setEnabled(_:forSegmentAt:)", arguments: { _: isOn, forSegmentAt: at } });
  const rename = { name: "setTitle(_:forSegmentAt:)", arguments: { _: "Month", forSegmentAt: 1 } };
  // A title that says nothing more is no part of its own.
  const segments = (...calls) => parts({ platform: "ios", type: "UIKit.UISegmentedControl", arguments: { items: ["Day", "Week"] }, calls }).map(({ control, children }) => [control.numbers, children[0].parts[0].value]);
  assert.deepEqual(segments(set(false, 1), rename), [[{ off: 1 }, "Month"]]);
  assert.deepEqual(segments(set(false, 1), set(true, 1)), []);
});
