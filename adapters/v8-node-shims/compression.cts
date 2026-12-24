// Stays (thin): CompressionStream and DecompressionStream, and zlib's stream functions, over the
// host's Rust codecs. The worker wraps both classes around zlib's streams
// (compression-streams.mjs), as it does in Node. No brotli encoder is in dui's tree, so brotli
// compression throws with its name; brotli decompression works.
import { absent, host } from "./host.cts";
const stream: typeof import("./stream.cts") = require("./stream.cts");
const buffer: typeof import("./buffer.cts") = require("./buffer.cts");

const { Buffer } = buffer;
type Kind = Parameters<typeof host.codecOpen>[0];
type Callback = (error?: Error | null, data?: Uint8Array) => void;

/** A Node Transform stream over one host codec. */
function codecStream(kind: Kind) {
  const id = host.codecOpen(kind);
  const run = (step: () => Uint8Array, callback: Callback) => {
    try {
      const bytes = step();
      callback(null, Buffer.from(bytes.buffer, bytes.byteOffset, bytes.byteLength));
    } catch (error) {
      callback(error instanceof Error ? error : new Error(String(error)));
    }
  };
  return new stream.Transform({
    transform(chunk: Uint8Array, _encoding: string, callback: Callback) {
      run(() => host.codecWrite(id, chunk), callback);
    },
    flush(callback: Callback) {
      run(() => host.codecFinish(id), callback);
    },
    destroy(error: Error | null, callback: (error: Error | null) => void) {
      host.codecClose(id);
      callback(error);
    },
  });
}

/** zlib's stream functions; the options of Node's (level, window) are not taken. */
const zlibStreams = {
  createDeflate: () => codecStream("deflate"),
  createDeflateRaw: () => codecStream("deflate-raw"),
  createGzip: () => codecStream("gzip"),
  createInflate: () => codecStream("inflate"),
  createInflateRaw: () => codecStream("inflate-raw"),
  createGunzip: () => codecStream("gunzip"),
  createBrotliDecompress: () => codecStream("brotli-decompress"),
  createBrotliCompress: absent("zlib.createBrotliCompress"),
  createZstdDecompress: absent("zlib.createZstdDecompress"),
};

const FORMATS = ["deflate", "deflate-raw", "gzip", "brotli"];
const ENCODE: Record<string, Kind | undefined> = {
  deflate: "deflate",
  "deflate-raw": "deflate-raw",
  gzip: "gzip",
};
const DECODE: Record<string, Kind> = {
  deflate: "inflate",
  "deflate-raw": "inflate-raw",
  gzip: "gunzip",
  brotli: "brotli-decompress",
};

function checkedFormat(className: string, format: unknown): string {
  const text = String(format);
  if (!FORMATS.includes(text)) {
    throw new TypeError(
      `Failed to construct '${className}': 1st argument value '${text}' is not a valid enum value of type CompressionFormat.`,
    );
  }
  return text;
}

function bytesOf(chunk: unknown): Uint8Array {
  if (chunk instanceof ArrayBuffer) return new Uint8Array(chunk);
  if (ArrayBuffer.isView(chunk))
    return new Uint8Array(chunk.buffer, chunk.byteOffset, chunk.byteLength);
  throw new TypeError("The chunk is not an ArrayBuffer or a view of one.");
}

const webStreams = require("web-streams-polyfill") as {
  TransformStream: typeof globalThis.TransformStream;
};

/** The readable and writable sides of one host codec, as the Compression standard has them. */
function codecPair(kind: Kind) {
  const id = host.codecOpen(kind);
  const enqueue = (controller: TransformStreamDefaultController<Uint8Array>, bytes: Uint8Array) => {
    if (bytes.byteLength > 0) controller.enqueue(new Uint8Array(bytes));
  };
  const step = (
    controller: TransformStreamDefaultController<Uint8Array>,
    produce: () => Uint8Array,
  ) => {
    try {
      enqueue(controller, produce());
    } catch (error) {
      throw new TypeError(error instanceof Error ? error.message : String(error), { cause: error });
    }
  };
  // `cancel` is in the Streams standard and the polyfill; TypeScript's ES2022 DOM types lack it.
  const transformer: Transformer<unknown, Uint8Array> & { cancel(): void } = {
    transform: (chunk, controller) => step(controller, () => host.codecWrite(id, bytesOf(chunk))),
    flush: (controller) => step(controller, () => host.codecFinish(id)),
    cancel: () => host.codecClose(id),
  };
  return new webStreams.TransformStream<unknown, Uint8Array>(transformer);
}

class CompressionStream {
  readonly #pair: TransformStream<unknown, Uint8Array>;
  constructor(format: string) {
    const checked = checkedFormat("CompressionStream", format);
    const kind = ENCODE[checked];
    if (!kind) throw new TypeError(`dui's V8 host has no ${checked} encoder`);
    this.#pair = codecPair(kind);
  }
  get readable() {
    return this.#pair.readable;
  }
  get writable() {
    return this.#pair.writable;
  }
}

class DecompressionStream {
  readonly #pair: TransformStream<unknown, Uint8Array>;
  constructor(format: string) {
    this.#pair = codecPair(DECODE[checkedFormat("DecompressionStream", format)]);
  }
  get readable() {
    return this.#pair.readable;
  }
  get writable() {
    return this.#pair.writable;
  }
}

const exported = { zlibStreams, CompressionStream, DecompressionStream };
export = exported;
