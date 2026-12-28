// The views of an Android window while a side of a navigation runs its content transition, against
// what the framework did on the Android host (`content-*` in fixtures/native-motion/android.json):
// the views that move, the transition of the theme or the resource, the waits that its propagation
// gives each view, and the order of a set.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import { transitionLength } from "../../adapters/native-map/motion-assembly.mts";
import { convertMotion } from "./convert-motion.mjs";
import { windowAt } from "./window-values.mts";

const { takes } = JSON.parse(readFileSync(new URL("../../fixtures/native-motion/android.json", import.meta.url), "utf8"));
const from = { syntax: "attribute", text: "sample", location: { file: "a", line: 1, column: 1, start: 0, end: 6 } };
/** The host writes its values to three places. */
const NEAR = 0.001;
/** A transition starts on the frame after the one that lays out the change, and its animators one
 * later; the host draws a frame every 20 ms, so its refresh rate is 50 a second. */
const LATE = 40;
/** The views of ContentTransitionTakes: three views, then a group with a background and two views. */
const VIEWS = [{ box: [20, 40, 100, 40] }, { box: [200, 300, 80, 80], id: "@id/second" }, { box: [40, 560, 280, 60] }, { box: [0, 400, 360, 100], background: true, children: [{ box: [10, 410, 100, 40] }, { box: [200, 450, 100, 40] }] }];
const targets = (kind) => [{ type: "targets", children: [{ type: "target", arguments: { [kind]: "@id/second" } }] }];
const SET = { type: "transitionSet", arguments: { transitionOrdering: "sequential", duration: 200 }, children: [{ type: "fade", arguments: {}, children: targets("targetId") }, { type: "slide", arguments: { slideEdge: "left", startDelay: 50 }, children: targets("excludeId") }] };
const TRANSITIONS = { "@transition/start": { type: "slide", arguments: { slideEdge: "start" } }, "@transition/set": SET };
const RESOURCES = { theme: undefined, slide: "@android:transition/slide_bottom", "slide-start": "@transition/start", explode: "@android:transition/explode", "explode-epicenter": "@android:transition/explode", set: "@transition/set" };

/** The animations of one view for a take: the side that comes in, or the one that goes back. */
function converted(name, node) {
  const [, kind, side] = name.match(/^content-(.+)-(enter|exit)$/);
  const resource = RESOURCES[kind];
  const fact = { from, platform: "Android", motion: "windowTransition", theme: "Theme.DeviceDefault.Light", items: resource ? { windowEnterTransition: resource } : {}, transitions: TRANSITIONS, window: [360, 640], density: 2, refreshRate: 50, views: VIEWS, node: [node] };
  if (kind === "explode-epicenter") fact.epicenter = [200, 300, 80, 80];
  return convertMotion([{ ...fact, attribute: side === "enter" ? "windowEnterTransition" : "windowReturnTransition" }], { target: "view" });
}

test("each view of a window moves as the framework moves it for the transition of a side", () => {
  const names = Object.keys(takes).filter((name) => name.startsWith("content-"));
  assert.equal(names.length, 12);
  for (const name of names) {
    const { frames } = takes[name];
    VIEWS.forEach((view, node) => {
      const { animations, unresolved } = converted(name, node);
      // The second view is the epicenter: Explode sends it in a random direction, which is said.
      if (name.startsWith("content-explode-epicenter") && node === 1) return assert.match(unresolved[0].reason, /random direction/);
      assert.deepEqual(unresolved, [], name);
      const box = { width: view.box[2], height: view.box[3] };
      // The first frame is read before the change; a view that has gone is drawn no more, and the
      // framework puts its values back then.
      const gone = Math.max(...animations.map(({ timing }) => (timing.delayMs ?? 0) + timing.durationMs));
      for (const row of frames.slice(1).filter(([time]) => !name.endsWith("-exit") || time - LATE < gone)) {
        const [x, y, alpha] = row.slice(1 + node * 3, 4 + node * 3);
        const shown = windowAt(animations, row[0] - LATE, box);
        for (const [actual, expected] of [[shown.x, x], [shown.y, y], [shown.alpha, alpha]]) assert.ok(Math.abs(actual - expected) <= NEAR, `${name} view ${node} at ${row[0]} ms: ${actual}, not ${expected}`);
      }
    });
  }
});

/** The animations of the first view for a side with `more` facts. */
const side = (attribute, more = {}) => convertMotion([{ from, platform: "Android", motion: "windowTransition", theme: "Theme.Material", window: [360, 640], density: 2, views: VIEWS, node: [0], attribute, ...more }], { target: "view" });
const reasons = ({ unresolved }) => unresolved.map(({ reason }) => reason);

test("a side without its own transition takes that of the other way, and @null or a window without activity transitions has none", () => {
  const values = ({ animations }) => animations.map(({ trigger, tracks }) => [trigger.phase, tracks[0].property, ...tracks[0].keyframes.map(({ value }) => value.value)]);
  // The theme's fade comes in, and the return side, which has none of its own, fades the same way out.
  assert.deepEqual([values(side("windowEnterTransition")), values(side("windowReturnTransition"))], [[["enter", "opacity", 0, 1]], [["exit", "opacity", 1, 0]]]);
  // The Material theme names no exit transition, so neither the exit nor the reenter side moves.
  assert.deepEqual([side("windowExitTransition"), side("windowReenterTransition")].map(({ animations }) => animations), [[], []]);
  assert.deepEqual(side("windowEnterTransition", { items: { windowEnterTransition: "@null" } }).animations, []);
  assert.deepEqual(side("windowEnterTransition", { theme: "Theme" }).animations, []);
  assert.deepEqual(side("windowEnterTransition", { items: { windowActivityTransitions: false } }).animations, []);
  assert.equal(side("windowReenterTransition", { items: { windowExitTransition: "@android:transition/slide_left" } }).animations.length, 1);
});

test("a side that may not overlap waits for the other window, whose transition gives the wait", () => {
  const items = { windowAllowEnterTransitionOverlap: false };
  assert.match(reasons(side("windowEnterTransition", { items }))[0], /other window/);
  const exiting = { platform: "Android", theme: "Theme.Material", items: { windowExitTransition: "@android:transition/slide_left" }, window: [360, 640], density: 2, views: VIEWS, attribute: "windowExitTransition" };
  const waitsMs = transitionLength(exiting);
  // The longest wait that the slide's propagation gives one of the views, and the slide itself.
  const ends = VIEWS.flatMap((view, node) => convertMotion([{ from, ...exiting, motion: "windowTransition", node: [node] }], { target: "view" }).animations.map(({ timing }) => (timing.delayMs ?? 0) + timing.durationMs));
  assert.equal(waitsMs, Math.max(...ends));
  assert.equal(side("windowEnterTransition", { items, waitsMs }).animations[0].timing.delayMs, waitsMs);
  // The flag of the returning window is the one of returns; the side that goes never waits.
  assert.equal(side("windowReenterTransition", { items: { windowExitTransition: "@android:transition/fade", windowAllowReturnTransitionOverlap: false }, waitsMs: 120 }).animations[0].timing.delayMs, 120);
  assert.equal(side("windowExitTransition", { items: { windowExitTransition: "@android:transition/fade", ...items } }).animations[0].timing.delayMs, undefined);
});

test("the window background fades in while the window comes the first time", () => {
  const [background] = side("windowEnterTransition", { part: "background", items: { windowTransitionBackgroundFadeDuration: 500 } }).animations;
  assert.deepEqual([background.timing.durationMs, background.tracks[0].property, background.timing.fill], [500, "opacity", "both"]);
  assert.equal(side("windowEnterTransition", { part: "background" }).animations[0].timing.durationMs, 300);
  assert.deepEqual([side("windowExitTransition", { part: "background" }), side("windowReenterTransition", { part: "background" })].map(({ animations }) => animations), [[], []]);
  assert.match(reasons(side("windowReturnTransition", { part: "background" }))[0], /translucent/);
});

test("the views that move are the visible ones and the groups that move as one, as the transition takes them", () => {
  const fade = (children, views = VIEWS, node = [0], more = {}) => side("windowEnterTransition", { items: { windowEnterTransition: "@t" }, transitions: { "@t": { type: "fade", arguments: {}, children } }, views, node, ...more }).animations.length;
  // A view in a group with a background moves with the group and has no animation of its own.
  assert.deepEqual([fade([], VIEWS, [3]), fade([], VIEWS, [3, 0])], [1, 0]);
  const plain = [{ box: [0, 0, 360, 100], children: [{ box: [0, 0, 100, 40] }] }];
  assert.deepEqual([fade([], plain, [0]), fade([], plain, [0, 0])], [0, 1]);
  assert.equal(fade([], [{ box: [0, 0, 360, 100], transitionGroup: true, children: [{ box: [0, 0, 100, 40] }] }], [0]), 1);
  assert.equal(fade([], [{ box: [0, 0, 360, 100], transitionName: "hero", children: [] }], [0]), 1);
  // Views that are not visible, off the window, or shared do not move.
  assert.deepEqual([{ visible: false }, { box: [400, 0, 10, 10] }, { shared: true }].map((own) => fade([], [{ box: [0, 0, 10, 10], ...own }])), [0, 0, 0]);
  const by = (kind, value, view) => fade([{ type: "targets", children: [{ type: "target", arguments: { [kind]: value } }] }], [{ box: [0, 0, 10, 10], ...view }]);
  assert.deepEqual([by("targetId", "@+id/a", { id: "@id/a" }), by("targetId", "@id/a", { id: "@id/b" }), by("excludeId", "@id/a", { id: "@id/a" })], [1, 0, 0]);
  assert.deepEqual([by("targetName", "hero", { transitionName: "hero" }), by("excludeName", "hero", { transitionName: "hero" })], [1, 0]);
  assert.deepEqual([by("targetClass", "android.widget.TextView", { classes: ["android.widget.TextView", "android.view.View"] }), by("excludeClass", "android.view.View", { classes: ["android.widget.Button", "android.view.View"] })], [1, 0]);
  assert.match(side("windowEnterTransition", { items: { windowEnterTransition: "@t" }, transitions: { "@t": { type: "fade", arguments: {}, children: [{ type: "targets", children: [{ type: "target", arguments: { targetClass: "android.widget.TextView" } }] }] } } }).unresolved[0].reason, /classes/);
});

test("a visibility mode, a transition of its own class and one that moves what stays", () => {
  const run = (resource) => side("windowEnterTransition", { items: { windowEnterTransition: "@t" }, transitions: { "@t": resource } });
  assert.deepEqual([run({ type: "slide", arguments: { transitionVisibilityMode: "mode_out" } }), run({ type: "fade", arguments: { fadingMode: "fade_out" } })].map(({ animations }) => animations.length), [0, 0]);
  assert.deepEqual(run({ type: "changeBounds", arguments: {} }).animations, []);
  assert.match(reasons(run({ type: "transition", class: "com.example.Reveal", arguments: {} }))[0], /own class.*: com.example.Reveal/);
  // AutoTransition fades in after the rest, which has nothing to do, so at once.
  const [auto] = run({ type: "autoTransition", arguments: {} }).animations;
  assert.deepEqual([auto.tracks[0].property, auto.timing.delayMs], ["opacity", undefined]);
  // A fragment's transition runs in its container.
  assert.match(reasons(side("fragmentEnterTransition", { items: { fragmentEnterTransition: "@android:transition/fade" } }))[0], /container/);
  assert.equal(side("fragmentReturnTransition", { items: { fragmentEnterTransition: "@android:transition/fade" }, root: [0, 0, 360, 640] }).animations[0].trigger.phase, "exit");
});

/** The animations of a shared element for a side with `more` facts. */
const hero = (attribute, more = {}) => convertMotion([{ from, platform: "Android", motion: "windowTransition", theme: "Theme.Material", attribute, matched: "other/hero", view: { transitionName: "hero" }, ...more }], { target: "hero" });
const moving = ({ animations }) => animations.find(({ geometry }) => geometry);

test("a shared element moves from the box of the other screen's by the ChangeBounds of its side", () => {
  const enter = hero("windowSharedElementEnterTransition");
  // The theme's move is the ChangeBounds that the host measured (changeBounds-*): 300 ms, eased both ways, content laid out once.
  const bounds = convertMotion([{ from, platform: "Android", motion: "widget", type: "changeBounds", arguments: {} }], { target: "box" }).animations[0];
  assert.deepEqual([moving(enter).timing.durationMs, moving(enter).timing.easing], [bounds.timing.durationMs, bounds.timing.easing]);
  assert.deepEqual(moving(enter).geometry, { changes: "both", keepsPlace: true, keepsContent: true, matched: "other/hero" });
  // In the window's overlay it is painted above the rest, unless the theme says otherwise; a fragment's moves in its place.
  assert.ok(enter.animations.some(({ tracks }) => tracks?.[0].property === "topLayer"));
  assert.equal(hero("windowSharedElementEnterTransition", { items: { windowSharedElementsUseOverlay: false } }).animations.length, 1);
  assert.equal(hero("fragmentSharedElementReturnTransition", { items: { fragmentSharedElementEnterTransition: "@android:transition/move" } }).animations.length, 1);
  // The return side takes the enter one; the sides that hand the element over keep its box.
  assert.deepEqual(moving(hero("windowSharedElementReturnTransition")).geometry, moving(enter).geometry);
  assert.deepEqual([hero("windowSharedElementExitTransition"), hero("windowSharedElementReenterTransition"), hero("windowSharedElementEnterTransition", { items: { windowActivityTransitions: false } })].map(({ animations }) => animations), [[], [], []]);
});

test("a shared element's own transition, its targets and what else differs between the screens", () => {
  const own = (resource, more = {}) => hero("windowSharedElementEnterTransition", { items: { windowSharedElementEnterTransition: "@t" }, transitions: { "@t": resource }, ...more });
  const set = { type: "transitionSet", arguments: { duration: 450, interpolator: "linear", startDelay: 30 }, children: [{ type: "changeBounds", arguments: {} }, { type: "changeImageTransform", arguments: {} }] };
  assert.deepEqual(["durationMs", "delayMs"].map((name) => moving(own(set)).timing[name]), [450, 30]);
  assert.equal(moving(own(set)).timing.easing, undefined);
  assert.match(own(set, { differs: ["imageMatrix"] }).unresolved[0].reason, /changeImageTransform: imageMatrix/);
  const excluding = { type: "changeBounds", arguments: {}, children: [{ type: "targets", children: [{ type: "target", arguments: { excludeName: "hero" } }] }] };
  assert.deepEqual(own(excluding).animations, []);
  assert.match(own({ type: "changeBounds", arguments: {}, children: [{ type: "arcMotion", arguments: {} }] }).unresolved[0].reason, /path motion/);
  assert.match(hero("windowSharedElementEnterTransition", { matched: undefined }).unresolved[0].reason, /transition name/);
});

test("a child's effect starts after its wait, and a random order or an unknown place is said", () => {
  const FADE = { type: "alpha", arguments: { fromAlpha: 0, toAlpha: 1, duration: 300 } };
  const effect = (more) => convertMotion([{ from, platform: "Android", motion: "effect", ...FADE, ...more }], { target: "child" });
  const { animations } = effect({ layoutAnimation: { type: "layoutAnimation", arguments: { delay: "50%" } }, place: { index: 2, count: 4 } });
  assert.equal(animations[0].timing.delayMs, 300);
  const reasons = (more) => effect(more).unresolved.map(({ reason }) => reason);
  assert.match(reasons({ layoutAnimation: { type: "layoutAnimation", arguments: { delay: 0.5, animationOrder: "random" } }, place: { index: 2, count: 4 } })[0], /Random/);
  assert.match(reasons({ layoutAnimation: { type: "layoutAnimation", arguments: { delay: 0.5 } } })[0], /place of the child/);
  // Without a delay every child starts at once.
  assert.equal(effect({ layoutAnimation: { type: "layoutAnimation", arguments: {} }, place: { index: 3, count: 4 } }).animations[0].timing.delayMs ?? 0, 0);
});
