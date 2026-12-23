// The effects of symbols, against what UIKit shows of the whole symbol or of each of its layers:
// scripts/platforms/uikit-motion.mjs records these in fixtures/native-motion/uikit-symbols.json.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import { convertMotion } from "./convert-motion.mjs";
import { between } from "./play-motion.mjs";

const read = (path) => JSON.parse(readFileSync(new URL("../../" + path, import.meta.url), "utf8"));
const { gaps } = read("rules/input/motion.v1.json");
const { rows } = read("fixtures/native-motion/uikit-symbols.json");
const from = { syntax: "call", text: "sample", location: { file: "a", line: 1, column: 1, start: 0, end: 6 } };
const convert = (fact) => convertMotion([{ from, platform: "iOS", motion: "symbol", ...fact }], { target: "symbol" });
const mix = (one, other, share) => one + (other - one) * share;

/** What an animation gives its node at `time`, or nothing while it does not run. */
function given({ timing, tracks }, time) {
  const { durationMs, delayMs = 0, iterations = 1, fill } = timing;
  const rounds = iterations === "infinite" ? Infinity : iterations;
  const past = time - delayMs;
  if ((past < -1e-6 || past >= durationMs * rounds - 1e-6) && fill !== "both") return {};
  const inside = past >= durationMs * rounds ? durationMs : Math.max(past, 0) % durationMs;
  const found = {};
  for (const track of tracks) {
    const [one, other, share] = between(track, { durationMs }, inside);
    if (track.property === "opacity") found.opacity = mix(one.value.value, other.value.value, share);
    else {
      const [[name, start], [, end]] = [one, other].map(({ value }) => Object.entries(value.operations[0])[0]);
      if (name === "scale") found.scale = mix(start.x, end.x, share);
      if (name === "rotate") found.degrees = mix(start.degrees, end.degrees, share);
      if (name === "translate") Object.assign(found, { x: mix(start.x.value, end.x.value, share), y: mix(start.y.value, end.y.value, share) });
    }
  }
  return found;
}

const turned = (degrees) => Math.abs(((((degrees + 90) % 180) + 180) % 180) - 90);
/** How far each value may be off: the picture has 8 bits and pixels, and slow effects are drawn
 * only every third frame, or every sixth at half the speed. */
const NEAR = { scale: 0.005, opacity: 0.075, degrees: 0.8, x: 0.045, y: 0.045 };
/** The layers of a symbol scale around one middle, so that they come into each other's columns. */
const NEAR_LAYERS = { scale: 0.016, opacity: 0.12 };
const STILL = { scale: 1, opacity: 1, degrees: 0, x: 0, y: 0 };
const apart = (name, one, other) => (name === "degrees" ? turned(one - other) : Math.abs(one - other));

/** What is off when the effect began `late` frames after the first one. */
function off({ facts: [{ layers }], at }, animations, late) {
  const near = layers ? NEAR_LAYERS : NEAR;
  return at.flatMap(([frame, parts]) =>
    (layers ?? ["symbol"]).flatMap((node, index) => {
      const own = animations.filter(({ target }) => target === node).map((animation) => given(animation, ((frame - late) * 1000) / 60));
      const values = Object.assign({}, STILL, ...own);
      const seen = parts[index];
      // The shape of a part that is hardly there cannot be read.
      const names = Object.keys(near).filter((name) => name === "opacity" || seen.opacity > 0.2);
      return names.filter((name) => apart(name, values[name], seen[name]) > near[name]).map((name) => `${node}, frame ${frame}: ${name} ${values[name]}, not ${seen[name]}`);
    }),
  );
}

/** UIKit begins an effect with the next turn of its display link, up to 4 frames later. */
const STARTS = Array.from({ length: 17 }, (_, index) => index / 4);

test("symbols look as UIKit shows them", () => {
  for (const row of rows) {
    const { animations, unresolved } = convert(row.facts[0]);
    assert.deepEqual(unresolved, [], row.name);
    const found = STARTS.map((late) => off(row, animations, late)).sort((one, other) => one.length - other.length)[0];
    assert.deepEqual(found, [], row.name);
  }
});

const reasonFor = (fact) => {
  const { animations, unresolved } = convert(fact);
  assert.deepEqual(animations, []);
  return unresolved[0].reason;
};

test("what only the symbol or the application knows is a gap", () => {
  assert.equal(reasonFor({ effect: "wiggle" }), `${gaps.symbolWay}: wiggle`);
  assert.equal(reasonFor({ effect: "variableColor" }), `${gaps.symbolLayers}: variableColor`);
  assert.equal(reasonFor({ effect: "variableColor.iterative", layers: ["a", "b"] }), gaps.symbolCount);
  assert.equal(reasonFor({ effect: "rotate.byLayer", layers: ["a", "b"] }), `${gaps.symbolGroups}: rotate`);
  assert.equal(reasonFor({ effect: "bounce.byLayer", layers: ["a", "b"], options: { repeat: "continuous" } }), gaps.symbolContinuous);
  assert.equal(reasonFor({ effect: "drawOn" }), `${gaps.symbolDraw}: drawOn`);
  assert.equal(reasonFor({ effect: "replace.magic" }), `${gaps.symbolMagic}: magic`);
});

test("a symbol comes and goes with the automatic effect", () => {
  for (const [phase, effect] of [["enter", "appear"], ["exit", "disappear"]]) {
    const { animations } = convert({ effect: "automatic", phase });
    assert.deepEqual(animations[0].trigger, { kind: "presence", phase });
    assert.deepEqual(animations[0].tracks, convert({ effect }).animations[0].tracks);
  }
});

test("a symbol whose effect ends runs its round to the end", () => {
  assert.deepEqual(convert({ effect: "pulse", removed: true }), { animations: [], parts: [], unresolved: [] });
});
