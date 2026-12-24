// The scroll and transformable calls of Compose that fixtures/native-motion/compose-started.json
// does not sample: a pager that jumps backwards, a lazy item out of view, and the facts that only
// the application has.
import assert from "node:assert/strict";
import test from "node:test";
import { convertMotion } from "./convert-motion.mjs";
import { valueAt } from "./started-values.mjs";

const from = {
  syntax: "call",
  text: "sample",
  location: { file: "a", line: 1, column: 1, start: 0, end: 6 },
};
const convert = (fact) =>
  convertMotion([{ from, platform: "Compose", motion: "started", input: "translationX", unit: "px", ...fact }], {
    target: "card",
  });
const pager = (values, visiblePages = 1) =>
  convert({ call: "PagerState.animateScrollToPage", values, pageSize: 400, visiblePages });

test("a pager jumps to a page far out of view first, the way it goes", () => {
  const ends = (values, visible) => {
    const [animation] = pager(values, visible).animations;
    return [valueAt(animation, 0), valueAt(animation, 5000)];
  };
  assert.deepEqual(ends({ from: 8, to: 2 }), [1200, 800]);
  assert.deepEqual(ends({ from: 0, to: 2 }), [0, 800]);
  assert.deepEqual(ends({ from: 0, to: 6 }, 2), [1600, 2400]);
  assert.deepEqual(ends({ from: 0, to: 1 }, 3), [0, 400]);
});

test("a pager without its layout stays unresolved", () => {
  const { animations, unresolved } = convert({ call: "PagerState.animateScrollToPage", values: { from: 0, to: 5 } });
  assert.deepEqual(animations, []);
  assert.match(unresolved[0].reason, /`pageSize` and `visiblePages`/);
});

test("a lazy item out of view stays unresolved", () => {
  const { animations, unresolved } = convert({ call: "LazyGridState.animateScrollToItem", values: { from: 0, to: 5000 } });
  assert.deepEqual(animations, []);
  assert.match(unresolved[0].reason, /only a target in view/);
});

test("a transformable change that moves nothing known stays unresolved", () => {
  const { animations, unresolved } = convert({ call: "TransformableStateKt.animateZoomBy", values: { from: 1, to: 2 }, input: undefined });
  assert.deepEqual(animations, []);
  assert.match(unresolved[0].reason, /The application decides what the change of zoom/);
});

test("zoom, pan and rotation together need all their distances and the default specs", () => {
  const fact = { call: "TransformableStateKt.animateBy", values: { from: 0, to: 300 } };
  assert.match(convert(fact).unresolved[0].reason, /distances of all of them/);
  const own = { ...fact, together: [1, 300, 0, 45], arguments: { panAnimationSpec: { type: "tween", arguments: {} } } };
  assert.match(convert(own).unresolved[0].reason, /specs of their own/);
  const [alone] = convert({ ...fact, together: [0, 300, 0, 0] }).animations;
  const [longer] = convert({ ...fact, together: [0, 3000, 0, 0] }).animations;
  assert.ok(longer.timing.durationMs > alone.timing.durationMs);
});
