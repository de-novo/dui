// The transform each drawing command runs under. Converters that write a command whose
// meaning depends on the space it is in (a layer's filters, an inverse clip) leave it to
// a pass over the finished list, which knows the transform at every command.

export const IDENTITY = [1, 0, 0, 1, 0, 0];

/** `a · b`, both as `a b c d e f`. */
export const multiply = ([a, b, c, d, e, f], [g, h, i, j, k, l]) => [
  a * g + c * h,
  b * g + d * h,
  a * i + c * j,
  b * i + d * j,
  a * k + c * l + e,
  b * k + d * l + f,
];

/** The inverse of `m`, or undefined when it has none. */
export function invert([a, b, c, d, e, f]) {
  const det = a * d - b * c;
  if (!Number.isFinite(det) || Math.abs(det) < 1e-12) return undefined;
  return [
    d / det,
    -b / det,
    -c / det,
    a / det,
    (c * f - d * e) / det,
    (b * e - a * f) / det,
  ];
}

/**
 * The commands with each one replaced by `visit(command, matrix)`, where `matrix` is the
 * transform it runs under: `save` and `restore` keep and bring back the transform, and
 * `transform` and `setTransform` change it.
 */
export function mapInSpace(commands, visit) {
  let matrix = IDENTITY;
  const saved = [];
  return commands.flatMap((command) => {
    const out = visit(command, matrix);
    switch (command.op) {
      case "save":
        saved.push(matrix);
        break;
      case "restore":
        matrix = saved.pop() ?? IDENTITY;
        break;
      case "transform":
        matrix = multiply(matrix, command.matrix);
        break;
      case "setTransform":
        matrix = command.matrix;
        break;
      default:
        break;
    }
    return out;
  });
}

/** A rectangle around the drawing in the space of `matrix`, wound `times` times. */
export function aroundDrawing({ width, height }, matrix, times) {
  const back = invert(matrix);
  if (!back) return undefined;
  const [a, b, c, d, e, f] = back;
  const corners = [
    [-1, -1],
    [width + 1, -1],
    [width + 1, height + 1],
    [-1, height + 1],
  ].map(([x, y]) => [a * x + c * y + e, b * x + d * y + f]);
  const order = times < 0 ? [...corners].reverse() : corners;
  const segments = [];
  for (let turn = 0; turn < Math.abs(times); turn += 1)
    for (const [index, [x, y]] of order.entries())
      segments.push({
        kind: index === 0 && turn === 0 ? "move" : "line",
        x,
        y,
      });
  segments.push({ kind: "close" });
  return segments;
}

/**
 * The commands with each fill marked `wholeDrawing` given a rectangle around the drawing as
 * its path, whatever transform it runs under; its paint stays in the space of the command.
 */
export function placeWholeFills(commands, size) {
  return mapInSpace(commands, (command, matrix) => {
    if (!command.wholeDrawing) return [command];
    const { wholeDrawing: _, ...fill } = command;
    const segments = aroundDrawing(size, matrix, 1);
    return segments ? [{ ...fill, path: { segments } }] : [];
  });
}
