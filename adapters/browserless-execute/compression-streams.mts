// Node's built-in streams do not expose pending codec work to the virtual clock.
import type { Transform } from "node:stream";
import { types } from "node:util";
import { compress, decompress } from "./compression-codecs.mts";

const { TransformStream, TypeError } = globalThis;
type Track = <T>(pending: Promise<T>) => Promise<T>;
type Format = keyof typeof compress;

function bytesOf(chunk: unknown) {
  if (types.isArrayBuffer(chunk)) return Buffer.from(chunk);
  if (ArrayBuffer.isView(chunk) && types.isArrayBuffer(chunk.buffer)) {
    return Buffer.from(chunk.buffer, chunk.byteOffset, chunk.byteLength);
  }
  throw new TypeError("The chunk is not an ArrayBuffer or a view of one.");
}

function transformer(
  codec: Transform,
  track: Track,
): Transformer<unknown, Uint8Array> & { cancel(): void } {
  const failed = new Promise<never>((_, reject) => {
    codec.once("error", (error) => reject(new TypeError(error.message, { cause: error })));
  });
  failed.catch(() => {});
  // Track only an outstanding native write or flush. A reader can wait on
  // an application timer between chunks, even while the stream stays open.
  const work = (start: (done: () => void) => void) =>
    track(Promise.race([new Promise<void>(start), failed]));
  return {
    start(controller) {
      codec.on("data", (chunk: Buffer) => controller.enqueue(new Uint8Array(chunk)));
    },
    transform(chunk) {
      const bytes = bytesOf(chunk);
      return work((done) => codec.write(bytes, done));
    },
    flush() {
      return work((done) => {
        codec.once("end", done);
        codec.end();
      });
    },
    cancel() {
      codec.destroy();
    },
  };
}

function install(
  name: "CompressionStream" | "DecompressionStream",
  factories: typeof compress | typeof decompress,
  track: Track,
) {
  const Native = globalThis[name];
  class Tracked extends Native {
    readonly #pair;

    constructor(format: CompressionFormat) {
      super(format);
      const codec = factories[`${format}` as Format]({ rejectGarbageAfterEnd: true });
      this.#pair = new TransformStream(transformer(codec, track));
    }

    get readable() {
      return this.#pair.readable;
    }
    get writable() {
      return this.#pair.writable;
    }
  }
  Object.defineProperty(Tracked, "name", { value: Native.name, configurable: true });
  Object.defineProperty(globalThis, name, { value: Tracked, configurable: true, writable: true });
}

export function trackCompression(track: Track) {
  install("CompressionStream", compress, track);
  install("DecompressionStream", decompress, track);
}
