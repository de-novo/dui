type Data = Record<string, any>;
import { paint } from "./rust.mts";
// The sparkling ink of a press: a soft circle of light that grows from the finger to the middle
// of the control, with glitter in its rim (the `ripple` paint of the model). The circle and
// its glitter fade at different times, so each is a node of its own under the content.
import { curveOf, COVERING } from "./motion-solvers.mts";
import { argumentsOf, gap } from "./motion-table.mts";

const px = (value: any) => ({ value, unit: "px" });
/** Half of the diagonal of a box: a circle in percent counts from the diagonal by √2. */
const halves = (count: number) => ({ value: 100 * Math.SQRT1_2 * count, unit: "percent" });
const number = (value: any) => ({ kind: "number", value });
/** Numbers of the source have few digits; more are left over from the arithmetic. */
const plain = paint.ink_round;
function parted([x1, y1, x2, y2]: any) {
  const [at, ...points] = paint.split(x1, y1, x2, y2);
  const curve = (points: any) => ({ kind: "cubicBezier", points });
  return { at, before: curve(points.slice(0, 4)), after: curve(points.slice(4)) };
}

/** Comes, stays and goes in times that count by their weights. */
function shown(weights: any) {
  const all = weights.reduce((sum: any, weight: any) => sum + weight, 0);
  const at = [0, weights[0], weights[0] + weights[1], all].map((weight: any) =>
    plain(weight / all),
  );
  const keyframes = at.map((offset: any, index: number) => ({
    offset,
    value: number(index === 1 || index === 2 ? 1 : 0),
  }));
  return { property: "opacity", keyframes };
}

/** The keyframes of a paint: the circle grows for a share of the time and is in the middle of
 * the control when it is half grown. */
function growth(platform: string, { share, curve }: Data, paint: any) {
  const { points } = curveOf(platform, curve);
  const { at, before, after } = parted(points);
  const frame = (offset: any, grown: any, easing?: any) => ({
    offset: plain(offset),
    value: { kind: "fillLayers", layers: [{ paint: paint(grown) }] },
    ...(easing ? { easing } : {}),
  });
  return {
    property: "fillLayers",
    keyframes: [frame(0, 0, before), frame(share * at, 0.5, after), frame(share, 1), frame(1, 1)],
  };
}

/** The animations of the ink of a rule. `press.at` is where the finger is, in pixels from the
 * middle. A finger that stays changes nothing. */
export function sparkleMotion(
  platform: string,
  rule: Data,
  given: any,
  { press = {}, trigger = { kind: "gesture" } }: Data,
) {
  const values = argumentsOf(rule, given);
  const { sparkle } = rule;
  const known = (name: string) => values[name] ?? gap("A motion value is not known", name);
  const color = known(sparkle.color);
  if (values[sparkle.cut] !== true)
    gap("Sparkling ink that its control does not cut off goes past the box its noise counts from");
  if (!press.at) gap("The place of the press is known only in playback");
  const { glitter } = sparkle;
  const radius = values[sparkle.radius];
  const reach = (count: number) =>
    radius === undefined ? halves(sparkle.reach * count) : px(radius * sparkle.reach * count);
  // The circle is in the middle once it is half grown.
  const place = (grown: any) => (offset: any) => ({
    alignment: 0.5,
    offset: px(grown < 0.5 ? offset * (1 - 2 * grown) : 0),
  });
  const ripple = (grown: any) => {
    const [x, y] = press.at.map(place(grown));
    return { kind: "ripple", center: { x, y }, radius: reach(grown), softness: sparkle.softness };
  };
  const { shows, thickness, grain, ...light } = glitter;
  const grains = (grown: any) => ({
    ...light,
    thickness: reach(thickness),
    grain: px(grain),
    phase: known(sparkle.seed) + grown,
  });
  const corner = values[sparkle.corner];
  const style = [
    ...COVERING,
    ...(corner
      ? [{ property: "borderRadius", value: { kind: "length", value: corner, unit: "px" } }]
      : []),
    { property: "opacity", value: number(0) },
  ];
  const layer = (id: any, weights: any, paint: any) => ({
    trigger,
    part: { id, place: "under", style },
    timing: { durationMs: sparkle.ms },
    tracks: [growth(platform, sparkle.grows, paint), shown(weights)],
  });
  return [
    layer("splash", sparkle.shows, (grown: any) => ({ ...ripple(grown), color })),
    layer("splash-glitter", shows, (grown: any) => ({ ...ripple(grown), glitter: grains(grown) })),
  ];
}
