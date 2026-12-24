// A change of scene on Android against what the framework did on the Android host (`scene-*` in
// fixtures/native-motion/android.json): the layout of the scene that goes fades or slides out, the
// title, which both scenes have, moves, and the layout of the scene that comes fades or slides in.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import { convertMotion } from "./convert-motion.mjs";
import { windowAt } from "./window-values.mjs";

const { takes } = JSON.parse(readFileSync(new URL("../../fixtures/native-motion/android.json", import.meta.url), "utf8"));
const from = { syntax: "attribute", text: "sample", location: { file: "a", line: 1, column: 1, start: 0, end: 6 } };
const NEAR = 0.001;
/** The transition starts on the frame after the change, its animators one later; frames of 20 ms. */
const LATE = 40;
/** The scenes of SceneTakes: a layout each, with the title and one view of its own. */
const layout = (title, other) => [{ box: [0, 0, 360, 640], children: [{ box: title, id: "@id/title" }, { box: other }] }];
const BEFORE = layout([0, 0, 100, 40], [0, 50, 100, 40]);
const AFTER = layout([0, 100, 100, 40], [0, 0, 100, 40]);
const TRANSITIONS = { "@transition/slide": { type: "slide", arguments: { slideEdge: "left" } } };
const halfCosine = (share) => (1 - Math.cos(Math.PI * Math.min(Math.max(share, 0), 1))) / 2;

/** The animations of one view of the change: `node` of the scene after, or `gone` of the one before. */
function converted(kind, more) {
  const manager = kind === "slide" ? { type: "transitionManager", children: [{ type: "transition", arguments: { fromScene: "@layout/first", toScene: "@layout/second", transition: "@transition/slide" } }] } : undefined;
  return convertMotion([{ from, platform: "Android", motion: "sceneTransition", before: BEFORE, after: AFTER, root: [0, 0, 360, 640], density: 2, refreshRate: 50, fromScene: "@layout/first", toScene: "@layout/second", manager, transitions: TRANSITIONS, ...more }], { target: "view" });
}

test("the layouts of two scenes come and go as the framework's transition takes them", () => {
  for (const kind of ["auto", "slide"]) {
    const { columns, frames } = takes[`scene-${kind}`];
    for (const [side, more, alpha, x] of [["comes", { node: [0] }, "comesAlpha", "comesX"], ["goes", { gone: [0] }, "goesAlpha", "goesX"]]) {
      const { animations, unresolved } = converted(kind, more);
      assert.deepEqual(unresolved, [], `${kind} ${side}`);
      const gone = Math.max(...animations.map(({ timing }) => (timing.delayMs ?? 0) + timing.durationMs));
      for (const row of frames.slice(1).filter(([time]) => side === "comes" || time - LATE < gone)) {
        const shown = windowAt(animations, row[0] - LATE, { width: 360, height: 640 });
        for (const [actual, column] of [[shown.alpha, alpha], [shown.x, x]]) {
          const expected = row[columns.indexOf(column)];
          assert.ok(Math.abs(actual - expected) <= NEAR, `${kind} ${side} ${column} at ${row[0]} ms: ${actual}, not ${expected}`);
        }
      }
    }
  }
});

test("the title moves by ChangeBounds once the old scene has faded, and a slide moves it at once", () => {
  const [move] = converted("auto", { node: [0, 0], matched: "first/title" }).animations.filter(({ geometry }) => geometry);
  assert.deepEqual(move.geometry, { changes: "both", keepsPlace: true, keepsContent: true, matched: "first/title" });
  const { columns, frames } = takes["scene-auto"];
  for (const row of frames.slice(1)) {
    const top = 100 * halfCosine((row[0] - LATE - move.timing.delayMs) / move.timing.durationMs);
    assert.ok(Math.abs(top - row[columns.indexOf("titleTop")]) <= 0.5, `title at ${row[0]} ms`);
  }
  assert.deepEqual(converted("slide", { node: [0, 0], matched: "first/title" }).animations, []);
  assert.ok(takes["scene-slide"].frames.slice(1).every((row) => row[2] === 100));
});

test("the transition of a scene, its matches, and a window that sets its content again", () => {
  const reasons = (more) => converted("auto", more).unresolved.map(({ reason }) => reason);
  // Views match by transition name before id; a list with stable ids matches at run time.
  const named = [{ box: [0, 0, 360, 640], transitionName: "page", children: [] }];
  assert.deepEqual(converted("auto", { before: named, after: [{ ...named[0], box: [0, 0, 360, 600] }], node: [0], matched: "first/page" }).animations.filter(({ geometry }) => geometry).length, 1);
  assert.match(reasons({ before: [{ box: [0, 0, 10, 10], itemId: 3 }], node: [0] })[0], /stable ids/);
  assert.match(reasons({ node: [0, 0] })[0], /matches is a fact/);
  // A window changes scene only with content transitions, and not for its first content.
  const window = (items, more = {}) => converted("auto", { window: true, theme: "Theme.Material", items, node: [0], ...more }).animations.length;
  assert.deepEqual([window({}), window({ windowContentTransitions: true }), window({ windowContentTransitions: true }, { first: true })], [0, 1, 0]);
  assert.match(converted("auto", { window: true, theme: "Theme.Material", items: { windowContentTransitions: true, windowContentTransitionManager: "@transition/manager" }, node: [0] }).unresolved[0].reason, /transition manager is a fact/);
});

/** The scenes of SceneTakes.reparented: the title is in a holder of each scene, which lie apart. */
const held = (holder, title) => [{ box: [0, 0, 360, 640], children: [{ box: holder, children: [{ box: title, id: "@id/title" }] }] }];
const HELD_BEFORE = held([0, 0, 200, 100], [10, 10, 100, 40]);
const HELD_AFTER = held([40, 300, 200, 100], [60, 330, 100, 40]);
const IN_PLACE = { type: "transitionSet", arguments: {}, children: [{ type: "changeBounds", arguments: {} }, { type: "changeTransform", arguments: { reparentWithOverlay: false } }] };

/** The title of the scene after, which a change of scene with `transition` moves to its new holder. */
function reparented(transition, more = {}) {
  const manager = { type: "transitionManager", children: [{ type: "transition", arguments: { toScene: "@layout/second", transition: "@transition/change" } }] };
  return converted("auto", { before: HELD_BEFORE, after: HELD_AFTER, manager, transitions: { "@transition/change": transition }, node: [0, 0, 0], matched: "first/title", ...more });
}

test("a view whose parent changes moves on the screen from the old parent, in the overlay unless the transition says not", () => {
  const sets = { "scene-reparent": { type: "transitionSet", arguments: {}, children: [{ type: "changeBounds", arguments: {} }, { type: "changeTransform", arguments: {} }] }, "scene-reparent-in-place": IN_PLACE };
  for (const [name, transition] of Object.entries(sets)) {
    const { animations, unresolved } = reparented(transition);
    assert.deepEqual(unresolved, [], name);
    const [move] = animations.filter(({ geometry }) => geometry);
    assert.deepEqual(move.geometry, { changes: "both", keepsPlace: true, keepsContent: true, matched: "first/title" });
    const above = animations.filter(({ tracks }) => tracks?.some(({ property }) => property === "topLayer"));
    const { columns, frames } = takes[name];
    for (const row of frames.slice(1)) {
      // The box goes from where the old holder put the title to where the new one does; ChangeBounds
      // sets its part in whole pixels, of 0.5 dp, as for the title above.
      const share = halfCosine((row[0] - LATE) / move.timing.durationMs);
      assert.ok(Math.abs(10 + 50 * share - row[columns.indexOf("x")]) <= 0.5 && Math.abs(10 + 320 * share - row[columns.indexOf("y")]) <= 0.5, `${name} at ${row[0]} ms`);
      const moving = row[0] - LATE < move.timing.durationMs;
      assert.equal(row[columns.indexOf("overlay")], above.length && moving ? 1 : 0, `${name} overlay at ${row[0]} ms`);
    }
  }
});

test("a view of a new parent says what it cannot follow", () => {
  const reasons = (transition) => reparented(transition).unresolved.map(({ reason }) => reason);
  assert.match(reasons({ type: "changeBounds", arguments: {} })[0], /reparent/);
  assert.match(reasons({ type: "transitionSet", arguments: {}, children: [{ type: "changeBounds", arguments: { duration: 200 } }, { type: "changeTransform", arguments: {} }] })[0], /different timing/);
  assert.match(reasons({ type: "changeTransform", arguments: {}, children: [{ type: "arcMotion", arguments: {} }] })[0], /curve/);
  // The same holder in both scenes, moved: a title that keeps its place in it moves with it, and
  // one that moves in it too would move twice.
  const named = (tree) => [{ ...tree[0], children: [{ ...tree[0].children[0], id: "@id/holder" }] }];
  const inHolder = (after) => converted("auto", { before: named(HELD_BEFORE), after: named(after), node: [0, 0, 0], matched: "first/title" });
  assert.deepEqual(inHolder(held([40, 300, 200, 100], [50, 310, 100, 40])), { animations: [], parts: [], unresolved: [] });
  assert.match(inHolder(HELD_AFTER).unresolved[0].reason, /moves the parent too/);
});
