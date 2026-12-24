// Whether the texts of a control are drawn in both pictures of it. The two sides rasterize
// glyphs differently, so a text is not compared pixel by pixel: its color must show at its
// place in both pictures, and cover about as much of it.
//
// The place is the one the host's own layout gave the text. The ground of a place is its most
// common color, and the ink of its text the color furthest from that. A pixel is inked when it
// is at least halfway from the ground to the ink.

/** How far apart two colors are in the channel that differs most. */
export const spread = (a, b) => Math.max(...a.map((value, at) => Math.abs(value - b[at])));

export const colorAt = (picture, x, y) => {
  const offset = (y * picture.width + x) * picture.channels;
  return [0, 1, 2].map((channel) => picture.pixels[offset + channel]);
};

/** The colors of the pixels whose middle lies in a frame, as far as the picture shows it. */
function colorsIn(picture, { x, y, width, height }) {
  const colors = [];
  const [right, bottom] = [Math.min(Math.round(x + width), picture.width), Math.min(Math.round(y + height), picture.height)];
  for (let row = Math.max(Math.round(y), 0); row < bottom; row += 1)
    for (let column = Math.max(Math.round(x), 0); column < right; column += 1) colors.push(colorAt(picture, column, row));
  return colors;
}

/** The color that most of them are. */
export function mostCommon(colors) {
  const counts = new Map();
  for (const color of colors) counts.set(String(color), (counts.get(String(color)) ?? 0) + 1);
  const [color] = [...counts].reduce((best, one) => (one[1] > best[1] ? one : best));
  return color.split(",").map(Number);
}

/** The colors of every row of pixels in a frame. */
function rowsOf(picture, frame) {
  const top = Math.max(Math.round(frame.y), 0);
  const count = Math.max(0, Math.min(Math.round(frame.y + frame.height), picture.height) - top);
  return Array.from({ length: count }, (_, at) => colorsIn(picture, { ...frame, y: top + at, height: 1 }));
}

/** How many rows of pixels in a frame show ink. */
const inkRows = (picture, frame, ground, ink) => rowsOf(picture, frame).filter((colors) => inked(colors, ground, ink) > 0).length;

/** How many rows lie between the first and the last one with ink in a frame, of our picture and of the
 * host's: each as `[most, fewest]`, with ink that is a third and two thirds of the way from the ground
 * to the host's ink. A line or an edge that is about half as strong as the text is in the one only.
 * Nothing where one of the pictures shows no ink. */
export function inkedHeights(pictures, frame, faintest = 12) {
  const [mine, host] = pictures.map((picture) => colorsIn(picture, frame));
  if (!mine.length || !host.length) return;
  const grounds = [mine, host].map(mostCommon);
  const ink = furthest(host, grounds[1]);
  if (grounds.some((ground) => spread(ink, ground) <= faintest)) return;
  const heights = pictures.map((picture, at) => {
    const rows = rowsOf(picture, frame);
    return [1 / 3, 2 / 3].map((part) => {
      const shown = rows.map((colors) => inked(colors, grounds[at], ink, part) > 0);
      return shown.includes(true) ? shown.lastIndexOf(true) - shown.indexOf(true) + 1 : 0;
    });
  });
  return heights.every(([, fewest]) => fewest) ? heights : undefined;
}

/** The colors just outside a frame. A frame that is `tight` around its ink may hold more ink
 * than ground, so its ground is read there. */
function around(picture, { x, y, width, height }) {
  const side = (left, top, wide, high) => colorsIn(picture, { x: left, y: top, width: wide, height: high });
  return [side(x - 2, y - 2, width + 4, 1), side(x - 2, y + height + 1, width + 4, 1), side(x - 2, y, 1, height), side(x + width + 1, y, 1, height)].flat();
}

/** The color that is furthest from the ground. */
export const furthest = (colors, ground) => colors.reduce((best, color) => (spread(color, ground) > spread(best, ground) ? color : best), ground);

/** How many of the colors lie at least halfway, or another part of the way, from the ground to the ink. */
function inked(colors, ground, ink, part = 0.5) {
  const way = ink.map((value, at) => value - ground[at]);
  const length = way.reduce((sum, value) => sum + value * value, 0);
  return colors.filter((color) => color.reduce((sum, value, at) => sum + (value - ground[at]) * way[at], 0) >= length * part).length;
}

/** The fewest inked pixels with which a text shows: what is less, such as the last row of a
 * wheel that its edge cuts, is what two rasterizers may differ in. */
const FEWEST = 4;
/** The part of the other picture's ink that a text needs at least. Texts that are there have
 * from 0.46 of it (a faint row of a wheel) to 1.6. */
const PART = 0.25;

const minus = (color, ground) => color.map((value, at) => value - ground[at]);
const dot = (a, b) => a.reduce((sum, value, at) => sum + value * b[at], 0);

/** The parts of a text's ink that may be there in one picture only when its color is the same:
 * the glyphs of two rasterizers cover 0.95 to 1.06 of each other. */
const SAME_COVER = 1.25;
/** The fewest rows of ink in which a color can be told: the last row of a wheel is squeezed to three,
 * and its strokes lie between the pixels. */
const FEWEST_ROWS = 4;

/** Whether the ink of two texts at one place is of two colors. The darkest pixel of a thin glyph
 * depends on the rasterizer: a colon of AppKit is 53 in one picture and 103 in the other, with the
 * same ink in all. A color that is fainter by a factor makes all of the ink fainter by it. So
 * the inks differ when no factor makes one of the other, or when the factor explains how much
 * ink there is better than equal colors do. `all` are the colors of the whole place, whose
 * outermost columns the first two leave out. */
function isRecolored([ours, theirs], all, grounds, limit) {
  const [[ownInk, ink], [own, ground]] = [[ours, theirs].map((colors, at) => furthest(colors, grounds[at])), grounds];
  // A line or an edge in the place of the text can be the strongest ink too, in one picture a
  // pixel further out than in the other.
  const shows = (colors, one) => colors.some((color) => spread(color, one) <= limit);
  if (shows(all[1], ownInk) && shows(all[0], ink)) return false;
  const [way, hostWay] = [minus(ownInk, own), minus(ink, ground)];
  const factor = dot(way, hostWay) / dot(hostWay, hostWay);
  if (spread(way, hostWay.map((value) => value * factor)) > limit) return true;
  const whole = (colors, from) => colors.reduce((sum, color) => sum + Math.max(0, dot(minus(color, from), hostWay)), 0);
  const amount = whole(ours, own) / whole(theirs, ground);
  const away = (part) => Math.abs(Math.log(part));
  return away(amount / factor) < Math.min(away(amount), Math.log(SAME_COVER));
}

/** A frame without its outermost columns, into which the edge of what stands beside the text can
 * reach. */
const within = (frame) => (frame.tight || frame.width < 4 ? frame : { ...frame, x: Math.round(frame.x) + 1, width: Math.round(frame.x + frame.width) - Math.round(frame.x) - 2 });

/** What our picture lacks of the text in a frame, or undefined. `faintest` is the smallest
 * difference from the ground that counts as ink, and `limit` the largest between two colors
 * that count as one. */
function lacks(ours, theirs, frame, { faintest, limit }) {
  const [mine, host] = [ours, theirs].map((picture) => colorsIn(picture, frame));
  if (!host.length) return;
  const [own, ground] = [ours, theirs].map((picture, at) => mostCommon(frame.tight ? around(picture, frame) : [mine, host][at]));
  const [ink, ownInk] = [furthest(host, ground), furthest(mine, own)];
  const drawn = spread(ownInk, own) > faintest ? inked(mine, own, ownInk) : 0;
  if (spread(ink, ground) <= faintest) return drawn < FEWEST ? undefined : "only in ours";
  const needed = inked(host, ground, ink) * PART;
  if (needed < FEWEST * PART) return;
  if (inked(mine, own, ink) >= needed) {
    const isTold = inkRows(theirs, frame, ground, ink) >= FEWEST_ROWS;
    return isTold && isRecolored([ours, theirs].map((picture) => colorsIn(picture, within(frame))), [mine, host], [own, ground], limit) ? "another color" : undefined;
  }
  return drawn >= needed ? "another color" : "not drawn";
}

/** A frame of a control in the pixels of a picture that has `scale` of them for a point. */
const inPixels = (frame, margin, scale) => ({ ...frame, x: (frame.x + margin) * scale, y: (frame.y + margin) * scale, width: frame.width * scale, height: frame.height * scale });

/** The places in which a host's picture shows a text, in its own coordinates, with the name the
 * host gives each. A host that names every label, or describes all it draws, answers for the
 * whole control. */
function namedFrames(one, margin, scale) {
  const parts = one.parts ?? {};
  // A view of several lines says where each stands, and has no label. AppKit only says how large
  // the lines are.
  const labels = [...(parts.labels ?? []), ...(parts.lines ?? []).filter(({ frame }) => frame)];
  // AppKit has a rect for the title of every control, also of one without a title: there it is
  // the whole control, whose pixels are compared as they are.
  const title = parts.labels || !textsOf(one).some(Boolean) ? undefined : one.cell?.titleRect ?? parts.titleFrame ?? parts.textRect ?? parts.contentFrame;
  // SwiftUI has no labels to ask: the host marks the ink of each text it draws.
  const words = Object.entries(one.scenes.light?.measured ?? {}).filter(([name, mark]) => /^(words|header)\./.test(name) && mark);
  const inset = one.geometry?.alignmentRectInsets ?? {};
  const placed = (frame) => inPixels({ ...frame, x: frame.x - (inset.left ?? 0), y: frame.y - (inset.top ?? 0) }, margin, scale);
  return [
    ...(title ? [{ frame: title }] : []),
    ...labels.map(({ text, frame }) => ({ name: typeof text === "string" ? text : undefined, frame })),
    ...words.map(([name, { x, y, width, height }]) => ({ name, frame: { x, y, width, height, tight: true } })),
  ].map(({ name, frame }) => ({ name, frame: placed(frame) }));
}

/** The frames of those places. */
export const textFrames = (one, margin, scale = 1) => namedFrames(one, margin, scale).map(({ frame }) => frame);

const describedTexts = (one) => (one.parts?.described ?? []).filter(({ text }) => text);

/** Every text a host recorded that it gave to the control, at any depth. */
function givenTexts(value) {
  if (typeof value === "string") return [value];
  if (Array.isArray(value)) return value.flatMap(givenTexts);
  const { text, label, content, slots } = value ?? {};
  return [text, label].filter((one) => typeof one === "string").concat([content, ...Object.values(slots ?? {})].filter(Boolean).flatMap(givenTexts));
}

/** `texts.color` is the color a picker shows, not a text it writes. */
const wordsOf = ({ color: _color, ...words } = {}) => words;

const textsOf = (one) => [wordsOf(one.texts), one.content, one.slots, one.given?.slots].flatMap((source) => Object.values(source ?? {})).flatMap(givenTexts);

/** The slots whose texts SwiftUI's own arguments call otherwise than a model does. */
const SLOTS = { value: "value-label", minimum: "minimum-label", maximum: "maximum-label" };

/** How far the ink of a mark may be from that of the word the host looked for there: its width and
 * its height in points, and the part of its area. A word that is there is at most 0.71 off, in
 * whatever style, and the ink of anything else at least 1.32. */
const FOUND = 1;

/** The text that the app gave to the slot that a mark has the name of, when it is a single one
 * and the host found it there. A mark also has a name where a style shows no such slot. */
function textOfSlot(one, name) {
  if (!(one.scenes.light.measured[name].distance <= FOUND)) return;
  const slot = name.slice(name.indexOf(".") + 1);
  const [text, ...more] = givenTexts(one.slots?.[SLOTS[slot] ?? slot]);
  return more.length ? undefined : text;
}

/** Every place of a text with what it is called: by the host or the slot it marks, else by the
 * only text the control was given, else by its number. `isSaid`: the name is the text that the
 * host shows there, and not what a screen reader says or a guess from the order of the texts. */
export function textPlaces(one, margin, scale = 1) {
  const given = textsOf(one).filter(Boolean);
  const frames = namedFrames(one, margin, scale).map(({ name, frame }) => {
    const text = frame.tight ? textOfSlot(one, name) : name;
    return { name: text ?? name, frame, isSaid: text !== undefined };
  });
  const described = describedTexts(one).map(({ text, frame }) => ({ name: text, frame: inPixels(frame, margin, scale), isSaid: false }));
  const places = [...frames, ...described];
  const only = places.length === given.length ? given : [];
  const isAlone = places.length === 1 && given.length === 1;
  return places.map(({ name, frame, isSaid }, at) => ({ text: name ?? only[at] ?? `#${at}`, frame, isSaid: isSaid || (isAlone && name === undefined) }));
}

/** Every text of a model node. */
const written = (node) => [
  ...(node.kind === "text" ? [node.parts.map(({ value }) => value).join("")] : []),
  ...(node.children ?? []).flatMap(written),
];

/** Compares the texts of one case: `missing` are those the model has no place for and those
 * that show in one picture only, `recolored` those in another color, and `unchecked` counts
 * the texts whose place the host did not record, but for those it says are not shown. */
export function compareTexts(one, node, [ours, theirs], { margin, scale = 1, faintest = 12, limit = 24 }) {
  const model = written(node);
  const [frames, described, given] = [textFrames(one, margin, scale), describedTexts(one), textsOf(one)];
  const missing = given.filter((text) => text && !model.includes(text)).map((text) => ({ text, why: "no place in the model" }));
  const recolored = [];
  const places = [...frames.map((frame) => ({ frame })), ...described.map(({ text, frame }) => ({ text, frame: inPixels(frame, margin, scale) }))];
  for (const { text, frame } of places) {
    const why = lacks(ours, theirs, frame, { faintest, limit });
    if (why) (why === "another color" ? recolored : missing).push({ ...(text ? { text } : {}), frame, why });
  }
  return { missing, recolored, unchecked: Math.max(0, given.length - (one.unshown ?? 0) - places.length) };
}
