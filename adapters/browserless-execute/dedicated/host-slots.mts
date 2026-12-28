// Only the engine can distinguish a branded host object from an ordinary
// record inheriting its prototype. These calls use captured intrinsics and
// never inspect an application's enumerable properties.
import { types } from "node:util";
import { suspendingSignature } from "../worker-rules.mts";

type Checks = WeakMap<object, Function>;
const nativeAccessors: [object, string][] = [
  [Response.prototype, "status"],
  [Request.prototype, "method"],
  [AbortSignal.prototype, "aborted"],
  [CompressionStream.prototype, "readable"],
  [DecompressionStream.prototype, "readable"],
  [ByteLengthQueuingStrategy.prototype, "highWaterMark"],
  [CountQueuingStrategy.prototype, "highWaterMark"],
  [URL.prototype, "href"],
  [URLSearchParams.prototype, "size"],
];
const headersHas = Headers.prototype.has;
const wasm = WebAssembly;
const Tag = Reflect.get(wasm, "Tag");
const Exception = Reflect.get(wasm, "Exception");
const isTag = Exception?.prototype.is;
const tag = Tag && new Tag({ parameters: [] });
const exception = tag && Exception && new Exception(tag, []);
const getters = Object.entries({ Instance: "exports", Table: "length", Global: "value" }).map(
  ([name, key]) => ({
    name,
    read: Object.getOwnPropertyDescriptor(Reflect.get(wasm, name).prototype, key)!.get!,
  }),
);

export function registerHostChecks(checks: Checks) {
  for (const [prototype, property] of nativeAccessors) {
    const read = Object.getOwnPropertyDescriptor(prototype, property)?.get;
    if (read) checks.set(prototype, read);
  }
  checks.set(Headers.prototype, function (this: object) {
    Reflect.apply(headersHas, this, ["content-type"]);
  });
}

let signature: WebAssembly.Module | undefined;

export function registerWasmChecks(checks: Checks, realm: typeof WebAssembly) {
  if (!realm) return;
  for (const { name, read } of getters) {
    const ctor = Reflect.get(realm, name);
    if (ctor) checks.set(ctor.prototype, read);
  }
  const tagType = Reflect.get(realm, "Tag");
  const exceptionType = Reflect.get(realm, "Exception");
  if (tagType && exceptionType && exception) {
    checks.set(tagType.prototype, function (this: object) {
      Reflect.apply(isTag, exception, [this]);
    });
    checks.set(exceptionType.prototype, function (this: object) {
      Reflect.apply(isTag, this, [tag]);
    });
  }
  const suspending = Reflect.get(realm, "Suspending");
  if (suspending)
    checks.set(suspending.prototype, function (this: object) {
      // A non-callable object satisfies a function import only if it carries
      // the Suspending slot. No code or start section can execute here.
      signature ??= new wasm.Module(Uint8Array.from(suspendingSignature));
      return new wasm.Instance(signature, { "": { "": this as () => void } });
    });
}

// An iterator has no non-consuming public brand getter. These prototypes
// identify candidates only. Native cloning distinguishes iterator state
// from an ordinary record that happens to inherit the same prototype.
const iterators = new WeakSet<object>();
const localeName = Object.getOwnPropertyDescriptor(Intl.Locale.prototype, "baseName")!.get!;

export function registerRecordChecks(checks: Checks, realm: typeof globalThis) {
  const { Array, String, RegExp, Intl } = realm;
  const samples = [
    new Array().values(),
    Reflect.apply(String.prototype[Symbol.iterator], "", []),
    Reflect.apply(RegExp.prototype[Symbol.matchAll], new RegExp("a", "g"), [""]),
  ];
  if (Intl?.Locale) checks.set(Intl.Locale.prototype, localeName);
  if (Intl?.Segmenter) {
    const segments = new Intl.Segmenter("en").segment("");
    iterators.add(Object.getPrototypeOf(segments));
    iterators.add(Object.getPrototypeOf(segments[Symbol.iterator]()));
  }
  for (const sample of samples) {
    iterators.add(Object.getPrototypeOf(sample));
    iterators.add(Object.getPrototypeOf(Object.getPrototypeOf(sample)));
  }
}

export function needsNativeRecordCheck(value: object) {
  let proto = Object.getPrototypeOf(value);
  if (!proto) return true;
  while (proto && !types.isProxy(proto)) {
    if (iterators.has(proto)) return true;
    proto = Object.getPrototypeOf(proto);
  }
  return false;
}
