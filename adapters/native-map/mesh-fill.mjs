// Mesh gradients as fill layers: colors at the points of a grid.
import { hasOnly, hex, isColor } from "./native-shapes.mjs";

const short = (n) => Number(n.toFixed(6));
const finite = (place) => place && [place.x, place.y].every(Number.isFinite);
const at = ({ x, y }) => ({ x: short(x), y: short(y) });
const minus = (a, b) => ({ x: a.x - b.x, y: a.y - b.y });

// The handle of each side in the model and in Compose, and the way to the neighbor there.
const SIDES = [
  ["left", "leftControlPoint", 0, -1],
  ["top", "topControlPoint", -1, 0],
  ["right", "rightControlPoint", 0, 1],
  ["bottom", "bottomControlPoint", 1, 0],
];

/**
 * Compose `MeshGradientPainter`: `{ rows, columns, hasBicubicColor, vertices }`, each vertex
 * with its row, column, position and color, and the handles that the application gives. It
 * documents that a missing handle follows the line between the two neighbors; its length is
 * 0.33 of the way to the neighbor. Colors mix in Oklab. The painter has no size of its own,
 * so it fills the box at any scale. A vertex left out is clear and lies at the origin.
 */
export function composeMesh(value) {
  if (!hasOnly(value, ["rows", "columns", "hasBicubicColor", "vertices"])) return;
  const { rows, columns, hasBicubicColor = false, vertices } = value;
  const size = [rows, columns].every((n) => Number.isInteger(n) && n >= 1 && n <= 64);
  if (!size || !Array.isArray(vertices) || typeof hasBicubicColor !== "boolean") return;
  const grid = Array.from({ length: rows + 1 }, () =>
    Array.from({ length: columns + 1 }, () => ({
      position: { x: 0, y: 0 },
      color: [0, 0, 0, 0],
    })),
  );
  for (const vertex of vertices) {
    if (!grid[vertex.row]?.[vertex.column]) return;
    const handles = SIDES.map(([, name]) => vertex[name]).filter(Boolean);
    if (!isColor(vertex.color) || ![vertex.position, ...handles].every(finite)) return;
    grid[vertex.row][vertex.column] = vertex;
  }
  const handleOf = (row, column, [, name, down, along]) => {
    const given = grid[row][column][name];
    if (given) return at(given);
    const here = grid[row][column].position;
    const neighbor = (way) => grid[row + way * down]?.[column + way * along]?.position;
    const next = neighbor(1);
    if (!next) return;
    // The line runs from the neighbor before to the one after, whichever side is asked for.
    const line = minus(next, neighbor(-1) ?? here);
    const length = Math.hypot(line.x, line.y);
    if (!length) return { x: 0, y: 0 };
    const reach = (0.33 * Math.hypot(...Object.values(minus(next, here)))) / length;
    return at({ x: line.x * reach, y: line.y * reach });
  };
  const points = grid.flatMap((line, row) =>
    line.map(({ position, color }, column) => ({
      ...at(position),
      color: hex(color),
      ...Object.fromEntries(
        SIDES.map((side) => [side[0], handleOf(row, column, side)]).filter(([, handle]) => handle),
      ),
    })),
  );
  return {
    paint: {
      kind: "meshGradient",
      columns,
      rows,
      points,
      ...(hasBicubicColor && { curve: "smooth" }),
      interpolation: { space: "oklab" },
    },
  };
}

/**
 * SwiftUI `MeshGradient`: `{ width, height, points, colors, background, smoothsColors }`
 * with points in shares of the box. Measured on macOS 26
 * (rules/controls/measured/swiftui-drawing.v1.json): between straight rows and columns the
 * colors run linearly, or along level cubics when they are smoothed. How it bends a patch
 * is not settled by the measurements, so a bent grid is not converted.
 */
export function swiftMesh({ width, height, points, colors, background, smoothsColors }) {
  const straight = points.every(
    ({ x, y }, index) =>
      Math.abs(x - points[index % width].x) < 1e-6 &&
      Math.abs(y - points[index - (index % width)].y) < 1e-6,
  );
  const mesh = {
    kind: "meshGradient",
    columns: width - 1,
    rows: height - 1,
    points: points.map((point, index) => ({ ...at(point), color: hex(colors[index]) })),
    ...(smoothsColors && { curve: "smoothLevel" }),
  };
  if (!straight) return;
  const behind = background[3] ? [{ paint: { kind: "solid", color: hex(background) } }] : [];
  return { kind: "fillLayers", layers: [...behind, { paint: mesh }] };
}
