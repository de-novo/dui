// The pixels of pictures and the parts of them that a comparison reads: colors, and what of a text
// is its ground and what its ink.

export interface Picture {
  width: number;
  height: number;
  channels: number;
  pixels: Uint8Array;
}
export interface Frame {
  x: number;
  y: number;
  width: number;
  height: number;
}
export type Color = number[];

const channelOf = (color: Color, at: number) => color[at] ?? 0;
const minus = (a: Color, b: Color): Color => a.map((value, at) => value - channelOf(b, at));
const dot = (a: Color, b: Color) => a.reduce((sum, value, at) => sum + value * channelOf(b, at), 0);

/** How far apart two colors are in the channel that differs most. */
export const spread = (a: Color, b: Color) => Math.max(...minus(a, b).map(Math.abs));

export function colorAt(picture: Picture, x: number, y: number): Color {
  const offset = (y * picture.width + x) * picture.channels;
  return Array.from(picture.pixels.subarray(offset, offset + 3));
}

/** The colors of the pixels whose middle lies in a frame, as far as the picture shows it. */
export function colorsIn(picture: Picture, { x, y, width, height }: Frame): Color[] {
  const colors: Color[] = [];
  const [right, bottom] = [
    Math.min(Math.round(x + width), picture.width),
    Math.min(Math.round(y + height), picture.height),
  ];
  for (let row = Math.max(Math.round(y), 0); row < bottom; row += 1)
    for (let column = Math.max(Math.round(x), 0); column < right; column += 1)
      colors.push(colorAt(picture, column, row));
  return colors;
}

/** The colors of every row of pixels in a frame. */
export function rowsOf(picture: Picture, frame: Frame): Color[][] {
  const top = Math.max(Math.round(frame.y), 0);
  const count = Math.max(0, Math.min(Math.round(frame.y + frame.height), picture.height) - top);
  return Array.from({ length: count }, (_, at) =>
    colorsIn(picture, { ...frame, y: top + at, height: 1 }),
  );
}

/** The color that most of them are. */
export function mostCommon(colors: Color[]): Color {
  const counts = new Map<string, number>();
  for (const color of colors) counts.set(String(color), (counts.get(String(color)) ?? 0) + 1);
  const [color] = [...counts].reduce((best, one) => (one[1] > best[1] ? one : best));
  return color.split(",").map(Number);
}

/** The color that is furthest from the ground. */
export const furthest = (colors: Color[], ground: Color): Color =>
  colors.reduce(
    (best, color) => (spread(color, ground) > spread(best, ground) ? color : best),
    ground,
  );

/** How many of the colors lie at least halfway, or another part of the way, from the ground to the ink. */
export function inked(colors: Color[], ground: Color, ink: Color, part = 0.5): number {
  const way = minus(ink, ground);
  const least = dot(way, way) * part;
  return colors.filter((color) => dot(minus(color, ground), way) >= least).length;
}
