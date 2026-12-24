// How far what a text's frame shows reaches: the filled box behind the text, and the text's own
// ink. The pixels in the frame of a text do not count, because the two sides rasterize glyphs
// differently. But no rasterizer makes a box or a word wider, so those pixels count after all:
//
// - where one picture shows the box and the other what lies around it, or a box of another color;
// - all that differ, when the ink of the text is wider in one picture than in the other.

import { marks } from "./picture-diff.mjs";
import { colorAt, furthest, mostCommon, spread } from "./picture-texts.mjs";

/** The smallest difference from the ground that counts as ink or as a box. */
const FAINTEST = 12;
/** How far apart two pixels of one flat color may be. */
const FLAT = 3;
/** The ground around a frame that is tight around its ink, in pixels. */
const AROUND = 3;
/** The least contrast of a text whose ends can be told. */
const CLEAR = 40;
/** How much wider the ink of a word may be, in points: glyphs may stand on whole pixels in one
 * picture and between them in the other. */
const WIDER = 1;

/** The whole pixels of a frame that both pictures show. */
function shown({ x, y, width, height, tight }, a, b) {
  const more = tight ? AROUND : 0;
  const [left, top] = [x, y].map((value) => Math.max(0, Math.round(value) - more));
  const right = Math.min(Math.round(x + width) + more, a.width, b.width);
  const bottom = Math.min(Math.round(y + height) + more, a.height, b.height);
  return { left, top, width: Math.max(0, right - left), height: Math.max(0, bottom - top) };
}

/** A part of a picture as a picture of its own. */
function cut(picture, { left, top, width, height }) {
  const pixels = Buffer.alloc(width * height * 3);
  for (let y = 0, at = 0; y < height; y += 1) for (let x = 0; x < width; x += 1, at += 3) pixels.set(colorAt(picture, left + x, top + y), at);
  return { width, height, channels: 3, pixels };
}

const colorsOf = (part) => Array.from({ length: part.width * part.height }, (_, at) => colorAt(part, at % part.width, Math.floor(at / part.width)));

/** The places on the edge of a part, and from there on those next to a place. */
function edgeOf({ width, height }) {
  const all = Array.from({ length: width * height }, (_, at) => at);
  return all.filter((at) => at % width === 0 || at % width === width - 1 || at < width || at >= width * (height - 1));
}
const beside = (at, { width, height }) => [
  ...(at % width ? [at - 1] : []),
  ...(at % width < width - 1 ? [at + 1] : []),
  ...(at >= width ? [at - width] : []),
  ...(at < width * (height - 1) ? [at + width] : []),
];

/** The pixels of one color that hang together with the edge of a part: what lies around a box in
 * it. White letters on a box in a white window are not part of it. */
function outsideOf(part, colors, color) {
  const isOutside = new Uint8Array(colors.length);
  const open = edgeOf(part).filter((at) => spread(colors[at], color) <= FLAT);
  for (const at of open) isOutside[at] = 1;
  while (open.length)
    for (const next of beside(open.pop(), part))
      if (!isOutside[next] && spread(colors[next], color) <= FLAT) {
        isOutside[next] = 1;
        open.push(next);
      }
  return isOutside;
}

/** What a part of a picture shows: its `ground`, the color most of it has, and the pixels that
 * lie outside of the box of that color, if there is one. */
function read(part) {
  const colors = colorsOf(part);
  const ground = mostCommon(colors);
  const around = mostCommon(edgeOf(part).map((at) => colors[at]));
  const isOutside = spread(around, ground) > FAINTEST ? outsideOf(part, colors, around) : new Uint8Array(colors.length);
  return { part, colors, ground, isOutside, isGround: (at) => !isOutside[at] && spread(colors[at], ground) <= FLAT };
}

/** How many columns lie between the first and the last ink of a text, or undefined for a text
 * whose ends cannot be told: a faint one, and one that its frame cuts off. */
function inkWidth({ part, colors, ground, isOutside }) {
  const ink = furthest(colors.filter((_, at) => !isOutside[at]), ground);
  if (spread(ink, ground) < CLEAR) return;
  const isInk = (at) => !isOutside[at] && spread(colors[at], ink) < spread(colors[at], ground);
  const columns = Array.from({ length: part.width }, (_, x) => x).filter((x) => Array.from({ length: part.height }, (_, y) => y * part.width + x).some(isInk));
  const [first, last] = [columns[0], columns.at(-1)];
  return first > 0 && last < part.width - 1 ? last - first + 1 : undefined;
}

/** What differs in the frame of a text although no rasterizer makes it: the `box` pixels, given by
 * their place in the picture, and by how many pixels our text is `wider`, 0 within a point. */
export function extentsIn([ours, theirs], frame, scale = 1) {
  const rect = shown(frame, ours, theirs);
  if (!rect.width || !rect.height) return { box: [], wider: 0 };
  const [own, host] = [ours, theirs].map((picture) => read(cut(picture, rect)));
  const isOther = spread(own.ground, host.ground) > FAINTEST;
  const mark = marks(own.part, host.part, FAINTEST);
  const isBox = (at) => mark[at] && ((own.isOutside[at] && host.isGround(at)) || (host.isOutside[at] && own.isGround(at)) || (isOther && own.isGround(at) && host.isGround(at)));
  const box = [...mark.keys()].filter(isBox).map((at) => (rect.top + Math.floor(at / rect.width)) * ours.width + rect.left + (at % rect.width));
  const [width, hostWidth] = [own, host].map(inkWidth);
  const wider = width === undefined || hostWidth === undefined ? 0 : width - hostWidth;
  return { box, wider: Math.abs(wider) > WIDER * scale ? wider : 0 };
}

const signed = (value) => `${value > 0 ? "+" : ""}${value}`;

/** Names the texts whose ink is wider or narrower than the host's, by the pixels. */
export function reportWider(rows, host) {
  const lines = rows.flatMap(({ id, scene, resized = [] }) => resized.map(({ text, wider }) => `${host} ${id} (${scene}) "${text}": ${signed(wider)} px wide`));
  return [...lines, `${lines.length} texts of another width, whose pixels count`];
}
