// Leaving with step C: the parts of `node:crypto` that the worker, jsdom and undici use. SHA-256
// is the host's. The random functions only check their arguments: the worker replaces every one
// with its seeded version (host-randomness.mjs) before any page runs, so no byte of the machine's
// randomness is ever used.
import { absent, host, withAbsent } from "./host.cts";
const buffer: typeof import("./buffer.cts") = require("./buffer.cts");

const { Buffer } = buffer;

class Hash {
  #parts: Uint8Array[] = [];
  update(data: string | Uint8Array, encoding?: string): this {
    this.#parts.push(typeof data === "string" ? Buffer.from(data, encoding) : data);
    return this;
  }
  digest(encoding?: string) {
    const bytes = host.digest("SHA-256", Buffer.concat(this.#parts));
    const digest = Buffer.from(bytes.buffer, bytes.byteOffset, bytes.byteLength);
    return encoding ? digest.toString(encoding) : digest;
  }
}

function createHash(algorithm: string): Hash {
  if (algorithm.toLowerCase() !== "sha256") return absent(`crypto.createHash('${algorithm}')`)();
  return new Hash();
}

function hash(algorithm: string, data: string | Uint8Array, encoding = "hex") {
  return createHash(algorithm).update(data).digest(encoding);
}

function checkedView<T extends ArrayBufferView>(view: T): T {
  if (!ArrayBuffer.isView(view))
    throw new TypeError('The "typedArray" argument must be an instance of a typed array');
  if (view.byteLength > 65_536)
    throw new RangeError(
      "The ArrayBufferView's byte length exceeds the number of bytes of entropy available via this API (65536)",
    );
  return view;
}

const DIGESTS: Record<string, "SHA-256" | "SHA-384" | "SHA-512"> = {
  "SHA-256": "SHA-256",
  "SHA-384": "SHA-384",
  "SHA-512": "SHA-512",
};

/** The Web Crypto standard's error for an operation or algorithm this host does not have: a
 * DOMException named NotSupportedError, with the name of what is missing. Never a made-up value. */
function notSupported(what: string): Error {
  return new globalThis.DOMException(`dui's V8 host has no ${what}`, "NotSupportedError");
}

/** Web Crypto: `digest` of the SHA-2 family from the host; every other operation rejects as the
 * standard rejects an unsupported one, with its name. */
class SubtleCrypto {
  async digest(
    algorithm: string | { name: string },
    data: ArrayBuffer | ArrayBufferView,
  ): Promise<ArrayBuffer> {
    const name = (typeof algorithm === "string" ? algorithm : algorithm.name).toUpperCase();
    const known = DIGESTS[name];
    if (!known) throw notSupported(`digest ${name}`);
    const bytes =
      data instanceof ArrayBuffer
        ? new Uint8Array(data)
        : new Uint8Array(data.buffer, data.byteOffset, data.byteLength);
    const digest = host.digest(known, bytes);
    return digest.buffer.slice(
      digest.byteOffset,
      digest.byteOffset + digest.byteLength,
    ) as ArrayBuffer;
  }
}
for (const name of [
  "encrypt",
  "decrypt",
  "sign",
  "verify",
  "generateKey",
  "deriveKey",
  "deriveBits",
  "importKey",
  "exportKey",
  "wrapKey",
  "unwrapKey",
]) {
  Object.defineProperty(SubtleCrypto.prototype, name, {
    value: async () => {
      throw notSupported(`crypto.subtle.${name}`);
    },
    configurable: true,
    writable: true,
  });
}

const webcrypto = {
  getRandomValues: <T extends ArrayBufferView>(view: T): T => checkedView(view),
  randomUUID: () => "00000000-0000-4000-8000-000000000000",
  subtle: new SubtleCrypto(),
};

const exported = withAbsent("crypto", {
  createHash,
  hash,
  getHashes: () => ["sha256"],
  randomBytes: (size: number) => Buffer.alloc(size),
  randomFillSync: <T extends ArrayBufferView>(view: T) => view,
  randomInt: (min: number, max?: number) => (max === undefined ? 0 : min),
  randomUUID: webcrypto.randomUUID,
  getRandomValues: webcrypto.getRandomValues,
  webcrypto,
  timingSafeEqual: (a: Uint8Array, b: Uint8Array) =>
    a.length === b.length && Buffer.compare(a, b) === 0,
});
export = exported;
