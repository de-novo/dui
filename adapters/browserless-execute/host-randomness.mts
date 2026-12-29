import { inputs } from "./input-rules.mts";
// Seeds the random sources of this Node process. The DOM engine, the request bodies and the
// frames of a client document use them behind the application; a server entry uses them itself.
import crypto from "node:crypto";
import {
  createDeterministicCrypto,
  createSeededPrng,
  fillSeededBytes,
  formatUuid,
} from "./determinism.mts";
import { noteUnseededObjects, seededNodeKeys } from "./seeded-node-keys.mjs";
import { seededSubtle } from "./seeded-subtle.mjs";

const { webcrypto } = crypto;

function replace(target: object, members: object) {
  for (const [name, value] of Object.entries(members)) {
    if (typeof Reflect.get(target, name) === "function") {
      Object.defineProperty(value, "name", { value: name, configurable: true });
      Object.defineProperty(target, name, { value, configurable: true, writable: true });
    }
  }
}

// The bytes a native fill of `view` from `offset` writes; both count elements of a typed array.
function filledPart(view: NodeJS.ArrayBufferView, offset = 0, size?: number) {
  const buffer = ArrayBuffer.isView(view) ? view.buffer : view;
  const unit = "BYTES_PER_ELEMENT" in view ? view.BYTES_PER_ELEMENT : 1;
  const start = offset * unit;
  return new Uint8Array(
    buffer,
    (view.byteOffset ?? 0) + start,
    size === undefined ? view.byteLength - start : size * unit,
  );
}

// Each function first runs the native one, so that its checks and errors stay.
function seededNodeCrypto(random: () => number, nextUint32: () => number) {
  const { randomBytes, randomFillSync, randomInt } = crypto;
  const answer = (callback: unknown, value: unknown) => {
    if (typeof callback !== "function") return value;
    process.nextTick(callback, null, value);
    return undefined;
  };
  const members = {
    randomBytes(size: number, callback?: unknown) {
      return answer(callback, fillSeededBytes(randomBytes(size), nextUint32));
    },
    randomFillSync(view: NodeJS.ArrayBufferView, offset?: number, size?: number) {
      randomFillSync(view, offset, size);
      fillSeededBytes(filledPart(view, offset, size), nextUint32);
      return view;
    },
    randomFill(view: NodeJS.ArrayBufferView, ...rest: unknown[]) {
      const callback = rest.pop();
      if (typeof callback !== "function")
        throw new TypeError('The "callback" argument must be of type function.');
      answer(callback, Reflect.apply(members.randomFillSync, members, [view, ...rest]));
    },
    randomInt(...args: unknown[]) {
      const callback = typeof args.at(-1) === "function" ? args.pop() : undefined;
      Reflect.apply(randomInt, crypto, args);
      const [min, max] = args.length > 1 && args[1] !== undefined ? args : [0, args[0]];
      return answer(callback, inputs.dui_integer(random(), min as number, max as number));
    },
    randomUUIDv7() {
      const bytes = fillSeededBytes(Buffer.alloc(16), nextUint32);
      bytes.writeUIntBE(Date.now(), 0, 6);
      bytes[6] = inputs.dui_version(bytes[6], 7);
      bytes[8] = inputs.dui_variant(bytes[8]);
      return formatUuid(bytes);
    },
  };
  return { ...members, pseudoRandomBytes: members.randomBytes };
}

/** Seeds this process. `noteUnseeded` receives the name of every operation that stays random. */
export function seedHostRandomness(seed: number, noteUnseeded: (name: string) => void = () => {}) {
  const { nextUint32, random } = createSeededPrng(seed);
  const { getRandomValues, randomUUID } = createDeterministicCrypto(undefined, nextUint32);
  replace(Math, { random });
  // `crypto.getRandomValues` and `crypto.subtle` are views of `crypto.webcrypto`.
  replace(crypto, {
    ...seededNodeCrypto(random, nextUint32),
    ...seededNodeKeys(nextUint32, noteUnseeded),
    randomUUID,
  });
  noteUnseededObjects(replace, noteUnseeded);
  replace(webcrypto, { getRandomValues, randomUUID });
  replace(webcrypto.subtle, seededSubtle(webcrypto.subtle, nextUint32, noteUnseeded));
}
