// Seeds the random sources of this Node process. The DOM engine, the request bodies and the
// frames of a client document use them behind the application; a server entry uses them itself.
import crypto from 'node:crypto';
import { createDeterministicCrypto, createSeededPrng, fillSeededBytes, formatUuid } from './determinism.mjs';

const { webcrypto } = crypto;

function replace(target, members) {
  for (const [name, value] of Object.entries(members)) {
    if (typeof target[name] === 'function') {
      Object.defineProperty(value, 'name', { value: name, configurable: true });
      Object.defineProperty(target, name, { value, configurable: true, writable: true });
    }
  }
}

// The bytes a native fill of `view` from `offset` writes; both count elements of a typed array.
function filledPart(view, offset = 0, size = undefined) {
  const buffer = ArrayBuffer.isView(view) ? view.buffer : view;
  const unit = view.BYTES_PER_ELEMENT ?? 1;
  const start = offset * unit;
  return new Uint8Array(buffer, (view.byteOffset ?? 0) + start, size === undefined ? view.byteLength - start : size * unit);
}

// Each function first runs the native one, so that its checks and errors stay.
function seededNodeCrypto(random, nextUint32) {
  const { randomBytes, randomFillSync, randomInt } = crypto;
  const answer = (callback, value) => {
    if (typeof callback !== 'function') return value;
    process.nextTick(callback, null, value);
    return undefined;
  };
  const members = {
    randomBytes(size, callback) {
      return answer(callback, fillSeededBytes(randomBytes(size), nextUint32));
    },
    randomFillSync(view, offset, size) {
      randomFillSync(view, offset, size);
      fillSeededBytes(filledPart(view, offset, size), nextUint32);
      return view;
    },
    randomFill(view, ...rest) {
      const callback = rest.pop();
      if (typeof callback !== 'function') throw new TypeError('The "callback" argument must be of type function.');
      answer(callback, members.randomFillSync(view, ...rest));
    },
    randomInt(...args) {
      const callback = typeof args.at(-1) === 'function' ? args.pop() : undefined;
      randomInt(...args);
      const [min, max] = args.length > 1 && args[1] !== undefined ? args : [0, args[0]];
      return answer(callback, min + Math.floor(random() * (max - min)));
    },
    randomUUIDv7() {
      const bytes = fillSeededBytes(Buffer.alloc(16), nextUint32);
      bytes.writeUIntBE(Date.now(), 0, 6);
      bytes[6] = (bytes[6] & 0x0f) | 0x70;
      bytes[8] = (bytes[8] & 0x3f) | 0x80;
      return formatUuid(bytes);
    },
  };
  members.pseudoRandomBytes = members.randomBytes;
  return members;
}

// A symmetric key is random bytes; importing seeded ones gives the same kind of key. The key
// pairs and the random parts of asymmetric signatures come from OpenSSL and stay random.
function seededKeyGeneration(subtle, nextUint32) {
  const generateKey = subtle.generateKey.bind(subtle);
  const importKey = subtle.importKey.bind(subtle);
  const hashBlockBits = { 'SHA-1': 512, 'SHA-256': 512, 'SHA-384': 1024, 'SHA-512': 1024 };
  return {
    async generateKey(algorithm, extractable, usages) {
      const key = await generateKey(algorithm, extractable, usages);
      if (key.type !== 'secret') return key;
      const { name, hash, length } = key.algorithm;
      if (!/^(?:AES-|HMAC$)/.test(name)) return key;
      const bits = length ?? hashBlockBits[hash?.name];
      const bytes = fillSeededBytes(new Uint8Array(Math.ceil(bits / 8)), nextUint32);
      const parameters = name === 'HMAC' ? { name, hash, length: bits } : { name };
      return importKey('raw', bytes, parameters, extractable, usages);
    },
  };
}

export function seedHostRandomness(seed) {
  const { nextUint32, random } = createSeededPrng(seed);
  const { getRandomValues, randomUUID } = createDeterministicCrypto(webcrypto, nextUint32);
  replace(Math, { random });
  // `crypto.getRandomValues` and `crypto.subtle` are views of `crypto.webcrypto`.
  replace(crypto, { ...seededNodeCrypto(random, nextUint32), randomUUID });
  replace(webcrypto, { getRandomValues, randomUUID });
  replace(webcrypto.subtle, seededKeyGeneration(webcrypto.subtle, nextUint32));
}
