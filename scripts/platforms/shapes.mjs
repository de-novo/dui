// Marks drawn from plain geometry: a check is two stroked segments, a chevron two, a
// magnifier a circle and a line, all with round caps. Each shape fills the box of the mark
// that a reference host measured (`x`, `y`, `width`, `height` in points), meets the vertices
// it measured (`leftY`, `rightY`, `topX`, `bottomX`: where the outermost columns and rows are
// covered most) and has the stroke whose painted area equals the measured `area`. No symbol
// of a platform is copied or traced; the result is a glyph of a control table.

const round = (value) => Math.round(value * 100) / 100;
const distance = ([ax, ay], [bx, by]) => Math.hypot(bx - ax, by - ay);

/// The stroke whose round-capped path covers `area`: area = stroke × length + π stroke² / 4,
/// where the length itself depends on the stroke through `path`.
function strokeFor(area, path) {
  let stroke = 1;
  for (let step = 0; step < 32; step += 1) {
    const { length } = path(stroke);
    stroke = (area - (Math.PI * stroke * stroke) / 4) / length;
  }
  if (!(stroke > 0)) throw new Error(`no stroke covers ${area}`);
  return stroke;
}

const glyph = (mark, d, stroke, source) => ({
  viewBox: `0 0 ${mark.width} ${mark.height}`,
  d,
  source,
  stroke: round(stroke),
});

/// A polyline through points that `vertices(stroke)` gives in the mark's box.
function polyline(mark, vertices, source) {
  const path = (stroke) => {
    const points = vertices(stroke);
    const length = points.slice(1).reduce((sum, point, at) => sum + distance(points[at], point), 0);
    return { points, length };
  };
  const stroke = strokeFor(mark.area, path);
  const [first, ...rest] = path(stroke).points.map(([x, y]) => `${round(x)} ${round(y)}`);
  return glyph(mark, `M${first}${rest.map((point) => `L${point}`).join("")}`, stroke, source);
}

/// A chevron that points `up` or `down`; its tip is at the measured top or bottom middle.
export function chevron(mark, direction, source) {
  const tip = (direction === "down" ? mark.bottomX : mark.topX) - mark.x;
  return polyline(
    mark,
    (stroke) => {
      const [base, apex] = direction === "down" ? [stroke / 2, mark.height - stroke / 2] : [mark.height - stroke / 2, stroke / 2];
      return [
        [stroke / 2, base],
        [tip, apex],
        [mark.width - stroke / 2, base],
      ];
    },
    source,
  );
}

/// A check: down from the left end to the lowest point, then up to the right end.
export function check(mark, source) {
  return polyline(
    mark,
    (stroke) => [
      [stroke / 2, mark.leftY - mark.y],
      [mark.bottomX - mark.x, mark.height - stroke / 2],
      [mark.width - stroke / 2, mark.rightY - mark.y],
    ],
    source,
  );
}

/// A magnifier: a ring whose middle is at the measured top middle and left middle, and a
/// handle from the ring towards the bottom right corner of the box.
export function magnifier(mark, source) {
  const [cx, cy] = [mark.topX - mark.x, mark.leftY - mark.y];
  const shape = (stroke) => {
    const radius = cx - stroke / 2;
    const end = [mark.width - stroke / 2, mark.height - stroke / 2];
    const angle = Math.atan2(end[1] - cy, end[0] - cx);
    const start = [cx + radius * Math.cos(angle), cy + radius * Math.sin(angle)];
    return { radius, start, end, length: 2 * Math.PI * radius + distance(start, end) };
  };
  const stroke = strokeFor(mark.area, shape);
  const { radius, start, end } = shape(stroke);
  const r = round(radius);
  const top = `${round(cx)} ${round(cy - radius)}`;
  const bottom = `${round(cx)} ${round(cy + radius)}`;
  const d = `M${top}A${r} ${r} 0 1 1 ${bottom}A${r} ${r} 0 1 1 ${top}ZM${round(start[0])} ${round(start[1])}L${round(end[0])} ${round(end[1])}`;
  return glyph(mark, d, stroke, source);
}
