// Only the engine can distinguish a branded host object from an ordinary
// record inheriting its prototype. These calls use captured intrinsics and
// never inspect an application's enumerable properties.
import { suspendingSignature } from "../worker-rules.mts";

type Checks = WeakMap<object, Function>;
const nativeAccessors: [object, string][] = [
  [Intl.Locale.prototype, "baseName"],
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

function validateHeaders(this: object) {
  Reflect.apply(headersHas, this, ["content-type"]);
}
const nativeReads = [
  ...nativeAccessors.map(
    ([prototype, key]) => Object.getOwnPropertyDescriptor(prototype, key)?.get,
  ),
  ...getters.map(({ read }) => read),
  validateHeaders,
].filter((read) => typeof read === "function");

// A changed prototype does not remove internal slots. Use the unbound
// intrinsics, including for objects whose own fields contain graph edges.
export function hasNativeSlots(value: object) {
  if (fetchObjects.has(value)) return true;
  for (const read of nativeReads) {
    try {
      Reflect.apply(read!, value, []);
      return true;
    } catch {
      /* different interface */
    }
  }
  return false;
}

export function registerHostChecks(checks: Checks) {
  for (const [prototype, property] of nativeAccessors) {
    const read = Object.getOwnPropertyDescriptor(prototype, property)?.get;
    if (read) checks.set(prototype, read);
  }
  checks.set(Headers.prototype, validateHeaders);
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

// Iterator.prototype.next is an observable operation. Remember the actual
// results of the intrinsic factories, before page code can run. Do not read
// iterator contents or use the current prototype as proof of its identity.
export function bindIterators(realm: typeof globalThis, handles: WeakSet<object>) {
  const wrapped = new Map<Function, Function>();
  function track(owner: object, keys: PropertyKey[]) {
    for (const key of keys) {
      const desc = Object.getOwnPropertyDescriptor(owner, key);
      if (typeof desc?.value !== "function") continue;
      const method: Function = desc.value;
      let hook = wrapped.get(method);
      if (!hook) {
        hook = new Proxy(method, {
          apply(original, receiver, args) {
            const result = Reflect.apply(original, receiver, args) as object;
            handles.add(result);
            return result;
          },
        });
        wrapped.set(method, hook);
      }
      Object.defineProperty(owner, key, { ...desc, value: hook });
    }
  }

  const { Array, String, Uint8Array, RegExp, Intl } = realm;
  const iterator = Object.getPrototypeOf(Object.getPrototypeOf(new Array().values()));
  const collection = ["entries", "keys", "values", Symbol.iterator];
  track(Array.prototype, collection);
  track(Object.getPrototypeOf(Uint8Array.prototype), collection);
  track(String.prototype, [Symbol.iterator]);
  track(RegExp.prototype, [Symbol.matchAll]);
  track(iterator, ["map", "filter", "drop", "take", "flatMap"]);
  const ctor = Reflect.get(realm, "Iterator");
  if (ctor) track(ctor, ["concat"]);
  if (Intl?.Segmenter) {
    const segments = new Intl.Segmenter("en").segment("");
    track(Object.getPrototypeOf(segments), [Symbol.iterator]);
    track(Intl.Segmenter.prototype, ["segment"]);
  }
}

// Some engines require an intact prototype for Fetch's getter checks.
// Record results at the host boundary while the internal slots are known.
// The weak registry retains neither a body nor any application property.
const fetchObjects = new WeakSet<object>();
export function rememberFetchObject<T extends object>(value: T): T {
  fetchObjects.add(value);
  return value;
}

export function bindFetchObjects(page: typeof globalThis) {
  function remember(owner: object, key: string, member: "value" | "get" = "value") {
    const descriptor = Object.getOwnPropertyDescriptor(owner, key);
    const original = descriptor?.[member];
    if (!descriptor || typeof original !== "function") return;
    const wrapped = new Proxy(original, {
      apply(method, receiver, args) {
        return rememberFetchObject(Reflect.apply(method, receiver, args) as object);
      },
    });
    Object.defineProperty(owner, key, { ...descriptor, [member]: wrapped });
  }
  for (const key of ["Request", "Response", "Headers"] as const) {
    const original = page[key];
    if (!original) continue;
    const bound: typeof original = new Proxy(original, {
      construct(target, args, newTarget): object {
        return rememberFetchObject(
          Reflect.construct(target, args, newTarget === bound ? target : newTarget),
        );
      },
    });
    Object.defineProperty(page, key, { value: bound });
    Object.defineProperty(original.prototype, "constructor", { value: bound });
    if (key !== "Headers") {
      remember(original.prototype, "clone");
      remember(original.prototype, "headers", "get");
    }
  }
  for (const key of ["json", "redirect", "error"]) remember(page.Response, key);
}
