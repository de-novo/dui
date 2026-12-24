// The waits of the children of an Android group that runs a layout animation, against the start
// offsets that the framework gave them on the Android host (`layout-*` in
// fixtures/native-motion/android.json): in order, the other way, through an interpolator, for a
// set, and in a grid by direction and priority.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import { layoutDelay } from "../../adapters/native-map/motion-layout-delays.mjs";
import { convertMotion } from "./convert-motion.mjs";

const { takes } = JSON.parse(readFileSync(new URL("../../fixtures/native-motion/android.json", import.meta.url), "utf8"));
const from = { syntax: "attribute", text: "sample", location: { file: "a", line: 1, column: 1, start: 0, end: 6 } };
const FADE = { type: "alpha", arguments: { fromAlpha: 0, toAlpha: 1, duration: 300 } };
const SET = { type: "set", arguments: { startOffset: 50 }, children: [{ type: "alpha", arguments: { fromAlpha: 0, toAlpha: 1, duration: 200 } }, { type: "translate", arguments: { fromYDelta: 40, toYDelta: 0, duration: 400, startOffset: 100 } }] };
/** The grid of LayoutAnimationTakes: six children in three columns, filled from the top. */
const cell = (index) => ({ column: index % 3, row: Math.floor(index / 3), columns: 3, rows: 2 });

test("each child of a group waits as the framework's controller makes it wait", () => {
  const names = Object.keys(takes).filter((name) => name.startsWith("layout-"));
  assert.equal(names.length, 8);
  for (const name of names) {
    const { given, frames } = takes[name];
    const grid = name.startsWith("layout-grid");
    const controller = grid ? { type: "gridLayoutAnimation", arguments: { columnDelay: "50%", rowDelay: "25%", direction: given.direction, directionPriority: given.directionPriority } } : { type: "layoutAnimation", arguments: { delay: given.delay, animationOrder: given.animationOrder, interpolator: given.interpolator } };
    const animation = name === "layout-set" ? SET : FADE;
    for (const [index, offset] of frames) {
      const place = grid ? cell(index) : { index, count: frames.length };
      const wait = layoutDelay("Android", controller, place, animation);
      assert.equal(wait + (animation.arguments.startOffset ?? 0), offset, `${name} child ${index}`);
    }
  }
});

test("a child's effect starts after its wait, and a random order or an unknown place is said", () => {
  const effect = (more) => convertMotion([{ from, platform: "Android", motion: "effect", ...FADE, ...more }], { target: "child" });
  const { animations } = effect({ layoutAnimation: { type: "layoutAnimation", arguments: { delay: "50%" } }, place: { index: 2, count: 4 } });
  assert.equal(animations[0].timing.delayMs, 300);
  const reasons = (more) => effect(more).unresolved.map(({ reason }) => reason);
  assert.match(reasons({ layoutAnimation: { type: "layoutAnimation", arguments: { delay: 0.5, animationOrder: "random" } }, place: { index: 2, count: 4 } })[0], /Random/);
  assert.match(reasons({ layoutAnimation: { type: "layoutAnimation", arguments: { delay: 0.5 } } })[0], /place of the child/);
  // Without a delay every child starts at once.
  assert.equal(layoutDelay("Android", { type: "layoutAnimation", arguments: {} }, { index: 3, count: 4 }, FADE), 0);
});
