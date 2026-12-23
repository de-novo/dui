// CompressionStream and DecompressionStream that tell when the threads of this process work for
// them. Those of Node do not, so the time at which their results arrive would vary.
import { types } from 'node:util';
import zlib from 'node:zlib';

const { TransformStream, TypeError } = globalThis;
const codecs = {
  CompressionStream: {
    deflate: zlib.createDeflate, 'deflate-raw': zlib.createDeflateRaw, gzip: zlib.createGzip,
    brotli: zlib.createBrotliCompress,
  },
  DecompressionStream: {
    deflate: zlib.createInflate, 'deflate-raw': zlib.createInflateRaw, gzip: zlib.createGunzip,
    brotli: zlib.createBrotliDecompress,
  },
};

function bytesOf(chunk) {
  if (types.isArrayBuffer(chunk)) return Buffer.from(chunk);
  if (ArrayBuffer.isView(chunk) && types.isArrayBuffer(chunk.buffer)) return Buffer.from(chunk.buffer, chunk.byteOffset, chunk.byteLength);
  throw new TypeError('The chunk is not an ArrayBuffer or a view of one.');
}
function codecTransformer(codec, track) {
  let failure;
  const failed = new Promise((_, reject) => {
    codec.once('error', (error) => {
      failure ??= new TypeError(error.message, { cause: error });
      reject(failure);
    });
  });
  failed.catch(() => {});
  const work = (start) => track(Promise.race([new Promise(start), failed]));
  return {
    start(controller) {
      codec.on('data', (chunk) => controller.enqueue(new Uint8Array(chunk)));
    },
    transform(chunk) {
      const bytes = bytesOf(chunk);
      return work((resolve) => { codec.write(bytes, resolve); });
    },
    flush: () => work((resolve) => {
      codec.once('end', resolve);
      codec.end();
    }),
    cancel() {
      codec.destroy();
    },
  };
}

function trackedStream(Native, create, track) {
  const Tracked = class extends Native {
    #pair;

    constructor(format) {
      // The native constructor checks the format.
      super(format);
      this.#pair = new TransformStream(codecTransformer(create[`${format}`]({ rejectGarbageAfterEnd: true }), track));
    }

    get readable() { return this.#pair.readable; }

    get writable() { return this.#pair.writable; }
  };
  Object.defineProperty(Tracked, 'name', { value: Native.name, configurable: true });
  return Tracked;
}

/** Replaces both classes of this process; `track` receives a promise for each piece of work. */
export function trackCompression(track) {
  for (const [name, create] of Object.entries(codecs)) {
    Object.defineProperty(globalThis, name, {
      value: trackedStream(globalThis[name], create, track), configurable: true, writable: true,
    });
  }
}
