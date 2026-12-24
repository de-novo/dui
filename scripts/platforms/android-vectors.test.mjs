// Android's animated vectors and animated selectors: the converter still writes the animations of
// fixtures/native-motion/android-vectors.json, whose values crates/dui-core/tests/vector_motion.rs
// compares with what the Android host read, and it names what it cannot convert.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import { chosen } from "../../adapters/native-map/motion-selectors.mjs";
import { from } from "./android-vectors.mjs";
import { convertMotion } from "./convert-motion.mjs";

const { rows } = JSON.parse(readFileSync(new URL("../../fixtures/native-motion/android-vectors.json", import.meta.url), "utf8"));
const convert = (fact) => convertMotion([{ from, platform: "Android", ...fact }], { target: "vector" });

test("the converter writes the animations that the sampler is compared with", () => {
  for (const { name, fact, animations } of rows) {
    const converted = convert(fact);
    assert.deepEqual(converted.unresolved, [], name);
    assert.deepEqual(converted.animations, animations, name);
  }
});

/** One path animated by one animator. */
const path = (given, values = { pathData: "M 0,0 l 1,0 z" }) => ({
  motion: "animatedVector",
  targets: [{ name: "p", animation: { type: "objectAnimator", arguments: { duration: "100", ...given }, children: [] } }],
  nodes: { p: { id: "p", type: "path", values } },
});
const reason = (fact) => convert(fact).unresolved[0]?.reason;

test("an animator converts only what Android would run", () => {
  assert.match(reason(path({ propertyName: "pathData", valueFrom: "M 0,0 l 1,0 z", valueTo: "M 0,0 L 1,0 z" })), /cannot morph/);
  assert.match(reason(path({ propertyName: "pathData", valueFrom: "M 0,0 a 1 1 0 0 1 2 0", valueTo: "M 0,0 a 2 2 0 0 1 2 0" })), /arc/);
  assert.match(reason(path({ propertyName: "trimPathEnd", valueTo: "1" }, {})), /valueFrom/);
  assert.match(reason(path({ propertyName: "rotation", valueTo: "1" })), /no property of the node.*path\.rotation/);
  assert.match(reason(path({ propertyName: "fillAlpha", valueFrom: "0", valueTo: "1", interpolator: "@interpolator/own" })), /resource of the application/);
  assert.match(reason({ ...path({ propertyName: "fillAlpha", valueFrom: "0", valueTo: "1", repeatCount: "-1" }), reversed: true }), /repeats without end/);
  assert.match(reason({ motion: "animatedVector", targets: [] }), /`nodes`/);
});

test("a color blends as ArgbEvaluator blends it, and a missing start is the node's own", () => {
  const { animations } = convert(path({ propertyName: "fillColor", valueTo: "#80ff0000" }, { fillColor: "#f00" }));
  const [track] = animations[0].tracks;
  assert.deepEqual(track.interpolation, { space: { space: "srgb" }, separateAlpha: true, gamma: 2.2 });
  assert.deepEqual(track.keyframes.map(({ value }) => value.value), ["#ff0000ff", "#ff000080"]);
});

test("the two axes of a group move in one part, and the group keeps its other parts", () => {
  const axis = (propertyName, duration) => ({ type: "objectAnimator", arguments: { propertyName, valueFrom: "0", valueTo: "2", duration }, children: [] });
  const group = (durations) => ({
    motion: "animatedVector",
    targets: [{ name: "g", animation: { type: "set", arguments: {}, children: [axis("scaleX", durations[0]), axis("scaleY", durations[1])] } }],
    nodes: { g: { id: "g", type: "group", values: { rotation: "30", translateX: "4" } } },
  });
  const [scale] = convert(group(["100", "100"])).animations;
  assert.deepEqual(scale.tracks.map(({ part, keyframes }) => [part, keyframes.map(({ value }) => value.operations[0])]), [
    ["scale", [{ scale: { x: 0, y: 0 } }, { scale: { x: 2, y: 2 } }]],
    ["translate", []],
    ["rotate", []],
  ]);
  assert.deepEqual(scale.tracks[2].base.operations, [{ rotate: { degrees: 30 } }]);
  assert.match(convert(group(["100", "200"])).unresolved[0].reason, /different clocks/);
});

test("a selector runs the transition between its two items, backwards on the way back", () => {
  const transitions = [
    { fromId: "a", toId: "b", reversible: "true", drawable: "ab" },
    { fromId: "c", toId: "a", drawable: "ca" },
  ];
  assert.deepEqual(chosen(transitions, "a", "b"), { transition: transitions[0], reversed: false });
  assert.deepEqual(chosen(transitions, "b", "a"), { transition: transitions[0], reversed: true });
  assert.equal(chosen(transitions, "a", "c"), undefined);
  // One written later for the same two items takes the place of the reversed one.
  const later = [...transitions, { fromId: "b", toId: "a", drawable: "ba" }];
  assert.deepEqual(chosen(later, "b", "a"), { transition: later[2], reversed: false });
  const none = convert({ motion: "animatedSelector", transitions, fromId: "a", toId: "c" });
  assert.deepEqual([none.animations, none.unresolved], [[], []]);
  const [row] = rows.filter(({ fact }) => fact.motion === "animatedSelector");
  assert.match(convert({ ...row.fact, shown: undefined }).unresolved[0].reason, /`shown`/);
});
