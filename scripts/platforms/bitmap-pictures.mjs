// The pixels of an AppKit bitmap (`NSBitmapImageRep`) as the PNG file that the archive keeps. The
// recorder writes the properties of the bitmap by their names and its bytes in base64 as `data`.
// Measured by scripts/platforms/appkit-pictures.swift. A bitmap that needs a color profile stays
// open here; AppKit itself writes it as a PNG (`representation(using:properties:)`).
import { createHash } from "node:crypto";
import { crc32, deflateSync } from "node:zlib";

/** The bits of `bitmapFormat` in AppKit's header. */
const FORMAT = { alphaFirst: 1, straight: 2, floats: 4, littleShorts: 256, littleWords: 512, bigShorts: 1024, bigWords: 2048 };
const GRAYS = new Set(["NSDeviceWhiteColorSpace"]);
const COLORS = new Set(["NSDeviceRGBColorSpace"]);

const clamped = (share) => Math.min(Math.max(share, 0), 1);

/** A reader of one sample as a share of the most, by the number of the bit where it begins. */
function reader(bytes, { bitsPerSample: bits, bitmapFormat: format }) {
  const view = new DataView(bytes.buffer, bytes.byteOffset, bytes.byteLength);
  const isLittle = !(format & (FORMAT.bigShorts | FORMAT.bigWords));
  if (format & FORMAT.floats) {
    if (bits !== 32) return "floating point samples of another length than 32 bits";
    return (at) => clamped(view.getFloat32(at / 8, isLittle));
  }
  if (bits === 16) return (at) => view.getUint16(at / 8, isLittle) / 65535;
  if (![1, 2, 4, 8].includes(bits)) return `samples of ${bits} bits`;
  const most = 2 ** bits - 1;
  return (at) => ((bytes[at >> 3] >> (8 - bits - (at % 8))) & most) / most;
}

/** The pixels as rows of red, green, blue and alpha that is not multiplied in, or the reason why
 * they are not known. */
export function bitmapPixels(bitmap) {
  const { width, height, samplesPerPixel, bitsPerSample, bitsPerPixel, bytesPerRow, bytesPerPlane, numberOfPlanes, hasAlpha, colorSpaceName, bitmapFormat: format } = bitmap;
  const colors = samplesPerPixel - (hasAlpha ? 1 : 0);
  if (!(colors === 1 ? GRAYS : COLORS).has(colorSpaceName) || ![1, 3].includes(colors)) return `the colors of ${colorSpaceName} need its profile`;
  const bytes = Buffer.from(bitmap.data ?? "", "base64");
  if (bytes.length < bytesPerPlane * numberOfPlanes) return "the bytes of the bitmap were not recorded";
  const read = reader(bytes, bitmap);
  if (typeof read === "string") return read;
  const isPlanar = numberOfPlanes > 1;
  const sample = (x, y, index) => read((isPlanar ? index * bytesPerPlane + y * bytesPerRow : y * bytesPerRow) * 8 + x * bitsPerPixel + (isPlanar ? 0 : index * bitsPerSample));
  const first = hasAlpha && format & FORMAT.alphaFirst ? 1 : 0;
  const pixels = Buffer.alloc(width * height * 4);
  for (let y = 0; y < height; y += 1)
    for (let x = 0; x < width; x += 1) {
      const alpha = hasAlpha ? sample(x, y, first ? 0 : colors) : 1;
      const share = format & FORMAT.straight || !alpha ? 1 : 1 / alpha;
      const color = [0, 1, 2].map((channel) => clamped(sample(x, y, first + (colors === 1 ? 0 : channel)) * share));
      pixels.set([...color, alpha].map((part) => Math.round(part * 255)), (y * width + x) * 4);
    }
  return pixels;
}

function chunk(type, data) {
  const body = Buffer.concat([Buffer.from(type), data]);
  const [length, sum] = [Buffer.alloc(4), Buffer.alloc(4)];
  length.writeUInt32BE(data.length);
  sum.writeUInt32BE(crc32(body));
  return Buffer.concat([length, body, sum]);
}

function png(pixels, width, height) {
  const head = Buffer.alloc(13);
  head.writeUInt32BE(width, 0);
  head.writeUInt32BE(height, 4);
  // Eight bits a sample, color with alpha.
  head.set([8, 6], 8);
  const rows = Array.from({ length: height }, (_, y) => Buffer.concat([Buffer.from([0]), pixels.subarray(y * width * 4, (y + 1) * width * 4)]));
  return Buffer.concat([Buffer.from([137, 80, 78, 71, 13, 10, 26, 10]), chunk("IHDR", head), chunk("IDAT", deflateSync(Buffer.concat(rows))), chunk("IEND", Buffer.alloc(0))]);
}

/** The archive file of a bitmap, `{ asset, bytes }`, or the reason why there is none. */
export function bitmapAsset(bitmap) {
  const pixels = bitmapPixels(bitmap);
  if (typeof pixels === "string") return pixels;
  const bytes = png(pixels, bitmap.width, bitmap.height);
  return { asset: `asset-${createHash("sha256").update(bytes).digest("hex")}.png`, bytes };
}
