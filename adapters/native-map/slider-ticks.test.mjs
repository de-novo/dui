import assert from "node:assert/strict";
import test from "node:test";
import { convertWidget } from "../../scripts/platforms/input-proofs.mjs";

const marks = (values) => {
  const { control, open } = convertWidget("ios", { type: "SwiftUI.Slider", arguments: { value: 3, ...values } });
  return open ?? control.numbers.tickMarks;
};
const tick = [{ type: "SwiftUI.SliderTick", arguments: { _: 0 } }];

test("iOS marks no steps by themselves, and every one with a closure for the marks", () => {
  assert.equal(marks({ in: [0, 10], step: 2 }), undefined);
  assert.equal(marks({ in: [0, 10], step: 2, tick }), 6);
  assert.equal(marks({ in: [0, 10], step: 2, tick: [] }), 6);
});

test("steps that do not end at the end of the range stay open", () => {
  assert.match(marks({ in: [0, 10], step: 3, tick })[0], /tick/);
  assert.match(marks({ in: [0, 10], tick })[0], /tick/);
});
