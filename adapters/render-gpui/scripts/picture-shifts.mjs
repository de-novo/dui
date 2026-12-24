// Whether the texts of a control stand where the host draws them. The pixels of a text do not
// count in a comparison, because the two sides rasterize glyphs differently, so a text a few
// pixels off its place would go unseen.
//
// Each picture of a text is read as ink: 0 where it has the ground's color and 1 where it has
// the text's. So neither the color nor the weight of the glyphs matters much. The shift of a
// text is the move that lays our ink on the host's best.

import { spread } from "./pixels.mts";

/** How far a text is looked for, in points. */
const REACH = { x: 6, y: 8 };
/** The pixels of ground around a frame that holds little but ink. */
const AROUND = 3;
/** The least contrast of a text whose place can be told. */
const FAINTEST = 40;
/** A text fits its place when at most this part of the host's ink is unlike ours. Glyphs of two
 * rasterizers on the same place differ in less, a stem moved by a pixel in more. */
const FITS = 0.5;
/** A move counts when the text fits after it, and when it leaves at most this part of the
 * misfit. Texts that differ otherwise, such as in their width, fit nowhere. */
const HEALS = 0.6;

/** A text is not near its place when at least this part of the host's ink is unlike ours after every
 * move within reach. Texts of other glyphs, or of a slightly other width, are at most 0.74. */
const LOST = 0.75;

/** Where both sides draw the same faces, at most half of the host's ink is unlike ours for a right
 * word on its place, or on one of the next pixels, and about all of it for another word. */
const SAME_WORD = 0.6;
/** The same where dui writes the text that the app gave for this place: only shapes that are clearly
 * others speak against it, since a short word in a small size has few pixels to compare. */
const GIVEN_WORD = 0.7;
const NEXT = 2;

/** Every move within reach, the shortest first, so that of two equal ones the shorter wins. */
function moves(wide, high) {
  const all = [];
  for (let dy = -high; dy <= high; dy += 1) for (let dx = -wide; dx <= wide; dx += 1) if (dx || dy) all.push([dx, dy]);
  return all.sort((a, b) => Math.hypot(...a) - Math.hypot(...b));
}
/** The moves to a next pixel. */
const STEPS = moves(1, 1);
/** The moves within reach for each number of pixels that a point has. */
const MOVES = new Map();
function movesOf(scale) {
  if (!MOVES.has(scale)) MOVES.set(scale, moves(REACH.x * scale, REACH.y * scale));
  return MOVES.get(scale);
}

/** The most common color of a rect, the one furthest from it, and how far that is in the
 * channel that differs most. */
function groundAndInk({ width, channels, pixels }, rect) {
  const counts = new Map();
  let ground = 0;
  for (let y = rect.y; y < rect.y + rect.height; y += 1)
    for (let x = rect.x, at = (y * width + x) * channels; x < rect.x + rect.width; x += 1, at += channels) {
      const color = (pixels[at] << 16) | (pixels[at + 1] << 8) | pixels[at + 2];
      const count = (counts.get(color) ?? 0) + 1;
      counts.set(color, count);
      if (count > (counts.get(ground) ?? 0)) ground = color;
    }
  const channelsOf = (color) => [color >> 16, (color >> 8) & 255, color & 255];
  const from = channelsOf(ground);
  let best = { away: 0, ink: from };
  for (const color of counts.keys()) {
    const ink = channelsOf(color);
    const away = Math.max(...ink.map((value, at) => Math.abs(value - from[at])));
    if (away > best.away) best = { away, ink };
  }
  return { ground: from, ...best };
}

/** The ink of a picture in and around a rect of whole pixels, as a function of the place, with the
 * colors of the two. */
function inkOf(picture, rect) {
  const { ground, ink, away } = groundAndInk(picture, rect);
  if (away < FAINTEST) return;
  const way = ink.map((value, at) => value - ground[at]);
  const length = way.reduce((sum, value) => sum + value * value, 0);
  const { width, height, channels, pixels } = picture;
  const inkAt = (x, y) => {
    if (x < 0 || y < 0 || x >= width || y >= height) return 0;
    const at = (y * width + x) * channels;
    const along = (pixels[at] - ground[0]) * way[0] + (pixels[at + 1] - ground[1]) * way[1] + (pixels[at + 2] - ground[2]) * way[2];
    return Math.min(1, Math.max(0, along / length));
  };
  return Object.assign(inkAt, { ink, ground });
}

/** The whole pixels of a frame that both pictures show. A frame that is `tight` around its ink
 * may hold more ink than ground, so it gets some ground around it. */
function shown({ x, y, width, height, tight }, a, b) {
  const more = tight ? AROUND : 0;
  const [left, top] = [x, y].map((value) => Math.max(0, Math.round(value) - more));
  const right = Math.min(Math.round(x + width) + more, a.width, b.width);
  const bottom = Math.min(Math.round(y + height) + more, a.height, b.height);
  return { x: left, y: top, width: Math.max(0, right - left), height: Math.max(0, bottom - top) };
}

/** How much of the host's ink in a rect is unlike ours after a move, and all of its ink. The
 * count stops at `most`. */
function misfits(own, host, rect) {
  const inks = [];
  for (let y = 0; y < rect.height; y += 1) for (let x = 0; x < rect.width; x += 1) inks.push(host(rect.x + x, rect.y + y));
  const misfit = (dx, dy, most) => {
    let sum = 0;
    for (let y = 0, at = 0; y < rect.height && sum < most; y += 1)
      for (let x = 0; x < rect.width; x += 1, at += 1) sum += Math.abs(inks[at] - own(rect.x + x + dx, rect.y + y + dy));
    return sum;
  };
  return { misfit, total: inks.reduce((sum, ink) => sum + ink, 0) };
}

/** How far our picture draws the text of a frame from where the host does, in pixels, or
 * undefined when it stands there or cannot be told. */
export function shiftOf(ours, theirs, frame, scale = 1) {
  const rect = shown(frame, ours, theirs);
  const host = inkOf(theirs, rect);
  const own = host && inkOf(ours, rect);
  if (!own) return;
  const { misfit, total } = misfits(own, host, rect);
  const here = misfit(0, 0, Infinity);
  if (here <= total * FITS) return;
  let best = { misfit: Math.min(here * HEALS, total * FITS) };
  const attempt = ([dx, dy]) => {
    const found = misfit(dx, dy, best.misfit);
    if (found < best.misfit) best = { misfit: found, dx, dy };
  };
  // A text that fits on a next pixel is followed from there; any other is looked for.
  STEPS.forEach(attempt);
  if (best.dx === undefined) movesOf(scale).forEach(attempt);
  if (best.dx === undefined) return;
  for (let from; from !== best; ) {
    from = best;
    for (const [dx, dy] of STEPS) attempt([from.dx + dx, from.dy + dy]);
  }
  return { dx: best.dx, dy: best.dy };
}

/** Whether our picture has the text of a frame nowhere near the place where the host draws it. The
 * strongest ink of a frame can be something else than the text, such as the window around a badge:
 * where it is another color in ours, nothing is told. */
function isLost(ours, theirs, frame, scale) {
  const rect = shown(frame, ours, theirs);
  const host = inkOf(theirs, rect);
  const own = host && inkOf(ours, rect);
  if (!own || spread(own.ink, host.ink) >= spread(own.ink, host.ground)) return false;
  const { misfit, total } = misfits(own, host, rect);
  return [[0, 0], ...movesOf(scale)].every(([dx, dy]) => misfit(dx, dy, total * LOST) >= total * LOST);
}

/** The texts of `places` that our picture does not have near their places. */
export const lostTexts = (places, [ours, theirs], scale = 1) => places.filter(({ frame }) => isLost(ours, theirs, frame, scale)).map(({ text, frame }) => ({ text, frame }));

/** Whether our picture shows another word in a frame than the host's, by the shapes of the glyphs.
 * One letter in a long text changes too little of it: the words of the render report tell that.
 * `isGiven`: our picture has the text there that the app gave. */
export function isAnotherText(ours, theirs, frame, scale = 1, isGiven = false) {
  const most = isGiven ? GIVEN_WORD : SAME_WORD;
  const rect = shown(frame, ours, theirs);
  const host = inkOf(theirs, rect);
  const own = host && inkOf(ours, rect);
  if (!own) return false;
  // Of a mark that fills half of its place either color can be the most common one.
  const readings = [own, (x, y) => 1 - own(x, y)].map((ink) => misfits(ink, host, rect));
  const near = [[0, 0], ...movesOf(scale).filter((move) => Math.max(...move.map(Math.abs)) <= NEXT * scale)];
  return readings.every(({ misfit, total }) => near.every(([dx, dy]) => misfit(dx, dy, total * most) >= total * most));
}

/** The texts of `places` that our picture draws elsewhere: their names, and the shift in pixels
 * to the right and down. */
export const movedTexts = (places, [ours, theirs], scale = 1) =>
  places.flatMap(({ text, frame }) => {
    const shift = shiftOf(ours, theirs, frame, scale);
    return shift ? [{ text, ...shift }] : [];
  });

/** Whether a text stands off its place by more than the next pixel, which the comparison of the
 * pixels allows too. */
const beyondNext = ({ dx, dy }) => Math.max(Math.abs(dx), Math.abs(dy)) > 1;

const signed = (value) => `${value > 0 ? "+" : ""}${value}`;

/** What the comparison of a host says about its moved texts: a line for each text and shift with
 * the pictures it is in, and the two numbers. A row has an `id`, a `scene` and its `moved`. */
export function reportMoved(rows, host) {
  const all = rows.flatMap(({ id, scene, moved = [] }) => moved.map((one) => ({ ...one, id, scene })));
  const far = all.filter(beyondNext);
  const lines = new Map();
  for (const { id, scene, text, dx, dy } of far) {
    const line = `${host} ${id} "${text}": ${signed(dx)},${signed(dy)} px`;
    lines.set(line, [...(lines.get(line) ?? []), scene]);
  }
  return [
    ...[...lines].map(([line, scenes]) => `${line} (${scenes.join(", ")})`),
    `${far.length} texts moved, ${all.length - far.length} more by one pixel`,
  ];
}
