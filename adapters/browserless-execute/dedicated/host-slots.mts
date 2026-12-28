// Only the engine can distinguish a branded host object from an ordinary
// record inheriting its prototype. These calls use captured intrinsics and
// never inspect an application's enumerable properties.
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
