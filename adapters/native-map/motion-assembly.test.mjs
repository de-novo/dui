// Small independent clocks for comparison with the full resource traversal.
import assert from "node:assert/strict";
import test from "node:test";
import { layoutDelay } from "./motion-layout-delays.mjs";
import { windowMoveMotion } from "./motion-navigation.mjs";
import { chosen } from "./motion-selectors.mjs";
import { vectorMotion } from "./motion-vectors.mjs";
import { popupTransitionMotion, sceneMotion, transitionLength, windowTransitionMotion } from "./motion-window-transitions.mjs";

const box = [0, 0, 40, 60];
const side = {
  attribute: "windowEnterTransition", theme: "Theme.Material", items: { windowEnterTransition: "side" },
  platform: "Android", density: 2, root: box, node: [0], views: [{ box }],
};
const fade = (duration) => ({ type: "fade", arguments: { duration } });
const sequence = (...children) => ({ type: "transitionSet", arguments: { transitionOrdering: "sequential" }, children });
const length = (resource, refreshRate) => transitionLength({ ...side, refreshRate, transitions: { side: resource } });

test("the next transition starts one frame past the last drawn frame", () => {
  for (const [duration, end] of [[0, 27], [19.999, 47], [20, 47], [20.001, 67], [40, 67]]) {
    assert.equal(length(sequence(fade(duration), fade(7)), 50), end);
  }
  assert.equal(length(sequence({ type: "changeBounds" }, fade(7))), 7);
  assert.throws(() => length(sequence(fade(0), fade(7))), /refresh rate/);
});

test("overlap keeps the original source and reflects the logical slide edge", () => {
  const from = { opaque: Symbol() };
  from.self = from;
  const transitions = { side: { type: "slide", arguments: { slideEdge: "start" } } };
  for (const direction of ["ltr", "rtl"]) {
    const items = { ...side.items, windowAllowEnterTransitionOverlap: false };
    const [call] = windowTransitionMotion({ ...side, items, transitions, direction, waitsMs: 12, from }, { animate: (call) => [call] });
    assert.equal(call.from, from);
    assert.equal(call.values.from, direction === "rtl" ? 40 : -40);
    assert.equal(call.spec.arguments.startOffset, 12);
  }
});

test("a missing popup anchor differs from an explicitly empty anchor", () => {
  const fact = { attribute: "popupEnterTransition", items: { popupEnterTransition: "fade" }, transitions: { fade: fade(12) }, size: [12, 20], density: 2 };
  const callbacks = { animate: (call) => [call] };
  assert.throws(() => popupTransitionMotion(fact, callbacks), /anchor/);
  for (const epicenter of [undefined, null]) assert.equal(popupTransitionMotion({ ...fact, epicenter }, callbacks).length, 1);
});

test("only the selected explode target needs a deterministic direction", () => {
  const transitions = { side: { type: "explode" } };
  const views = [{ box }, { box: [1, 1, 6, 6] }];
  const calls = (node) => windowTransitionMotion({ ...side, transitions, views, node }, { animate: (call) => [call] });
  assert.throws(() => calls([0]), /random direction/);
  assert.equal(calls([1]).length, 2);
});

test("a scene uses the original matched handle and compares local boxes", () => {
  const matched = { id: Symbol() };
  const before = [{ id: "a", box }];
  const after = [{ id: "a", box: [2, 0, 40, 60] }];
  const [call] = sceneMotion({ before, after, root: box, matched, node: [0], refreshRate: 60 }, { shared: (call) => [call] });
  assert.equal(call.matched, matched);
  assert.equal(call.arguments.startDelay, 0);
});

test("non-finite coordinates cannot become a default window position", () => {
  for (const x of [NaN, Infinity, -Infinity, undefined]) {
    assert.throws(() => windowMoveMotion({ theme: "Theme", before: [x, 1], after: [0, 1] }, {}), /layout: before/);
  }
});

test("list and single-column grid yield the same delay at either end", () => {
  for (const index of [0, 1, 7]) for (const animationOrder of ["normal", "reverse"]) {
    const delay = (type, place) => layoutDelay("Android", { type, arguments: { delay: 0.25, rowDelay: 0.25, animationOrder } }, place, { arguments: { duration: 100 } });
    const expected = (animationOrder === "reverse" ? 7 - index : index) * 25;
    assert.equal(delay("layoutAnimation", { index, count: 8 }), expected);
    assert.equal(delay("gridLayoutAnimation", { row: index, column: 0, rows: 8, columns: 1 }), expected);
  }
});

test("selector choice keeps the original drawable and vector node identity", () => {
  const id = { opaque: Symbol() };
  const animation = { type: "objectAnimator", arguments: { propertyName: "alpha", valueFrom: 0, valueTo: 1, duration: 10 } };
  const drawable = { platform: "Android", targets: [{ name: "v", animation }], nodes: { v: { id, type: "vector" } } };
  const transition = { fromId: "a", toId: "b", reversible: true, drawable };
  const hit = chosen([transition], "b", "a");
  assert.equal(hit.transition, transition);
  const [run] = vectorMotion({ ...drawable, reversed: hit.reversed }, {}, () => [{ tracks: [], timing: { durationMs: 10 } }]);
  assert.equal(run.node, id);
  assert.equal(run.timing.direction, "reverse");
});

test("an invalid pair of path strings leaves a motion gap instead of treating parser diagnostics as commands", () => {
  const animation = { type: "objectAnimator", arguments: { propertyName: "pathData", valueFrom: "#123", valueTo: "#fff" } };
  const drawable = { platform: "Android", targets: [{ name: "p", animation }], nodes: { p: { id: "p", type: "path" } } };
  assert.throws(() => vectorMotion(drawable, {}, assert.fail), {
    message: "The path data of the animator cannot morph: Android refuses the drawable: #123 → #fff",
  });
});

test("a slide with an unknown edge has no numeric length and reports its cause on the selected view", () => {
  const transitions = { side: { type: "slide", arguments: { slideEdge: "missing" } } };
  assert.ok(Number.isNaN(transitionLength({ ...side, transitions })));
  assert.throws(() => windowTransitionMotion({ ...side, transitions }, {}), /edge of the slide is not known: missing/);
});

test("an infinite first duration reaches the callback as an infinite next offset", () => {
  const leaf = (duration) => ({ type: "objectAnimator", arguments: { propertyName: "alpha", valueFrom: 0, valueTo: 1, duration } });
  const animation = { type: "set", arguments: { ordering: "sequentially" }, children: [leaf(Infinity), leaf(5)] };
  const times = [];
  const animate = ({ spec }) => {
    const { startOffset, duration } = spec.arguments;
    times.push([startOffset, duration]);
    return [{ tracks: [], timing: { delayMs: startOffset, durationMs: duration } }];
  };
  const drawable = { platform: "Android", targets: [{ name: "v", animation }], nodes: { v: { id: "v", type: "vector" } } };
  assert.throws(() => vectorMotion(drawable, {}, animate), /needs finite numbers/);
  assert.deepEqual(times, [[0, Infinity], [Infinity, 5]]);
});
