// Path geometry on the model's path segments (docs/en/source-model.md, Drawings): the
// outlines that platform path calls compute from other outlines and that a drawing then
// paints. Reversing, trimming to a part of the length and flattening into lines change
// the outline itself, so they are computed here as pure functions; boolean combinations
// and stroke outlines are painted from their operands instead (drawing.mjs).
//
// Arcs (Canvas 2D `ellipse()` semantics, the model's arc segment) become cubic Béziers of
// at most a quarter turn each first; the largest distance of such a cubic from its
// circle is 2.7e-4 of the radius, far below a device pixel at drawing sizes.

const TURN = 2 * Math.PI;

const point = (x, y) => ({ x, y });

/** The swept angle of a model arc, as Canvas 2D `ellipse()` reads start, end and direction. */
export function arcSweep({ start, end, counterclockwise }) {
  const sweep = end - start;
  if (!counterclockwise) {
    if (sweep >= TURN) return TURN;
    const turned = sweep % TURN;
    return turned < 0 ? turned + TURN : turned;
  }
  if (-sweep >= TURN) return -TURN;
  const turned = sweep % TURN;
  return turned > 0 ? turned - TURN : turned;
}

/** The cubics of an arc, as parts that start at the arc's start point. */
function arcCubics(arc) {
  const sweep = arcSweep(arc);
  const pieces = Math.max(1, Math.ceil(Math.abs(sweep) / (Math.PI / 2) - 1e-9));
  const step = sweep / pieces;
  const k = (4 / 3) * Math.tan(step / 4);
  const rotation = arc.rotation ?? 0;
  const [cos, sin] = [Math.cos(rotation), Math.sin(rotation)];
  const at = (x, y) =>
    point(
      arc.cx + cos * arc.rx * x - sin * arc.ry * y,
      arc.cy + sin * arc.rx * x + cos * arc.ry * y,
    );
  const parts = [];
  for (let index = 0; index < pieces; index += 1) {
    const a = arc.start + index * step;
    const b = a + step;
    const c1 = at(Math.cos(a) - k * Math.sin(a), Math.sin(a) + k * Math.cos(a));
    const c2 = at(Math.cos(b) + k * Math.sin(b), Math.sin(b) - k * Math.cos(b));
    const end = at(Math.cos(b), Math.sin(b));
    parts.push({
      kind: "cubic",
      x1: c1.x,
      y1: c1.y,
      x2: c2.x,
      y2: c2.y,
      x: end.x,
      y: end.y,
    });
  }
  return { from: at(Math.cos(arc.start), Math.sin(arc.start)), parts };
}

/**
 * The subpaths of model segments: a start point, its parts (lines, quadratic and cubic
 * curves, each ending at its own point) and whether it is closed.
 */
export function subpaths(segments) {
  const out = [];
  let current;
  let pen = point(0, 0);
  const open = (at) => {
    current = { start: at, parts: [], closed: false };
    out.push(current);
  };
  for (const s of segments) {
    if (s.kind === "move") {
      pen = point(s.x, s.y);
      open(pen);
      continue;
    }
    if (s.kind === "close") {
      if (current) {
        current.closed = true;
        pen = current.start;
        current = undefined;
      }
      continue;
    }
    if (s.kind === "arc") {
      const { from, parts } = arcCubics(s);
      if (!current) open(from);
      else if (from.x !== pen.x || from.y !== pen.y)
        current.parts.push({ kind: "line", x: from.x, y: from.y });
      current.parts.push(...parts);
    } else {
      if (!current) open(pen);
      current.parts.push({ ...s });
    }
    const last = current.parts[current.parts.length - 1];
    pen = point(last.x, last.y);
  }
  return out;
}

/** Model segments of subpaths. */
export function segmentsOf(paths) {
  return paths.flatMap(({ start, parts, closed }) => [
    { kind: "move", x: start.x, y: start.y },
    ...parts.map((part) => ({ ...part })),
    ...(closed ? [{ kind: "close" }] : []),
  ]);
}

/**
 * The same outline drawn the other way: each subpath from its end to its start, the
 * subpaths in reverse order. A closed subpath starts where it ended.
 */
export function reverseSegments(segments) {
  const paths = subpaths(segments).map(({ start, parts, closed }) => {
    const points = [start, ...parts.map((part) => point(part.x, part.y))];
    const reversed = parts
      .map((part, index) => {
        const to = points[index];
        if (part.kind === "line") return { kind: "line", x: to.x, y: to.y };
        if (part.kind === "quad")
          return { kind: "quad", x1: part.x1, y1: part.y1, x: to.x, y: to.y };
        return {
          kind: "cubic",
          x1: part.x2,
          y1: part.y2,
          x2: part.x1,
          y2: part.y1,
          x: to.x,
          y: to.y,
        };
      })
      .reverse();
    return { start: points[points.length - 1], parts: reversed, closed };
  });
  return segmentsOf(paths.reverse());
}

/** The point at `t` of a part that starts at `from`. */
export function pointAt(from, part, t) {
  const u = 1 - t;
  if (part.kind === "line")
    return point(
      from.x + t * (part.x - from.x),
      from.y + t * (part.y - from.y),
    );
  if (part.kind === "quad")
    return point(
      u * u * from.x + 2 * u * t * part.x1 + t * t * part.x,
      u * u * from.y + 2 * u * t * part.y1 + t * t * part.y,
    );
  const at = (a, b, c, d) =>
    u * u * u * a + 3 * u * u * t * b + 3 * u * t * t * c + t * t * t * d;
  return point(
    at(from.x, part.x1, part.x2, part.x),
    at(from.y, part.y1, part.y2, part.y),
  );
}

// Gauss-Legendre nodes and weights on [-1, 1], eight points.
const NODES = [
  [0.1834346424956498, 0.362683783378362],
  [0.525532409916329, 0.3137066458778873],
  [0.7966664774136267, 0.2223810344533745],
  [0.9602898564975363, 0.1012285362903763],
];

/** The speed of a part at `t`. */
function speed(from, part, t) {
  const u = 1 - t;
  let dx;
  let dy;
  if (part.kind === "line") [dx, dy] = [part.x - from.x, part.y - from.y];
  else if (part.kind === "quad") {
    dx = 2 * u * (part.x1 - from.x) + 2 * t * (part.x - part.x1);
    dy = 2 * u * (part.y1 - from.y) + 2 * t * (part.y - part.y1);
  } else {
    dx =
      3 * u * u * (part.x1 - from.x) +
      6 * u * t * (part.x2 - part.x1) +
      3 * t * t * (part.x - part.x2);
    dy =
      3 * u * u * (part.y1 - from.y) +
      6 * u * t * (part.y2 - part.y1) +
      3 * t * t * (part.y - part.y2);
  }
  return Math.hypot(dx, dy);
}

/** The length of a part from `t = 0` to `t = to`, in 16 Gauss-Legendre intervals. */
function lengthTo(from, part, to = 1) {
  if (part.kind === "line")
    return to * Math.hypot(part.x - from.x, part.y - from.y);
  const intervals = 16;
  let total = 0;
  for (let index = 0; index < intervals; index += 1) {
    const a = (index / intervals) * to;
    const b = ((index + 1) / intervals) * to;
    const [mid, half] = [(a + b) / 2, (b - a) / 2];
    for (const [x, w] of NODES)
      total +=
        w *
        half *
        (speed(from, part, mid - half * x) + speed(from, part, mid + half * x));
  }
  return total;
}

/** The `t` at which a part has run `length`, by bisection. */
export function tAtLength(from, part, length, whole) {
  if (part.kind === "line" || whole === 0)
    return whole === 0 ? 0 : length / whole;
  let [low, high] = [0, 1];
  for (let step = 0; step < 40; step += 1) {
    const mid = (low + high) / 2;
    if (lengthTo(from, part, mid) < length) low = mid;
    else high = mid;
  }
  return (low + high) / 2;
}

/** The part between `a` and `b` (0 ≤ a ≤ b ≤ 1) of a part that starts at `from`. */
function partBetween(from, part, a, b) {
  const start = pointAt(from, part, a);
  const end = pointAt(from, part, b);
  if (part.kind === "line")
    return { start, part: { kind: "line", x: end.x, y: end.y } };
  // The control points of a piece of a Bézier curve: blossoms of the curve at a and b.
  const span = b - a;
  if (part.kind === "quad") {
    const d = (k) => {
      const u = 1 - a;
      const p = [from[k], part[`${k}1`], part[k]];
      const d0 = 2 * (p[1] - p[0]) * u + 2 * (p[2] - p[1]) * a;
      return start[k] + (d0 * span) / 2;
    };
    return {
      start,
      part: { kind: "quad", x1: d("x"), y1: d("y"), x: end.x, y: end.y },
    };
  }
  const derivative = (t, k) => {
    const u = 1 - t;
    const p = [from[k], part[`${k}1`], part[`${k}2`], part[k]];
    return (
      3 * u * u * (p[1] - p[0]) +
      6 * u * t * (p[2] - p[1]) +
      3 * t * t * (p[3] - p[2])
    );
  };
  const c = (k) => [
    start[k] + (derivative(a, k) * span) / 3,
    end[k] - (derivative(b, k) * span) / 3,
  ];
  const [x1, x2] = c("x");
  const [y1, y2] = c("y");
  return { start, part: { kind: "cubic", x1, y1, x2, y2, x: end.x, y: end.y } };
}

/** The parts of a subpath with the closing line written out, each with its start and length. */
export function measured({ start, parts, closed }) {
  const all = [...parts];
  const last = all.length ? all[all.length - 1] : start;
  if (closed && (last.x !== start.x || last.y !== start.y))
    all.push({ kind: "line", x: start.x, y: start.y });
  let from = start;
  return all.map((part) => {
    const entry = { from, part, length: lengthTo(from, part) };
    from = point(part.x, part.y);
    return entry;
  });
}

/** The length of the outline, all subpaths together. */
export function pathLength(segments) {
  return subpaths(segments)
    .flatMap(measured)
    .reduce((sum, entry) => sum + entry.length, 0);
}

/** The number of subpaths that have a length. */
export function contourCount(segments) {
  return subpaths(segments).filter((path) =>
    measured(path).some((e) => e.length > 0),
  ).length;
}

/**
 * The part of the outline between the fractions `from` and `to` of its length, all
 * subpaths in order (SwiftUI `trimmedPath(from:to:)`; Compose and Android trim a single
 * contour the same way). The result is open unless a closed subpath is kept whole.
 */
export function trimSegments(segments, from, to) {
  const [a0, b0] = [
    Math.max(0, Math.min(1, from)),
    Math.max(0, Math.min(1, to)),
  ];
  if (!(b0 > a0)) return [];
  const paths = subpaths(segments);
  const total = pathLength(segments);
  const [a, b] = [a0 * total, b0 * total];
  const out = [];
  let travelled = 0;
  for (const path of paths) {
    const entries = measured(path);
    const length = entries.reduce((sum, entry) => sum + entry.length, 0);
    const [begin, end] = [travelled, travelled + length];
    travelled = end;
    if (end <= a || begin >= b || length === 0) continue;
    if (begin >= a && end <= b) {
      out.push(path);
      continue;
    }
    let kept;
    let at = begin;
    for (const entry of entries) {
      const [lo, hi] = [at, at + entry.length];
      at = hi;
      if (hi <= a || lo >= b || entry.length === 0) continue;
      const ta = tAtLength(
        entry.from,
        entry.part,
        Math.max(0, a - lo),
        entry.length,
      );
      const tb = tAtLength(
        entry.from,
        entry.part,
        Math.min(entry.length, b - lo),
        entry.length,
      );
      const piece = partBetween(entry.from, entry.part, ta, tb);
      if (!kept) kept = { start: piece.start, parts: [], closed: false };
      kept.parts.push(piece.part);
    }
    if (kept) out.push(kept);
  }
  return segmentsOf(out);
}

/**
 * The outline with its curves replaced by lines no farther than `flatness` from them
 * (AppKit `bezierPathByFlatteningPath`; its default flatness is 0.6).
 */
export function flattenSegments(segments, flatness = 0.6) {
  const paths = subpaths(segments).map(({ start, parts, closed }) => {
    const lines = [];
    let from = start;
    for (const part of parts) {
      if (part.kind === "line") lines.push({ ...part });
      else {
        // The distance of a chord from a curve falls with the square of the steps.
        const reach =
          part.kind === "quad"
            ? Math.hypot(
                from.x - 2 * part.x1 + part.x,
                from.y - 2 * part.y1 + part.y,
              ) / 4
            : (3 / 4) *
              Math.max(
                Math.hypot(
                  from.x - 2 * part.x1 + part.x2,
                  from.y - 2 * part.y1 + part.y2,
                ),
                Math.hypot(
                  part.x1 - 2 * part.x2 + part.x,
                  part.y1 - 2 * part.y2 + part.y,
                ),
              );
        const steps = Math.max(
          1,
          Math.ceil(Math.sqrt(reach / Math.max(flatness, 1e-3))),
        );
        for (let index = 1; index <= steps; index += 1) {
          const at = pointAt(from, part, index / steps);
          lines.push({ kind: "line", x: at.x, y: at.y });
        }
      }
      from = point(part.x, part.y);
    }
    return { start, parts: lines, closed };
  });
  return segmentsOf(paths);
}
