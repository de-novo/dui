// Easing curves of the platforms as easings of the model (source model §9).
import { approximated } from "./motion-approximated.mjs";
import { pathDataSegments } from "./path-data.mjs";
import { catmullRom } from "./motion-splines.mjs";
import { argumentsOf, gap, isNode, isRecord, listOf, numberOf, own, ruleOf } from "./motion-table.mjs";

const LINEAR = { kind: "linear" };
const bezier = (points) => ({ kind: "cubicBezier", points });
/** The curve turned by half a turn, `1 − f(1 − t)`. */
export function flipped(easing) {
  if (easing.kind === "linear") return easing;
  return easing.kind === "flipped" ? easing.easing : { kind: "flipped", easing };
}
const split = (at, first, second) => ({ kind: "split", at, first, second });

/** Android's fling curve as a table that is read in straight lines: at each of `samples` even
 * shares of the time, the Bézier curve with the handles `handles` and the start `tension`, found
 * to `near` of that time by halving (AndroidFlingSpline.kt). */
function splineTable({ samples, handles: [one, two], tension, near }) {
  const along = (a, b, x, coef) => coef * ((1 - x) * a + x * b) + x ** 3;
  const points = Array.from({ length: samples }, (_, index) => {
    const time = index / samples;
    let [low, high, x, coef] = [0, 1, 0.5, 0.75];
    for (;;) {
      x = low + (high - low) / 2;
      coef = 3 * x * (1 - x);
      const found = along(one, two, x, coef);
      if (Math.abs(found - time) < near) break;
      if (found > time) high = x;
      else low = x;
    }
    return { input: time, output: along(tension, 1, x, coef) };
  });
  return { kind: "points", points: [...points, { input: 1, output: 1 }] };
}

/** A curve given for one end of the way at the end a platform asks for. */
const ENDS = {
  in: (curve) => curve,
  out: flipped,
  inOut: (curve) => split(0.5, curve, flipped(curve)),
};

/** The easing of a table entry: a name without numbers or one with its numbers. */
function written(entry) {
  if (typeof entry === "string") return { kind: entry };
  if (entry.open) gap(entry.open);
  if (entry.approximate) return tabled(written({ ...entry, approximate: undefined }), entry.approximate);
  const [[kind, value]] = Object.entries(entry).filter(([, given]) => given !== undefined);
  switch (kind) {
    case "bezier":
      return bezier(value);
    case "path":
      return { kind: "bezierPath", segments: value };
    case "power":
      return { kind: "power", exponent: value };
    case "elastic":
      return { kind: "elastic", period: value };
    case "cycle":
      return { kind: "cycle", count: value };
    case "flipped":
      return flipped(written(value));
    case "split":
      return split(value[0], written(value[1]), written(value[2]));
    default:
      return gap("The motion table has an unknown curve", kind);
  }
}

/** A Bézier curve or path of curves as the table of points that the platform reads instead. */
function tabled(easing, near) {
  if (easing.kind === "cubicBezier") return approximated([[...easing.points, 1, 1]], near);
  if (easing.kind === "bezierPath") return approximated(easing.segments, near);
  return gap("Only a curve of Bézier segments is read from a table", easing.kind);
}

// `controlPoint1.x` reads the member of an argument, `controlPoints.0` an item of a list.
const member = (values, path) =>
  path in values ? values[path] : path.split(".").reduce((value, key) => (value == null ? value : value[key]), values);

/** The segments of `android:pathData` of a path interpolator, which must go from (0, 0) to (1, 1)
 * in one contour without going back in time (PathInterpolator.initPath). */
function pathEasing(data, near) {
  if (typeof data !== "string") gap("The path data of the curve is not known");
  // A path without a first move starts at (0, 0).
  const all = pathDataSegments(data);
  const [first] = all;
  if (first?.kind === "move" && (first.x !== 0 || first.y !== 0)) gap("A path interpolator starts at (0, 0)");
  const rest = first?.kind === "move" ? all.slice(1) : all;
  let x = 0;
  const segments = rest.map((segment) => {
    const points = { line: ["x", "y"], quad: ["x1", "y1", "x", "y"], cubic: ["x1", "y1", "x2", "y2", "x", "y"] }[segment.kind];
    if (!points) gap("A path interpolator has one contour of lines and curves", segment.kind);
    if (segment.x < x) gap("A path interpolator does not go back in time");
    x = segment.x;
    return points.map((name) => segment[name]);
  });
  const end = segments.at(-1)?.slice(-2);
  if (end?.[0] !== 1 || end[1] !== 1) gap("A path interpolator ends at (1, 1)");
  return approximated(segments, near);
}

const CALLS = {
  spline: ({ rule }) => splineTable(rule),
  bezier({ points, numbers }) {
    return bezier(points.map(numbers));
  },
  // Two curves that meet at a point with one tangent.
  joined({ points, values, platform }) {
    const [a1, b1, midpoint, a2, b2] = points.map((name) => {
      const { dx, dy } = values[name] ?? {};
      return [numberOf(platform, dx, name), numberOf(platform, dy, name)];
    });
    return { kind: "bezierPath", segments: [[...a1, ...b1, ...midpoint], [...a2, ...b2, 1, 1]] };
  },
  flipped: ({ curve }) => flipped(curve("curve")),
  interval: ({ curve, numbers, rule }) => ({ kind: "interval", start: numbers(rule.start), end: numbers(rule.end), easing: curve("curve") }),
  split: ({ curve, numbers, rule }) => split(numbers(rule.at), curve("first"), curve("second")),
  sawtooth: ({ numbers, rule }) => ({ kind: "sawtooth", count: numbers(rule.count) }),
  // Off before the threshold, on from it.
  threshold({ numbers, rule }) {
    const at = numbers(rule.at);
    const points = [[0, 0], [at, 0], [at, 1], [1, 1]];
    return { kind: "points", points: points.map(([input, output]) => ({ input, output })) };
  },
  cycle: ({ numbers, rule }) => ({ kind: "cycle", count: numbers(rule.count) }),
  // One control point makes a quadratic curve, whose cubic form has both of its points two
  // thirds of the way to it.
  path({ points, values, numbers, rule }) {
    const [x1, y1, x2] = points;
    if (values[rule.data] !== undefined) return pathEasing(values[rule.data], rule.approximate);
    if (values[x2] !== undefined) return rule.approximate ? tabled(bezier(points.map(numbers)), rule.approximate) : bezier(points.map(numbers));
    const [x, y] = [numbers(x1), numbers(y1)];
    if (rule.approximate) return approximated([[x, y, 1, 1]], rule.approximate);
    return bezier([(2 * x) / 3, (2 * y) / 3, (2 * x + 1) / 3, (2 * y + 1) / 3]);
  },
  // The factor counts squares: 1 is the square of the time.
  squares: ({ rule, numbers }) => ENDS[rule.end]({ kind: "power", exponent: 2 * numbers(rule.factor) }),
  // `(t + 1) x³ − t x²`, which a Bézier curve with evenly spaced inputs is exactly.
  back({ rule, numbers }) {
    const tension = numbers(rule.tension) * (rule.extra ? numbers(rule.extra) : 1);
    return ENDS[rule.end](bezier([1 / 3, 0, 2 / 3, -tension / 3]));
  },
  // The model's curve swings around the end of the way.
  elastic: ({ rule, numbers }) => ENDS[rule.end](flipped({ kind: "elastic", period: numbers(rule.period) })),
  through({ rule, values, platform, numbers }) {
    const points = listOf(values, rule.through).map(({ dx, dy }) => [numberOf(platform, dx, "dx"), numberOf(platform, dy, "dy")]);
    return catmullRom(points, numbers(rule.tension));
  },
  easingMode({ rule, values, numbers }) {
    const curve = rule.power ? { kind: "power", exponent: numbers(rule.power) } : written(rule.curve);
    const mode = String(values.EasingMode).replace(/^.*\.?Ease/, "");
    const end = own(ENDS, mode.charAt(0).toLowerCase() + mode.slice(1)) ?? gap("The easing mode is not known", mode);
    return end(curve);
  },
};

/** The easing for a curve of the source: a name, a call with numbers, or four control points. */
export function curveOf(platform, value) {
  if (Array.isArray(value) && value.length === 4) return bezier(value.map((number) => numberOf(platform, number, "control point")));
  if (isRecord(value) && value.open) gap(value.open);
  const name = isNode(value) ? value.type : value;
  if (name === "linear") return LINEAR;
  const rule = typeof name === "string" ? ruleOf(platform, "curves", name) : undefined;
  if (!rule) gap("The curve is not known", typeof name === "string" ? name : undefined);
  if (!rule.call) return written(rule);
  const values = argumentsOf(rule, value.arguments);
  const label = own(values, rule.named);
  if (label !== undefined) return curveOf(platform, label);
  return CALLS[rule.call]({
    platform,
    rule,
    values,
    points: rule.points,
    numbers: (path) => numberOf(platform, member(values, path), path),
    curve: (field) => curveOf(platform, values[rule[field]] ?? rule[field]),
  });
}
