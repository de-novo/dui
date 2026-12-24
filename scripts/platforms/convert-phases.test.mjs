// Views of SwiftUI that go through phases, against what it shows: scripts/platforms/uikit-motion.mjs
// records these in fixtures/native-motion/swiftui-phases.json and swiftui-followed.json.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import { convertMotion } from "./convert-motion.mjs";
import { between } from "./play-motion.mjs";

const read = (name) => JSON.parse(readFileSync(new URL(`../../fixtures/native-motion/${name}.json`, import.meta.url), "utf8")).rows;
const from = { syntax: "modifier", text: "sample", location: { file: "a", line: 1, column: 1, start: 0, end: 6 } };
const numberIn = (value) => (value.kind === "number" ? value.value : value.operations[0].translate.x.value);

function animationsOf(fact) {
  const { animations, unresolved } = convertMotion([{ from, platform: "iOS", ...fact }], { target: "card" });
  assert.deepEqual(unresolved, []);
  return animations;
}

/** What the animations give the value at `time`: the last one that shows, or `rest`. */
function valueAt(animations, time, rest) {
  const shows = animations.findLast(({ timing: { delayMs = 0, durationMs, iterations = 1 } }) => time >= delayMs && (iterations === "infinite" || time < delayMs + durationMs));
  if (!shows) return rest;
  const { timing: { delayMs = 0, durationMs }, tracks: [track] } = shows;
  const [first, last, share] = between(track, { durationMs }, (time - delayMs) % durationMs);
  return numberIn(first.value) + (numberIn(last.value) - numberIn(first.value)) * share;
}

/** How long a phase lasts in milliseconds, as a window on the screen showed it. */
function phaseLength(spec) {
  if (!spec) return 0;
  const { duration = 0.5, stiffness } = spec.arguments ?? {};
  return stiffness ? (2000 * Math.PI) / Math.sqrt(stiffness) : duration * 1000;
}

/** One frame of the host, which begins an animation up to two of them late. */
const FRAME = 1000 / 60;
/** The step in which SwiftUI moves a spring. A frame shows the one before or after its time. */
const STEP = 1000 / 300;

test("a view goes on to its next phase when the duration of the animation is over", () => {
  for (const { name, begins, facts: [fact], at } of read("swiftui-phases")) {
    const animations = animationsOf(fact);
    const { phases } = fact;
    const size = Math.max(...phases) - Math.min(...phases);
    let ideal = 0;
    begins.forEach((begin, round) => {
      const end = begins[round + 1] ?? at.at(-1)[0] + 1;
      const rows = at.filter(([time]) => time > begin && time < end);
      const length = phaseLength(fact.animations[(round + 1) % phases.length]);
      const within = (time) => ideal + Math.max(0, fact.once && round === phases.length - 1 ? time : Math.min(time, length - 1e-6));
      const off = (late) => Math.max(0, ...rows.map(([time, shown]) => Math.min(...[-STEP, 0, STEP].map((step) => Math.abs(valueAt(animations, within(time - begin - late + step), phases[0]) - shown)))));
      const best = Math.min(...[0, 1, 2].map((count) => off(count * FRAME)));
      // A spring under a phase that begins late has gone on until then.
      assert.ok(best < 0.01 * size, `${name}, phase ${round + 1} at ${begin} ms: ${best}`);
      ideal += length;
    });
  }
});

test("a spring after a finger begins at rest, whether its speed was followed or not", () => {
  for (const { name, end, facts: [fact], at } of read("swiftui-followed")) {
    const first = at.findLastIndex(([, shown]) => shown === at[0][1]);
    const [{ timing, tracks: [track] }] = animationsOf({ ...fact, values: { from: at[0][1], to: end } });
    for (const [time, shown] of at.slice(first)) {
      const [one, other, share] = between(track, timing, time - at[first][0]);
      const value = numberIn(one.value) + (numberIn(other.value) - numberIn(one.value)) * share;
      // SwiftUI moves the spring in steps, and the sampler here does not.
      assert.ok(Math.abs(value - shown) < 0.02 * Math.abs(end - at[0][1]), `${name}, ${time} ms: ${value}, not ${shown}`);
    }
  }
});

test("phases that the converter cannot follow say why", () => {
  const linear = { type: "Animation.linear", arguments: { duration: 0.4 } };
  const spring = { type: "Animation.spring", arguments: { duration: 0.4 } };
  const reasonOf = (fact) => {
    const { animations, unresolved: [{ reason }] } = convertMotion([{ from, platform: "iOS", motion: "phases", input: "View.opacity", phases: [0, 1], ...fact }], { target: "card" });
    assert.deepEqual(animations, []);
    return reason;
  };
  assert.match(reasonOf({ animations: [{ type: "repeatForever", arguments: { animation: linear } }, linear] }), /repeats without end/);
  assert.match(reasonOf({ animations: [null, null] }), /have no end/);
  assert.match(reasonOf({ input: "View.foregroundStyle", phases: ["#000000", "#ffffff"], animations: [spring, spring] }), /values that are numbers/);
});
