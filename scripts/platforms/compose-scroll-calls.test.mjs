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

test("a snapping fling needs the layout, the screen and a provider whose rules are known", () => {
  const fact = { values: { from: 0 }, velocity: 2000, itemSize: 50, snapPoints: [25, 75, 575, 625], frameMs: 16, density: 1 };
  const reason = (more) => convert({ call: "LazyListSnapLayoutInfoProviderKt.rememberSnapFlingBehavior", ...fact, ...more }).unresolved[0]?.reason;
  assert.equal(reason({}), undefined);
  assert.match(reason({ snapPoints: undefined }), /`itemSize`.*`snapPoints`/);
  assert.match(reason({ frameMs: undefined }), /`frameMs` and the `density`/);
  const provided = (provider) =>
    convert({ call: "SnapFlingBehaviorKt.rememberSnapFlingBehavior", ...fact, arguments: { snapLayoutInfoProvider: provider } });
  assert.equal(provided({ type: "LazyListSnapLayoutInfoProviderKt.SnapLayoutInfoProvider", arguments: {} }).unresolved.length, 0);
  assert.match(provided({ type: "MyProvider", arguments: {} }).unresolved[0].reason, /A provider of the application/);
});

test("a fling too slow to pass the snap point goes to the nearest one, and one that ends on it stays", () => {
  const fling = (from, velocity, snapPoints) =>
    convert({ call: "LazyListSnapLayoutInfoProviderKt.rememberSnapFlingBehavior", values: { from }, velocity, itemSize: 50, snapPoints, frameMs: 16, density: 1 }).animations[0];
  assert.equal(valueAt(fling(0, 0, [-20, 30]), 5000), -20);
  assert.equal(valueAt(fling(0, 0, [0, 50]), 5000), 0);
  const fast = fling(0, 3000, Array.from({ length: 40 }, (_, item) => item * 50));
  assert.equal(valueAt(fast, 10000) % 50, 0);
});

test("a slow fling of a pager goes by the drag that ended in it", () => {
  const end = (from, dragDelta, more = {}) => {
    const fact = { call: "PagerDefaults.flingBehavior", values: { from }, velocity: 100, pageSize: 400, pageCount: 10, bounds: [0, 3600], dragDelta, frameMs: 16, density: 1, ...more };
    return valueAt(convert(fact).animations[0], 10000);
  };
  // Without a drag it goes to the nearest page; past half a page of drag to the next one; past
  // 56 dp back to the page it left; and at the end of the pager it stays.
  assert.deepEqual([end(120, 0), end(300, 0)], [0, 400]);
  assert.equal(end(120, -210), 400);
  assert.equal(end(120, -100), 0);
  assert.equal(end(300, -100), 0);
  assert.equal(end(300, -20), 400);
  assert.equal(end(3600, -100), 3600);
  assert.match(convert({ call: "PagerDefaults.flingBehavior", values: { from: 0 }, velocity: 100, pageSize: 400, pageCount: 10, bounds: [0, 3600], frameMs: 16, density: 1 }).unresolved[0].reason, /`dragDelta`/);
});

test("an anchored box picks its anchor as Compose does, and a spring stops there", () => {
  const fling = (from, velocity, more = {}) =>
    convert({ call: "AnchoredDraggableDefaults.flingBehavior", values: { from }, velocity, anchors: [0, 200, 400], frameMs: 16, density: 1, ...more });
  const end = (...given) => valueAt(fling(...given).animations[0], 10000);
  assert.deepEqual([end(130, 0), end(90, 0), end(330, -1000), end(330, -50), end(230, -50)], [200, 0, 200, 400, 200]);
  const spring = { animationSpec: { type: "spring", arguments: { dampingRatio: 0.2 } } };
  const [bouncy] = fling(130, 3000, { arguments: spring }).animations;
  for (const ms of [0, 50, 100, 200, 400, 800]) assert.ok(valueAt(bouncy, ms) <= 200, `${ms} ms`);
  assert.match(fling(80, 50, { arguments: { positionalThreshold: { type: "lambda" } } }).unresolved[0].reason, /positional threshold of the application/);
  assert.match(fling(80, 50, { anchors: undefined }).unresolved[0].reason, /`anchors`/);
});
