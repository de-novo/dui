// Only live handles, intrinsic conversions and delivery cross this boundary.
// Rust determines the conversion order and owns the numeric and CSS rules.
// @ts-expect-error jsdom does not ship declarations for its brand checks.
import ElementIDL from "jsdom/lib/generated/idl/Element.js";
// @ts-expect-error jsdom does not ship declarations for its brand checks.
import DocumentIDL from "jsdom/lib/generated/idl/Document.js";
// @ts-expect-error jsdom does not ship declarations for its IDL factories.
import ExceptionIDL from "jsdom/lib/generated/idl/DOMException.js";
import { window } from "../host/sandbox.mjs";
import { intersection as op, rules } from "../worker-rules.mts";

type Page = Window & typeof globalThis;
type Box = { x: number; y: number; width: number; height: number; displayNone?: boolean };
type Client = {
  clientLeft?: number;
  clientTop?: number;
  clientWidth?: number;
  clientHeight?: number;
};
type Subscription = {
  observe(target: Element): void;
  unobserve(target: Element): void;
  disconnect(): void;
};
type Options = {
  root: Document | Element | null;
  rootMargin: string;
  scrollMargin: string;
  delay: number;
  trackVisibility: boolean;
  unmeasured?: string;
  layout: Float64Array;
};

const encoder = new TextEncoder();
const decoder = new TextDecoder();
// A sweep can measure many targets against the same sorted thresholds.
// Only the box words change during measurement. Retain neither a Wasm
// view across memory growth nor an observer's list after disconnection.
let loadedLayout: WeakRef<Float64Array> | undefined;
const unmeasured = new Map([
  [op.DELAY, "delay"],
  [op.TRACK_VISIBILITY, "trackVisibility"],
]);

// Wasm can grow memory during any call. Obtain the pointer first and
// consume the resulting view before the next call or any application code.
function bytes(size: number) {
  const offset = rules.dui_intersection_text(size);
  if (!offset) throw new RangeError("Intersection margin exceeds worker memory");
  return new Uint8Array(rules.memory.buffer, offset, size);
}

function numbers(count: number) {
  const offset = rules.dui_intersection_numbers(count);
  if (!offset) throw new RangeError("Intersection thresholds exceed worker memory");
  return new Float64Array(rules.memory.buffer, offset, count);
}

function initialize(
  root: string,
  scroll: string,
  thresholds: number[],
  delay: number,
  track: boolean,
) {
  const first = encoder.encode(root);
  const second = encoder.encode(scroll);
  const input = bytes(first.length + second.length);
  input.set(first);
  input.set(second, first.length);
  loadedLayout = undefined;
  numbers(thresholds.length).set(thresholds);
  const count = rules.dui_intersection_init(first.length, delay, track);
  if (count <= op.HEADER) return count;
  const layout = numbers(count).slice();
  const text = bytes(layout[1]);
  return {
    rootMargin: decoder.decode(text.subarray(0, layout[0])),
    scrollMargin: decoder.decode(text.subarray(layout[0])),
    layout,
  };
}

// The lazy image path has no observer object and shares the same parser.
export function imageMargin(value: string) {
  const result = initialize(value, "", [], 0, false);
  return typeof result === "number" ? undefined : result.layout;
}

const styleOf = window.getComputedStyle.bind(window);
const parent = Object.getOwnPropertyDescriptor(window.Node.prototype, "parentElement")!.get!;
function clip(element: Element) {
  const css = styleOf(element);
  const facts = encoder.encode(
    [css.overflowX, css.overflowY, css.clipPath, css.transform].join("\0"),
  );
  bytes(facts.length).set(facts);
  return rules.dui_intersection_clip();
}

export function measuredIntersection(
  target: Box,
  root: Box,
  layout: Float64Array,
  element: Element,
  explicitRoot: Element | null,
  client: Client,
) {
  // A measured root is insufficient to reconstruct a different ancestor's
  // clip. Do not apply root or scroll margins through an unmeasured clip.
  if (layout[3] && !target.displayNone) {
    for (let node = parent.call(element); node && node !== explicitRoot; node = parent.call(node)) {
      if (clip(node) !== op.NO_CLIP) return undefined;
    }
  }
  const kind = explicitRoot ? clip(explicitRoot) : op.VIEWPORT;
  const data = numbers(layout.length);
  if (loadedLayout?.deref() !== layout) {
    data.set(layout);
    loadedLayout = new WeakRef(layout);
  }
  data.set([
    target.x,
    target.y,
    target.width,
    target.height,
    root.x,
    root.y,
    root.width,
    root.height,
    client.clientLeft ?? NaN,
    client.clientTop ?? NaN,
    client.clientWidth ?? NaN,
    client.clientHeight ?? NaN,
  ]);
  const hit = rules.dui_intersection_measure(!!target.displayNone || !!root.displayNone, kind);
  if (hit < 0) return undefined;
  const out = numbers(layout.length);
  return {
    root: out.slice(0, 4),
    intersection: out.slice(4, 8),
    intersectionRatio: out[8],
    thresholdIndex: out[9],
    isIntersecting: !!hit,
  };
}

function tag(value: unknown) {
  if (value === undefined) return op.UNDEFINED;
  if (value === null) return op.NULL;
  if (typeof value === "function") return op.CALLABLE;
  if (typeof value === "object") return op.OBJECT;
  return value === true ? op.TRUE : op.OTHER;
}

// Share the brand across Windows without sharing their constructors or
// treating a prototype, nodeType property or proxy as a platform object.
const slots = new WeakMap<object, { options: Options; subscription: Subscription }>();

export function observerInterface(
  page: Page,
  subscribe: (options: Options, notify: (entries: unknown[]) => void) => Subscription,
) {
  const { TypeError: Type, RangeError: Range, Array: List } = page;
  const { get, apply } = page.Reflect;
  const concat = page.String.prototype.concat;
  // A single argument to Math.max performs ToNumber, preserving -0 and
  // throwing this Window's TypeError on a BigInt or Symbol.
  const number = page.Math.max;
  const string = (value: unknown) =>
    value === undefined ? "" : apply(concat, "", [value as string]);
  const array = <T,>(items: Iterable<T>) => apply(Array.from, List, [items]) as T[];

  function convert(callback: unknown, input: unknown): Options {
    let action = rules.dui_intersection_step(op.CALLBACK, tag(callback), 0);
    let root: Document | Element | null = null;
    let rootMargin = "",
      scrollMargin = "",
      delay = 0,
      trackVisibility = false;
    const thresholds: number[] = [];
    const dict = input as object;
    let threshold: unknown, item: unknown;
    let method: () => unknown, next: () => unknown, iterator: object, result: object;
    for (;;) {
      let fact = op.UNDEFINED;
      let converted = 0;
      switch (action) {
        case op.DICTIONARY:
          fact = tag(input);
          break;
        case op.DELAY:
          delay = number(get(dict, "delay"));
          break;
        case op.ROOT: {
          const value = get(dict, "root");
          fact = ElementIDL.is(value)
            ? op.ELEMENT
            : DocumentIDL.is(value)
              ? op.DOCUMENT
              : tag(value);
          root = value ?? null;
          break;
        }
        case op.ROOT_MARGIN:
          rootMargin = string(get(dict, "rootMargin"));
          break;
        case op.SCROLL_MARGIN:
          scrollMargin = string(get(dict, "scrollMargin"));
          break;
        case op.THRESHOLD:
          fact = tag((threshold = get(dict, "threshold")));
          break;
        // GetMethod runs once for the union. A for-of would obtain the
        // method again and close the iterator on an abrupt conversion.
        case op.METHOD:
          fact = tag((method = get(threshold as object, Symbol.iterator)));
          break;
        case op.OPEN:
          fact = tag((iterator = apply(method!, threshold, []) as object));
          break;
        case op.NEXT_METHOD:
          fact = tag((next = get(iterator!, "next")));
          break;
        case op.NEXT:
          fact = tag((result = apply(next!, iterator!, []) as object));
          break;
        case op.DONE:
          fact = tag(!!get(result!, "done"));
          break;
        case op.VALUE:
          item = get(result!, "value");
          break;
        case op.SCALAR:
        case op.ITEM:
          converted = number((action === op.SCALAR ? threshold : item) as number);
          thresholds.push(converted);
          break;
        case op.TRACK_VISIBILITY:
          trackVisibility = !!get(dict, "trackVisibility");
          break;
        case op.INITIALIZE: {
          const parsed = initialize(rootMargin, scrollMargin, thresholds, delay, trackVisibility);
          if (parsed === op.INVALID_RANGE) throw new Range("Intersection threshold outside [0, 1]");
          if (typeof parsed === "number") {
            const member = parsed === op.INVALID_ROOT_MARGIN ? "rootMargin" : "scrollMargin";
            // The public DOMException constructor would reconvert both
            // strings through the page's replaceable String function.
            throw ExceptionIDL.create(page, [
              "Invalid IntersectionObserver " + member,
              "SyntaxError",
            ]);
          }
          return {
            ...parsed,
            root,
            trackVisibility,
            delay: parsed.layout[2],
            unmeasured: unmeasured.get(parsed.layout[4]),
          };
        }
        case op.TYPE_ERROR:
          throw new Type("Invalid IntersectionObserver argument");
        default:
          throw new Error("Unknown IntersectionObserver instruction");
      }
      action = rules.dui_intersection_step(action, fact, converted);
    }
  }

  function state(receiver: object) {
    const stored = slots.get(receiver);
    if (!stored) throw new Type("Illegal invocation");
    return stored;
  }
  function element(value: Element) {
    if (!ElementIDL.is(value)) throw new Type("Expected an Element");
    return value;
  }
  class IntersectionObserver {
    constructor(
      callback: (entries: unknown[], observer: object) => void,
      input: unknown = undefined,
    ) {
      const options = convert(callback, input);
      const subscription = subscribe(options, (entries) =>
        apply(callback, this, [array(entries), this]),
      );
      slots.set(this, { options, subscription });
    }
    get root() {
      return state(this).options.root;
    }
    get rootMargin() {
      return state(this).options.rootMargin;
    }
    get scrollMargin() {
      return state(this).options.scrollMargin;
    }
    get thresholds() {
      const { layout } = state(this).options;
      return Object.freeze(array(layout.subarray(op.HEADER)));
    }
    get delay() {
      return state(this).options.delay;
    }
    get trackVisibility() {
      return state(this).options.trackVisibility;
    }
    observe(target: Element) {
      state(this).subscription.observe(element(target));
    }
    unobserve(target: Element) {
      state(this).subscription.unobserve(element(target));
    }
    disconnect() {
      state(this).subscription.disconnect();
    }
    takeRecords() {
      state(this);
      return new List();
    }
  }
  // Expose Web IDL members, leaving the scheduler and registration maps
  // private. Calling the interface without new also throws in this Window.
  const bound = new Proxy(IntersectionObserver, {
    apply() {
      throw new Type("IntersectionObserver requires new");
    },
  });
  const prototype = bound.prototype;
  Object.setPrototypeOf(bound, page.Function.prototype);
  Object.setPrototypeOf(prototype, page.Object.prototype);
  Object.defineProperty(prototype, "constructor", { value: bound });
  for (const key of Object.getOwnPropertyNames(prototype)) {
    if (key === "constructor") continue;
    const descriptor = Object.getOwnPropertyDescriptor(prototype, key)!;
    Object.setPrototypeOf(descriptor.get ?? descriptor.value, page.Function.prototype);
    Object.defineProperty(prototype, key, { enumerable: true });
  }
  return bound;
}
