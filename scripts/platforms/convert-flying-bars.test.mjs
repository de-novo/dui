// The navigation bars of two iOS screens against the parts that Flutter's own flight draws:
// scripts/platforms/flutter-host/test/bars.dart records them, from the lowest to the highest one.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import { convertMotion } from "./convert-motion.mjs";
import { between } from "./play-motion.mjs";

const { bars: scenes } = JSON.parse(readFileSync(new URL("../../fixtures/native-motion/samples.json", import.meta.url), "utf8")).flutter;
const from = { syntax: "call", text: "sample", location: { file: "a", line: 1, column: 1, start: 0, end: 6 } };
const WIDTH = 390;
const ROLES = ["background", "leading", "backChevron", "backLabel", "middle", "largeTitle", "trailing", "bottom"];
const STEP_MS = 50;
/** Flutter solves its curves to a thousandth of the time. The steepest parts here, a fade in a
 * fifth of the flight and a way of 390 pixels, move by so much in it. */
const [TONE, NEAR] = [0.015, 1.6];
/** The host sets text on whole pixels. */
const PIXEL = 1;

function barsOf({ below, above, belowLarge, aboveLarge }) {
  const looks = { title: below.middle.style, back: above.backLabel?.style };
  const bar = (parts, large) => ({ width: WIDTH, large, parts, styles: { ...looks, largeTitle: parts.largeTitle?.style } });
  return { below: bar(below, belowLarge), above: bar(above, aboveLarge) };
}

const convert = (scene, side, role, given = {}) =>
  convertMotion([{ from, platform: "Flutter", motion: "widget", type: "CupertinoNavigationBar.transitionBetweenRoutes", side, role, bars: barsOf(scene), ...given }], { target: role, direction: scene.direction });

const channels = (color) => [1, 3, 5].map((at) => Number.parseInt(color.slice(at, at + 2), 16));
const mix = (one, other, share) => one + (other - one) * share;

/** What the tracks of a part make of it at a time. */
function shownAt({ timing, tracks }, time) {
  const shown = { x: 0, y: 0, scale: 1 };
  for (const track of tracks) {
    const [one, other, share] = between(track, timing, time);
    const read = (get) => mix(get(one.value), get(other.value), share);
    if (track.part === "translate") for (const axis of ["x", "y"]) shown[axis] = read(({ operations: [{ translate }] }) => translate[axis].value);
    else if (track.part === "scale") shown.scale = read(({ operations: [{ scale }] }) => scale.x);
    else if (one.value.kind === "color") shown[track.property] = [0, 1, 2].map((index) => read(({ value }) => channels(value)[index]));
    else if (one.value.kind === "keyword") shown[track.property] = (share < 0.5 ? one : other).value.value;
    else shown[track.property] = read(({ value }) => value);
  }
  return shown;
}

const near = (one, other, most, name) => assert.ok(Math.abs(one - other) <= most, `${name}: ${one}, not ${other}`);

function sameText(part, seen, shown, name) {
  const look = { ...part.style, ...shown };
  near(look.fontSize, seen.style.fontSize, 0.1, `${name} size`);
  near(look.fontWeight, seen.style.fontWeight, 1.5, `${name} weight`);
  near(look.letterSpacing, seen.style.letterSpacing, 0.01, `${name} spacing`);
  assert.equal(look.fontFamily, seen.style.fontFamily, name);
  const color = Array.isArray(look.color) ? look.color : channels(look.color);
  channels(seen.style.color).forEach((value, index) => near(color[index], value, 2.5, `${name} color`));
}

function same({ part, animation, name }, seen, time, rtl) {
  const shown = shownAt(animation, time);
  near(shown.opacity ?? 1, seen.opacity, TONE, `${name} opacity`);
  const [box, there] = [part.textBox ?? part.box, seen.textBox ?? seen.box];
  if (seen.style) sameText(part, seen, shown, name);
  if (shown.scale < 0.999) return;
  // A text that changes its size keeps the edge at which it starts.
  const edge = ([x, , width]) => (rtl ? x + width : x);
  near(edge(box) + shown.x, edge(there), NEAR, `${name} x`);
  near(box[1] + shown.y, there[1], PIXEL + 0.2, `${name} y`);
}

test("the parts of two navigation bars fly as in Flutter", () => {
  assert.equal(scenes.length, 6);
  for (const [index, scene] of scenes.entries())
    for (const phase of ["comes", "goes"]) {
      const parts = ["below", "above"].flatMap((side) =>
        ROLES.filter((role) => scene[side][role]).map((role) => {
          const { animations, unresolved } = convert(scene, side, role);
          assert.deepEqual(unresolved, []);
          const animation = animations.find(({ trigger }) => trigger.phase === ((phase === "comes") === (side === "above") ? "enter" : "exit"));
          const order = animation.tracks.find(({ property }) => property === "zIndex").keyframes[0].value.value;
          return { part: scene[side][role], animation, order, name: `${index} ${phase} ${side} ${role}` };
        }),
      );
      const isHidden = ({ animation }) => animation.tracks[0].property === "opacity" && animation.tracks[0].keyframes.every(({ value }) => value.value === 0);
      const shown = parts.filter((part) => !isHidden(part)).sort((one, other) => one.order - other.order);
      for (const [step, seen] of scene[phase].entries()) {
        assert.equal(shown.length, seen.length, `${index} ${phase}`);
        const time = step === 10 ? 499 : step * STEP_MS;
        shown.forEach((part, at) => same({ ...part, name: `${part.name} at ${time}` }, seen[at], time, scene.direction === "rtl"));
      }
    }
});

test("a bar that stays with its screen, one without a background and one without the other bar", () => {
  const [scene] = scenes;
  assert.deepEqual(convert(scene, "below", "middle", { arguments: { transitionBetweenRoutes: false } }).animations, []);
  const bars = barsOf(scene);
  assert.deepEqual(convert(scene, "below", "background", { bars: { ...bars, below: { ...bars.below, background: false } } }).animations, []);
  assert.match(convert(scene, "below", "middle", { bars: undefined }).unresolved[0].reason, /two navigation bars/);
});

test("the bar below takes the border of the bar above while they fly", () => {
  const bars = barsOf(scenes[0]);
  const { animations } = convert(scenes[0], "below", "background", { bars: { ...bars, above: { ...bars.above, border: "#0000004d" } } });
  const border = animations[0].tracks.find(({ property }) => property === "borderBottomColor");
  assert.deepEqual(border.keyframes.map(({ value }) => value.value), ["#0000004d", "#0000004d"]);
});
