// Also embedded as a standalone function in render-page's classic script.
type Json = Record<string, any>;

/// Paints the triangles of a mesh paint into the bitmap of `ctx`, pixel by pixel, under
/// `matrix`: the premultiplied sRGB colors of the corners, weighted by the barycentric
/// coordinates of the pixel's center. Canvas 2D has no paint of its own for it.
export function drawingMesh(ctx: CanvasRenderingContext2D, data: Json, matrix: DOMMatrix): void {
  const { width, height } = ctx.canvas;
  const image = ctx.createImageData(width, height);
  const points = (data.points as [number, number][]).map(([x, y]) => {
    const { x: across, y: down } = matrix.transformPoint({ x, y });
    return [across, down] as const;
  });
  const colors = (data.colors as string[]).map((color) =>
    [1, 3, 5, 7].map((at) => parseInt(color.slice(at, at + 2), 16) / 255),
  );
  type Point = readonly [number, number];
  const area = (a: Point, b: Point, c: Point) =>
    (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0]);
  for (const corners of data.triangles as number[][]) {
    const [a, b, c] = corners.map((index) => points[index]!) as [Point, Point, Point];
    const inks = corners.map((index) => colors[index]!);
    const whole = area(a, b, c);
    if (whole === 0) continue;
    const range = (axis: 0 | 1, most: number) => {
      const places = [a[axis], b[axis], c[axis]];
      const from = Math.max(0, Math.floor(Math.min(...places)));
      return [from, Math.min(most, Math.ceil(Math.max(...places)))] as const;
    };
    const [[left, right], [top, bottom]] = [range(0, width), range(1, height)];
    for (let row = top; row < bottom; row++)
      for (let column = left; column < right; column++) {
        const p = [column + 0.5, row + 0.5] as const;
        const shares = [area(p, b, c), area(a, p, c), area(a, b, p)].map((part) => part / whole);
        if (shares.some((share) => share < -1e-9)) continue;
        const alpha = inks.reduce((sum, ink, at) => sum + ink[3]! * shares[at]!, 0);
        const at = 4 * (row * width + column);
        for (let channel = 0; channel < 3; channel++) {
          const mixed = inks.reduce((sum, ink, k) => sum + ink[channel]! * ink[3]! * shares[k]!, 0);
          image.data[at + channel] = alpha > 0 ? (255 * mixed) / alpha : 0;
        }
        image.data[at + 3] = 255 * alpha;
      }
  }
  ctx.putImageData(image, 0, 0);
}
