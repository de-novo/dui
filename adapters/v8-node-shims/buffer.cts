// Leaving with step C: Node's Buffer, the parts jsdom, undici and the worker use. Text goes
// through the host's UTF-8 coding, the other encodings are done here.
import { host, withAbsent } from "./host.cts";

type Encoding = "utf8" | "utf16le" | "latin1" | "base64" | "base64url" | "hex" | "ascii";

const ALIASES: Record<string, Encoding> = {
  utf8: "utf8",
  "utf-8": "utf8",
  utf16le: "utf16le",
  "utf-16le": "utf16le",
  ucs2: "utf16le",
  "ucs-2": "utf16le",
  latin1: "latin1",
  binary: "latin1",
  base64: "base64",
  base64url: "base64url",
  hex: "hex",
  ascii: "ascii",
};

function encodingOf(name: unknown): Encoding {
  if (name === undefined || name === null) return "utf8";
  const encoding = ALIASES[String(name).toLowerCase()];
  if (!encoding) throw new TypeError(`Unknown encoding: ${String(name)}`);
  return encoding;
}

const BASE64 = "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

function base64Bytes(text: string): Uint8Array {
  const clean = text.replace(/[\s=]/g, "").replace(/-/g, "+").replace(/_/g, "/");
  const bytes = new Uint8Array(Math.floor((clean.length * 3) / 4));
  let bits = 0;
  let value = 0;
  let length = 0;
  for (const char of clean) {
    const digit = BASE64.indexOf(char);
    if (digit < 0) break;
    value = (value << 6) | digit;
    bits += 6;
    if (bits >= 8) {
      bits -= 8;
      bytes[length++] = (value >> bits) & 255;
    }
  }
  return bytes.subarray(0, length);
}

function base64Text(bytes: Uint8Array, url: boolean): string {
  let text = "";
  for (let at = 0; at < bytes.length; at += 3) {
    const [a, b = 0, c = 0] = [bytes[at], bytes[at + 1], bytes[at + 2]];
    const triple = (a << 16) | (b << 8) | c;
    text += BASE64[(triple >> 18) & 63] + BASE64[(triple >> 12) & 63];
    text += at + 1 < bytes.length ? BASE64[(triple >> 6) & 63] : "=";
    text += at + 2 < bytes.length ? BASE64[triple & 63] : "=";
  }
  return url ? text.replace(/\+/g, "-").replace(/\//g, "_").replace(/=+$/, "") : text;
}

function encode(text: string, encoding: Encoding): Uint8Array {
  switch (encoding) {
    case "utf8":
      return host.encodeText(text);
    case "utf16le": {
      const bytes = new Uint8Array(text.length * 2);
      for (let at = 0; at < text.length; at++) {
        const unit = text.charCodeAt(at);
        bytes[at * 2] = unit & 255;
        bytes[at * 2 + 1] = unit >> 8;
      }
      return bytes;
    }
    case "latin1":
    case "ascii":
      return Uint8Array.from(text, (char) => char.charCodeAt(0) & 255);
    case "base64":
    case "base64url":
      return base64Bytes(text);
    case "hex": {
      const bytes = new Uint8Array(text.length >> 1);
      for (let at = 0; at < bytes.length; at++) {
        const byte = parseInt(text.slice(at * 2, at * 2 + 2), 16);
        if (Number.isNaN(byte)) return bytes.subarray(0, at);
        bytes[at] = byte;
      }
      return bytes;
    }
  }
}

function decode(bytes: Uint8Array, encoding: Encoding): string {
  switch (encoding) {
    case "utf8":
      return host.decodeText(bytes, "utf-8", false);
    case "utf16le":
      return host.decodeText(bytes, "utf-16le", false);
    case "latin1":
      return host.decodeText(bytes, "latin1", false);
    case "ascii":
      return host.decodeText(
        bytes.map((byte) => byte & 127),
        "latin1",
        false,
      );
    case "base64":
    case "base64url":
      return base64Text(bytes, encoding === "base64url");
    case "hex":
      return Array.from(bytes, (byte) => byte.toString(16).padStart(2, "0")).join("");
  }
}

class Buffer extends Uint8Array {
  static from(value: unknown, encodingOrOffset?: unknown, length?: number): Buffer {
    if (typeof value === "string") return Buffer.#of(encode(value, encodingOf(encodingOrOffset)));
    if (value instanceof ArrayBuffer || value instanceof SharedArrayBuffer) {
      const offset = Number(encodingOrOffset ?? 0);
      return new Buffer(value as ArrayBuffer, offset, length ?? value.byteLength - offset);
    }
    if (ArrayBuffer.isView(value)) {
      return Buffer.#of(new Uint8Array(value.buffer, value.byteOffset, value.byteLength).slice());
    }
    if (value && typeof value === "object" && (value as { type?: string }).type === "Buffer") {
      return Buffer.#of(Uint8Array.from((value as { data: number[] }).data));
    }
    return Buffer.#of(Uint8Array.from(value as ArrayLike<number>));
  }
  static #of(bytes: Uint8Array): Buffer {
    return new Buffer(bytes.buffer as ArrayBuffer, bytes.byteOffset, bytes.byteLength);
  }
  static alloc(size: number, fill?: string | number, encoding?: string): Buffer {
    const buffer = new Buffer(size);
    if (fill !== undefined) buffer.fill(fill as number, 0, size, encoding);
    return buffer;
  }
  static allocUnsafe(size: number): Buffer {
    return new Buffer(size);
  }
  static allocUnsafeSlow(size: number): Buffer {
    return new Buffer(size);
  }
  static isBuffer(value: unknown): value is Buffer {
    return value instanceof Buffer;
  }
  static isEncoding(name: unknown): boolean {
    return typeof name === "string" && name.toLowerCase() in ALIASES;
  }
  static byteLength(value: unknown, encoding?: string): number {
    if (typeof value === "string") return encode(value, encodingOf(encoding)).length;
    return (value as ArrayBufferView | ArrayBuffer).byteLength;
  }
  static concat(list: readonly Uint8Array[], total?: number): Buffer {
    const length = total ?? list.reduce((sum, part) => sum + part.length, 0);
    const buffer = Buffer.alloc(length);
    let at = 0;
    for (const part of list) {
      if (at >= length) break;
      buffer.set(part.subarray(0, length - at), at);
      at += part.length;
    }
    return buffer;
  }
  static compare(a: Uint8Array, b: Uint8Array): number {
    for (let at = 0; at < Math.min(a.length, b.length); at++) {
      if (a[at] !== b[at]) return a[at] < b[at] ? -1 : 1;
    }
    return Math.sign(a.length - b.length);
  }
  override toString(encoding?: string, start = 0, end = this.length): string {
    return decode(this.subarray(start, end), encodingOf(encoding));
  }
  toJSON(): { type: "Buffer"; data: number[] } {
    return { type: "Buffer", data: Array.from(this) };
  }
  equals(other: Uint8Array): boolean {
    return Buffer.compare(this, other) === 0;
  }
  compare(other: Uint8Array): number {
    return Buffer.compare(this, other);
  }
  copy(target: Uint8Array, targetStart = 0, sourceStart = 0, sourceEnd = this.length): number {
    const part = this.subarray(
      sourceStart,
      Math.min(sourceEnd, sourceStart + target.length - targetStart),
    );
    target.set(part, targetStart);
    return part.length;
  }
  write(
    text: string,
    offset: number | string = 0,
    length?: number | string,
    encoding?: string,
  ): number {
    if (typeof offset === "string") [offset, encoding] = [0, offset];
    if (typeof length === "string") [length, encoding] = [undefined, length];
    const bytes = encode(text, encodingOf(encoding)).subarray(0, length ?? this.length - offset);
    const written = bytes.subarray(0, this.length - offset);
    this.set(written, offset);
    return written.length;
  }
  override fill(
    value: number | string | Uint8Array,
    start = 0,
    end = this.length,
    encoding?: string,
  ): this {
    if (typeof value === "number") return super.fill(value & 255, start, end);
    const bytes = typeof value === "string" ? encode(value, encodingOf(encoding)) : value;
    if (bytes.length === 0) return super.fill(0, start, end);
    for (let at = start; at < end; at++) this[at] = bytes[(at - start) % bytes.length];
    return this;
  }
  override indexOf(value: number | string | Uint8Array, from = 0, encoding?: string): number {
    if (typeof value === "number") return super.indexOf(value & 255, from);
    const needle = typeof value === "string" ? encode(value, encodingOf(encoding)) : value;
    outer: for (let at = Math.max(0, from); at <= this.length - needle.length; at++) {
      for (let k = 0; k < needle.length; k++) if (this[at + k] !== needle[k]) continue outer;
      return at;
    }
    return -1;
  }
  override includes(value: number | string | Uint8Array, from = 0, encoding?: string): boolean {
    return this.indexOf(value, from, encoding) !== -1;
  }
  #view(): DataView {
    return new DataView(this.buffer, this.byteOffset, this.byteLength);
  }
  readUInt8(at = 0): number {
    return this.#view().getUint8(at);
  }
  readUInt16BE(at = 0): number {
    return this.#view().getUint16(at);
  }
  readUInt16LE(at = 0): number {
    return this.#view().getUint16(at, true);
  }
  readUInt32BE(at = 0): number {
    return this.#view().getUint32(at);
  }
  readUInt32LE(at = 0): number {
    return this.#view().getUint32(at, true);
  }
  readInt8(at = 0): number {
    return this.#view().getInt8(at);
  }
  readInt16BE(at = 0): number {
    return this.#view().getInt16(at);
  }
  readInt16LE(at = 0): number {
    return this.#view().getInt16(at, true);
  }
  readInt32BE(at = 0): number {
    return this.#view().getInt32(at);
  }
  readInt32LE(at = 0): number {
    return this.#view().getInt32(at, true);
  }
  writeUInt8(value: number, at = 0): number {
    this.#view().setUint8(at, value);
    return at + 1;
  }
  writeUInt16BE(value: number, at = 0): number {
    this.#view().setUint16(at, value);
    return at + 2;
  }
  writeUInt16LE(value: number, at = 0): number {
    this.#view().setUint16(at, value, true);
    return at + 2;
  }
  writeUInt32BE(value: number, at = 0): number {
    this.#view().setUint32(at, value);
    return at + 4;
  }
  writeUInt32LE(value: number, at = 0): number {
    this.#view().setUint32(at, value, true);
    return at + 4;
  }
}

function isUtf8(bytes: Uint8Array): boolean {
  try {
    host.decodeText(bytes, "utf-8", true);
    return true;
  } catch {
    return false;
  }
}

function isAscii(bytes: Uint8Array): boolean {
  return bytes.every((byte) => byte < 128);
}

const exported = withAbsent("buffer", {
  Buffer,
  isUtf8,
  isAscii,
  kMaxLength: 2 ** 32,
  kStringMaxLength: 2 ** 29 - 24,
  constants: { MAX_LENGTH: 2 ** 32, MAX_STRING_LENGTH: 2 ** 29 - 24 },
  atob: (text: string) => decode(base64Bytes(text), "latin1"),
  btoa: (text: string) => base64Text(encode(text, "latin1"), false),
});
export = exported;
