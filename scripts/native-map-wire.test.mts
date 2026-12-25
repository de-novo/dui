import assert from "node:assert/strict";
import test from "node:test";
import { problem, typed } from "../adapters/native-map/inputs.mts";
import { widgetStep } from "../adapters/native-map/themes.mts";

const parent = { platform: "android" };
function roundTrip(args: object) {
  const view = { ...parent, type: "test.Widget", arguments: { ...args } };
  return widgetStep(parent, view).ready.node.arguments;
}

test("repeated widget requests resolve the current callback and SDK references", () => {
  for (const label of ["first", "second"]) {
    const args = {
      callback: () => label,
      empty: undefined,
      value: typed("Length", { label }).value,
      unresolved: problem(label).value,
    };
    const result = roundTrip(args);
    assert.equal(result.callback, args.callback);
    assert.equal(result.value, args.value);
    assert.equal(result.unresolved, args.unresolved);
    assert.ok(Object.hasOwn(result, "empty"));
    assert.equal(result.empty, undefined);
  }
});

test("a cached plain reply is independent of edits to the preceding result", () => {
  const args = { child: { type: "test.Label", arguments: { title: "Title" } } };
  const first = roundTrip(args);
  first.child.arguments.title = "Edited";
  assert.deepEqual(roundTrip(args), args);
});
