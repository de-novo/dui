// Leaving with step C: `node:zlib` over the host's Rust codecs: the synchronous functions the worker
// uses, and the stream functions (compression.cts) that its CompressionStream wraps.
import { host, withAbsent } from "./host.cts";
const buffer: typeof import("./buffer.cts") = require("./buffer.cts");
const compression: typeof import("./compression.cts") = require("./compression.cts");

const { Buffer } = buffer;

/** Node's numbers for the names undici reads while it loads. */
const constants = {
  Z_NO_FLUSH: 0,
  Z_PARTIAL_FLUSH: 1,
  Z_SYNC_FLUSH: 2,
  Z_FULL_FLUSH: 3,
  Z_FINISH: 4,
  Z_BLOCK: 5,
  Z_OK: 0,
  Z_STREAM_END: 1,
  Z_NEED_DICT: 2,
  Z_ERRNO: -1,
  Z_STREAM_ERROR: -2,
  Z_DATA_ERROR: -3,
  Z_DEFAULT_COMPRESSION: -1,
  Z_DEFAULT_WINDOWBITS: 15,
  Z_DEFAULT_MEMLEVEL: 8,
  Z_DEFAULT_STRATEGY: 0,
  BROTLI_OPERATION_PROCESS: 0,
  BROTLI_OPERATION_FLUSH: 1,
  BROTLI_OPERATION_FINISH: 2,
  BROTLI_DECODE: 1,
  BROTLI_ENCODE: 0,
};

interface Options {
  level?: number;
  maxOutputLength?: number;
}

function limited(bytes: Uint8Array, options?: Options): InstanceType<typeof Buffer> {
  if (options?.maxOutputLength !== undefined && bytes.length > options.maxOutputLength) {
    throw Object.assign(
      new RangeError("Cannot create a Buffer larger than the maximum output length"),
      { code: "ERR_BUFFER_TOO_LARGE" },
    );
  }
  // The host's bytes are new and ours: a view over them, not a copy.
  return Buffer.from(bytes.buffer, bytes.byteOffset, bytes.byteLength);
}

const bytesOf = (data: string | Uint8Array) =>
  typeof data === "string" ? Buffer.from(data) : data;

const exported = withAbsent("zlib", {
  constants,
  ...constants,
  inflateSync: (data: Uint8Array, options?: Options) =>
    limited(host.inflate(bytesOf(data), false), options),
  inflateRawSync: (data: Uint8Array, options?: Options) =>
    limited(host.inflate(bytesOf(data), true), options),
  deflateSync: (data: string | Uint8Array, options?: Options) => {
    const level = options?.level === undefined || options.level < 0 ? 6 : options.level;
    return limited(host.deflate(bytesOf(data), level), options);
  },
  brotliDecompressSync: (data: Uint8Array, options?: Options) =>
    limited(host.brotliDecompress(bytesOf(data)), options),
  ...compression.zlibStreams,
});
export = exported;
