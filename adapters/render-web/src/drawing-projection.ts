// Also embedded as standalone functions in render-page's classic script.

/// Maps a point by a 3x3 matrix in rows; `undefined` behind the viewer.
export function projectPoint(m: number[], x: number, y: number): [number, number] | undefined {
  const row = (at: number) => m[at]! * x + m[at + 1]! * y + m[at + 2]!;
  const w = row(6);
  return w > 1e-9 ? [row(0) / w, row(3) / w] : undefined;
}

/// The inverse of a 3x3 matrix in rows, up to a factor that keeps the points in front of the
/// viewer in front.
export function invertProjection(m: number[]): number[] {
  const [a, b, c, d, e, f, g, h, i] = m as [
    number,
    number,
    number,
    number,
    number,
    number,
    number,
    number,
    number,
  ];
  const out = [
    e * i - f * h,
    c * h - b * i,
    b * f - c * e,
    f * g - d * i,
    a * i - c * g,
    c * d - a * f,
    d * h - e * g,
    b * g - a * h,
    a * e - b * d,
  ];
  const determinant = a * out[0]! + b * out[3]! + c * out[6]!;
  if (determinant === 0) throw new Error("the projection has no inverse");
  return out.map((value) => value / determinant);
}

/// The part `x y width height` of a layer's plane that a projection brings into a bitmap of
/// `width` by `height`, and the pixels of a unit to draw it with.
export function projectionArea(
  matrix: number[],
  width: number,
  height: number,
): { area: number[]; density: number } {
  const inverse = invertProjection(matrix);
  const STEPS = 64;
  const [xs, ys]: [number[], number[]] = [[], []];
  for (let index = 0; index < (STEPS + 1) ** 2; index += 1) {
    const point = projectPoint(
      inverse,
      ((index % (STEPS + 1)) / STEPS) * width,
      (Math.floor(index / (STEPS + 1)) / STEPS) * height,
    );
    if (!point) continue;
    xs.push(Math.min(17 * width, Math.max(-16 * width, point[0])));
    ys.push(Math.min(17 * height, Math.max(-16 * height, point[1])));
  }
  if (!xs.length) return { area: [0, 0, 1, 1], density: 1 };
  const [left, top] = [Math.floor(Math.min(...xs)) - 1, Math.floor(Math.min(...ys)) - 1];
  const area = [
    left,
    top,
    Math.ceil(Math.max(...xs)) + 1 - left,
    Math.ceil(Math.max(...ys)) + 1 - top,
  ];
  return { area, density: Math.min(4, Math.sqrt(2 ** 24 / (area[2]! * area[3]!))) };
}

/// The layer `from`, which holds `area` with `density` pixels a unit, seen through the
/// matrix on a bitmap of `width` by `height`: each pixel the mean of sixteen points.
export function projectLayer(
  from: HTMLCanvasElement,
  { area, density }: { area: number[]; density: number },
  matrix: number[],
  { width, height }: { width: number; height: number },
): HTMLCanvasElement {
  const inverse = invertProjection(matrix);
  const out = from.ownerDocument.createElement("canvas");
  [out.width, out.height] = [width, height];
  const read = from.getContext("2d")?.getImageData(0, 0, from.width, from.height).data;
  const into = out.getContext("2d");
  const pixels = into?.createImageData(width, height);
  if (!read || !into || !pixels) return out;
  for (let index = 0; index < width * height; index += 1) {
    const sum = [0, 0, 0, 0] as [number, number, number, number];
    for (let step = 0; step < 16; step += 1) {
      const x = (index % width) + ((step % 4) + 0.5) / 4;
      const y = Math.floor(index / width) + (Math.floor(step / 4) + 0.5) / 4;
      const point = projectPoint(inverse, x, y);
      if (!point) continue;
      const column = Math.floor((point[0] - area[0]!) * density);
      const row = Math.floor((point[1] - area[1]!) * density);
      if (column < 0 || row < 0 || column >= from.width || row >= from.height) continue;
      const at = 4 * (row * from.width + column);
      const alpha = read[at + 3]!;
      for (const channel of [0, 1, 2] as const) sum[channel] += read[at + channel]! * alpha;
      sum[3] += alpha;
    }
    for (const channel of [0, 1, 2] as const)
      pixels.data[4 * index + channel] = sum[3] ? sum[channel] / sum[3] : 0;
    pixels.data[4 * index + 3] = sum[3] / 16;
  }
  into.putImageData(pixels, 0, 0);
  return out;
}
