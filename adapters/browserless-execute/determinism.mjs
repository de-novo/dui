// Shared deterministic execution environment parameters and helpers for both
// the browserless executor and opt-in Chrome reference captures.
import { defaultNow, fixedDate } from './clock.mjs';

export { defaultNow, fixedDate };

export const defaultSeed = 0x762762;
export const defaultLocale = 'en-US';
export const defaultTimezone = 'UTC';
export const determinismSchemaVersion = 1;

export const defaultDeterminism = Object.freeze({
  schemaVersion: determinismSchemaVersion,
  fixedNow: defaultNow,
  seed: defaultSeed,
  locale: defaultLocale,
  timezone: defaultTimezone,
});

const HEX_BYTES = Array.from({ length: 256 }, (_, index) => index.toString(16).padStart(2, '0'));

export const INTEGER_TYPED_ARRAY_TAGS = new Set([
  '[object Int8Array]',
  '[object Uint8Array]',
  '[object Uint8ClampedArray]',
  '[object Int16Array]',
  '[object Uint16Array]',
  '[object Int32Array]',
  '[object Uint32Array]',
  '[object BigInt64Array]',
  '[object BigUint64Array]',
]);

export function createSeededPrng(seed = defaultSeed, { onRandom } = {}) {
  let randomState = seed >>> 0;
  function nextUint32() {
    randomState = (randomState + 0x6D2B79F5) >>> 0;
    let z = randomState;
    z = Math.imul(z ^ (z >>> 15), z | 1);
    z ^= z + Math.imul(z ^ (z >>> 7), z | 61);
    return (z ^ (z >>> 14)) >>> 0;
  }
  function random() {
    if (typeof onRandom === 'function') onRandom();
    return nextUint32() / 4294967296;
  }
  return { nextUint32, random };
}

export function createDeterministicCrypto(
  baseCrypto,
  nextUint32,
  { TypeErrorCtor = TypeError, DOMExceptionCtor = DOMException, onRandom } = {},
) {
  function getRandomValues(typedArray) {
    if (!ArrayBuffer.isView(typedArray)) {
      throw new TypeErrorCtor("Failed to execute 'getRandomValues' on 'Crypto': parameter 1 is not of type 'ArrayBufferView'.");
    }
    const tag = Object.prototype.toString.call(typedArray);
    if (!INTEGER_TYPED_ARRAY_TAGS.has(tag)) {
      throw new DOMExceptionCtor(
        "Failed to execute 'getRandomValues' on 'Crypto': The provided ArrayBufferView is not an integer array type.",
        'TypeMismatchError',
      );
    }
    if (typedArray.byteLength > 65536) {
      throw new DOMExceptionCtor(
        `Failed to execute 'getRandomValues' on 'Crypto': The ArrayBufferView's byte length (${typedArray.byteLength}) exceeds the number of bytes of entropy available via this API (65536).`,
        'QuotaExceededError',
      );
    }
    if (typeof onRandom === 'function') onRandom();
    const bytes = new Uint8Array(typedArray.buffer, typedArray.byteOffset, typedArray.byteLength);
    let index = 0;
    while (index < bytes.length) {
      let word = nextUint32();
      for (let shift = 0; shift < 4 && index < bytes.length; shift += 1) {
        bytes[index] = word & 0xff;
        word >>>= 8;
        index += 1;
      }
    }
    return typedArray;
  }

  function randomUUID() {
    const bytes = getRandomValues(new Uint8Array(16));
    bytes[6] = (bytes[6] & 0x0f) | 0x40;
    bytes[8] = (bytes[8] & 0x3f) | 0x80;
    return (
      HEX_BYTES[bytes[0]] + HEX_BYTES[bytes[1]] + HEX_BYTES[bytes[2]] + HEX_BYTES[bytes[3]] + '-' +
      HEX_BYTES[bytes[4]] + HEX_BYTES[bytes[5]] + '-' +
      HEX_BYTES[bytes[6]] + HEX_BYTES[bytes[7]] + '-' +
      HEX_BYTES[bytes[8]] + HEX_BYTES[bytes[9]] + '-' +
      HEX_BYTES[bytes[10]] + HEX_BYTES[bytes[11]] + HEX_BYTES[bytes[12]] + HEX_BYTES[bytes[13]] + HEX_BYTES[bytes[14]] + HEX_BYTES[bytes[15]]
    );
  }

  return {
    get [Symbol.toStringTag]() {
      return 'Crypto';
    },
    get subtle() {
      return baseCrypto?.subtle;
    },
    getRandomValues,
    randomUUID,
  };
}

export function buildChromeDeterminismScript({
  fixedNow = defaultNow,
  seed = defaultSeed,
  locale = defaultLocale,
  performanceNow = 0,
} = {}) {
  const safeNow = Number.isFinite(fixedNow) ? fixedNow : defaultNow;
  const safeSeed = (Number.isFinite(seed) ? seed : defaultSeed) >>> 0;
  const safeLocale = typeof locale === 'string' && locale.trim() ? locale.trim() : defaultLocale;
  const safePerformanceNow = Number.isFinite(performanceNow) ? performanceNow : 0;

  return `(() => {
  'use strict';
  const defaultNow = ${JSON.stringify(defaultNow)};
  const fixedNow = ${JSON.stringify(safeNow)};
  const seed = ${JSON.stringify(safeSeed)};
  const locale = ${JSON.stringify(safeLocale)};
  const performanceNow = ${JSON.stringify(safePerformanceNow)};
  const fixedDate = ${fixedDate.toString()};

  const NativeDate = globalThis.Date;
  Object.defineProperty(globalThis, 'Date', {
    value: fixedDate(NativeDate, fixedNow),
    configurable: true,
    writable: true,
  });

  if (globalThis.performance) {
    if (typeof Performance !== 'undefined' && Performance.prototype) {
      try {
        Object.defineProperty(Performance.prototype, 'now', {
          value: () => performanceNow,
          configurable: true,
          writable: true,
        });
      } catch {}
      try {
        Object.defineProperty(Performance.prototype, 'timeOrigin', {
          get: () => fixedNow,
          configurable: true,
        });
      } catch {}
    }
    try {
      Object.defineProperty(globalThis.performance, 'now', {
        value: () => performanceNow,
        configurable: true,
        writable: true,
      });
    } catch {}
    try {
      Object.defineProperty(globalThis.performance, 'timeOrigin', {
        get: () => fixedNow,
        configurable: true,
      });
    } catch {}
  }

  let randomState = seed >>> 0;
  function seededUint32() {
    randomState = (randomState + 0x6D2B79F5) >>> 0;
    let z = randomState;
    z = Math.imul(z ^ (z >>> 15), z | 1);
    z ^= z + Math.imul(z ^ (z >>> 7), z | 61);
    return (z ^ (z >>> 14)) >>> 0;
  }
  function seededRandom() {
    return seededUint32() / 4294967296;
  }
  Object.defineProperty(Math, 'random', {
    value: seededRandom,
    configurable: true,
    writable: true,
  });

  const HEX_BYTES = Array.from({ length: 256 }, (_, index) => index.toString(16).padStart(2, '0'));
  const INTEGER_TYPED_ARRAY_TAGS = new Set(${JSON.stringify([...INTEGER_TYPED_ARRAY_TAGS])});
  function deterministicGetRandomValues(typedArray) {
    if (!ArrayBuffer.isView(typedArray)) {
      throw new globalThis.TypeError("Failed to execute 'getRandomValues' on 'Crypto': parameter 1 is not of type 'ArrayBufferView'.");
    }
    const tag = Object.prototype.toString.call(typedArray);
    if (!INTEGER_TYPED_ARRAY_TAGS.has(tag)) {
      throw new globalThis.DOMException(
        "Failed to execute 'getRandomValues' on 'Crypto': The provided ArrayBufferView is not an integer array type.",
        'TypeMismatchError',
      );
    }
    if (typedArray.byteLength > 65536) {
      throw new globalThis.DOMException(
        \`Failed to execute 'getRandomValues' on 'Crypto': The ArrayBufferView's byte length (\${typedArray.byteLength}) exceeds the number of bytes of entropy available via this API (65536).\`,
        'QuotaExceededError',
      );
    }
    const bytes = new Uint8Array(typedArray.buffer, typedArray.byteOffset, typedArray.byteLength);
    let index = 0;
    while (index < bytes.length) {
      let word = seededUint32();
      for (let shift = 0; shift < 4 && index < bytes.length; shift += 1) {
        bytes[index] = word & 0xff;
        word >>>= 8;
        index += 1;
      }
    }
    return typedArray;
  }
  function deterministicRandomUUID() {
    const bytes = deterministicGetRandomValues(new Uint8Array(16));
    bytes[6] = (bytes[6] & 0x0f) | 0x40;
    bytes[8] = (bytes[8] & 0x3f) | 0x80;
    return (
      HEX_BYTES[bytes[0]] + HEX_BYTES[bytes[1]] + HEX_BYTES[bytes[2]] + HEX_BYTES[bytes[3]] + '-' +
      HEX_BYTES[bytes[4]] + HEX_BYTES[bytes[5]] + '-' +
      HEX_BYTES[bytes[6]] + HEX_BYTES[bytes[7]] + '-' +
      HEX_BYTES[bytes[8]] + HEX_BYTES[bytes[9]] + '-' +
      HEX_BYTES[bytes[10]] + HEX_BYTES[bytes[11]] + HEX_BYTES[bytes[12]] + HEX_BYTES[bytes[13]] + HEX_BYTES[bytes[14]] + HEX_BYTES[bytes[15]]
    );
  }
  if (typeof Crypto !== 'undefined' && Crypto.prototype) {
    try {
      Object.defineProperty(Crypto.prototype, 'getRandomValues', {
        value: deterministicGetRandomValues,
        configurable: true,
        writable: true,
      });
    } catch {}
    try {
      Object.defineProperty(Crypto.prototype, 'randomUUID', {
        value: deterministicRandomUUID,
        configurable: true,
        writable: true,
      });
    } catch {}
  }
  if (globalThis.crypto) {
    try {
      Object.defineProperty(globalThis.crypto, 'getRandomValues', {
        value: deterministicGetRandomValues,
        configurable: true,
        writable: true,
      });
    } catch {}
    try {
      Object.defineProperty(globalThis.crypto, 'randomUUID', {
        value: deterministicRandomUUID,
        configurable: true,
        writable: true,
      });
    } catch {}
  }

  if (globalThis.navigator) {
    const languages = Object.freeze([locale]);
    if (typeof Navigator !== 'undefined' && Navigator.prototype) {
      try {
        Object.defineProperty(Navigator.prototype, 'language', {
          get: () => locale,
          configurable: true,
        });
        Object.defineProperty(Navigator.prototype, 'languages', {
          get: () => languages,
          configurable: true,
        });
      } catch {}
    }
    try {
      Object.defineProperty(globalThis.navigator, 'language', {
        get: () => locale,
        configurable: true,
      });
      Object.defineProperty(globalThis.navigator, 'languages', {
        get: () => languages,
        configurable: true,
      });
    } catch {}
  }
})();`;
}
