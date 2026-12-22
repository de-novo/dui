// 4 by 4 matrices as 16 numbers in the order of `CATransform3D` (m11, m12, …, m44), which
// multiplies a row vector from the left. CSS `matrix3d()` lists the same matrix, written
// for column vectors, in the same order.
export const identity = () => [1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1];
export const translation = (x, y, z) => [1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0, x, y, z, 1];
export const scaling = (x, y, z) => [x, 0, 0, 0, 0, y, 0, 0, 0, 0, z, 0, 0, 0, 0, 1];

// A turn of `angle` radians about an axis. A zero axis turns nothing.
export function rotation(angle, x, y, z) {
  const length = Math.hypot(x, y, z);
  if (length === 0) return identity();
  const [u, v, w] = [x / length, y / length, z / length];
  const [c, s] = [Math.cos(angle), Math.sin(angle)];
  const t = 1 - c;
  return [
    t * u * u + c, t * u * v + s * w, t * u * w - s * v, 0,
    t * u * v - s * w, t * v * v + c, t * v * w + s * u, 0,
    t * u * w + s * v, t * v * w - s * u, t * w * w + c, 0,
    0, 0, 0, 1,
  ];
}

// `a` applied first, then `b`.
export const concat = (a, b) =>
  Array.from({ length: 16 }, (_, i) => {
    const [row, column] = [Math.floor(i / 4), i % 4];
    return [0, 1, 2, 3].reduce((sum, k) => sum + a[row * 4 + k] * b[k * 4 + column], 0);
  });

// The inverse, or nothing for a singular matrix.
export function invert(matrix) {
  const rows = [0, 1, 2, 3].map((r) => [
    ...matrix.slice(r * 4, r * 4 + 4),
    ...[0, 1, 2, 3].map((c) => (c === r ? 1 : 0)),
  ]);
  for (let column = 0; column < 4; column++) {
    let pivot = column;
    for (let r = column + 1; r < 4; r++) if (Math.abs(rows[r][column]) > Math.abs(rows[pivot][column])) pivot = r;
    if (Math.abs(rows[pivot][column]) < 1e-12) return;
    [rows[column], rows[pivot]] = [rows[pivot], rows[column]];
    const scale = rows[column][column];
    rows[column] = rows[column].map((n) => n / scale);
    for (let r = 0; r < 4; r++) {
      if (r === column) continue;
      const factor = rows[r][column];
      rows[r] = rows[r].map((n, i) => n - factor * rows[column][i]);
    }
  }
  return rows.flatMap((row) => row.slice(4));
}
