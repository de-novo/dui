// What UIKit shows on an iOS simulator and not under Mac Catalyst: scripts/platforms/uikit-simulator.mjs
// records it in fixtures/native-motion/uikit-simulator.json.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import { bodyPlaces } from "../../adapters/native-map/motion-bodies.mjs";
import { convertMotion } from "./convert-motion.mjs";
import { progressAt, shownAt } from "./play-motion.mjs";

const read = (name) => JSON.parse(readFileSync(new URL(`../../fixtures/native-motion/${name}.json`, import.meta.url), "utf8"));
const { snaps, pages, flash, zooms, keyboard, tilts } = read("uikit-simulator");
const { rows: bars } = read("uikit-status-bar");
const from = { syntax: "call", text: "sample", location: { file: "a", line: 1, column: 1, start: 0, end: 6 } };

function animationsOf(fact, options) {
  const { animations, unresolved } = convertMotion([{ from, platform: "iOS", ...fact }], { target: "card", ...options });
  assert.deepEqual(unresolved, []);
  return animations;
}

/** How far a movement is from what was seen, when it begins up to `most` milliseconds late. */
function nearest(most, off) {
  return Math.min(...Array.from({ length: most * 4 + 1 }, (_, step) => off(step / 4)));
}

const SHAPES = [{}, { shape: "ellipse" }];

test("an item snaps to its point by four springs", () => {
  for (const { size: [width, height], move: [x, y], damping, turns, density, kind, places } of snaps) {
    const snap = { snapPoint: { x, y }, ...(damping === null ? {} : { damping }) };
    const behaviors = [{ type: "UISnapBehavior", arguments: snap }, { type: "UIDynamicItemBehavior", arguments: { allowsRotation: turns, density } }];
    const found = bodyPlaces({ platform: "iOS", items: [{ center: { x: 0, y: 0 }, size: { width, height }, ...SHAPES[kind] }], behaviors }, places.at(-1)[0]);
    for (const [step, ...expected] of places) {
      const [[across, down, angle]] = found[step - 1];
      [across, down, (angle * 180) / Math.PI].forEach((value, axis) => assert.ok(Math.abs(value - expected[axis]) < 0.03, `${JSON.stringify(snap)}, step ${step}: ${value}, not ${expected[axis]}`));
    }
  }
});

test("a page scrolls away for the next one, also in right-to-left text", () => {
  const size = { width: 300, height: 400 };
  for (const { way, rightToLeft, steps } of pages) {
    const [axis, direction] = way.split(" ");
    const space = way === "vertical reverse" ? 0 : 20;
    const transition = { type: "UIPageViewController.TransitionStyle.scroll", arguments: { navigationOrientation: axis, direction, interPageSpacing: space } };
    const animations = animationsOf({ motion: "transition", transition, size }, { direction: rightToLeft ? "rtl" : "ltr" });
    const off = (late) =>
      Math.max(...steps.flatMap(([time, ...both]) =>
        ["exit", "enter"].flatMap((phase, index) => {
          const { corners: [[x, y]] } = shownAt(animations.filter(({ trigger }) => trigger.phase === phase), Math.max(time * 1000 - late, 0), size);
          return [Math.abs(x + size.width / 2 - both[index][0]), Math.abs(y + size.height / 2 - both[index][1])];
        }),
      ));
    // A busy Mac draws a frame later than its time.
    assert.ok(nearest(34, off) < (rightToLeft ? 20 : 1), `${way}: ${nearest(34, off)}`);
  }
});

test("the bars of a scroll view flash", () => {
  const [{ timing, tracks: [{ keyframes }] }] = animationsOf({ motion: "widget", type: "scrollIndicatorsFlash", arguments: { thumbColor: "#000000" } });
  assert.equal(timing.durationMs, 1500);
  assert.deepEqual(keyframes.map(({ offset }) => offset), [0, 0.333333, 0.666667, 1]);
  const ramp = { easing: { kind: "cubicBezier", points: [0.42, 0, 0.58, 1] }, durationMs: 500 };
  const opacity = (time) => (time < 1000 ? progressAt({ timing: ramp }, time) : 1 - progressAt({ timing: ramp }, time - 1000));
  const off = (late) => Math.max(...flash.map(([time, seen]) => Math.abs(opacity(Math.max(time * 1000 - late, 0)) - seen)));
  assert.ok(nearest(17, off) < 0.05, `${nearest(17, off)}`);
});

test("a zoom takes longer the more it changes", () => {
  for (const { from: zoomScale, to, animations } of zooms) {
    const [{ timing }] = animationsOf({ motion: "change", box: "both", spec: { type: "UIScrollView.setZoomScale", arguments: { zoomScale, to } } });
    for (const { duration, bezier } of animations) {
      assert.ok(Math.abs(timing.durationMs - duration * 1000) < 0.01, `${zoomScale} to ${to}: ${timing.durationMs}`);
      assert.deepEqual(timing.easing.points, bezier);
    }
  }
});

test("a view moves with the keyboard on its spring", () => {
  for (const { name, duration, animations: [{ duration: length, spring: { mass, stiffness, damping } }] } of keyboard) {
    const message = `UIResponder.Keyboard${name[0].toUpperCase()}${name.slice(1)}Message`;
    const spec = { type: "UIView.animate", arguments: { withDuration: `${message}.animationDuration`, options: [`${message}.animationCurve`] } };
    const [{ timing }] = animationsOf({ motion: "change", box: "position", spec });
    // Core Animation damps no more than to the critical amount.
    assert.deepEqual(timing.easing, { kind: "spring", mass, stiffness, damping: Math.min(damping, 2 * Math.sqrt(mass * stiffness)) });
    assert.ok(Math.abs(timing.durationMs - length * 1000) < 0.01);
    const [plain] = animationsOf({ motion: "change", box: "position", spec: { type: "UIView.animate", arguments: { withDuration: `${message}.animationDuration` } } });
    assert.ok(Math.abs(plain.timing.durationMs - duration * 1000) < 0.01);
  }
});

test("a view with a motion effect is where the tilt of the device puts it", () => {
  for (const { horizontal, vertical, across, down } of tilts) {
    for (const [type, input, values, expected] of [["Horizontal", "center.x", { from: -10, to: 30 }, across], ["Vertical", "center.y", { from: 4, to: 8 }, down]]) {
      const spec = { type: "UIInterpolatingMotionEffect", arguments: { type: `.tiltAlong${type}Axis`, viewerOffset: { horizontal, vertical } } };
      const animations = animationsOf({ motion: "animate", input, values, spec });
      assert.equal(animations[0].timing.paused, true);
      const share = progressAt(animations[0], 0);
      assert.ok(Math.abs(values.from + (values.to - values.from) * share - Number(expected[input])) < 0.001);
    }
  }
});

test("the status bar fades as long as the animation around the change", () => {
  for (const { animation, duration, hides, steps } of bars) {
    const values = { preferredStatusBarUpdateAnimation: `UIStatusBarAnimation.${animation}`, duration };
    const all = animationsOf({ motion: "transition", transition: { type: "UIViewController.setNeedsStatusBarAppearanceUpdate", arguments: values } });
    const animations = all.filter(({ trigger }) => trigger.phase === (hides ? "exit" : "enter"));
    const opacity = (time) => (animations.length && duration ? shownAt(animations, time, { width: 1, height: 1 }).opacity : hides ? 0 : 1);
    const off = (late) => Math.max(...steps.map(([time, seen]) => Math.abs(opacity(Math.max(time * 1000 - late, 0)) - seen)));
    assert.ok(nearest(125, off) < 0.03, `${animation}, ${duration}: ${nearest(125, off)}`);
  }
});
