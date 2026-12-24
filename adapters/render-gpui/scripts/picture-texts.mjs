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

function mostCommon(colors) {
  const counts = new Map();
  for (const color of colors) counts.set(String(color), (counts.get(String(color)) ?? 0) + 1);
  const [color] = [...counts].reduce((best, one) => (one[1] > best[1] ? one : best));
  return color.split(",").map(Number);
}

/** The colors just outside a frame. A frame that is `tight` around its ink may hold more ink
 * than ground, so its ground is read there. */
function around(picture, { x, y, width, height }) {
  const side = (left, top, wide, high) => colorsIn(picture, { x: left, y: top, width: wide, height: high });
  return [side(x - 2, y - 2, width + 4, 1), side(x - 2, y + height + 1, width + 4, 1), side(x - 2, y, 1, height), side(x + width + 1, y, 1, height)].flat();
}

const furthest = (colors, ground) => colors.reduce((best, color) => (spread(color, ground) > spread(best, ground) ? color : best), ground);

/** How many of the colors lie at least halfway from the ground to the ink. */
function inked(colors, ground, ink) {
  const way = ink.map((value, at) => value - ground[at]);
  const length = way.reduce((sum, value) => sum + value * value, 0);
  return colors.filter((color) => color.reduce((sum, value, at) => sum + (value - ground[at]) * way[at], 0) >= length / 2).length;
}

/** The fewest inked pixels with which a text shows: what is less, such as the last row of a
 * wheel that its edge cuts, is what two rasterizers may differ in. */
const FEWEST = 4;
/** The part of the other picture's ink that a text needs at least. Texts that are there have
 * from 0.46 of it (a faint row of a wheel) to 1.6. */
const PART = 0.25;

/** What our picture lacks of the text in a frame, or undefined. `faintest` is the smallest
 * difference from the ground that counts as ink. */
function lacks(ours, theirs, frame, faintest) {
  const [mine, host] = [ours, theirs].map((picture) => colorsIn(picture, frame));
  if (!host.length) return;
  const [own, ground] = [ours, theirs].map((picture, at) => mostCommon(frame.tight ? around(picture, frame) : [mine, host][at]));
  const [ink, ownInk] = [furthest(host, ground), furthest(mine, own)];
  const drawn = spread(ownInk, own) > faintest ? inked(mine, own, ownInk) : 0;
  if (spread(ink, ground) <= faintest) return drawn < FEWEST ? undefined : "only in ours";
  const needed = inked(host, ground, ink) * PART;
  if (needed < FEWEST * PART || inked(mine, own, ink) >= needed) return;
  return drawn >= needed ? "another color" : "not drawn";
}

/** A frame of a control in the pixels of a picture that has `scale` of them for a point. */
const inPixels = (frame, margin, scale) => ({ ...frame, x: (frame.x + margin) * scale, y: (frame.y + margin) * scale, width: frame.width * scale, height: frame.height * scale });

/** The places in which a host's picture shows a text, in its own coordinates, with the name the
 * host gives each. A host that names every label, or describes all it draws, answers for the
 * whole control. */
function namedFrames(one, margin, scale) {
  const parts = one.parts ?? {};
  const title = parts.labels ? undefined : one.cell?.titleRect ?? parts.titleFrame ?? parts.textRect ?? parts.contentFrame;
  // SwiftUI has no labels to ask: the host marks the ink of each text it draws.
  const words = Object.entries(one.scenes.light?.measured ?? {}).filter(([name, mark]) => /^(words|header)\./.test(name) && mark);
  const inset = one.geometry?.alignmentRectInsets ?? {};
  const placed = (frame) => inPixels({ ...frame, x: frame.x - (inset.left ?? 0), y: frame.y - (inset.top ?? 0) }, margin, scale);
  return [
    ...(title ? [{ frame: title }] : []),
    ...(parts.labels ?? []).map(({ text, frame }) => ({ name: typeof text === "string" ? text : undefined, frame })),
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

/** Every place of a text with what it is called: by the host, else by the only text the control
 * was given, else by its number. */
export function textPlaces(one, margin, scale = 1) {
  const given = textsOf(one).filter(Boolean);
  const frames = namedFrames(one, margin, scale);
  const described = describedTexts(one).map(({ text, frame }) => ({ name: text, frame: inPixels(frame, margin, scale) }));
  const places = [...frames, ...described];
  const only = places.length === given.length ? given : [];
  return places.map(({ name, frame }, at) => ({ text: name ?? only[at] ?? `#${at}`, frame }));
}

/** Every text of a model node. */
const written = (node) => [
  ...(node.kind === "text" ? [node.parts.map(({ value }) => value).join("")] : []),
  ...(node.children ?? []).flatMap(written),
];

/** Compares the texts of one case: `missing` are those the model has no place for and those
 * that show in one picture only, `recolored` those in another color, and `unchecked` counts
 * the texts whose place the host did not record, but for those it says are not shown. */
export function compareTexts(one, node, [ours, theirs], { margin, scale = 1, faintest = 12 }) {
  const model = written(node);
  const [frames, described, given] = [textFrames(one, margin, scale), describedTexts(one), textsOf(one)];
  const missing = given.filter((text) => text && !model.includes(text)).map((text) => ({ text, why: "no place in the model" }));
  const recolored = [];
  const places = [...frames.map((frame) => ({ frame })), ...described.map(({ text, frame }) => ({ text, frame: inPixels(frame, margin, scale) }))];
  for (const { text, frame } of places) {
    const why = lacks(ours, theirs, frame, faintest);
    if (why) (why === "another color" ? recolored : missing).push({ ...(text ? { text } : {}), frame, why });
  }
  return { missing, recolored, unchecked: Math.max(0, given.length - (one.unshown ?? 0) - places.length) };
}
