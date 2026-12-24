// The converted glyphs of a changing text against what SwiftUI shows in the motion hosts.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import { convertMotion } from "./convert-motion.mjs";
import { between } from "./play-motion.mjs";

const { rows } = JSON.parse(readFileSync(new URL("../../fixtures/native-motion/swiftui-texts.json", import.meta.url), "utf8"));
const from = { syntax: "modifier", text: "sample", location: { file: "a", line: 1, column: 1, start: 0, end: 6 } };
/** The blocks that have a color in the host, in the order of the fixture. */
const BLOCKS = ["▆", "▇", "█"];
/** Text at rest keeps to the pixels, and a picture has 255 steps of a color: in points, and as a
 * share of the ink. */
const PLACE = 0.65;
const SPREAD = 0.45;
const INK = 0.05;
/** What a glyph shows of its color, in points², when the rounding takes most of its blurred edges. */
const FAINT = 20;

const mix = (one, other, share) => one + (other - one) * share;

function converted({ transition, duration, glyphs, numbers = [] }, more) {
  const call = numbers.length ? { ...transition, arguments: { value: numbers[1] } } : transition;
  const fact = { from, platform: "iOS", motion: "transition", transition: call, spec: { type: "linear", arguments: { duration: duration / 1000 } }, glyphs: { ...glyphs, previousValue: numbers[0] }, ...more };
  return convertMotion([fact], { target: "text" });
}

/** The value of a property of `node` at a time, or `rest` where none is under way. */
function valueOf(animations, node, { property, part }, time, read, rest) {
  for (const { timing, tracks } of animations.filter((one) => one.target === node)) {
    const track = tracks.find((one) => one.property === property && one.part === part);
    if (!track || !timing) continue;
    const [one, other, share] = between(track, timing, Math.max(time - (timing.delayMs ?? 0), 0));
    return mix(read(one.value), read(other.value), share);
  }
  return rest;
}

const styleOf = ({ style }, name) => style.find(({ property }) => property === name).value.value;

/** One glyph as drawn at a time: how much of a color it has, its middle and its spread. */
function drawn(animations, part, ink, time) {
  const get = (property, name, read, rest) => valueOf(animations, part.id, { property, part: name }, time, read, rest);
  const plain = ({ value }) => value;
  const axis = (name) => get("transform", "translate", ({ operations }) => operations[0].translate[name].value, 0);
  const scale = get("transform", "scale", ({ operations }) => operations[0].scale.x, 1);
  const blur = get("filter", undefined, ({ operations }) => operations[0].radius.value, 0);
  const middle = { x: styleOf(part, "left") + styleOf(part, "transformOriginX") + axis("x"), y: styleOf(part, "top") + styleOf(part, "transformOriginY") + axis("y") };
  const spread = (side) => scale * Math.hypot(side / Math.sqrt(12), blur);
  return { sum: get("opacity", undefined, plain, 1) * scale ** 2 * ink.width * ink.height, x: middle.x, y: middle.y, across: spread(ink.width), down: spread(ink.height) };
}

const still = ({ x, y, width, height }) => ({ sum: width * height, x: x + width / 2, y: y + height / 2, across: width / Math.sqrt(12), down: height / Math.sqrt(12) });

/** What a color shows of several glyphs together. */
function together(all) {
  const sum = all.reduce((total, one) => total + one.sum, 0);
  const mean = (read) => all.reduce((total, one) => total + one.sum * read(one), 0) / sum;
  const [x, y] = [mean((one) => one.x), mean((one) => one.y)];
  return [sum, x, y, Math.sqrt(mean((one) => one.across ** 2 + (one.x - x) ** 2)), Math.sqrt(mean((one) => one.down ** 2 + (one.y - y) ** 2))];
}

function shownAt({ animations, parts }, { before, after }, block, time) {
  const hiding = animations.find(({ target }) => target === "text");
  if (!hiding || time > hiding.timing.durationMs) return after.filter(({ text }) => text === block).map(({ ink }) => still(ink));
  return parts.filter(({ text }) => text === block).map((part) => {
    const glyphs = part.id.includes("/glyph-old") ? before : after;
    const own = glyphs.find(({ text, x }) => text === block && x === styleOf(part, "left"));
    return drawn(animations, part, own.ink, time);
  });
}

/** Whether a color that the host shows is where the converted glyphs are. */
function compare(what, all, expected, full) {
  const [seen, area] = [expected?.[0] ?? 0, Math.max(0, ...all.map(({ sum }) => sum))];
  if (seen < FAINT) return assert.ok(area < FAINT, `${what}: ${area}, not ${seen}`);
  const found = together(all);
  const blurred = seen < INK * full ? 2 : 1;
  const least = [INK * full, PLACE, PLACE, SPREAD * blurred, SPREAD * blurred];
  found.forEach((value, side) => assert.ok(Math.abs(value - expected[side]) <= least[side], `${what}: ${found}, not ${expected}`));
}

const largest = ({ before, after }, block) => Math.max(...[...before, ...after].filter(({ text }) => text === block).map(({ ink }) => ink.width * ink.height));

test("each glyph of a text comes, stays and goes as SwiftUI shows it", () => {
  for (const { name, at, covered, ...row } of rows) {
    const result = converted(row);
    assert.deepEqual(result.unresolved, [], name);
    for (const [time, ...colors] of at) {
      for (const [index, block] of BLOCKS.entries()) {
        const all = shownAt(result, row.glyphs, block, time);
        if (block !== covered) compare(`${name}, ${block} at ${time}`, all, colors[index], largest(row.glyphs, block));
      }
    }
  }
});

test("a glyph lies over the one before it in the text", () => {
  for (const { name, at, covered, ...row } of rows.filter((one) => one.covered)) {
    const result = converted(row);
    const hidden = at.map(([time, ...colors]) => together(shownAt(result, row.glyphs, covered, time))[0] - (colors[BLOCKS.indexOf(covered)]?.[0] ?? 0));
    assert.ok(Math.max(...hidden) > INK * largest(row.glyphs, covered), name);
    const seen = result.parts.map(({ text }) => text).filter((text) => BLOCKS.includes(text));
    const over = seen[seen.indexOf(covered) + 1];
    assert.ok(over && over !== covered, `${name}: ${covered} is the last of ${seen}`);
  }
});

test("a changing text needs its glyphs, the numbers and one font", () => {
  const [row] = rows;
  const reason = (more, given = row) => converted(given, more).unresolved[0].reason;
  const [glyph] = row.glyphs.after;
  assert.match(reason({ glyphs: undefined }), /glyphs of the text/);
  assert.match(reason({ glyphs: { ...row.glyphs, after: [{ ...glyph, ink: undefined }] } }), /ink of a glyph/);
  assert.match(reason({ spec: undefined }), /animation of its own/);
  assert.match(reason({}, { ...row, numbers: [undefined, 2] }), /number before or after/);
  assert.match(reason({ glyphs: { before: [glyph], after: [{ ...glyph, ink: { ...glyph.ink, height: 20 } }] } }), /changes its font/);
});

test("a text that does not change does not move", () => {
  const [{ glyphs: { after }, ...row }] = rows;
  assert.deepEqual(converted({ ...row, glyphs: { before: after, after } }), { animations: [], parts: [], unresolved: [] });
});
