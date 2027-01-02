import { unsupportedCall } from "./unsupported-calls.mts";
// The host owns the DOM receivers and each Window's intrinsics. Only primitive
// media facts and the result of JavaScript ToNumber cross the Wasm boundary.
import exceptions from "jsdom/lib/generated/idl/DOMException.js";
import media from "jsdom/lib/generated/idl/HTMLMediaElement.js";
import { putNumbers, rules } from "../worker-rules.mts";
import { define } from "./sandbox.mjs";

// A borrowed method accepts genuine snapshots from other Windows. Neither the
// receiver's prototype nor a page-defined length supplies the private data.
const snapshots = new WeakMap<object, Float64Array | null>();
const empty = new Float64Array();

export function installMediaRanges(page: Window & typeof globalThis) {
  const Type = page.TypeError;
  // With one argument, this Window's Math.max performs ToNumber and preserves
  // its result. Number() would accept BigInt, and host unary + throws in Node.
  const toNumber = page.Math.max;
  const illegal = (): never => {
    throw new Type("Illegal constructor");
  };
  function install(name: string, Interface: new () => object) {
    const Exposed = new Proxy(Interface, { apply: illegal, construct: illegal });
    const prototype = Exposed.prototype;
    Object.setPrototypeOf(Exposed, page.Function.prototype);
    Object.setPrototypeOf(prototype, page.Object.prototype);
    Object.defineProperty(prototype, "constructor", { value: Exposed });
    define(name, Exposed, page);
    return Exposed;
  }
  const { prototype } = install("TimeRanges", class TimeRanges {});

  // A player reads these codes while its module loads. No element has such an error here,
  // because the worker plays nothing. jsdom lacks the member as well.
  const MediaError = install("MediaError", class MediaError {});
  const codes = {
    MEDIA_ERR_ABORTED: 1,
    MEDIA_ERR_NETWORK: 2,
    MEDIA_ERR_DECODE: 3,
    MEDIA_ERR_SRC_NOT_SUPPORTED: 4,
  };
  for (const [name, value] of Object.entries(codes)) {
    for (const owner of [MediaError, MediaError.prototype]) {
      Object.defineProperty(owner, name, { value, enumerable: true });
    }
  }

  function members(target: object, properties: object) {
    for (const [key, descriptor] of Object.entries(Object.getOwnPropertyDescriptors(properties))) {
      Object.setPrototypeOf(descriptor.get ?? descriptor.value, page.Function.prototype);
      Object.defineProperty(target, key, descriptor);
    }
  }

  function read(receiver: object, end?: boolean, count?: number, index?: unknown) {
    const data = snapshots.get(receiver);
    if (data === undefined) throw new Type("Illegal invocation");
    if (count === 0) throw new Type("A range index is required.");
    // A hook may reenter the worker or throw any value. Finish coercion
    // before touching shared Wasm storage or reporting an unavailable range.
    const number = end === undefined ? 0 : toNumber(index as number);
    if (data === null) {
      throw exceptions.create(page, ["Media ranges are unavailable.", "NotSupportedError"]);
    }
    if (end === undefined) return data.length / 2;
    const time = rules.dui_media_range(putNumbers(data), number, end);
    if (Number.isNaN(time)) {
      throw exceptions.create(page, ["The range index is out of bounds.", "IndexSizeError"]);
    }
    return time;
  }

  members(prototype, {
    get length() {
      return read(this);
    },
    start(index: unknown) {
      return read(this, false, arguments.length, index);
    },
    end(index: unknown) {
      return read(this, true, arguments.length, index);
    },
  });

  function snapshot(receiver: object, key: string) {
    if (!media.is(receiver)) throw new Type("Illegal invocation");
    // Read the DOM's own facts, never application overrides of the getters.
    const element = media.convert(page, receiver);
    // jsdom lacks srcObject. Its write probe leaves an own data property.
    // An accessor on the receiver cannot establish that a provider is absent.
    const provider = Object.getOwnPropertyDescriptor(receiver, "srcObject");
    const known = rules.dui_media_empty(
      element.hasAttribute("src"),
      element.querySelector(":scope > source[src]") !== null,
      provider !== undefined && (!("value" in provider) || provider.value != null),
      element.currentSrc !== "",
      element.networkState,
      element.readyState,
      element.duration,
      element.paused,
    );
    if (!known) unsupportedCall(`HTMLMediaElement.${key}`);
    const object = Object.create(prototype);
    snapshots.set(object, known ? empty : null);
    return object;
  }

  members(page.HTMLMediaElement.prototype, {
    get error() {
      if (!media.is(this)) throw new Type("Illegal invocation");
      return null;
    },
    get buffered() {
      return snapshot(this, "buffered");
    },
    get played() {
      return snapshot(this, "played");
    },
    get seekable() {
      return snapshot(this, "seekable");
    },
  });
}
