import assert from "node:assert/strict";
import { test } from "node:test";

import { compareTexts, textFrames, textPlaces } from "./picture-texts.mjs";

const [WHITE, BLACK, GREY, BLUE] = [[255, 255, 255], [0, 0, 0], [190, 190, 190], [0, 0, 255]];

/** A picture of one ground with blocks of ink on it. */
function picture(ground, ...blocks) {
  const [width, height, channels] = [40, 20, 3];
  const pixels = Buffer.alloc(width * height * channels);
  for (let y = 0; y < height; y += 1)
    for (let x = 0; x < width; x += 1) {
      const block = blocks.find((one) => x >= one.x && x < one.x + one.width && y >= one.y && y < one.y + one.height);
      pixels.set(block?.color ?? ground, (y * width + x) * channels);
    }
  return { width, height, channels, pixels };
}

const word = (color, x = 12) => ({ x, y: 8, width: 6, height: 4, color });
const label = { x: 6, y: 1, width: 20, height: 12 };
const one = { texts: { label: "Save" }, parts: { labels: [{ frame: label }] }, scenes: {} };
const model = (...texts) => ({ kind: "element", children: texts.map((value) => ({ kind: "text", parts: [{ value }] })) });
const compared = (ours, theirs, facts = one, node = model("Save")) => compareTexts(facts, node, [ours, theirs], { margin: 4 });
const reasons = (found) => [...found.missing, ...found.recolored].map(({ why }) => why);

test("a text that both pictures show at its place is there, wherever its glyphs start", () => {
  assert.deepEqual(compared(picture(WHITE, word(BLACK, 13)), picture(WHITE, word(BLACK))), { missing: [], recolored: [], unchecked: 0 });
});

test("a text that only one picture shows is missing", () => {
  assert.deepEqual(reasons(compared(picture(WHITE), picture(WHITE, word(BLACK)))), ["not drawn"]);
  assert.deepEqual(reasons(compared(picture(WHITE, word(BLACK)), picture(WHITE))), ["only in ours"]);
  assert.deepEqual(reasons(compared(picture(WHITE), picture(WHITE))), []);
});

test("a text outside its place does not count as drawn", () => {
  assert.deepEqual(reasons(compared(picture(WHITE, word(BLACK, 33)), picture(WHITE, word(BLACK)))), ["not drawn"]);
});

test("a text in another color is not equal, on whatever ground", () => {
  const found = compared(picture(BLUE, word(GREY)), picture(BLUE, word(BLACK)));
  assert.deepEqual([found.missing, reasons(found)], [[], ["another color"]]);
  assert.deepEqual(reasons(compared(picture(WHITE, word(GREY)), picture(WHITE, word(BLACK)))), ["another color"]);
});

test("a text in a slightly other color is not equal, whether its hue or its strength is another", () => {
  const [PURPLE, FAINT] = [[208, 188, 255], [230, 224, 233]];
  const ground = [20, 18, 24];
  assert.deepEqual(reasons(compared(picture(ground, word([202, 196, 208])), picture(ground, word(PURPLE)))), ["another color"]);
  assert.deepEqual(reasons(compared(picture(ground, word(FAINT)), picture(ground, word([255, 255, 255])))), ["another color"]);
  assert.deepEqual(reasons(compared(picture(ground, word([240, 236, 245])), picture(ground, word([255, 255, 255])))), []);
});

test("the same ink spread over more pixels is the rasterizer's, not another color", () => {
  const sharp = [word([53, 53, 53])];
  const soft = [{ ...word([103, 103, 103]), width: 8 }];
  assert.deepEqual(reasons(compared(picture(WHITE, ...soft), picture(WHITE, ...sharp))), []);
});

test("the edge of what stands beside a text is not its color", () => {
  const button = (x) => ({ x, y: 5, width: 1, height: 12, color: BLUE });
  assert.deepEqual(reasons(compared(picture(WHITE, word(BLACK), button(10)), picture(WHITE, word(BLACK), button(9)))), []);
  assert.deepEqual(reasons(compared(picture(WHITE, word(GREY), button(10)), picture(WHITE, word(BLACK), button(9)))), ["another color"]);
  // The last column belongs to the edge of the place, the one before it to its inside.
  assert.deepEqual(reasons(compared(picture(WHITE, word(GREY), button(28)), picture(WHITE, word(GREY), button(29)))), []);
});

test("a text squeezed to a few rows of pixels has no color to compare", () => {
  const flat = (color) => ({ ...word(color), height: 3 });
  assert.deepEqual(reasons(compared(picture(WHITE, flat([143, 143, 143])), picture(WHITE, flat([100, 100, 100])))), []);
  assert.deepEqual(reasons(compared(picture(WHITE, word([143, 143, 143])), picture(WHITE, word([100, 100, 100])))), ["another color"]);
});

test("a text the model has no place for is missing, at any depth of the content", () => {
  const facts = { ...one, slots: { actions: [{ slots: { label: "Undo" } }] } };
  assert.deepEqual(compared(picture(WHITE), picture(WHITE), facts).missing, [{ text: "Undo", why: "no place in the model" }]);
  assert.deepEqual(compared(picture(WHITE), picture(WHITE), facts, model("Save", "Undo")).missing, []);
});

test("the color that a picker shows is a value, not a text it writes", () => {
  const facts = { ...one, texts: { label: "Save", color: "#123456" } };
  assert.deepEqual(compared(picture(WHITE, word(BLACK)), picture(WHITE, word(BLACK)), facts), { missing: [], recolored: [], unchecked: 0 });
});

test("a text without a recorded place is counted, not passed over", () => {
  assert.equal(compared(picture(WHITE), picture(WHITE), { texts: { label: "Save" }, scenes: {} }).unchecked, 1);
});

test("a mark that is tight around its ink takes its ground from around it", () => {
  const facts = { texts: { label: "Save" }, scenes: { light: { measured: { "words.label": { x: 8, y: 4, width: 6, height: 4 } } } } };
  assert.deepEqual(reasons(compared(picture(WHITE, word(BLACK)), picture(WHITE, word(BLACK)), facts)), []);
  assert.deepEqual(reasons(compared(picture(WHITE), picture(WHITE, word(BLACK)), facts)), ["not drawn"]);
});

test("the described texts of a host are checked at their frames", () => {
  const facts = { texts: { label: "Save" }, parts: { described: [{ text: "Save", frame: label }, { text: "", frame: label }] }, scenes: {} };
  assert.deepEqual(compared(picture(WHITE), picture(WHITE, word(BLACK)), facts).missing.map(({ text }) => text), ["Save"]);
});

test("the place of a text follows the pixels a picture has for a point", () => {
  const halved = { ...one, parts: { labels: [{ frame: Object.fromEntries(Object.entries(label).map(([name, value]) => [name, value / 2])) }] } };
  const at = (scale, margin) => compareTexts(halved, model("Save"), [picture(WHITE), picture(WHITE, word(BLACK))], { margin, scale });
  assert.deepEqual(reasons(at(2, 2)), ["not drawn"]);
});

test("a place has the words of the host only where the host says what it shows there", () => {
  const frame = { x: 0, y: 0, width: 20, height: 10 };
  const places = (parts, given = {}, scenes = {}) => textPlaces({ parts, scenes, ...given }, 0).map(({ text, isSaid }) => [text, isSaid]);
  assert.deepEqual(places({ labels: [{ text: "One", frame }] }), [["One", true]]);
  // The only text in the only place, but not two texts in some order.
  assert.deepEqual(places({ labels: [{ frame }] }, { content: ["One"] }), [["One", true]]);
  assert.deepEqual(places({ labels: [{ frame }, { frame }] }, { content: ["One", "Two"] }), [["One", false], ["Two", false]]);
  // What a screen reader says, and the ink of a mark.
  assert.deepEqual(places({ labels: [], described: [{ text: "Sunday, June 1", frame }] }), [["Sunday, June 1", false]]);
  assert.deepEqual(places({}, {}, { light: { measured: { "words.label": frame } } }), [["words.label", false]]);
});

test("a mark on the ink of a slot shows the text that the slot was given", () => {
  const mark = (distance) => ({ x: 0, y: 0, width: 20, height: 10, distance });
  const places = (slots, measured) => textPlaces({ slots, scenes: { light: { measured } } }, 0).map(({ text, isSaid }) => [text, isSaid]);
  assert.deepEqual(places({ label: "Speed", "value-label": "40" }, { "words.label": mark(0.7), "words.value": mark(0) }), [["Speed", true], ["40", true]]);
  // Two texts in one slot, and a mark that no slot has the name of.
  assert.deepEqual(places({ label: ["One", "Two"] }, { "words.label": mark(0), "words.badge.3": mark(0) }), [["words.label", false], ["words.badge.3", false]]);
  // Other ink than that of the word, and a mark for which the host looked for no word.
  assert.deepEqual(places({ label: "Speed", "value-label": "40" }, { "words.label": mark(1.4), "words.value": mark(undefined) }), [["words.label", false], ["words.value", false]]);
});

test("a control that was given no text has no place of one, whatever the toolkit calls its title", () => {
  const cell = { titleRect: label };
  const icon = { slots: { icon: [{ block: { color: "#008080" } }] } };
  for (const facts of [{ cell, scenes: {} }, { cell, scenes: {}, given: icon }]) {
    assert.deepEqual([textPlaces(facts, 4), textFrames(facts, 4)], [[], []]);
  }
  assert.equal(textPlaces({ cell, scenes: {}, texts: { string: "Text" } }, 4).length, 1);
});

test("lines that a host only gives the size of have no place", () => {
  const texts = { string: "Alpha Beta" };
  assert.deepEqual(textFrames({ parts: { labels: [], lines: [{ x: 0, y: 0, width: 40, height: 14 }] }, scenes: {}, texts }, 4), []);
  assert.equal(textFrames({ parts: { labels: [], lines: [{ text: "Alpha", frame: label }] }, scenes: {}, texts }, 4).length, 1);
});
