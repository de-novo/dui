import assert from "node:assert/strict";
import { test } from "node:test";

import { extentsIn, reportWider } from "./picture-extents.mjs";

const [WHITE, BLACK, BLUE, GREY] = [[255, 255, 255], [0, 0, 0], [0, 0, 255], [238, 238, 239]];
const frame = { x: 2, y: 2, width: 36, height: 16 };

/** A white window with blocks on it, the later ones over the earlier. */
function picture(...blocks) {
  const [width, height, channels] = [40, 20, 3];
  const pixels = Buffer.alloc(width * height * channels, 255);
  for (const { x, y, wide, high, color } of blocks) for (let row = y; row < y + high; row += 1) for (let column = x; column < x + wide; column += 1) pixels.set(color, (row * width + column) * channels);
  return { width, height, channels, pixels };
}
const box = (color, x, wide) => ({ x, y: 4, wide, high: 12, color });
const word = (color, x, wide) => ({ x, y: 8, wide, high: 4, color });

test("the same box and word differ in nothing, also when the word stands a few pixels off", () => {
  const host = picture(box(GREY, 4, 32), word(BLACK, 12, 14));
  assert.deepEqual(extentsIn([host, host], frame), { box: [], wider: 0 });
  assert.deepEqual(extentsIn([picture(box(GREY, 4, 32), word(BLACK, 16, 14)), host], frame), { box: [], wider: 0 });
});

test("a faint box that ends elsewhere is seen, but not by the pixel next to its edge", () => {
  const host = picture(box(GREY, 4, 32), word(BLACK, 12, 14));
  const found = (x) => extentsIn([picture(box(GREY, x, 36 - x), word(BLACK, 12, 14)), host], frame).box;
  assert.deepEqual(found(5), []);
  assert.ok(found(7).length > 30);
  assert.ok(found(7).every((at) => [4, 5, 6].includes(at % 40)));
});

test("a box of another color is seen where it is flat in both", () => {
  const found = extentsIn([picture(box(BLUE, 4, 32), word(WHITE, 12, 14)), picture(box(GREY, 4, 32), word(WHITE, 12, 14))], frame);
  assert.ok(found.box.length > 200);
});

test("white letters that stand elsewhere on a box are no box, though the window is white too", () => {
  assert.deepEqual(extentsIn([picture(box(BLUE, 4, 32), word(WHITE, 16, 14)), picture(box(BLUE, 4, 32), word(WHITE, 12, 14))], frame).box, []);
});

test("a word is wider from more than a point on", () => {
  const widths = (own, host, scale) => extentsIn([picture(word(BLACK, 8, own)), picture(word(BLACK, 8, host))], frame, scale).wider;
  assert.equal(widths(15, 14, 1), 0);
  assert.equal(widths(17, 14, 1), 3);
  assert.equal(widths(11, 14, 2), -3);
  assert.equal(widths(17, 14, 3), 0);
});

test("a word that its frame cuts off has no width to compare", () => {
  assert.equal(extentsIn([picture(word(BLACK, 1, 38)), picture(word(BLACK, 8, 14))], frame).wider, 0);
});

test("each text of another width has a line", () => {
  assert.deepEqual(reportWider([{ id: "button", scene: "light", resized: [{ text: "Save", wider: -9 }] }, { id: "switch", scene: "light" }], "uikit"), ['uikit button (light) "Save": -9 px wide', "1 texts of another width, whose pixels count"]);
});
