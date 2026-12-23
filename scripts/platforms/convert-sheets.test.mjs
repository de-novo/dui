// The page below a sheet of iOS against what Flutter's own widgets have on the way:
// scripts/platforms/flutter-host/test/sheets.dart records them.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import { superellipseSegments } from "../../adapters/native-map/rounded-superellipse.mjs";
import { convertMotion } from "./convert-motion.mjs";
import { between, shownAt } from "./play-motion.mjs";

const { sheets } = JSON.parse(readFileSync(new URL("../../fixtures/native-motion/samples.json", import.meta.url), "utf8")).flutter;
const from = { syntax: "call", text: "sample", location: { file: "a", line: 1, column: 1, start: 0, end: 6 } };
const STEP_MS = 25;
/** Flutter solves its curves to a thousandth of the time, which is so much of the way at most
 * where they are steep. */
const WAY = 0.004;
/** An opacity has 256 steps in the model's colors. */
const TONE = 0.1 * WAY + 0.5 / 255;

const sizeOf = ([left, top, right, bottom]) => ({ width: right - left, height: bottom - top });

function convert({ hasParentSheet, topViewPadding, brightness, rest }, given = {}) {
  const type = hasParentSheet ? "CupertinoSheetTransition.secondary" : "CupertinoSheetRoute.delegatedTransition";
  return convertMotion([{ from, platform: "Flutter", motion: "widget", type, arguments: hasParentSheet ? {} : { topViewPadding, brightness }, size: sizeOf(rest), ...given }], { target: "card" });
}

/** The points of an outline: the ends of its segments and places along its curves. */
function pointsOf(segments) {
  let at;
  return segments.filter(({ kind }) => kind !== "close").flatMap(({ kind, x, y, x1, y1, x2, y2 }) => {
    const [start, shares] = [at, kind === "cubic" ? [0.25, 0.5, 0.75, 1] : [1]];
    at = [x, y];
    if (kind !== "cubic") return [at];
    return shares.map((t) => [0, 1].map((axis) => (1 - t) ** 3 * start[axis] + 3 * (1 - t) ** 2 * t * [x1, y1][axis] + 3 * (1 - t) * t ** 2 * [x2, y2][axis] + t ** 3 * at[axis]));
  });
}

/** The points of the cut at a time, where straight lines between its keyframes put them. */
function cutAt(animations, time) {
  const { timing, tracks } = animations.find((one) => one.tracks[0].property === "clipShape");
  const [one, other, share] = between(tracks[0], timing, time);
  const segments = ({ value }) => value.clips[0].shape.path.segments;
  if (other.value.kind === "keyword") return pointsOf(segments(one));
  const [start, end] = [one, other].map(segments);
  return pointsOf(start.map((segment, index) => Object.fromEntries(Object.entries(segment).map(([key, value]) => [key, key === "kind" ? value : value + (end[index][key] - value) * share]))));
}

function outlineOf(corners, { width, height }) {
  const radii = corners.map((radius) => ({ x: Math.max(radius, 0.1), y: Math.max(radius, 0.1) }));
  return pointsOf(superellipseSegments({ left: 0, top: 0, right: width, bottom: height }, radii));
}

function distance([x, y], [[ax, ay], [bx, by]]) {
  const [dx, dy] = [bx - ax, by - ay];
  const share = Math.min(Math.max(((x - ax) * dx + (y - ay) * dy) / (dx * dx + dy * dy || 1), 0), 1);
  return Math.hypot(x - ax - share * dx, y - ay - share * dy);
}

/** How far the points of one outline lie from another one at most. */
const apart = (points, outline) => Math.max(...points.map((point) => Math.min(...outline.map((from, index) => distance(point, [from, outline[(index + 1) % outline.length]])))));
const farthest = (one, other) => Math.max(...one.map((value, index) => Math.abs(value - other[index])));

function same(scene) {
  const { animations, parts = [], unresolved } = convert(scene);
  assert.deepEqual(unresolved, []);
  const ofPhase = animations.filter(({ trigger }) => trigger.phase === scene.phase);
  const [size, name] = [sizeOf(scene.rest), JSON.stringify({ ...scene, samples: undefined })];
  for (const [index, { box, corners, veil, shade }] of scene.samples.entries()) {
    const time = index * STEP_MS;
    const shown = shownAt(ofPhase, time, size);
    const [left, top] = [scene.rest[0] + size.width / 2, scene.rest[1] + size.height / 2];
    const [[x1, y1], , [x2, y2]] = shown.corners;
    assert.ok(farthest([x1 + left, y1 + top, x2 + left, y2 + top], box) < WAY * 80, `${name} at ${time}`);
    if (!corners) continue;
    assert.ok(Math.abs(shown.shade - shade) < TONE, `${name} at ${time}: shade ${shown.shade}, not ${shade}`);
    assert.ok(apart(cutAt(ofPhase, time), outlineOf(corners, size)) < 0.15, `${name} at ${time}: the corners`);
    const { value } = ofPhase.flatMap(({ tracks }) => tracks).find(({ property }) => property === "background").keyframes[0];
    assert.equal(value.value.slice(0, 7), veil, name);
  }
  if (!scene.hasParentSheet) assert.deepEqual(parts.map(({ place }) => place), ["inside"], name);
}

test("a page below a sheet moves, darkens and is cut as in Flutter", () => {
  assert.equal(sheets.length, 7);
  sheets.forEach(same);
});

test("the cut goes away with the sheet", () => {
  const { animations } = convert(sheets[3]);
  const cuts = animations.filter(({ tracks }) => tracks[0].property === "clipShape");
  assert.deepEqual(cuts.map(({ trigger, tracks }) => [trigger.phase, tracks[0].keyframes.at(-1).value.kind]), [["enter", "keyword"], ["exit", "clipShape"]]);
});

test("a page below a sheet without its size, its theme or the room at the top is a gap", () => {
  const { topViewPadding, brightness } = sheets[0];
  const reason = (given) => convert(sheets[0], given).unresolved[0].reason;
  assert.match(reason({ size: undefined }), /size of the element/);
  assert.match(reason({ arguments: { topViewPadding } }), /brightness/);
  assert.match(reason({ arguments: { brightness } }), /topViewPadding/);
});
