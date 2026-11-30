import { deflateSync, inflateSync } from "node:zlib";

const SIGNATURE = Buffer.from([137, 80, 78, 71, 13, 10, 26, 10]);

function crc32(buffer) {
  let crc = 0xffffffff;
  for (const byte of buffer) {
    crc ^= byte;
    for (let bit = 0; bit < 8; bit++) crc = (crc >>> 1) ^ (crc & 1 ? 0xedb88320 : 0);
  }
  return (crc ^ 0xffffffff) >>> 0;
}

function chunk(type, data) {
  const body = Buffer.concat([Buffer.from(type), data]);
  const out = Buffer.alloc(12 + data.length);
  out.writeUInt32BE(data.length, 0);
  body.copy(out, 4);
  out.writeUInt32BE(crc32(body), 8 + data.length);
  return out;
}

function paeth(left, up, upLeft) {
  const estimate = left + up - upLeft;
  const leftDistance = Math.abs(estimate - left);
  const upDistance = Math.abs(estimate - up);
  const diagonal = Math.abs(estimate - upLeft);
  if (leftDistance <= upDistance && leftDistance <= diagonal) return left;
  if (upDistance <= diagonal) return up;
  return upLeft;
}

export function encodePng(width, height, rgba) {
  if (rgba.length !== width * height * 4) throw Error("png buffer length");
  const stride = width * 4;
  const raw = Buffer.alloc(height * (1 + stride));
  for (let y = 0; y < height; y++) {
    raw[y * (1 + stride)] = 0;
    rgba.copy(raw, y * (1 + stride) + 1, y * stride, (y + 1) * stride);
  }
  const ihdr = Buffer.alloc(13);
  ihdr.writeUInt32BE(width, 0);
  ihdr.writeUInt32BE(height, 4);
  ihdr[8] = 8;
  ihdr[9] = 6;
  return Buffer.concat([
    SIGNATURE,
    chunk("IHDR", ihdr),
    chunk("IDAT", deflateSync(raw)),
    chunk("IEND", Buffer.alloc(0)),
  ]);
}

export function decodePng(bytes) {
  const buffer = Buffer.isBuffer(bytes) ? bytes : Buffer.from(bytes);
  if (!buffer.subarray(0, 8).equals(SIGNATURE)) throw Error("not a png");
  let offset = 8;
  let width = 0;
  let height = 0;
  let bitDepth = 0;
  let colorType = 0;
  let interlace = 0;
  const parts = [];
  while (offset + 8 <= buffer.length) {
    const length = buffer.readUInt32BE(offset);
    const type = buffer.toString("ascii", offset + 4, offset + 8);
    const data = buffer.subarray(offset + 8, offset + 8 + length);
    offset += 12 + length;
    if (type === "IHDR") {
      width = data.readUInt32BE(0);
      height = data.readUInt32BE(4);
      bitDepth = data[8];
      colorType = data[9];
      interlace = data[12];
    } else if (type === "IDAT") parts.push(data);
    else if (type === "IEND") break;
  }
  if (bitDepth !== 8 || interlace !== 0) throw Error(`unsupported png bitDepth=${bitDepth} interlace=${interlace}`);
  const channels = { 0: 1, 2: 3, 4: 2, 6: 4 }[colorType];
  if (!channels) throw Error(`unsupported png color=${colorType}`);
  const raw = inflateSync(Buffer.concat(parts));
  const stride = width * channels;
  const expected = height * (1 + stride);
  if (raw.length < expected) throw Error(`png inflated ${raw.length} < ${expected}`);
  const rgba = Buffer.alloc(width * height * 4);
  let cursor = 0;
  let previous = Buffer.alloc(stride);
  for (let y = 0; y < height; y++) {
    const filter = raw[cursor++];
    const scanline = raw.subarray(cursor, cursor + stride);
    cursor += stride;
    const reconstructed = Buffer.alloc(stride);
    for (let index = 0; index < stride; index++) {
      const left = index >= channels ? reconstructed[index - channels] : 0;
      const up = previous[index];
      const upLeft = index >= channels ? previous[index - channels] : 0;
      let value = scanline[index];
      if (filter === 1) value += left;
      else if (filter === 2) value += up;
      else if (filter === 3) value += (left + up) >> 1;
      else if (filter === 4) value += paeth(left, up, upLeft);
      else if (filter !== 0) throw Error(`bad png filter ${filter}`);
      reconstructed[index] = value & 255;
    }
    previous = reconstructed;
    for (let x = 0; x < width; x++) {
      const target = (y * width + x) * 4;
      const source = x * channels;
      if (channels === 4) reconstructed.copy(rgba, target, source, source + 4);
      else if (channels === 3) {
        reconstructed.copy(rgba, target, source, source + 3);
        rgba[target + 3] = 255;
      } else if (channels === 1) {
        rgba[target] = rgba[target + 1] = rgba[target + 2] = reconstructed[source];
        rgba[target + 3] = 255;
      } else {
        rgba[target] = rgba[target + 1] = rgba[target + 2] = reconstructed[source];
        rgba[target + 3] = reconstructed[source + 1];
      }
    }
  }
  return { width, height, data: rgba };
}
