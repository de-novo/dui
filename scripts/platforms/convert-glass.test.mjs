// Pieces of glass that come and go in a container of SwiftUI against what the motion hosts saw:
// scripts/platforms/uikit-motion.mjs records fixtures/native-motion/swiftui-glass.json.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import { convertMotion } from "./convert-motion.mjs";
import { between } from "./play-motion.mjs";

const { rows } = JSON.parse(readFileSync(new URL("../../fixtures/native-motion/swiftui-glass.json", import.meta.url), "utf8"));
const from = { syntax: "modifier", text: "sample", location: { file: "a", line: 1, column: 1, start: 0, end: 6 } };
const LENGTH = 1000;

const mix = (one, other, share) => one + (other - one) * share;
/** The host shows a piece that has another box as another view. */
const named = (pieces) => pieces.map((piece) => ({ ...piece, node: JSON.stringify(piece) }));
const isAmong = (pieces, { node }) => pieces.some((other) => other.node === node);

/** What lies on a piece in the host. */
const markOf = ({ x, y }) => ({ x: x + 3, y: y + 2, width: 10, height: 10 });

function converted({ transition, spacing, before, after }, box, more) {
  const fact = { from, platform: "iOS", motion: "transition", transition: `GlassEffectTransition.${transition}`, spec: { type: "linear", arguments: { duration: LENGTH / 1000 } }, cornerRadius: box.cornerRadius, glass: { node: box.node, before, after, spacing, content: [{ node: "label", ...markOf(box) }] }, ...more };
  return convertMotion([fact], { target: "card" });
}

/** The value of a property of `node` at a time, by what `read` finds in a keyframe. */
function valueOf(animations, node, { property, part }, time, read, rest) {
  for (const { timing, tracks } of animations.filter((one) => one.target === node)) {
    const track = tracks.find((one) => one.property === property && one.part === part);
    if (!track) continue;
    const [one, other, share] = between(track, timing, time);
    return mix(read(one.value), read(other.value), share);
  }
  return rest;
}

/** A box of a node on the screen: moved, and scaled around its own middle. */
function drawn(animations, node, box, time) {
  const part = (name, read, rest) => ["x", "y"].map((axis) => valueOf(animations, node, { property: "transform", part: name }, time, ({ operations }) => read(operations[0], axis), rest));
  const [move, scale] = [part("translate", ({ translate }, axis) => translate[axis].value, 0), part("scale", (one, axis) => one.scale[axis], 1)];
  const at = [box.x, box.y].map((value, axis) => value + move[axis] + ([box.width, box.height][axis] * (1 - scale[axis])) / 2);
  return { at, scale };
}

const within = ({ at, scale }, { x, y, width, height }) => [at[0] + x * scale[0], at[1] + y * scale[1], width * scale[0], height * scale[1]];

/** What is seen of a piece at a time: its shape and what lies on it. */
function seen({ animations }, phase, box, time) {
  const own = animations.filter(({ trigger }) => trigger.phase === phase);
  const get = (node, property, read, rest) => valueOf(own, node, { property }, time, read, rest);
  const plain = ({ value }) => value;
  const side = (name) => get("card", "decorationArea", ({ clips }) => clips[0].shape.xywh[name].value, box[name]);
  const surface = { x: 0, y: 0, width: side("width"), height: side("height") };
  const card = drawn(own, "card", box, time);
  const opacity = get("card", "opacity", plain, 1);
  const isHidden = own.some(({ tracks }) => tracks.some(({ property, keyframes }) => property === "visibility" && keyframes[0].value.value === "hidden"));
  const round = get("card", "borderRadius", plain, Math.min(box.cornerRadius, surface.width / 2, surface.height / 2));
  const radius = round * card.scale[0];
  assert.ok(Math.abs(get("card", "borderTopLeftRadiusY", plain, round) * card.scale[1] - radius) < 0.2);
  const mark = markOf(box);
  const inPiece = drawn(own, "label", { ...mark, x: mark.x - box.x, y: mark.y - box.y }, time);
  const [x, y, width, height] = within(inPiece, { x: 0, y: 0, width: mark.width, height: mark.height });
  const shown = opacity * get("label", "opacity", plain, 1);
  const blur = get("label", "filter", ({ operations }) => operations[0].radius.value, 0);
  return { shapes: isHidden ? [] : [[...within(card, surface), radius]], contents: shown > 1e-9 ? [[...within(card, { x, y, width, height }), shown, blur]] : [] };
}

const inOrder = (all) => all.toSorted((one, other) => one[0] - other[0] || one[2] - other[2] || one[1] - other[1]);

function near(found, expected, what) {
  const [one, other] = [found, expected].map(inOrder);
  assert.equal(one.length, other.length, `${what}: ${JSON.stringify(one)}, not ${JSON.stringify(other)}`);
  one.forEach((values, index) => values.forEach((value, at) => assert.ok(Math.abs(value - other[index][at]) < 0.11, `${what}: ${values}, not ${other[index]}`)));
}

test("pieces of glass come and go as SwiftUI shows them", () => {
  for (const { name, at, ...given } of rows) {
    const [before, after] = [given.before, given.after].map(named);
    const row = { ...given, before, after };
    const still = after.filter((piece) => isAmong(before, piece));
    const moving = [["enter", after, before], ["exit", before, after]].flatMap(([phase, pieces, others]) => pieces.filter((piece) => !isAmong(others, piece)).map((piece) => ({ phase, piece, result: converted(row, piece) })));
    for (const { result } of moving) assert.deepEqual(result.unresolved, [], name);
    for (const [share, { shapes, contents }] of at) {
      // Where no piece comes or goes, those after the change are there at once.
      const isStill = !moving.some(({ result }) => result.animations.length);
      const shown = (isStill ? after : still).map((piece) => seen({ animations: [] }, "enter", piece, 0));
      if (!isStill) shown.push(...moving.map(({ phase, piece, result }) => seen(result, phase, piece, share * LENGTH)));
      near(shown.flatMap((piece) => piece.shapes), shapes, `${name}, shapes at ${share}`);
      near(shown.flatMap((piece) => piece.contents), contents, `${name}, contents at ${share}`);
    }
  }
});

test("glass needs the pieces around it and the nodes on it", () => {
  const [{ before, after, ...row }] = rows;
  const [box] = named(after);
  const reason = (glass) => converted({ ...row, before, after }, box, { glass }).unresolved[0].reason;
  assert.match(reason(undefined), /pieces of glass/);
  assert.match(reason({ node: box.node, before }), /pieces of glass/);
  assert.match(reason({ node: "other", before, after: [box] }), /box of a piece/);
  assert.match(reason({ node: box.node, before, after: [box] }), /nodes on the glass/);
});

test("only glass that comes out of a neighbour needs the spacing of the container", () => {
  const row = rows.find(({ transition, before }) => transition === "materialize" && !before.length);
  const [box] = named(row.after);
  assert.deepEqual(converted({ ...row, after: [box], spacing: undefined }, box).unresolved, []);
});
