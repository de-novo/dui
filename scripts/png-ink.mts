import { inflateSync } from "node:zlib";

function dataByte(colorType: number): number {
  if (colorType === 0) return 1;
  if (colorType === 2) return 3;
  if (colorType === 4) return 2;
  if (colorType === 6) return 4;
  return 0;
}

function reconstruct(filter: number, left: number, up: number, upLeft: number): number {
  if (filter === 1) return left;
  if (filter === 2) return up;
  if (filter === 3) return Math.floor((left + up) / 2);
  if (filter === 4) {
    const estimate = left + up - upLeft;
    const dl = Math.abs(estimate - left);
    const du = Math.abs(estimate - up);
    const dul = Math.abs(estimate - upLeft);
    if (dl <= du && dl <= dul) return left;
    if (du <= dul) return up;
    return upLeft;
  }
  return 0;
}

export function pngHasInk(png: Buffer, inflate: (bytes: Buffer) => Buffer = inflateSync): boolean {
  if (png.subarray(0, 8).toString("hex") !== "89504e470d0a1a0a") return false;
  let offset = 8;
  let width = 0;
  let height = 0;
  let colorType = 0;
  let interlace = 0;
  const idat: Buffer[] = [];
  while (offset + 12 <= png.length) {
    const length = png.readUInt32BE(offset);
    const type = png.subarray(offset + 4, offset + 8).toString("ascii");
    const data = png.subarray(offset + 8, offset + 8 + length);
    if (type === "IHDR") {
      if (data.length !== 13 || data[8] !== 8) return false;
      width = data.readUInt32BE(0);
      height = data.readUInt32BE(4);
      colorType = data[9] ?? 0;
      interlace = data[12] ?? 0;
    } else if (type === "IDAT") {
      idat.push(data);
    } else if (type === "IEND") {
      break;
    }
    offset += 12 + length;
  }
  if (width < 2 || height < 2 || interlace !== 0 || dataByte(colorType) === 0) return false;
  const bpp = dataByte(colorType);
  const raw = inflate(Buffer.concat(idat));
  const stride = width * bpp;
  if (raw.length !== (stride + 1) * height) return false;
  let prev = Buffer.alloc(stride);
  let rowStart = 0;
  let first: number | undefined;
  const grayscale = colorType === 0 || colorType === 4;
  const hasAlpha = colorType === 4 || colorType === 6;
  for (let y = 0; y < height; y++) {
    const filter = raw[rowStart] ?? 0;
    const row = Buffer.from(raw.subarray(rowStart + 1, rowStart + 1 + stride));
    for (let i = 0; i < stride; i++) {
      const left = i >= bpp ? (row[i - bpp] ?? 0) : 0;
      const up = prev[i] ?? 0;
      const upLeft = i >= bpp ? (prev[i - bpp] ?? 0) : 0;
      const value = row[i] ?? 0;
      row[i] = (value + reconstruct(filter, left, up, upLeft)) & 255;
    }
    // Compare reconstructed pixels, including alpha. Hidden color channels
    // contribute nothing, but must stay intact for the next row's filters.
    for (let i = 0; i < stride; i += bpp) {
      const alpha = hasAlpha ? row[i + bpp - 1] : 255;
      const color = grayscale ? row[i] : row.readUIntBE(i, 3);
      const key = alpha === 0 ? 0 : color * 256 + alpha;
      if (first === undefined) first = key;
      else if (key !== first) return true;
    }
    prev = row;
    rowStart += stride + 1;
  }
  return false;
}
