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
