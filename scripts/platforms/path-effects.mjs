// Path effects of a paint (Compose and Android `PathEffect`): the outline a stroke follows,
// changed before it is drawn. The recorder writes a paint's `pathEffect` as
//   { kind: dash, intervals, phase } | { kind: corner, radius }
//   { kind: stamped, shape: <path>, advance, phase, style: translate | rotate | morph }
//   { kind: chain, outer, inner }          `outer` works on what `inner` made
// Compose documents what they are for, not their curves. Measured with Compose
// Multiplatform 1.13 (rules/controls/measured/compose-drawing.v1.json):
//   - a corner of the radius r starts r before the corner and ends r after it, or halfway
//     along a line shorter than 2r, as a quadratic curve whose control point is the corner.
//     Only lines are cut; a curve after a line starts where the line now ends;
//   - stamps stand at `advance` steps from the start of every contour. A phase moves them
//     back along it, so the first one stands at -phase, brought into 0 to `advance`; the
//     last one starts before the end of the contour;
//   - translate puts the origin of the stamp on the line, rotate also turns the stamp about
//     it by the direction there, and morph maps every x of the stamp onto the length along
//     the line and every y onto the distance from it, up to the end of the contour;
//   - stamps are filled, whatever the style of the paint.
import {
  flattenSegments,
  measured,
  pointAt,
  segmentsOf,
  subpaths,
  tAtLength,
  trimSegments,
} from "../../adapters/native-map/path-geometry.mjs";

const MOST_STAMPS = 4096;
/** The parts a line of a morphed stamp is bent in. */
const BENDS = 8;

const mod = (value, by) => ((value % by) + by) % by;

/** The cut of a line at each end: `radius` along it, or half of a line that is too short. */
function cut(from, to, radius) {
  const length = Math.hypot(to.x - from.x, to.y - from.y);
  const share = length <= 2 * radius ? 0.5 : radius / length;
  return {
    whole: share === 0.5,
    x: (to.x - from.x) * share,
    y: (to.y - from.y) * share,
  };
}

const quad = (corner, step) => ({
  kind: "quad",
  x1: corner.x,
  y1: corner.y,
  x: corner.x + step.x,
  y: corner.y + step.y,
});

/** The outline with the corners between its lines rounded. */
export function cornerSegments(segments, radius) {
  if (!(radius > 0)) return segments;
  const paths = subpaths(segments).map((path) => {
    const entries = measured(path).filter(({ length }) => length > 0);
    if (!entries.length) return path;
    const parts = [];
    let { start } = path;
    let first;
    for (const [index, { from, part }] of entries.entries()) {
      if (part.kind !== "line") {
        parts.push(part);
        continue;
      }
      const step = cut(from, part, radius);
      if (index === 0) {
        first = step;
        if (path.closed) start = { x: from.x + step.x, y: from.y + step.y };
        else
          parts.push({ kind: "line", x: from.x + step.x, y: from.y + step.y });
      } else parts.push(quad(from, step));
      if (!step.whole)
        parts.push({ kind: "line", x: part.x - step.x, y: part.y - step.y });
    }
    const last = entries.at(-1).part;
    if (path.closed && first) parts.push(quad(last, first));
    else if (last.kind === "line")
      parts.push({ kind: "line", x: last.x, y: last.y });
    return { start, parts, closed: path.closed };
  });
  return segmentsOf(paths);
}

/** The point of a contour at a length along it, and the direction there. */
function placeAt(entries, along) {
  let rest = Math.max(0, along);
  let entry = entries[0];
  for (entry of entries) {
    if (rest <= entry.length) break;
    rest -= entry.length;
  }
  const { from, part, length } = entry;
  const t = tAtLength(from, part, Math.min(rest, length), length);
  const [a, b] = [Math.max(0, t - 1e-4), Math.min(1, t + 1e-4)].map((at) =>
    pointAt(from, part, at),
  );
  const run = Math.hypot(b.x - a.x, b.y - a.y);
  return {
    ...pointAt(from, part, t),
    cos: (b.x - a.x) / run,
    sin: (b.y - a.y) / run,
  };
}

/** Every point of a segment moved by `map`. */
const mapped = (segments, map) =>
  segments.map((segment) => {
    const out = { kind: segment.kind };
    for (const [x, y] of [
      ["x1", "y1"],
      ["x2", "y2"],
      ["x", "y"],
    ])
      if (segment[x] !== undefined)
        [out[x], out[y]] = map(segment[x], segment[y]);
    return out;
  });

/** The stamp as short lines, which a morph can bend. */
function bendable(shape) {
  const paths = subpaths(flattenSegments(shape, 0.05)).map((path) => {
    const parts = measured(path).flatMap(({ from, part }) =>
      Array.from({ length: BENDS }, (_, at) => ({
        kind: "line",
        ...pointAt(from, part, (at + 1) / BENDS),
      })),
    );
    return { ...path, parts };
  });
  return segmentsOf(paths);
}

/** One stamp at a length along a contour. */
function stampAt(shape, style, entries, along) {
  if (style === "morph")
    return mapped(shape, (x, y) => {
      const at = placeAt(entries, along + x);
      return [at.x - y * at.sin, at.y + y * at.cos];
    });
  const { x, y, cos, sin } = placeAt(entries, along);
  return style === "rotate"
    ? mapped(shape, (a, b) => [x + a * cos - b * sin, y + a * sin + b * cos])
    : mapped(shape, (a, b) => [x + a, y + b]);
}

/** The stamps along an outline, or the reason they are not drawn. */
export function stampedSegments(
  segments,
  shape,
  { advance, phase = 0, style },
) {
  if (!(advance > 0)) return "stamps without an advance are not drawn";
  if (!["translate", "rotate", "morph"].includes(style))
    return `the stamp style ${style} is not modeled`;
  const own = segmentsOf(subpaths(shape));
  const stamp = style === "morph" ? bendable(own) : own;
  const out = [];
  let count = 0;
  for (const path of subpaths(segments)) {
    const entries = measured(path).filter(({ length }) => length > 0);
    const whole = entries.reduce((sum, { length }) => sum + length, 0);
    for (let at = mod(-phase, advance); at < whole; at += advance) {
      count += 1;
      if (count > MOST_STAMPS)
        return `more than ${MOST_STAMPS} stamps are not drawn`;
      out.push(...stampAt(stamp, style, entries, at));
    }
  }
  return out;
}

/** The outline cut into its dashes. */
function dashedSegments(segments, { intervals, phase = 0 }) {
  const cycle = intervals.reduce((sum, length) => sum + length, 0);
  if (!(cycle > 0)) return segments;
  return subpaths(segments).flatMap((path) => {
    const whole = measured(path).reduce((sum, { length }) => sum + length, 0);
    if (!(whole > 0) || whole / cycle > MOST_STAMPS) return [];
    const own = segmentsOf([path]);
    const out = [];
    for (let at = -mod(phase, cycle); at < whole;)
      for (const [index, length] of intervals.entries()) {
        if (index % 2 === 0 && at + length > 0 && at < whole)
          out.push(...trimSegments(own, at / whole, (at + length) / whole));
        at += length;
      }
    return out;
  });
}

/**
 * What a path effect makes of an outline: `{ segments }`, with `filled` once stamps replaced
 * the line and `dash` while a dash is still the stroke's own, or the reason there is none.
 * `pathOf` reads the recorded path of a stamp.
 */
export function effectOf(segments, effect, pathOf) {
  switch (effect?.kind) {
    case "dash":
      return { segments, dash: effect };
    case "corner":
      return { segments: cornerSegments(segments, effect.radius) };
    case "stamped": {
      const shape = pathOf(effect.shape);
      if (typeof shape === "string") return shape;
      const stamps = stampedSegments(segments, shape.path.segments, effect);
      return typeof stamps === "string"
        ? stamps
        : { segments: stamps, filled: true };
    }
    case "chain": {
      const inner = effectOf(segments, effect.inner, pathOf);
      if (typeof inner === "string") return inner;
      const line = inner.dash
        ? dashedSegments(inner.segments, inner.dash)
        : inner.segments;
      const outer = effectOf(line, effect.outer, pathOf);
      return typeof outer === "string"
        ? outer
        : { ...outer, ...(inner.filled ? { filled: true } : {}) };
    }
    default:
      return `the path effect ${effect?.kind} is not modeled`;
  }
}
