// Source text, and the way between its UTF-8 bytes and the UTF-16 positions of the compiler.
import { readFileSync, statSync } from "node:fs";

const fileDataCache = new Map();

export function conversionForText(text) {
  const bytesAt = new Uint32Array(text.length + 1);
  let bytes = 0;
  let position = 0;
  while (position < text.length) {
    bytesAt[position] = bytes;
    const codePoint = text.codePointAt(position) ?? 0;
    bytes += codePoint <= 0x7f ? 1 : codePoint <= 0x7ff ? 2 : codePoint <= 0xffff ? 3 : 4;
    position += codePoint > 0xffff ? 2 : 1;
  }
  bytesAt[text.length] = bytes;
  return bytesAt;
}

export function fileData(file) {
  let stat;
  try {
    stat = statSync(file, { bigint: true });
  } catch {
    return null;
  }
  const key = `${stat.mtimeNs}:${stat.size}`;
  const cached = fileDataCache.get(file);
  if (cached?.key === key) return cached;
  let buffer;
  try {
    buffer = readFileSync(file);
  } catch {
    return null;
  }
  const text = buffer.toString("utf8");
  const data = { key, buffer, text, bytesAt: conversionForText(text) };
  fileDataCache.set(file, data);
  return data;
}

export function byteToPosition(data, byte) {
  const { bytesAt } = data;
  let low = 0;
  let high = bytesAt.length - 1;
  while (low < high) {
    const middle = Math.ceil((low + high) / 2);
    if (bytesAt[middle] <= byte) low = middle;
    else high = middle - 1;
  }
  return low;
}

function identifierPart(codePoint) {
  return /[$\p{ID_Continue}]/u.test(String.fromCodePoint(codePoint));
}

export function isIdentifierText(text) {
  return /^[$\p{ID_Start}][_$\p{ID_Continue}]*$/u.test(text);
}

function nameOffsetInRange(text, name) {
  if (typeof name !== "string" || !name) return -1;
  let at = text.indexOf(name);
  while (at >= 0) {
    const before = at > 0 ? text.codePointAt(at - 1) : 0;
    const afterAt = at + name.length;
    const after = afterAt < text.length ? text.codePointAt(afterAt) : 0;
    if ((!at || !identifierPart(before)) && (!after || !identifierPart(after))) return at;
    at = text.indexOf(name, at + 1);
  }
  return -1;
}

export function rangeData(data, query) {
  const range = data.buffer.subarray(query.start, query.end).toString("utf8");
  const nameOffset = nameOffsetInRange(range, query.name);
  const byteOffset =
    nameOffset >= 0
      ? query.start + Buffer.byteLength(range.slice(0, nameOffset), "utf8")
      : query.start;
  return { range, nameOffset, byteOffset };
}

export function clampPosition(position, length) {
  if (!Number.isFinite(position) || position < 0) return 0;
  if (position > length) return length;
  return position;
}

export function byteRange(data, start, end) {
  return {
    start: data.bytesAt[clampPosition(start, data.text.length)],
    end: data.bytesAt[clampPosition(end, data.text.length)],
  };
}
