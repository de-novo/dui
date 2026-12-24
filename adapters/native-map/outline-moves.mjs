// Turns, moves and scales the segments of a path, and finds its bounds.

/** The points of a segment by the names of their two coordinates. */
const PAIRS = [["x1", "y1"], ["x2", "y2"], ["x", "y"]];

export const mapped = (segments, change) =>
  segments.map((segment) => {
    const output = { ...segment };
    for (const [x, y] of PAIRS) if (x in segment) [output[x], output[y]] = change(segment[x], segment[y]);
    return output;
  });

// Where one coordinate of a cubic turns back, between its ends.
function turns(a, b, c, d) {
  const [p, q, r] = [-a + 3 * b - 3 * c + d, 2 * (a - 2 * b + c), b - a];
  const root = Math.sqrt(q * q - 4 * p * r);
  const at = Math.abs(p) < 1e-12 ? [-r / q] : [(-q + root) / (2 * p), (-q - root) / (2 * p)];
  return at.filter((t) => t > 0 && t < 1).map((t) => (1 - t) ** 3 * a + 3 * (1 - t) ** 2 * t * b + 3 * (1 - t) * t * t * c + t ** 3 * d);
}

/** The bounds of an outline of lines and cubics. With `handles` those of all its points. */
export function boundsOf(segments, { handles = false } = {}) {
  const [across, down] = [[], []];
  let last;
  for (const segment of segments) {
    if (segment.kind === "close") continue;
    const { x1, y1, x2, y2, x, y } = segment;
    across.push(x);
    down.push(y);
    if (segment.kind === "cubic") {
      across.push(...(handles ? [x1, x2] : turns(last.x, x1, x2, x)));
      down.push(...(handles ? [y1, y2] : turns(last.y, y1, y2, y)));
    }
    last = { x, y };
  }
  return { left: Math.min(...across), top: Math.min(...down), right: Math.max(...across), bottom: Math.max(...down) };
}

/** Turns clockwise as the screen shows it, `degrees` around a point. */
export function turned(segments, degrees, pivot) {
  const [cos, sin] = [Math.cos((degrees * Math.PI) / 180), Math.sin((degrees * Math.PI) / 180)];
  return mapped(segments, (x, y) => [pivot.x + (x - pivot.x) * cos - (y - pivot.y) * sin, pivot.y + (x - pivot.x) * sin + (y - pivot.y) * cos]);
}

const scaled = (segments, [across, down], pivot) => mapped(segments, (x, y) => [pivot.x + (x - pivot.x) * across, pivot.y + (y - pivot.y) * down]);
export const shifted = (segments, across, down) => mapped(segments, (x, y) => [x + across, y + down]);

/** One step of `PolygonShape.transform`. A pivot left out is the middle of the box. */
export function moved(segments, step, { width, height }) {
  const { rotate, scale, translate, pivot = { x: width / 2, y: height / 2 } } = step ?? {};
  const all = (...values) => values.every(Number.isFinite);
  if (!all(pivot?.x, pivot?.y)) return;
  if (rotate !== undefined) return all(rotate) ? turned(segments, rotate, pivot) : undefined;
  if (scale) return all(scale.x, scale.y) ? scaled(segments, [scale.x, scale.y], pivot) : undefined;
  if (translate) return all(translate.x, translate.y) ? shifted(segments, translate.x, translate.y) : undefined;
}

const FITS = {
  Fit: (x, y) => [Math.min(x, y), Math.min(x, y)],
  Crop: (x, y) => [Math.max(x, y), Math.max(x, y)],
  FillBounds: (x, y) => [x, y],
  FillWidth: (x) => [x, x],
  FillHeight: (_, y) => [y, y],
  Inside: (x, y) => [Math.min(x, y, 1), Math.min(x, y, 1)],
  None: () => [1, 1],
};

const BIAS = { Top: -1, Bottom: 1, Start: -1, End: 1, Center: 0 };

/** The two biases of a named alignment, such as `TopStart` or `CenterEnd`. */
function biasOf(alignment, direction) {
  if (alignment === "Center") return [0, 0];
  const [, vertical, horizontal] = /^(Top|Center|Bottom)(Start|Center|End)$/.exec(alignment) ?? [];
  if (!vertical || (horizontal !== "Center" && !["ltr", "rtl"].includes(direction))) return;
  return [direction === "rtl" ? -BIAS[horizontal] : BIAS[horizontal], BIAS[vertical]];
}

/** `scaleToFit`: the outline, with the points that shape its curves, takes the box as a picture does. */
export function scaledToFit(segments, { contentScale = "Fit", alignment = "Center" }, { width, height }, direction) {
  const { left, top, right, bottom } = boundsOf(segments, { handles: true });
  const fit = Object.hasOwn(FITS, contentScale) && FITS[contentScale](width / (right - left), height / (bottom - top));
  const bias = biasOf(alignment, direction);
  if (!fit || !bias) return;
  const at = bias.map((one) => (one + 1) / 2);
  const start = [(width - (right - left) * fit[0]) * at[0], (height - (bottom - top) * fit[1]) * at[1]];
  return mapped(segments, (x, y) => [start[0] + (x - left) * fit[0], start[1] + (y - top) * fit[1]]);
}
