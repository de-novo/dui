type Data = Record<string, any>;
// How far a value is on its way at a share of the time, by an easing of the model (source model §9).

import { play } from "./rust.mts";
function cubic([x1, y1, x2, y2]: any, share: number) {
  return play.cubic(x1, y1, x2, y2, share);
}
function through(points: any, share: number) {
  const next = points.findIndex(({ input }: Data) => input > share);
  if (next < 1) return points.at(next === 0 ? 0 : -1).output;
  const [from, to] = [points[next - 1], points[next]];
  return play.mix(from.output, to.output, play.fraction(share, from.input, to.input));
}

/** Joined Bézier curves, each `[x1, y1, x2, y2, x, y]`. */
function joined(segments: any, share: number) {
  const at = segments.findIndex((segment: any) => share <= segment[4]);
  const [x0, y0] = at > 0 ? segments[at - 1].slice(4) : [0, 0];
  const [x1, y1, x2, y2, x, y] = segments[at];
  return play.path(x0, y0, x1, y1, x2, y2, x, y, share);
}

/** The share of the way at a share of the time. */
export function eased(easing: any, share: number): number {
  if (!easing || easing.kind === "linear")
    return easing?.points ? through(easing.points, share) : share;
  if (easing.kind === "cubicBezier") return cubic(easing.points, share);
  if (easing.kind === "bezierPath") return joined(easing.segments, share);
  if (easing.kind === "points") return through(easing.points, share);
  if (easing.kind === "halfCosine") return play.cosine(share);
  if (easing.kind === "power") return play.power(share, easing.exponent);
  if (easing.kind === "flipped") return play.flip(eased(easing.easing, play.flip(share)));
  if (easing.kind === "sawtooth") return play.teeth(share, easing.count);
  if (easing.kind === "cycle") return play.cycle(share, easing.count);
  if (easing.kind === "elastic") return play.elastic(share, easing.period);
  if (easing.kind === "interval")
    return eased(easing.easing, play.interval(share, easing.start, easing.end));
  if (easing.kind === "split") {
    const { at, first, second } = easing;
    return share < at
      ? play.split(eased(first, play.fraction(share, 0, at)), at, true)
      : at >= 1
        ? 1
        : play.split(eased(second, play.fraction(share, at, 1)), at, false);
  }
  if (easing.kind === "steps") return share < 1 ? 0 : 1;
  throw new Error(`no such easing: ${easing.kind}`);
}
