// Leaving with step C: the parts of `node:util` that jsdom, undici and the worker use. `inspect`
// only formats log text, which never reaches a result.
import { withAbsent } from "./host.cts";
const types: typeof import("./util-types.cts") = require("./util-types.cts");

const CUSTOM = Symbol.for("nodejs.util.inspect.custom");
const PROMISIFY = Symbol.for("nodejs.util.promisify.custom");
/** Terminal colour codes: ESC, `[`, numbers, `m`. */
const ESCAPE_CODES = new RegExp(`${String.fromCharCode(27)}\\[[0-9;]*m`, "g");

function inspect(value: unknown, _options?: unknown): string {
  if (typeof value === "string") return `'${value}'`;
  if (value instanceof Error) return value.stack ?? String(value);
  if (typeof value === "function") return `[Function: ${value.name || "(anonymous)"}]`;
  if (value && typeof value === "object") {
    const custom = (value as Record<symbol, unknown>)[CUSTOM];
    if (typeof custom === "function") return String(custom.call(value, 2, {}, inspect));
    try {
      return JSON.stringify(value) ?? String(value);
    } catch {
      return Object.prototype.toString.call(value);
    }
  }
  return String(value);
}
inspect.custom = CUSTOM;
inspect.defaultOptions = {};

function format(first?: unknown, ...rest: unknown[]): string {
  if (typeof first !== "string") return [first, ...rest].map((part) => inspect(part)).join(" ");
  let used = 0;
  const text = first.replace(/%[sdifjoO%]/g, (token) => {
    if (token === "%%") return "%";
    if (used >= rest.length) return token;
    const value = rest[used++];
    switch (token) {
      case "%s":
        return typeof value === "string" ? value : inspect(value);
      case "%d":
      case "%i":
        return String(token === "%i" ? Math.trunc(Number(value)) : Number(value));
      case "%f":
        return String(Number(value));
      case "%j":
        return JSON.stringify(value);
      default:
        return inspect(value);
    }
  });
  return [
    text,
    ...rest.slice(used).map((part) => (typeof part === "string" ? part : inspect(part))),
  ].join(" ");
}

type NodeCallback = (error: unknown, value?: unknown) => void;

function promisify(original: (...args: any[]) => unknown) {
  const custom = (original as unknown as Record<symbol, unknown>)[PROMISIFY];
  if (typeof custom === "function") return custom;
  return function (this: unknown, ...args: unknown[]) {
    return new Promise((resolve, reject) => {
      const callback: NodeCallback = (error, value) => (error ? reject(error) : resolve(value));
      original.call(this, ...args, callback);
    });
  };
}
promisify.custom = PROMISIFY;

function inherits(child: Function, parent: Function): void {
  Object.setPrototypeOf(child.prototype, parent.prototype);
  Object.setPrototypeOf(child, parent);
}

function deprecate<T>(original: T): T {
  return original;
}

function debuglog() {
  const log = () => {};
  log.enabled = false;
  return log;
}

function isDeepStrictEqual(a: unknown, b: unknown): boolean {
  if (Object.is(a, b)) return true;
  if (typeof a !== "object" || typeof b !== "object" || a === null || b === null) return false;
  if (Object.getPrototypeOf(a) !== Object.getPrototypeOf(b)) return false;
  const keys = Object.keys(a);
  if (keys.length !== Object.keys(b).length) return false;
  return keys.every((key) =>
    isDeepStrictEqual((a as Record<string, unknown>)[key], (b as Record<string, unknown>)[key]),
  );
}

const exported = withAbsent("util", {
  inspect,
  format,
  formatWithOptions: (_options: unknown, ...args: unknown[]) => format(...args),
  promisify,
  inherits,
  deprecate,
  debuglog,
  debug: debuglog,
  isDeepStrictEqual,
  types,
  stripVTControlCharacters: (text: string) => text.replace(ESCAPE_CODES, ""),
  toUSVString: (text: string) =>
    text.replace(
      /[\uD800-\uDBFF](?![\uDC00-\uDFFF])|(?<![\uD800-\uDBFF])[\uDC00-\uDFFF]/g,
      "\uFFFD",
    ),
  get TextEncoder() {
    return globalThis.TextEncoder;
  },
  get TextDecoder() {
    return globalThis.TextDecoder;
  },
});
export = exported;
