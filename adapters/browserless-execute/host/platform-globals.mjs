// Standard global objects the DOM engine lacks, taken from Node.
import { createDeterministicCrypto } from '../determinism.mjs';
import { noteRandomRead, seededUint32 } from '../time/randomness.mjs';
import { define, window } from './sandbox.mjs';
import { hostWork } from './task-boundary.mjs';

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

function bridgeAbortSignal(signal) {
  const controller = new globalThis.AbortController();
  if (signal.aborted) {
    controller.abort(signal.reason);
  } else {
    signal.addEventListener('abort', () => controller.abort(signal.reason), { once: true });
  }
  return controller.signal;
}
function sandboxRequestConstructor() {
  const NativeRequest = globalThis.Request;
  const SandboxRequest = new Proxy(NativeRequest, {
    construct(target, args, newTarget) {
      if (args.length === 0) {
        return Reflect.construct(target, args, newTarget === SandboxRequest ? target : newTarget);
      }
      const [input, init] = args;
      let resolvedInput = input;
      if (typeof input === 'string' || (window.URL && input instanceof window.URL) || input instanceof URL) {
        try {
          resolvedInput = new URL(String(input), window.location.href).href;
        } catch {
          resolvedInput = input;
        }
      }
      let resolvedInit = init;
      if (
        init
        && typeof init === 'object'
        && window.AbortSignal
        && init.signal instanceof window.AbortSignal
        && !(init.signal instanceof globalThis.AbortSignal)
      ) {
        resolvedInit = { ...init, signal: bridgeAbortSignal(init.signal) };
      }
      const nextArgs = args.length >= 2 ? [resolvedInput, resolvedInit] : [resolvedInput];
      return Reflect.construct(target, nextArgs, newTarget === SandboxRequest ? target : newTarget);
    },
  });
  return SandboxRequest;
}
export function installRequestGlobals() {
  if (typeof globalThis.Headers !== "undefined") define("Headers", globalThis.Headers);
  if (typeof globalThis.Response !== "undefined") define("Response", globalThis.Response);
  if (typeof globalThis.Request !== "undefined") define("Request", sandboxRequestConstructor());
}
