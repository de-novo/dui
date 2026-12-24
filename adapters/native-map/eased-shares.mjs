// How far a value is on its way at a share of the time, by an easing of the model (source model §9).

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

/** The share of the way at a share of the time. */
export function eased(easing, share) {
  if (!easing || easing.kind === "linear") return easing?.points ? through(easing.points, share) : share;
  if (easing.kind === "cubicBezier") return cubic(easing.points, share);
  if (easing.kind === "bezierPath") return joined(easing.segments, share);
  if (easing.kind === "points") return through(easing.points, share);
  if (easing.kind === "halfCosine") return (1 - Math.cos(Math.PI * share)) / 2;
  if (easing.kind === "power") return share ** easing.exponent;
  if (easing.kind === "flipped") return 1 - eased(easing.easing, 1 - share);
  if (easing.kind === "sawtooth") return share >= 1 ? 1 : (share * easing.count) % 1;
  if (easing.kind === "cycle") return Math.sin(2 * Math.PI * easing.count * share);
  if (easing.kind === "elastic") return share <= 0 || share >= 1 ? Math.min(Math.max(share, 0), 1) : 1 - 2 ** (-10 * share) * Math.cos((2 * Math.PI * share) / easing.period);
  if (easing.kind === "interval") return eased(easing.easing, Math.min(Math.max((share - easing.start) / (easing.end - easing.start), 0), 1));
  if (easing.kind === "split") {
    const { at, first, second } = easing;
    return share < at ? at * eased(first, share / at) : at >= 1 ? 1 : at + (1 - at) * eased(second, (share - at) / (1 - at));
  }
  if (easing.kind === "steps") return share < 1 ? 0 : 1;
  throw new Error(`no such easing: ${easing.kind}`);
}
