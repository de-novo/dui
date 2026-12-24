// The vertices and corner radii of the polygons of Compose's foundation library, laid out in a box
// of `width` by `height`. What the reference leaves open, the first vertex, the base of a share and the way
// around a pill, comes from outlines of the library itself: rules/input/material-shapes.v1.json.
import { hasOnly } from "./native-shapes.mjs";

const MAX_VERTICES = 256;
const between = (from, to, at) => from + (to - from) * at;

/** Every second vertex on the outer line, from three o'clock clockwise as the screen shows it. */
function star({ count, innerRadius }, { width, height }) {
  const radius = Math.min(width, height) / 2;
  return Array.from({ length: 2 * count }, (_, at) => {
    const reach = at % 2 ? radius * innerRadius : radius;
    const angle = (Math.PI * at) / count;
    return { x: width / 2 + reach * Math.cos(angle), y: height / 2 + reach * Math.sin(angle) };
  });
}

/** A star around a pill. The vertices keep one distance on a pill between the outer and the inner. */
function pillStar({ count, innerRadius, vertexSpacing, startLocation }, { width, height }) {
  const radius = Math.min(width, height) / 2;
  const [flat, high] = [Math.max(width - height, 0), Math.max(height - width, 0)];
  const quarter = (Math.PI / 2) * radius * between(innerRadius, 1, vertexSpacing);
  // From the middle of the right side: the straight runs and the four turns between them.
  const runs = [
    [high / 2, 1, 1, 0], [quarter, 1, 1, "turn"], [flat, 1, 1, 1], [quarter, -1, 1, "turn"], [high, -1, 1, 2],
    [quarter, -1, -1, "turn"], [flat, -1, -1, 3], [quarter, 1, -1, "turn"], [high / 2, 1, -1, 4],
  ];
  const total = runs.reduce((sum, [length]) => sum + length, 0);
  const place = (distance, reach) => {
    let left = distance;
    let turned = 0;
    for (const [length, right, below, side] of runs) {
      if (left > length && side !== 4) {
        left -= length;
        if (side === "turn") turned += 1;
        continue;
      }
      const middle = { x: width / 2 + (right * flat) / 2, y: height / 2 + (below * high) / 2 };
      if (side === "turn") {
        const angle = (Math.PI / 2) * (turned + left / length);
        return { x: middle.x + reach * Math.cos(angle), y: middle.y + reach * Math.sin(angle) };
      }
      if (side === 0) return { x: middle.x + reach, y: height / 2 + left };
      if (side === 1) return { x: middle.x - left, y: middle.y + reach };
      if (side === 2) return { x: middle.x - reach, y: middle.y - left };
      if (side === 3) return { x: middle.x + left, y: middle.y - reach };
      return { x: middle.x + reach, y: middle.y + left };
    }
  };
  return Array.from({ length: 2 * count }, (_, at) => {
    const distance = ((startLocation + at / (2 * count)) % 1) * total;
    return place(distance, at % 2 ? radius * innerRadius : radius);
  });
}

// A polygon has three corners at least, a star two points.
const isCount = (value, factory) => Number.isInteger(value) && value >= (factory === "regularPolygon" ? 3 : 2) && value <= MAX_VERTICES / 2;
const isShare = (value) => Number.isFinite(value) && value > 0 && value < 1;

/** The radius of a circular corner: a length, or a share of `base`. Undefined for flanking curves. */
export function cornerRadius(rounding, base) {
  if (rounding === "Unrounded" || rounding === undefined || rounding === null) return 0;
  if (!hasOnly(rounding, ["radius", "smoothing"]) || (rounding.smoothing ?? 0) !== 0) return;
  const { value, unit } = rounding.radius ?? {};
  if (!Number.isFinite(value) || value < 0) return;
  if (unit === "fraction") return value * base;
  return unit === "dp" ? value : undefined;
}

/** The vertices of a factory polygon in a box, with the radius of each. Undefined for another value. */
export function factoryPolygon(value, size) {
  const { factory, count, innerRadius = 0.5, vertexSpacing = 0.5, startLocation = 0 } = value;
  if (!isCount(count, factory)) return;
  const base = Math.min(size.width, size.height) / 2;
  const outer = cornerRadius(value.rounding, base);
  const inner = value.innerRounding === undefined ? outer : cornerRadius(value.innerRounding, base);
  if (outer === undefined || inner === undefined) return;
  if (factory === "regularPolygon") {
    const vertices = star({ count, innerRadius: 1 }, size).filter((_, at) => at % 2 === 0);
    return { vertices, radii: vertices.map(() => outer) };
  }
  if (!isShare(innerRadius) || !(vertexSpacing >= 0 && vertexSpacing <= 1) || !(startLocation >= 0 && startLocation <= 1)) return;
  const make = { star, pillStar }[factory];
  const vertices = make?.({ count, innerRadius, vertexSpacing, startLocation }, size);
  return vertices && { vertices, radii: vertices.map((_, at) => (at % 2 ? inner : outer)) };
}
