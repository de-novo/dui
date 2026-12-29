// Web IDL exposes members declared by a [Global] interface on the global
// object. The inherited WorkerGlobalScope members live on its prototype.
// Keep the receiver checks and replacement setters in the receiving VM.
import type { Globals } from "./messages.mts";

export function globalBindings(global: Globals, prototype: EventTarget) {
  const Type = global.TypeError;
  const fn = global.Function.prototype;
  const properties = { configurable: true, enumerable: true };
  function brand(receiver: unknown) {
    if (receiver !== global) throw new Type("Illegal invocation");
  }
  function expose(holder: object, key: string, initial: unknown, replaceable = false) {
    function get(this: unknown) {
      brand(this);
      return initial;
    }
    function set(this: object, value: unknown) {
      brand(this);
      Object.defineProperty(this, key, { ...properties, value, writable: true });
    }
    Object.setPrototypeOf(get, fn);
    Object.defineProperty(get, "name", { value: "get " + key });
    if (replaceable) {
      Object.setPrototypeOf(set, fn);
      Object.defineProperty(set, "name", { value: "set " + key });
    }
    Object.defineProperty(holder, key, { ...properties, get, set: replaceable ? set : undefined });
  }
  function operation(holder: object, key: string, length: number) {
    const run = Reflect.get(global, key) as Function;
    const callable = {
      [key](this: unknown, ...args: unknown[]) {
        if (this != null) brand(this);
        return Reflect.apply(run, global, args);
      },
    }[key];
    Object.setPrototypeOf(callable, fn);
    Object.defineProperty(callable, "length", { value: length });
    if (holder !== global) Reflect.deleteProperty(global, key);
    Object.defineProperty(holder, key, { ...properties, writable: true, value: callable });
  }
  function installOperations() {
    for (const key of [
      "importScripts",
      "fetch",
      "structuredClone",
      "queueMicrotask",
      "reportError",
      "setTimeout",
      "setInterval",
      "clearTimeout",
      "clearInterval",
    ]) {
      operation(prototype, key, key === "importScripts" || key.startsWith("clear") ? 0 : 1);
    }
    for (const key of ["postMessage", "close", "requestAnimationFrame", "cancelAnimationFrame"]) {
      operation(global, key, key === "close" ? 0 : 1);
    }
  }
  return { expose, brand, installOperations };
}
