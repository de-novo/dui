// Standard global objects the DOM engine lacks, taken from Node.
import { trackCompression } from '../compression-streams.mts';
import { createDeterministicCrypto } from '../determinism.mts';
import { noteRandomRead, seededUint32 } from '../time/randomness.mts';
import { define, window } from './sandbox.mjs';
import { hostWork } from '../time/instant-host.mts';

// WebCrypto runs on threads. The document waits for its results as for its own work.
function trackCryptoOperations(subtle) {
  const prototype = Object.getPrototypeOf(subtle);
  for (const name of Object.getOwnPropertyNames(prototype)) {
    const operation = subtle[name];
    if (name === 'constructor' || typeof operation !== 'function') continue;
    const tracked = { [name](...args) { return hostWork(Reflect.apply(operation, subtle, args)); } }[name];
    Object.defineProperty(subtle, name, { value: tracked, configurable: true, writable: true });
  }
}
export function installCrypto() {
  trackCryptoOperations(globalThis.crypto.subtle);
  define('crypto', createDeterministicCrypto(globalThis.crypto, seededUint32, {
    TypeErrorCtor: window.TypeError,
    DOMExceptionCtor: window.DOMException,
    onRandom: noteRandomRead,
  }));
}

// jsdom does not implement the SVG anchor subclass used by framework runtime checks.
// Elements still come from jsdom; this only supplies the missing standard interface identity.
export function installPlatformGlobals() {
  trackCompression(hostWork);
  if (typeof window.SVGAElement === 'undefined' && typeof window.SVGElement === 'function') {
    define('SVGAElement', class SVGAElement extends window.SVGElement {});
  }
  // Standard web platform objects present in Node but absent from jsdom's window.
  for (const name of [
    "ByteLengthQueuingStrategy",
    "CountQueuingStrategy",
    "ReadableStream",
    "WritableStream",
    "TransformStream",
    "CompressionStream",
    "DecompressionStream",
    "TextEncoder",
    "TextDecoder",
    "structuredClone",
    "queueMicrotask",
    "AbortController",
    "AbortSignal",
    "EventTarget",
    "performance",
  ]) {
    if (typeof window[name] === "undefined" && typeof globalThis[name] !== "undefined") define(name, globalThis[name]);
  }
}
