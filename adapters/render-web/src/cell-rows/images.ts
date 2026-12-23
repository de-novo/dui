// Small pictures for the image cells, written into the fixture as data URLs so that the
// cells need no asset files. PNG data is stored without compression, which keeps the
// bytes the same on every machine.
import { deflateSync } from "node:zlib";

type Rgb = [number, number, number];

const CRC_TABLE = Array.from({ length: 256 }, (_, n) => {
  let c = n;
  for (let bit = 0; bit < 8; bit += 1) c = c & 1 ? 0xedb88320 ^ (c >>> 1) : c >>> 1;
  return c >>> 0;
});

function crc32(bytes: Buffer): number {
  let c = 0xffffffff;
  for (const byte of bytes) c = CRC_TABLE[(c ^ byte) & 0xff] ^ (c >>> 8);
  return (c ^ 0xffffffff) >>> 0;
}

function chunk(type: string, data: Buffer): Buffer {
  const length = Buffer.alloc(4);
  length.writeUInt32BE(data.length);
  const body = Buffer.concat([Buffer.from(type, "ascii"), data]);
  const crc = Buffer.alloc(4);
  crc.writeUInt32BE(crc32(body));
  return Buffer.concat([length, body, crc]);
}

/** An opaque RGB PNG; `orientation` is the Exif orientation tag (0x0112) of an eXIf chunk. */
export function pngDataUrl(
  width: number,
  height: number,
  pixel: (x: number, y: number) => Rgb,
  orientation?: number,
): string {
  const header = Buffer.alloc(13);
  header.writeUInt32BE(width, 0);
  header.writeUInt32BE(height, 4);
  header.set([8, 2, 0, 0, 0], 8);
  const rows: number[] = [];
  for (let y = 0; y < height; y += 1) {
    rows.push(0);
    for (let x = 0; x < width; x += 1) rows.push(...pixel(x, y));
  }
  // A big-endian TIFF header with one IFD entry: the orientation, a SHORT of count 1.
  const exif = orientation
    ? [
        chunk(
          "eXIf",
          Buffer.from(
            `4d4d002a000000080001011200030000000100${orientation.toString(16).padStart(2, "0")}0000000000000000`,
            "hex",
          ),
        ),
      ]
    : [];
  const png = Buffer.concat([
    Buffer.from([0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a]),
    chunk("IHDR", header),
    ...exif,
    chunk("IDAT", deflateSync(Buffer.from(rows), { level: 0 })),
    chunk("IEND", Buffer.alloc(0)),
  ]);
  return `data:image/png;base64,${png.toString("base64")}`;
}

/** A 4x3 checker of orange and blue, whose pixels show how an image is sampled. */
export const CHECKER = pngDataUrl(4, 3, (x, y) => ((x + y) % 2 ? [255, 160, 0] : [0, 40, 160]));

/** Four colored quarters stored lying down; Exif 6 turns them a quarter clockwise. */
export const TURNED = pngDataUrl(
  8,
  4,
  (x, y) =>
    (
      [
        [255, 0, 0],
        [0, 160, 0],
        [0, 0, 255],
        [255, 200, 0],
      ] as Rgb[]
    )[(y < 2 ? 0 : 2) + (x < 4 ? 0 : 1)],
  6,
);

/**
 * A 50x50 picture with a 10px frame of red and blue around a green middle. Fifty pixels
 * make the crop shapes' percentages whole pixels: Chrome samples a fractional view box
 * edge differently at different heights of the page.
 */
export const FRAMED = pngDataUrl(50, 50, (x, y) => {
  const edge = x < 10 || x >= 40 || y < 10 || y >= 40;
  if (!edge) return [0, 160, 0];
  return (x + y) % 20 < 10 ? [220, 0, 0] : [0, 0, 220];
});
