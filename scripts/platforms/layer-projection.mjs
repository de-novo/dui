// Projective transforms of a drawing: Compose's 4x4 `Matrix` with a perspective part
// (`Perspective0..2`, `rotateX`, `rotateY`), and SwiftUI's `ProjectionTransform`. The
// model's transform is affine, so what is drawn under a projective matrix becomes a layer
// with a `projection`: its commands run under the transform before the matrix, and the
// finished layer is seen through it. A recorder writes matrices in column-major order, as
// Compose stores them and as SwiftUI's m11 m12 m13 m21 ... reads for column vectors.
// A drawing is flat, at z = 0, so the z row and column of a 4x4 matrix never show.

import { invert, mapInSpace } from "./command-space.mjs";

/** The 3x3 matrix in rows of a column-major matrix of 6, 9 or 16 values, or undefined. */
export function flat(m) {
  if (!m?.every(Number.isFinite)) return undefined;
  if (m.length === 6) return [m[0], m[2], m[4], m[1], m[3], m[5], 0, 0, 1];
  if (m.length === 9)
    return [m[0], m[3], m[6], m[1], m[4], m[7], m[2], m[5], m[8]];
  if (m.length === 16)
    return [m[0], m[4], m[12], m[1], m[5], m[13], m[3], m[7], m[15]];
  return undefined;
}

/** The `a b c d e f` of a 3x3 matrix in rows that divides by a constant, or undefined. */
export function affine(m) {
  if (m[6] !== 0 || m[7] !== 0 || m[8] === 0) return undefined;
  return [m[0], m[3], m[1], m[4], m[2], m[5]].map((value) => value / m[8]);
}

const rows = ([a, b, c, d, e, f]) => [a, c, e, b, d, f, 0, 0, 1];

const product = (a, b) =>
  a.map((_, at) => {
    const [row, column] = [Math.floor(at / 3) * 3, at % 3];
    return [0, 1, 2].reduce(
      (sum, k) => sum + a[row + k] * b[k * 3 + column],
      0,
    );
  });

/**
 * The commands with each layer's `localProjection`, a 3x3 matrix in rows in the space where
 * the layer begins, moved into the drawing's space.
 */
export function placeProjections(commands) {
  return mapInSpace(commands, (command, matrix) => {
    if (command.op !== "beginLayer" || !command.localProjection)
      return [command];
    const { localProjection, ...layer } = command;
    const back = invert(matrix);
    // Under a transform without an inverse nothing is drawn, whatever the projection.
    if (!back) return [layer];
    const placed = product(product(rows(matrix), localProjection), rows(back));
    return [{ ...layer, projection: placed }];
  });
}
