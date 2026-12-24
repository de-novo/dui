// Values that the application starts, snaps, stops or seeks, against what Compose shows:
// scripts/platforms/compose-started.mjs records these in fixtures/native-motion/compose-started.json, and
// crates/dui-core/tests/native_motion.rs plays the same animations with the sampler of the model.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import { convertMotion } from "./convert-motion.mjs";
import { valueAt } from "./started-values.mjs";

const { rows } = JSON.parse(
  readFileSync(
    new URL("../../fixtures/native-motion/compose-started.json", import.meta.url),
    "utf8",
  ),
);
const from = {
  syntax: "call",
  text: "sample",
  location: { file: "a", line: 1, column: 1, start: 0, end: 6 },
};
const convert = (fact) =>
  convertMotion([{ from, platform: "Compose", ...fact }], { target: "card" });

test("a started value moves as Compose moves it", () => {
  for (const {
    name,
    facts: [fact],
    at,
    tolerance = 0.001,
  } of rows) {
    const { animations, unresolved } = convert(fact);
    assert.deepEqual(unresolved, [], name);
    assert.equal(animations.length, 1, name);
    for (const [time, { matrix }] of at) {
      const value = valueAt(animations[0], time);
      assert.ok(
        Math.abs(value - matrix[4]) < tolerance,
        `${name}, ${time} ms: ${value}, not ${matrix[4]}`,
      );
    }
  }
});

test("the recorded rows have the animations that the converter writes", () => {
  for (const {
    name,
    facts: [fact],
    animations,
  } of rows)
    assert.deepEqual(JSON.parse(JSON.stringify(convert(fact).animations)), animations, name);
});

test("a started value without the facts around it stays unresolved", () => {
  const needs = {
    values: "startedValues",
    stopsAfterMs: "startedStop",
    fraction: "startedFraction",
  };
  for (const {
    name,
    facts: [fact],
  } of rows) {
    for (const [field, reason] of Object.entries(needs)) {
      const inner = fact.running && field === "values" ? "running" : undefined;
      if (
        fact[field] === undefined &&
        !inner &&
        !(field === "fraction" && fact.arguments?.fraction !== undefined)
      )
        continue;
      const without = inner
        ? { ...fact, running: { ...fact.running, values: undefined } }
        : field === "fraction" && fact.fraction === undefined
          ? { ...fact, arguments: { ...fact.arguments, fraction: undefined } }
          : { ...fact, [field]: undefined };
      const { animations, unresolved } = convert(without);
      assert.equal(animations.length, 0, `${name} without ${field}`);
      assert.match(
        unresolved[0].reason,
        new RegExp(
          reason === "startedValues"
            ? "`values`"
            : reason === "startedStop"
              ? "`stopsAfterMs`"
              : "`fraction`",
        ),
        `${name} without ${field}`,
      );
    }
  }
});

test("a value of the running application comes with the fact", () => {
  const target = { reads: "AnchoredDraggableState.targetValue" };
  const fact = {
    motion: "started",
    call: "AnchoredDraggableKt.animateTo",
    input: "translationX",
    unit: "px",
    values: { from: 0, to: target },
  };
  const {
    animations: [moved],
  } = convert({ ...fact, given: { [target.reads]: 100 } });
  assert.equal(valueAt(moved, 1000), 100);
  const {
    animations,
    unresolved: [unknown],
  } = convert(fact);
  assert.deepEqual(
    [animations, unknown.reason],
    [[], `Only the running application has the value: ${target.reads}`],
  );
});

test("only a spring takes the speed the value has when it starts", () => {
  const fact = {
    motion: "started",
    call: "Animatable.animateTo",
    input: "translationX",
    unit: "px",
    values: { from: 0, to: 100 },
    velocity: 2000,
  };
  const {
    unresolved: [fixed],
  } = convert({ ...fact, arguments: { animationSpec: { type: "tween", arguments: {} } } });
  assert.match(fixed.reason, /Only a spring starts with the speed/);
});

test("a fling without the speed of the finger stays unresolved", () => {
  for (const { name, facts: [fact] } of rows.filter(({ facts: [fact] }) => fact.call.includes("ling") || fact.call.includes("Decay"))) {
    const { animations, unresolved } = convert({ ...fact, velocity: undefined });
    assert.deepEqual(animations, [], name);
    assert.match(unresolved[0].reason, /speed at the start/, name);
  }
});
