import assert from "node:assert/strict";
import { test } from "node:test";

import { isAnotherText, lostTexts, movedTexts, reportMoved, shiftOf } from "./picture-shifts.mjs";

const [WHITE, BLACK, GREY, BLUE] = [[255, 255, 255], [0, 0, 0], [90, 90, 90], [0, 0, 255]];
/// The stems of a word: their places and heights differ, so that it fits only itself.
const STEMS = [[0, 9], [3, 6], [4, 6], [8, 9], [13, 5], [15, 9]];

/** A picture of a word whose first stem starts at a place. */
function picture(x, y, { ink = BLACK, ground = WHITE, stems = STEMS } = {}) {
  const [width, height, channels] = [60, 40, 3];
  const pixels = Buffer.alloc(width * height * channels);
  for (let at = 0; at < width * height; at += 1) pixels.set(ground, at * channels);
  for (const [left, high] of stems)
    for (let row = 0; row < high; row += 1) pixels.set(ink, ((y + 9 - high + row) * width + x + left) * channels);
  return { width, height, channels, pixels };
}

const frame = { x: 18, y: 10, width: 24, height: 16 };
const host = picture(20, 14);

test("a text on its place has not moved, in whatever color", () => {
  assert.equal(shiftOf(host, host, frame), undefined);
  assert.equal(shiftOf(picture(20, 14, { ink: GREY, ground: BLUE }), host, frame), undefined);
});

test("the shift is how far ours stands to the right of the host's and below it", () => {
  assert.deepEqual(shiftOf(picture(23, 12), host, frame), { dx: 3, dy: -2 });
  assert.deepEqual(shiftOf(picture(21, 14, { ink: GREY }), host, frame), { dx: 1, dy: 0 });
});

test("a text is looked for twice as far where a point has two pixels", () => {
  assert.deepEqual(shiftOf(picture(20, 25), host, { ...frame, height: 24 }, 2), { dx: 0, dy: 11 });
});

test("another text, or none, has no shift", () => {
  assert.equal(shiftOf(picture(20, 14, { stems: [[1, 2], [2, 2], [5, 2], [6, 2], [7, 2], [10, 2], [11, 2]] }), host, frame), undefined);
  assert.equal(shiftOf(picture(20, 14, { ink: WHITE }), host, frame), undefined);
  assert.equal(shiftOf(host, host, { x: 100, y: 100, width: 5, height: 5 }), undefined);
});

test("another word in the place of a text is told by its glyphs", () => {
  const other = picture(20, 14, { stems: [[1, 9], [5, 5], [6, 9], [10, 6], [11, 9], [14, 4]] });
  assert.equal(isAnotherText(other, host, frame), true);
  for (const same of [host, picture(20, 14, { ink: GREY, ground: BLUE }), picture(21, 15)]) assert.equal(isAnotherText(same, host, frame), false);
});

test("shapes that are a little unlike do not speak against the text that the app gave", () => {
  // The same word in a small size: three stems have another height, and one stands a pixel off.
  const small = picture(20, 14, { stems: [[0, 6], [3, 9], [4, 6], [9, 9], [13, 9], [15, 9]] });
  assert.deepEqual([false, true].map((isGiven) => isAnotherText(small, host, frame, 1, isGiven)), [true, false]);
  const other = picture(20, 14, { stems: [[1, 9], [5, 5], [6, 9], [10, 6], [11, 9], [14, 4]] });
  assert.equal(isAnotherText(other, host, frame, 1, true), true);
});

test("a mark that fills about half of its frame is itself on whichever side its color counts as ground", () => {
  const block = (columns) => picture(20, 14, { stems: Array.from({ length: columns }, (_, at) => [at, 9]) });
  const half = { x: 20, y: 5, width: 8, height: 9 + 9 };
  assert.equal(isAnotherText(block(8), block(8), half), false);
  assert.equal(isAnotherText(block(8), block(8), { ...half, y: 6 }), false);
  const [own, theirs] = [block(8), block(8)];
  own.pixels.set(BLACK, (13 * own.width + 20) * 3);
  assert.equal(isAnotherText(own, theirs, half), false);
});

test("a text that only one side draws is no other word", () => {
  assert.equal(isAnotherText(picture(20, 14, { ink: WHITE }), host, frame), false);
});

test("a frame that holds little but ink is read with the ground around it", () => {
  const letter = { stems: [[0, 9], [1, 9], [2, 9], [3, 9]] };
  const tight = { x: 20, y: 14, width: 4, height: 9, tight: true };
  assert.equal(shiftOf(picture(20, 14, letter), picture(20, 14, letter), tight), undefined);
  assert.deepEqual(shiftOf(picture(22, 14, letter), picture(20, 14, letter), tight), { dx: 2, dy: 0 });
});

test("a moved text is named, and a shift by one pixel is counted apart", () => {
  const places = [{ text: "Save", frame }];
  const moved = movedTexts(places, [picture(23, 12), host]);
  assert.deepEqual(moved, [{ text: "Save", dx: 3, dy: -2 }]);
  const rows = [
    { id: "button", scene: "light", moved },
    { id: "button", scene: "dark", moved },
    { id: "chip", scene: "light", moved: [{ text: "Tag", dx: 0, dy: 1 }] },
    { id: "error", scene: "light" },
  ];
  assert.deepEqual(reportMoved(rows, "gtk"), ['gtk button "Save": +3,-2 px (light, dark)', "2 texts moved, 1 more by one pixel"]);
});

test("a text that stands further off than it is looked for is not found near its place", () => {
  // The title of a bar that stands eight pixels off the middle.
  const place = [{ text: "Title", frame }];
  assert.equal(shiftOf(picture(28, 14), host, frame), undefined);
  assert.deepEqual(lostTexts(place, [picture(28, 14), host]), place);
  for (const near of [host, picture(23, 12), picture(21, 14, { ink: GREY })]) assert.deepEqual(lostTexts(place, [near, host]), []);
});

test("nothing is told of a text beside which something stronger stands in one picture", () => {
  const badge = picture(28, 14, { ink: WHITE, ground: [255, 59, 48] });
  assert.deepEqual(lostTexts([{ text: "3", frame }], [badge, picture(20, 14, { ink: BLACK, ground: [255, 59, 48] })]), []);
});
