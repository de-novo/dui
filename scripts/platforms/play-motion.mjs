// Plays the animations of the model for the tests: where the corners of a box are, how opaque and
// blurred it is and how dark a shade lies over it at one moment. It knows what the converter writes for
// transitions; the model has its own sampler in crates/dui-core.

const bezier = (one, two, at) => 3 * one * at * (1 - at) ** 2 + 3 * two * at ** 2 * (1 - at) + at ** 3;

function cubic([x1, y1, x2, y2], share) {
  let [low, high] = [0, 1];
  for (let step = 0; step < 40; step += 1) {
    const middle = (low + high) / 2;
    if (bezier(x1, x2, middle) < share) low = middle;
    else high = middle;
  }
  return bezier(y1, y2, low);
}

function through(points, share) {
  const next = points.findIndex(({ input }) => input > share);
  if (next < 1) return points.at(next === 0 ? 0 : -1).output;
  const [from, to] = [points[next - 1], points[next]];
  return from.output + ((share - from.input) / (to.input - from.input)) * (to.output - from.output);
}

/** Joined Bézier curves, each `[x1, y1, x2, y2, x, y]`. */
function joined(segments, share) {
  const at = segments.findIndex((segment) => share <= segment[4]);
  const [x0, y0] = at > 0 ? segments[at - 1].slice(4) : [0, 0];
  const [x1, y1, x2, y2, x, y] = segments[at];
  const inside = (value, low, high) => (value - low) / (high - low);
  return y0 + (y - y0) * cubic([inside(x1, x0, x), inside(y1, y0, y), inside(x2, x0, x), inside(y2, y0, y)], inside(share, x0, x));
}

/** A spring that is damped to its critical amount or less, after `seconds`. */
function sprung({ mass, stiffness, damping, velocity = 0 }, seconds) {
  const frequency = Math.sqrt(stiffness / mass);
  const slowed = damping / (2 * mass);
  const turn = Math.sqrt(Math.max(frequency ** 2 - slowed ** 2, 0));
  const swing = turn > 1e-6 ? Math.cos(turn * seconds) + ((slowed - velocity) / turn) * Math.sin(turn * seconds) : 1 + (slowed - velocity) * seconds;
  return 1 - Math.exp(-slowed * seconds) * swing;
}

function eased(easing, share) {
  if (!easing || easing.kind === "linear") return easing?.points ? through(easing.points, share) : share;
  if (easing.kind === "cubicBezier") return cubic(easing.points, share);
  if (easing.kind === "bezierPath") return joined(easing.segments, share);
  if (easing.kind === "points") return through(easing.points, share);
  if (easing.kind === "halfCosine") return (1 - Math.cos(Math.PI * share)) / 2;
  if (easing.kind === "power") return share ** easing.exponent;
  if (easing.kind === "flipped") return 1 - eased(easing.easing, 1 - share);
  if (easing.kind === "steps") return share < 1 ? 0 : 1;
  throw new Error(`no such easing: ${easing.kind}`);
}

/** The two keyframes around a moment and how far it is from one to the other. */
function around({ keyframes }, { durationMs, easing }, time) {
  const share = easing?.kind === "spring" ? sprung(easing, time / 1000) : eased(easing, durationMs === 0 ? 1 : Math.min(time / durationMs, 1));
  const next = Math.max(1, keyframes.findIndex(({ offset }) => offset > share));
  const index = share >= 1 ? keyframes.length - 1 : next;
  const [from, to] = [keyframes[index - 1], keyframes[index]];
  return [from, to, eased(from.easing, (share - from.offset) / (to.offset - from.offset))];
}

const mix = (from, to, share) => from + (to - from) * share;
const NUMBERS = { opacity: 1, zIndex: 0 };

function number(track, timing, time) {
  const [from, to, share] = around(track, timing, time);
  const rest = NUMBERS[track.property];
  return mix(from.value?.value ?? rest, to.value?.value ?? rest, share);
}

const filterOf = (kind, field, rest) => ({ value }) => value.operations.find((one) => one.kind === kind)?.[field] ?? rest;
const radiusOf = (frame) => filterOf("blur", "radius", { value: 0 })(frame).value;
const lightOf = filterOf("brightness", "amount", 1);
const cutOf = ({ value }) => (value.clips?.[0].shape.inset?.top.value ?? 0) / 100;
const alphaOf = ({ value }) => (value.value.length === 9 ? Number.parseInt(value.value.slice(7), 16) / 255 : 1);

const length = ({ value, unit }, size) => (unit === "percent" ? (value / 100) * size : value);
const RADIANS = Math.PI / 180;

/** A point moved by one operation; the first operation of a list comes first. `at` is how much
 * of the operation there is. */
const MOVES = {
  scale: ({ x, y }, at, [px, py, pz, w]) => [px * at(x), py * at(y), pz, w],
  translate: ({ x, y, z }, at, [px, py, pz, w], box) => [px + at(length(x, box.width)), py + at(length(y, box.height)), pz + at(z ? length(z) : 0), w],
  rotate: ({ degrees }, at, [px, py, pz, w]) => {
    const [cos, sin] = [Math.cos(at(degrees) * RADIANS), Math.sin(at(degrees) * RADIANS)];
    return [px * cos - py * sin, px * sin + py * cos, pz, w];
  },
  rotate3d: ({ x, y, z, degrees }, at, [px, py, pz, w]) => {
    const [cos, sin] = [Math.cos(at(degrees) * RADIANS), Math.sin(at(degrees) * RADIANS)];
    const [ax, ay, az] = [x, y, z].map((part) => part / Math.hypot(x, y, z));
    const along = (ax * px + ay * py + az * pz) * (1 - cos);
    return [px * cos + (ay * pz - az * py) * sin + ax * along, py * cos + (az * px - ax * pz) * sin + ay * along, pz * cos + (ax * py - ay * px) * sin + az * along, w];
  },
  perspective: ({ distance, longerSides }, _at, [px, py, pz, w], box) => [px, py, pz, w - pz / (longerSides ? longerSides * Math.max(box.width, box.height) : length(distance))],
};

/** Where a list of operations puts a point around the middle of a box. */
export function pointAt(operations, point, box) {
  const [x, y, , w] = operations.reduce((at, operation) => moved(operation, operation, 0, at, box), [...point, 0, 1]);
  return [x / w, y / w];
}

/** One operation part way from `from` to `to`; a missing one is that which changes nothing. */
function moved(from, to, share, point, box) {
  const [name, one] = Object.entries(from ?? to)[0];
  const [, other] = Object.entries(to ?? from)[0];
  const [start, end] = [(from ? 1 : 0) * (1 - share), (to ? 1 : 0) * share];
  if (name === "perspective") return MOVES.perspective(one, undefined, point, box);
  if (name === "scale") return MOVES.scale({ x: mix(from?.scale.x ?? 1, to?.scale.x ?? 1, share), y: mix(from?.scale.y ?? 1, to?.scale.y ?? 1, share) }, (value) => value, point);
  const values = Object.fromEntries(Object.entries(one).map(([key, value]) => [key, blend(value, other[key], start, end, key, box)]));
  return MOVES[name](values, (value) => value, point, box);
}

function blend(one, other, start, end, key, box) {
  if (typeof one === "number") return key === "degrees" ? one * start + other * end : one;
  const size = key === "x" ? box.width : box.height;
  return { value: length(one, size) * start + length(other, size) * end, unit: "px" };
}

/** The parts of a transform in the order in which they apply. */
const PARTS = ["functions", "scale", "rotate", "translate"];

/** Where the transforms of the tracks put a corner of the box around its middle. */
function placed(tracks, timing, time, corner, box) {
  let point = [...corner, 0, 1];
  for (const track of tracks.toSorted((one, other) => PARTS.indexOf(one.part) - PARTS.indexOf(other.part))) {
    const [from, to, share] = around(track, timing, time);
    const [one, other] = [from, to].map(({ value }) => value?.operations ?? []);
    for (let index = 0; index < Math.max(one.length, other.length); index += 1) point = moved(one[index], other[index], share, point, box);
  }
  const [x, y, , w] = point;
  return [x / w, y / w];
}

/** How far the box of an animation is on its way. */
export function progressAt({ timing }, time) {
  const way = { keyframes: [{ offset: 0 }, { offset: 1 }] };
  const passed = Math.max((timing.paused ? 0 : time) - (timing.delayMs ?? 0), 0);
  const isBackwards = timing.direction === "reverse";
  if (timing.durationMs === 0) return isBackwards ? 0 : 1;
  return around(way, timing, isBackwards ? Math.max(timing.durationMs - passed, 0) : passed)[2];
}

/** The keyframes around a time and how far it is from one to the other. */
export const between = (track, timing, time) => around(track, timing, time);

/** The value of the only track of a repeated animation: its `alpha` or `length`, or the value
 * at the `start` of the step that is under way. */
export function valueAt({ timing, tracks: [track] }, time) {
  const repeats = timing.iterations !== undefined;
  const [from, to, share] = around(track, timing, repeats ? time % timing.durationMs : time);
  if (from.value.kind === "length") return { length: mix(from.value.value, to.value.value, share) };
  return from.value.kind === "color" ? { alpha: mix(alphaOf(from), alphaOf(to), share) } : { start: from.value };
}

/** What the box looks like `time` milliseconds after the change. */
export function shownAt(animations, time, box) {
  const running = animations.filter(({ timing: { durationMs, delayMs = 0, iterations, fill } }) => ["both", "forwards"].includes(fill) || iterations || time <= durationMs + delayMs);
  const tracks = running.flatMap(({ target, timing, tracks: all }) => all.map((track) => ({ target, timing, track })));
  const own = tracks.filter(({ target }) => target === "card");
  const opacity = own.filter(({ track }) => track.property === "opacity").reduce((all, { track, timing }) => all * number(track, timing, time), 1);
  const transforms = own.filter(({ track }) => track.property === "transform").map(({ track }) => track);
  const [x, y] = [box.width / 2, box.height / 2];
  const corners = [[-x, -y], [x, -y], [x, y], [-x, y]].map((corner) => placed(transforms, own[0]?.timing, time, corner, box));
  const veil = tracks.find(({ track }) => track.property === "background");
  const [from, to, share] = veil ? around(veil.track, veil.timing, time) : [];
  /** A value of the only track of a property. */
  const single = (property, read, rest) => {
    const found = own.find(({ track }) => track.property === property);
    if (!found) return rest;
    const [one, other, way] = around(found.track, found.timing, time);
    return mix(read(one), read(other), way);
  };
  const shadow = own.find(({ track }) => track.property === "boxShadow")?.track.keyframes[0].value.value;
  return {
    corners,
    opacity,
    blur: single("filter", radiusOf, 0),
    brightness: single("filter", lightOf, 1),
    // How much of its top is cut off, in pixels.
    cut: single("clipShape", cutOf, 0) * box.height,
    shade: veil ? mix(alphaOf(from), alphaOf(to), share) : 0,
    ...(shadow ? { shadow } : {}),
  };
}
