import { inputs } from "./input-rules.mts";
// Shared deterministic execution environment parameters and helpers for both
// the browserless executor and opt-in Chrome reference captures.
import { defaultNow, fixedDate } from "./clock.mts";

export { defaultNow, fixedDate };

export const defaultSeed = inputs.dui_default_seed();
export const defaultLocale = "en-US";
export const defaultTimezone = "UTC";
/** `navigator.hardwareConcurrency`, a value browsers report on many machines. */
export const hardwareConcurrency = inputs.dui_processors();
export const determinismSchemaVersion = 1;

export const INTEGER_TYPED_ARRAY_TAGS = new Set([
  "[object Int8Array]",
  "[object Uint8Array]",
  "[object Uint8ClampedArray]",
  "[object Int16Array]",
  "[object Uint16Array]",
  "[object Int32Array]",
  "[object Uint32Array]",
  "[object BigInt64Array]",
  "[object BigUint64Array]",
]);

export function createSeededPrng(seed = defaultSeed, { onRandom }: { onRandom?: () => void } = {}) {
  let randomState = seed >>> 0;
  function nextUint32() {
    randomState = inputs.dui_advance(randomState);
    return inputs.dui_word(randomState) >>> 0;
  }
  return {
    nextUint32,
    // A method keeps its name in the bundle, and applications see this function.
    random() {
      if (typeof onRandom === "function") onRandom();
      return inputs.dui_fraction(nextUint32());
    },
  };
}

/** The text of the identifier that the input rules wrote. */
export function readUuid(address: number) {
  return String.fromCharCode(...new Uint8Array(inputs.memory.buffer, address, 36));
}

/** Fills a view with the next words of a seeded generator, low byte first. */
export function fillSeededBytes<T extends ArrayBufferView>(view: T, nextUint32: () => number): T {
  const bytes = new Uint8Array(view.buffer, view.byteOffset, view.byteLength);
  let index = 0;
  while (index < bytes.length) {
    let word = nextUint32();
    for (let shift = 0; shift < 4 && index < bytes.length; shift += 1) {
      bytes[index] = word & 0xff;
      word >>>= 8;
      index += 1;
    }
  }
  return view;
}

export function createDeterministicCrypto(
  baseCrypto: Pick<Crypto, "subtle"> | undefined | null,
  nextUint32: () => number,
  {
    TypeErrorCtor = TypeError,
    DOMExceptionCtor = DOMException,
    onRandom,
  }: {
    TypeErrorCtor?: typeof TypeError;
    DOMExceptionCtor?: typeof DOMException;
    onRandom?: () => void;
  } = {},
) {
  function getRandomValues<T extends ArrayBufferView>(typedArray: T) {
    if (!ArrayBuffer.isView(typedArray)) {
      throw new TypeErrorCtor(
        "Failed to execute 'getRandomValues' on 'Crypto': parameter 1 is not of type 'ArrayBufferView'.",
      );
    }
    const tag = Object.prototype.toString.call(typedArray);
    if (!INTEGER_TYPED_ARRAY_TAGS.has(tag)) {
      throw new DOMExceptionCtor(
        "Failed to execute 'getRandomValues' on 'Crypto': The provided ArrayBufferView is not an integer array type.",
        "TypeMismatchError",
      );
    }
    if (inputs.dui_quota_exceeded(typedArray.byteLength)) {
      throw new DOMExceptionCtor(
        `Failed to execute 'getRandomValues' on 'Crypto': The ArrayBufferView's byte length (${typedArray.byteLength}) exceeds the number of bytes of entropy available via this API (65536).`,
        "QuotaExceededError",
      );
    }
    if (typeof onRandom === "function") onRandom();
    return fillSeededBytes(typedArray, nextUint32);
  }

  function randomUUID() {
    if (typeof onRandom === "function") onRandom();
    return readUuid(inputs.dui_uuid(nextUint32(), nextUint32(), nextUint32(), nextUint32()));
  }

  return {
    get [Symbol.toStringTag]() {
      return "Crypto";
    },
    get subtle() {
      return baseCrypto?.subtle;
    },
    getRandomValues,
    randomUUID,
  };
}
