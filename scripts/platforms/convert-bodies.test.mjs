// Items that UIKit's physics move, against the places that UIKit gives them:
// scripts/platforms/uikit-motion.mjs records these in fixtures/native-motion/uikit-bodies.json.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import { bodyPlaces } from "../../adapters/native-map/motion-bodies.mjs";
import { convertMotion } from "./convert-motion.mjs";

const read = (path) => JSON.parse(readFileSync(new URL("../../" + path, import.meta.url), "utf8"));
const { gaps } = read("rules/input/motion.v1.json");
const { rows: bodies } = read("fixtures/native-motion/uikit-bodies.json");
const from = { syntax: "call", text: "sample", location: { file: "a", line: 1, column: 1, start: 0, end: 6 } };
const bounds = { width: 400, height: 800 };
const factOf = (name) => bodies.find(({ facts }) => facts.name === name).facts;
const motion = (fact) => convertMotion([{ from, platform: "iOS", motion: "bodies", bounds, trigger: { kind: "change" }, ...fact }], { target: "card" });

const NOT_CONVERTED = { "thrown rough": "stoppedSlide", "circle between circles": "stackedContact", "oval dropped": "turnedContact", "pair overlap": "overlapAtStart", snap: "snap" };
/** An item that comes slowly to a boundary, or lies on one that moves, stops up to this far from
 * where UIKit has it. */
const NEAR = { "ref 1 0 12": 0.11, "circle on a circle": 0.04 };

test("items are where UIKit has them", () => {
  for (const { facts, rows } of bodies.filter(({ facts }) => !NOT_CONVERTED[facts.name])) {
    const places = bodyPlaces({ platform: "iOS", bounds, ...facts }, rows.at(-1)[0]);
    for (const [step, ...expected] of rows.filter(([step]) => step >= 0)) {
      const actual = places[step].flatMap(([x, y, angle]) => [x, y, (angle * 180) / Math.PI]);
      actual.forEach((value, index) => {
        const turn = index % 3 === 2 ? 360 : Infinity;
        const off = Math.abs(value - expected[index]) % turn;
        assert.ok(Math.min(off, turn - off) < (NEAR[facts.name] ?? 0.005), `${facts.name}, step ${step}: ${actual}, not ${expected}`);
      });
    }
  }
});

test("a movement that was not measured is a gap", () => {
  for (const [name, reason] of Object.entries(NOT_CONVERTED)) {
    const { animations, unresolved } = motion(factOf(name));
    assert.deepEqual(animations, [], name);
    assert.ok(unresolved[0].reason.startsWith(gaps[reason]), `${name}: ${unresolved[0].reason}`);
  }
  const { seconds: _seconds, ...endless } = factOf("gravity");
  assert.equal(motion(endless).unresolved[0].reason, gaps.endlessMovement);
});

test("the places become keyframes of the transform", () => {
  const [{ timing, tracks }] = motion(factOf("push off center")).animations;
  assert.equal(timing.durationMs, 800);
  assert.deepEqual(tracks.map(({ part }) => part), ["translate", "rotate"]);
  const [move, turn] = tracks.map(({ keyframes }) => keyframes);
  assert.deepEqual([move[0].offset, move.at(-1).offset], [0, 1]);
  assert.ok(move.length < 40 && turn.length < 40, `${move.length} and ${turn.length} keyframes`);
});

test("an item that comes to rest needs no length", () => {
  const { seconds: _seconds, ...bounce } = factOf("bounce");
  const [{ timing, tracks }] = motion(bounce).animations;
  assert.ok(timing.durationMs > 1000 && timing.durationMs < 3000, `${timing.durationMs}`);
  const last = tracks[0].keyframes.at(-1).value;
  assert.match(JSON.stringify(last), /14[89]/);
});

test("a group with a circle that touches something is a gap", () => {
  const fact = structuredClone(factOf("group dropped"));
  fact.items[0].shape = "ellipse";
  assert.ok(motion(fact).unresolved[0].reason.startsWith(gaps.dynamicShape));
});

test("the shape of an item without a known name is a gap", () => {
  const fact = structuredClone(factOf("circle thrown"));
  fact.items[0].shape = "star";
  assert.match(motion(fact).unresolved[0].reason, /shape of the item is not known/);
});
