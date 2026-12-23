// The sparkling ink of a press: a soft circle of light that grows from the finger to the middle
// of the control, with glitter in its rim (the `ripple` paint of the model). The circle and
// its glitter fade at different times, so each is a node of its own under the content.
import { curveOf } from "./motion-curves.mjs";
import { argumentsOf, gap } from "./motion-table.mjs";
import { COVERING } from "./motion-veils.mjs";

const px = (value) => ({ value, unit: "px" });
/** Half of the diagonal of a box: a circle in percent counts from the diagonal by √2. */
const halves = (count) => ({ value: 100 * Math.SQRT1_2 * count, unit: "percent" });
const number = (value) => ({ kind: "number", value });
/** Numbers of the source have few digits; more are left over from the arithmetic. */
const plain = (value) => Math.round(value * 1e12) / 1e12;

/** The two parts of a curve before and after the time at which it reaches `level`. */
function parted([x1, y1, x2, y2], level) {
  const along = (a, b, t) => 3 * (1 - t) ** 2 * t * a + 3 * (1 - t) * t * t * b + t ** 3;
  let [low, high] = [0, 1];
  while (high - low > 1e-15) {
    const middle = (low + high) / 2;
    if (middle === low || middle === high) break;
    if (along(y1, y2, middle) < level) low = middle;
    else high = middle;
  }
  const between = (a, b) => a + (b - a) * low;
  const axis = (first, second) => {
    const [start, inner, end] = [between(0, first), between(first, second), between(second, 1)];
    const [left, right] = [between(start, inner), between(inner, end)];
    const point = between(left, right);
    const from = (value) => (value - point) / (1 - point);
    return { point, before: [start / point, left / point], after: [from(right), from(end)] };
  };
  const [x, y] = [axis(x1, x2), axis(y1, y2)];
  const curve = (part) => ({ kind: "cubicBezier", points: [x[part][0], y[part][0], x[part][1], y[part][1]].map(plain) });
  return { at: x.point, before: curve("before"), after: curve("after") };
}

/** Comes, stays and goes in times that count by their weights. */
function shown(weights) {
  const all = weights.reduce((sum, weight) => sum + weight, 0);
  const at = [0, weights[0], weights[0] + weights[1], all].map((weight) => plain(weight / all));
  const keyframes = at.map((offset, index) => ({ offset, value: number(index === 1 || index === 2 ? 1 : 0) }));
  return { property: "opacity", keyframes };
}

/** The keyframes of a paint: the circle grows for a share of the time and is in the middle of
 * the control when it is half grown. */
function growth(platform, { share, curve }, paint) {
  const { points } = curveOf(platform, curve);
  const { at, before, after } = parted(points, 0.5);
  const frame = (offset, grown, easing) => ({ offset: plain(offset), value: { kind: "fillLayers", layers: [{ paint: paint(grown) }] }, ...(easing ? { easing } : {}) });
  return { property: "fillLayers", keyframes: [frame(0, 0, before), frame(share * at, 0.5, after), frame(share, 1), frame(1, 1)] };
}

/** The animations of the ink of a rule. `press.at` is where the finger is, in pixels from the
 * middle. A finger that stays changes nothing. */
export function sparkleMotion(platform, rule, given, { press = {}, trigger = { kind: "gesture" } }) {
  const values = argumentsOf(rule, given);
  const { sparkle } = rule;
  const known = (name) => values[name] ?? gap("A motion value is not known", name);
  const color = known(sparkle.color);
  if (values[sparkle.cut] !== true) gap("Sparkling ink that its control does not cut off goes past the box its noise counts from");
  if (!press.at) gap("The place of the press is known only in playback");
  const { glitter } = sparkle;
  const radius = values[sparkle.radius];
  const reach = (count) => (radius === undefined ? halves(sparkle.reach * count) : px(radius * sparkle.reach * count));
  // The circle is in the middle once it is half grown.
  const place = (grown) => (offset) => ({ alignment: 0.5, offset: px(grown < 0.5 ? offset * (1 - 2 * grown) : 0) });
  const ripple = (grown) => {
    const [x, y] = press.at.map(place(grown));
    return { kind: "ripple", center: { x, y }, radius: reach(grown), softness: sparkle.softness };
  };
  const { shows, thickness, grain, ...light } = glitter;
  const grains = (grown) => ({ ...light, thickness: reach(thickness), grain: px(grain), phase: known(sparkle.seed) + grown });
  const corner = values[sparkle.corner];
  const style = [
    ...COVERING,
    ...(corner ? [{ property: "borderRadius", value: { kind: "length", value: corner, unit: "px" } }] : []),
    { property: "opacity", value: number(0) },
  ];
  const layer = (id, weights, paint) => ({
    trigger,
    part: { id, place: "under", style },
    timing: { durationMs: sparkle.ms },
    tracks: [growth(platform, sparkle.grows, paint), shown(weights)],
  });
  return [
    layer("splash", sparkle.shows, (grown) => ({ ...ripple(grown), color })),
    layer("splash-glitter", shows, (grown) => ({ ...ripple(grown), glitter: grains(grown) })),
  ];
}
