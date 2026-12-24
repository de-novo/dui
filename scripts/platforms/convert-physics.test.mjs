// Where the content of a Flutter scroll view goes once the finger lets go, against what each
// physics of Flutter computes: scripts/platforms/flutter-physics.mjs records these in
// fixtures/native-motion/flutter-physics.json.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import { convertMotion } from "./convert-motion.mjs";
import { valueAt } from "./started-values.mjs";

const { rows } = JSON.parse(readFileSync(new URL("../../fixtures/native-motion/flutter-physics.json", import.meta.url), "utf8"));
const from = { syntax: "modifier", text: "sample", location: { file: "a", line: 1, column: 1, start: 0, end: 6 } };
const convert = (fact) => convertMotion([{ from, platform: "Flutter", ...fact }], { target: "card" });
const byName = (name) => rows.find((row) => row.name === name).facts[0];

test("the content goes where the physics of Flutter takes it", () => {
  for (const { name, facts: [fact], tolerance, at } of rows) {
    const { animations, unresolved } = convert(fact);
    assert.deepEqual(unresolved, [], name);
    for (const [time, { top }] of at) {
      const value = valueAt(animations[0], time);
      assert.ok(Math.abs(value - top) < tolerance, `${name}, ${time} ms: ${value}, not ${top}`);
    }
    // Once Flutter is done, the content stays where it is.
    assert.ok(Math.abs(valueAt(animations[0], 60000) - at.at(-1)[1].top) < tolerance, name);
  }
});

test("the recorded rows have the animations that the converter writes", () => {
  for (const { name, facts: [fact], animations } of rows) assert.deepEqual(JSON.parse(JSON.stringify(convert(fact).animations)), animations, name);
});

test("a fling without the facts around it stays unresolved", () => {
  const fact = byName("ClampingScrollPhysics");
  const needs = { velocity: /speed at the start/, values: /`values`/, extents: /scroll extents/, pixelRatio: /pixels of the screen/, refreshRate: /frames of the screen/ };
  for (const [field, reason] of Object.entries(needs)) {
    const { animations, unresolved } = convert({ ...fact, [field]: undefined });
    assert.deepEqual(animations, [], field);
    assert.match(unresolved[0].reason, reason, field);
  }
});

test("a scroll view without physics of its own takes those of the platform", () => {
  const fact = { ...byName("ClampingScrollPhysics"), call: "widgets.ListView.physics" };
  const { unresolved: [unknown] } = convert({ ...fact, call: "widgets.ScrollView.physics" });
  assert.match(unknown.reason, /platform the application runs on/);
  const ways = (one) => convert(one).animations[0];
  const [android, ios] = ["android", "iOS"].map((targetPlatform) => ways({ ...fact, call: "widgets.ScrollView.physics", targetPlatform }));
  assert.deepEqual(android, ways(byName("ClampingScrollPhysics")));
  assert.deepEqual(ios, ways({ ...byName("BouncingScrollPhysics") }));
  const given = ways({ ...fact, call: "widgets.PageView.physics", arguments: { physics: { type: "PageScrollPhysics" } }, values: { from: 430 }, velocity: 500 });
  assert.deepEqual(given, ways(byName("PageScrollPhysics")));
});
