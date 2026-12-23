// Reads marks in a picture of a screen: the color at a point, and the box, the vertices and the
// area of the ink in a rect, as the hosts written in Swift give them (host-shared). Lengths are in
// points from the corner of `origin`.
import { colorAt, spread } from "../../adapters/render-gpui/scripts/picture-texts.mjs";

const round = (value) => Math.round(value * 10000) / 10000;
const hex = (color) => `#${color.map((value) => value.toString(16).padStart(2, "0")).join("")}`;

/// The color of the pixel that holds a point.
export const colorOf = (picture, scale, origin, [x, y]) => hex(colorAt(picture, Math.floor((origin.x + x) * scale), Math.floor((origin.y + y) * scale)));

const mostCommon = (colors) => {
  const counts = new Map();
  for (const color of colors) counts.set(hex(color), { color, count: (counts.get(hex(color))?.count ?? 0) + 1 });
  return [...counts.values()].reduce((best, one) => (one.count > best.count ? one : best)).color;
};

/// The middle of what a column or a row holds, by coverage.
function middle(cover) {
  const total = cover.reduce((sum, value) => sum + value, 0);
  return cover.reduce((sum, value, at) => sum + value * (at + 0.5), 0) / total;
}

/// The ink in a rect: a pixel counts by how far it is on the way from the ground, which is the
/// most common color of the rect, to the ink, which is the color furthest from it.
export function markIn(picture, scale, origin, [x, y, width, height]) {
  const [left, top] = [Math.round((origin.x + x) * scale), Math.round((origin.y + y) * scale)];
  const [wide, high] = [Math.round(width * scale), Math.round(height * scale)];
  const rows = Array.from({ length: high }, (_, row) => Array.from({ length: wide }, (_, column) => colorAt(picture, left + column, top + row)));
  const all = rows.flat();
  const ground = mostCommon(all);
  const ink = all.reduce((best, color) => (spread(color, ground) > spread(best, ground) ? color : best), ground);
  const full = spread(ink, ground);
  if (full < 6) throw new Error(`nothing is drawn at ${x} ${y} ${width} ${height}`);
  const cover = rows.map((row) => row.map((color) => {
    const share = spread(color, ground) / full;
    return share < 0.04 ? 0 : share;
  }));
  const column = (at) => cover.map((row) => row[at]);
  const isInked = (values) => values.some((value) => value > 0.12);
  const ys = cover.flatMap((row, at) => (isInked(row) ? [at] : []));
  const xs = cover[0].flatMap((_, at) => (isInked(column(at)) ? [at] : []));
  const [x0, x1, y0, y1] = [xs[0], xs.at(-1), ys[0], ys.at(-1)];
  const at = { x: left / scale - origin.x, y: top / scale - origin.y };
  return {
    x: round(at.x + x0 / scale), y: round(at.y + y0 / scale), width: round((x1 - x0 + 1) / scale), height: round((y1 - y0 + 1) / scale),
    area: round(cover.flat().reduce((sum, value) => sum + value, 0) / scale ** 2),
    leftY: round(at.y + middle(column(x0)) / scale), rightY: round(at.y + middle(column(x1)) / scale),
    topX: round(at.x + middle(cover[y0]) / scale), bottomX: round(at.x + middle(cover[y1]) / scale),
    color: hex(ink),
  };
}
