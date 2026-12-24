// What a row for a gesture shows: a ring where each finger touches and an arrow for its way. GTK
// draws hands there; these shapes are dui's own and say the same gesture.
const SIDE = 64;
const RING = 7;
const HEAD = 7;
const round = (value) => Math.round(value * 100) / 100;
const at = ([x, y]) => `${round(x)} ${round(y)}`;

const touch = ([x, y]) => `M${at([x - RING, y])}A${RING} ${RING} 0 1 0 ${at([x + RING, y])}A${RING} ${RING} 0 1 0 ${at([x - RING, y])}Z`;
/// The two strokes of an arrow that ends at `tip` and goes along `angle`.
const head = (tip, angle) => {
  const side = (turn) => [tip[0] - HEAD * Math.cos(angle + turn), tip[1] - HEAD * Math.sin(angle + turn)];
  return `M${at(side(Math.PI / 4))}L${at(tip)}L${at(side(-Math.PI / 4))}`;
};
const arrow = (from, tip) => `M${at(from)}L${at(tip)}${head(tip, Math.atan2(tip[1] - from[1], tip[0] - from[0]))}`;
const mirrored = ([x, y]) => [SIDE - x, y];

const FINGERS = [[14, 50], [50, 14]];
const pair = FINGERS.map(touch).join("");
const between = (share) => FINGERS[0].map((value, axis) => value + (FINGERS[1][axis] - value) * share);
const near = [between(0.28), between(0.72)];
const inner = [between(0.44), between(0.56)];
/// An arc over two fingers side by side, with its head at the right or at the left.
const turned = (clockwise) => {
  const [start, tip] = clockwise ? [[12, 26], [52, 26]] : [[52, 26], [12, 26]];
  return `${touch([20, 44])}${touch([44, 44])}M${at(start)}A22 22 0 0 ${clockwise ? 1 : 0} ${at(tip)}${head(tip, clockwise ? 1.1 : Math.PI - 1.1)}`;
};
const swiped = (fingers, flip) => {
  const place = flip ? mirrored : (point) => point;
  return `${fingers.map((y) => touch(place([48, y]))).join("")}${arrow(place([34, 32]), place([8, 32]))}`;
};

const DRAWN = {
  pinch: `${pair}${arrow(near[0], inner[0])}${arrow(near[1], inner[1])}`,
  stretch: `${pair}${arrow(inner[0], near[0])}${arrow(inner[1], near[1])}`,
  "rotate-clockwise": turned(true),
  "rotate-counterclockwise": turned(false),
  "two-finger-swipe-left": swiped([20, 44]),
  "two-finger-swipe-right": swiped([20, 44], true),
  "swipe-left": swiped([32]),
  "swipe-right": swiped([32], true),
};

/// The marks of the gestures that GTK names, by their name in the look.
export const GESTURES = Object.keys(DRAWN);
export const gestureGlyph = (name) => `gesture-${name}`;
export const GESTURE_GLYPHS = Object.fromEntries(Object.entries(DRAWN).map(([name, d]) => [gestureGlyph(name), { viewBox: `0 0 ${SIDE} ${SIDE}`, d, source: "drawn", stroke: 4 }]));
