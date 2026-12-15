import { inflateSync } from "node:zlib";

export type Rgba = [number, number, number, number];

export type PngImage = {
  width: number;
  height: number;
  data: Uint8Array;
};

function paeth(left: number, above: number, upperLeft: number): number {
  const estimate = left + above - upperLeft;
  const leftDistance = Math.abs(estimate - left);
  const aboveDistance = Math.abs(estimate - above);
  const upperLeftDistance = Math.abs(estimate - upperLeft);
  if (leftDistance <= aboveDistance && leftDistance <= upperLeftDistance) return left;
  if (aboveDistance <= upperLeftDistance) return above;
  return upperLeft;
}

export function decodePng(bytes: Uint8Array): PngImage {
  const signature = [137, 80, 78, 71, 13, 10, 26, 10];
  if (bytes.length < 8 || signature.some((byte, index) => bytes[index] !== byte)) {
    throw new Error("not a PNG file");
  }
  let offset = 8;
  let width = 0;
  let height = 0;
  let bitDepth = 0;
  let colorType = 0;
  let interlace = 0;
  const compressed: Uint8Array[] = [];
  while (offset < bytes.length) {
    const length = new DataView(bytes.buffer, bytes.byteOffset + offset, 4).getUint32(0);
    const type = String.fromCharCode(...bytes.slice(offset + 4, offset + 8));
    const payload = bytes.slice(offset + 8, offset + 8 + length);
    if (type === "IHDR") {
      const view = new DataView(payload.buffer, payload.byteOffset, payload.byteLength);
      width = view.getUint32(0);
      height = view.getUint32(4);
      bitDepth = payload[8];
      colorType = payload[9];
      interlace = payload[12];
    } else if (type === "IDAT") {
      compressed.push(payload);
    } else if (type === "IEND") {
      break;
    }
    offset += 12 + length;
  }
  if (bitDepth !== 8 || interlace !== 0 || ![2, 6].includes(colorType)) {
    throw new Error(
      `unsupported PNG format bitDepth=${bitDepth} colorType=${colorType} interlace=${interlace}`,
    );
  }
  const channels = colorType === 6 ? 4 : 3;
  const stride = width * channels;
  const expected = height * (stride + 1);
  if (!width || !height || !Number.isSafeInteger(expected))
    throw new Error("invalid PNG dimensions");
  const inflated = inflateSync(Buffer.concat(compressed.map((part) => Buffer.from(part))), {
    maxOutputLength: expected,
  });
  if (inflated.length !== expected) throw new Error("incomplete PNG scanlines");
  const raw = new Uint8Array(height * stride);
  let input = 0;
  for (let y = 0; y < height; y += 1) {
    const filter = inflated[input];
    input += 1;
    const row = y * stride;
    const previous = (y - 1) * stride;
    for (let x = 0; x < stride; x += 1) {
      const value = inflated[input + x];
      const left = x >= channels ? raw[row + x - channels] : 0;
      const above = y > 0 ? raw[previous + x] : 0;
      const upperLeft = y > 0 && x >= channels ? raw[previous + x - channels] : 0;
      let reconstructed = value;
      if (filter === 1) reconstructed = value + left;
      else if (filter === 2) reconstructed = value + above;
      else if (filter === 3) reconstructed = value + Math.floor((left + above) / 2);
      else if (filter === 4) reconstructed = value + paeth(left, above, upperLeft);
      else if (filter !== 0) throw new Error(`unsupported PNG filter ${filter}`);
      raw[row + x] = reconstructed & 0xff;
    }
    input += stride;
  }
  const rgba = new Uint8Array(width * height * 4);
  for (let index = 0; index < width * height; index += 1) {
    rgba[index * 4] = raw[index * channels];
    rgba[index * 4 + 1] = raw[index * channels + 1];
    rgba[index * 4 + 2] = raw[index * channels + 2];
    rgba[index * 4 + 3] = channels === 4 ? raw[index * channels + 3] : 255;
  }
  return { width, height, data: rgba };
}

export function sample(image: PngImage, x: number, y: number): Rgba {
  if (
    !Number.isInteger(x) ||
    !Number.isInteger(y) ||
    x < 0 ||
    y < 0 ||
    x >= image.width ||
    y >= image.height
  ) {
    throw new Error(`sample outside capture: ${x},${y}`);
  }
  const index = (y * image.width + x) * 4;
  return [image.data[index], image.data[index + 1], image.data[index + 2], image.data[index + 3]];
}

export function hexColor(value: string): Rgba {
  const hex = value.startsWith("#") ? value.slice(1) : value;
  if (!/^[0-9a-f]{6}([0-9a-f]{2})?$/.test(hex)) throw new Error(`not an sRGB hex color: ${value}`);
  return [
    Number.parseInt(hex.slice(0, 2), 16),
    Number.parseInt(hex.slice(2, 4), 16),
    Number.parseInt(hex.slice(4, 6), 16),
    hex.length === 8 ? Number.parseInt(hex.slice(6, 8), 16) : 255,
  ];
}

export function colorDistance(left: Rgba, right: Rgba): number {
  return Math.max(
    Math.abs(left[0] - right[0]),
    Math.abs(left[1] - right[1]),
    Math.abs(left[2] - right[2]),
    Math.abs(left[3] - right[3]),
  );
}

export type Rect = { x: number; y: number; width: number; height: number };

export function equalRegions(
  image: PngImage,
  target: Rect,
  reference: Rect,
  tolerance: number,
): { equal: boolean; differentPixels: number; maxChannelDifference: number; totalPixels: number } {
  if (target.width !== reference.width || target.height !== reference.height) {
    throw new Error("region sizes differ");
  }
  let differentPixels = 0;
  let maxChannelDifference = 0;
  for (let y = 0; y < target.height; y += 1) {
    for (let x = 0; x < target.width; x += 1) {
      const left = sample(image, target.x + x, target.y + y);
      const right = sample(image, reference.x + x, reference.y + y);
      const distance = colorDistance(left, right);
      maxChannelDifference = Math.max(maxChannelDifference, distance);
      if (distance > tolerance) differentPixels += 1;
    }
  }
  return {
    equal: differentPixels === 0,
    differentPixels,
    maxChannelDifference,
    totalPixels: target.width * target.height,
  };
}

// The pixel closest to `color`, so a failed exact-colour assertion can say what was painted instead.
export function nearestColor(
  image: PngImage,
  color: Rgba,
): { x: number; y: number; color: Rgba; distance: number } | undefined {
  let best: { x: number; y: number; color: Rgba; distance: number } | undefined;
  for (let y = 0; y < image.height; y += 1) {
    for (let x = 0; x < image.width; x += 1) {
      const actual = sample(image, x, y);
      const distance = colorDistance(actual, color);
      if (!best || distance < best.distance) best = { x, y, color: actual, distance };
    }
  }
  return best;
}

export function colorBounds(image: PngImage, color: Rgba, tolerance = 0): Rect | undefined {
  let minX = image.width;
  let minY = image.height;
  let maxX = -1;
  let maxY = -1;
  for (let y = 0; y < image.height; y += 1) {
    for (let x = 0; x < image.width; x += 1) {
      if (colorDistance(sample(image, x, y), color) <= tolerance) {
        minX = Math.min(minX, x);
        minY = Math.min(minY, y);
        maxX = Math.max(maxX, x);
        maxY = Math.max(maxY, y);
      }
    }
  }
  if (maxX < minX || maxY < minY) return undefined;
  return { x: minX, y: minY, width: maxX - minX + 1, height: maxY - minY + 1 };
}
