// The pictures that the cases draw, made here so that the host and the model hold the same bytes.
import { encodePng } from "../../../adapters/render-gpui/scripts/png.mjs";

function picture(width, height, colorAt) {
  const rgba = Buffer.alloc(width * height * 4);
  for (let y = 0; y < height; y += 1) for (let x = 0; x < width; x += 1) rgba.set(colorAt(x, y), (y * width + x) * 4);
  return encodePng(width, height, rgba);
}

const BLUE = [0, 96, 224, 255];
const YELLOW = [248, 208, 64, 255];
const RED = [216, 48, 40, 255];

export const pictures = {
  // A square of 40 points at two pixels each, with a hole, whose lower half is half covered.
  mark: picture(80, 80, (x, y) => (Math.max(Math.abs(x - 39.5), Math.abs(y - 39.5)) < 20 ? [0, 0, 0, 0] : [...YELLOW.slice(0, 3), y < 40 ? 255 : 128])),
  // One color, so that stretching the picture says nothing of its own.
  blue: picture(60, 60, () => BLUE),
  red: picture(60, 60, () => RED),
  // Stripes of 7 pixels, so that each way to draw them smaller reads other pixels.
  stripes: picture(180, 180, (x, y) => (Math.floor((x + (y < 90 ? 0 : y - 90)) / 7) % 2 ? BLUE : YELLOW)),
};
