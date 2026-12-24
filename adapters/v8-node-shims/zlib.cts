// Leaving with step C: the synchronous `node:zlib` functions the worker uses, over the host's
// Rust decoders. Its streams are absent: only undici's HTTP decoding would use them.
import { absent, host, withAbsent } from "./host.cts";
const buffer: typeof import("./buffer.cts") = require("./buffer.cts");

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
  return Buffer.from(bytes);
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
  createInflate: absent("zlib.createInflate"),
  createInflateRaw: absent("zlib.createInflateRaw"),
  createGunzip: absent("zlib.createGunzip"),
  createBrotliDecompress: absent("zlib.createBrotliDecompress"),
  createZstdDecompress: absent("zlib.createZstdDecompress"),
});
export = exported;
