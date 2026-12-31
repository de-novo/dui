// Rust owns the observer queues and measurements. Only the live DOM, JS
// identities, realm intrinsics, scheduling and callback calls stay here.
import ElementIDL from "jsdom/lib/generated/idl/Element.js";
import DocumentIDL from "jsdom/lib/generated/idl/Document.js";
import ExceptionIDL from "jsdom/lib/generated/idl/DOMException.js";
import { sha256Hex } from "../host/digest.mjs";
import { recordThrown } from "../host/error-handles.mts";
import { hostObserver } from "../host/observers.mts";
import type { HostObserver } from "../host/observers.mts";
import { height, liveResizeEnabled, width } from "../host/options.mts";
import { xpath } from "../host/paths.mts";
import { define, recordMissingBrowserApi, window } from "../host/sandbox.mjs";
import { scrollStyleRevision } from "../style/cssom-writes.mjs";
import { virtualNow } from "../time/instant-host.mts";
import { intersection as op, putUnits, readUnits, resize, rules } from "../worker-rules.mts";
import { bindResizeDelivery, currentRectangle } from "../report/replay-time.mts";
import { rectObject, transformNeedsVisualRect } from "../run/replay-access.mts";
import {
  boxLookups,
  boxLookupsAligned,
  capturingReadTime,
  layoutMeasurements,
  movedIntersections,
  movedMetrics,
  measurementBoxFor,
  nodeDocument,
  notePendingResize,
  priorLookupIndex,
  recordMeasurementRead,
  rectMeasurementAnswer,
  setCapturingReadTime,
  setResizeCallbackBox,
  type Box as LayoutBox,
} from "./past-reads.mts";
import { checkingSweep, clearSweepLayout, setCheckingSweep } from "../document/observations.mts";
import {
  elementScrollOffset,
  hasElementScroll,
  viewportScroll,
} from "../document/control-handles.mts";
import {
  liveDocumentSnapshot,
  rectangleBytes,
  requestLayoutSnapshot,
  snapshotLimit,
} from "../document/mount-handles.mts";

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
  unmeasured?: "delay" | "trackVisibility";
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
] as const);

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
  if (rules.dui_intersection_ancestors(!!layout[3], !!target.displayNone)) {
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

type Found = ReturnType<typeof measurementBoxFor>;
const numeric = (value: unknown) => (typeof value === "number" ? value : NaN);
const contains = window.Node.prototype.contains;
const reasons = {
  target: op.TARGET,
  root: op.ROOT,
  margin: op.MARGIN,
  delay: op.DELAY,
  trackVisibility: op.TRACK_VISIBILITY,
};

function source(node: Document | Element | null, target?: Element) {
  return rules.dui_intersection_source(
    target === undefined,
    !!node,
    node === window.document,
    !!node && nodeDocument.call(node) === window.document,
    node === target,
    !!node && !!target && contains.call(node, target),
  );
}

// A clock-origin sample belongs only to this read. Never put it back into
// the shared layout that later observers or a nested sweep can request.
function intersectionSample(element: Element, key: string) {
  const box = currentRectangle(element, key, "intersection");
  const initial = box?.initialVisual;
  const sample = rules.dui_intersection_sample(
    viewportScroll.x,
    viewportScroll.y,
    !!box?.viewportAnchored,
    virtualNow(),
    initial?.length ?? 0,
    numeric(initial?.[0]),
    numeric(initial?.[1]),
    numeric(initial?.[2]),
    numeric(initial?.[3]),
  );
  if (sample === op.NO_BOX) return null;
  if (sample !== op.INITIAL) return box;
  const [visualX, visualY, visualWidth, visualHeight] = initial!;
  return {
    ...box,
    visualStatus: "known",
    visualRectRequired: true,
    visualX,
    visualY,
    visualWidth,
    visualHeight,
  };
}

function intersectionRectFor(element: Element, api: string, client?: { box?: Client }) {
  const found = measurementBoxFor(element);
  const row = boxLookups[found.lookupIndex];
  const read = rules.dui_intersection_read(
    api === "IntersectionObserver",
    resizeDelivered,
    liveResizeEnabled,
    movedIntersections.has(found.key),
    !!found.disconnected,
    !!found.deliveryTime,
    !!found.flowRead,
    found.box?.visualStatus === "unresolved",
    virtualNow(),
  );
  if (row && read & op.AFTER_RESIZE) row.afterResize = true;
  if (read & op.LIVE_READ) {
    found.box = intersectionSample(element, found.key);
    found.readTime = found.box ? true : undefined;
    if (row) row.metricAtRead = [api, null];
  }
  const { box } = found;
  const transformed = !!box && !box.hidden && transformNeedsVisualRect(element);
  const offset = box?.hidden ? null : elementScrollOffset(element);
  const kind = rules.dui_intersection_rect(
    !!box,
    !!box?.hidden,
    transformed,
    box?.visualRectRequired === true,
    box?.visualStatus === "unresolved",
    !!offset,
    viewportScroll.x,
    viewportScroll.y,
    numeric(offset?.x),
    numeric(offset?.y),
    numeric(box?.x),
    numeric(box?.y),
    numeric(box?.width),
    numeric(box?.height),
    numeric(box?.visualX ?? box?.x),
    numeric(box?.visualY ?? box?.y),
    numeric(box?.visualWidth ?? box?.width),
    numeric(box?.visualHeight ?? box?.height),
  );
  if (kind === op.NO_BOX) {
    recordMeasurementRead(element, api, { ...found, box: null });
    return null;
  }
  const coordinate = rules.dui_intersection_coordinate;
  const rect: ReturnType<typeof rectObject> & { displayNone?: boolean } = rectObject(
    coordinate(0),
    coordinate(1),
    coordinate(2),
    coordinate(3),
  );
  const answer = rectMeasurementAnswer(rect);
  if (kind === op.HIDDEN_BOX) rect.displayNone = true;
  else {
    if (client && kind === op.LAYOUT_BOX) client.box = box!;
    if (row && read & op.MARK_INTERSECTION) row.intersection = true;
    if (row && found.readTime) row.metricAtRead = [api, answer];
  }
  recordMeasurementRead(element, api, found, answer);
  return rect;
}

function unknown(reason: keyof typeof reasons) {
  return { status: "unknown" as const, reason };
}

// The Rust projection requests each live read in order. Keep handles
// local to the call so a DOM getter can safely perform another lookup.
const outcomes: Readonly<Record<number, string>> = op.outcomes;
export function computeIntersection(
  element: Element,
  root: Options["root"],
  margin: string | Float64Array,
  api: string,
) {
  const next = rules.dui_intersection_project;
  const client: { box?: Client } = {};
  let targetRect: ReturnType<typeof intersectionRectFor> = null;
  let rootRect: ReturnType<typeof intersectionRectFor> = null;
  let explicit: Element | null = null;
  let result: ReturnType<typeof measuredIntersection>;
  let step = next(op.CHECK_TARGET, source(element));
  for (;;) {
    switch (step) {
      case op.READ_TARGET:
        targetRect = intersectionRectFor(element, api);
        step = next(step, Number(!!targetRect));
        break;
      case op.CHECK_ROOT:
        step = next(step, source(root, element));
        break;
      case op.READ_VIEWPORT:
        rootRect = rectObject(0, 0, width, height);
        step = next(step, 1);
        break;
      case op.READ_ROOT:
        explicit = root as Element;
        rootRect = intersectionRectFor(explicit, `${api}:root`, client);
        step = next(step, Number(!!rootRect));
        break;
      case op.MEASURE: {
        const layout = typeof margin === "string" ? imageMargin(margin) : margin;
        result =
          layout &&
          measuredIntersection(targetRect!, rootRect!, layout, element, explicit, client.box ?? {});
        step = next(step, Number(result?.isIntersecting ?? -1));
        break;
      }
      case op.HIT:
      case op.MISS: {
        const bounds = (v: Float64Array) => rectObject(v[0], v[1], v[2], v[3]);
        return {
          status: outcomes[step] as "intersecting" | "not-intersecting",
          targetRect: targetRect!,
          rootRect: bounds(result!.root),
          intersectionRect: bounds(result!.intersection),
          intersectionRatio: result!.intersectionRatio,
          thresholdIndex: result!.thresholdIndex,
          isIntersecting: result!.isIntersecting,
        };
      }
      default:
        return unknown(outcomes[step] as keyof typeof reasons);
    }
  }
}

// Weak membership survives re-observation without retaining removed nodes.
const seen = new WeakMap<Element, number>();
export function intersectionEvidence() {
  const size = rules.dui_intersection_evidence();
  if (size < 0) throw new RangeError("Intersection evidence buffer unavailable");
  if (size) return JSON.parse(readUnits(rules.dui_utf16(size), size));
}

export const intersectionObservers = new Map<number, LayoutIntersectionObserver>();
export function deliverIntersections(id = 0, generation = 0) {
  if (!rules.dui_intersection_begin(id, generation)) return;
  clearSweepLayout();
  const previous = checkingSweep;
  setCheckingSweep(true);
  try {
    for (let group; (group = rules.dui_intersection_group());) {
      intersectionObservers.get(group)!.deliver();
    }
  } finally {
    rules.dui_intersection_end();
    clearSweepLayout();
    setCheckingSweep(previous);
  }
}

class LayoutIntersectionObserver implements Subscription {
  readonly #id = rules.dui_intersection_observer();
  readonly #elements = new Map<number, Element>();
  readonly #handles = new Map<Element, number>();
  readonly #options: Options;
  readonly #notify: (entries: unknown[]) => void;

  constructor(options: Options, notify: (entries: unknown[]) => void) {
    this.#options = options;
    this.#notify = notify;
    intersectionObservers.set(this.#id, this);
  }

  observe(element: Element) {
    const ticket = rules.dui_intersection_observe(this.#id, this.#handles.get(element) ?? 0);
    if (!ticket) return;
    this.#elements.set(ticket, element);
    this.#handles.set(element, ticket);
    intersectionObservers.set(this.#id, this);
    if (rules.dui_intersection_enqueue(this.#id, ticket)) {
      queueMicrotask(() => deliverIntersections(this.#id, ticket));
    }
  }

  unobserve(element: Element) {
    const ticket = this.#handles.get(element) ?? 0;
    rules.dui_intersection_unobserve(this.#id, ticket);
    this.#handles.delete(element);
    this.#elements.delete(ticket);
  }

  disconnect() {
    rules.dui_intersection_disconnect(this.#id);
    this.#elements.clear();
    this.#handles.clear();
    intersectionObservers.delete(this.#id);
  }

  deliver() {
    const entries = [];
    const { root, layout, unmeasured } = this.#options;
    for (let ticket; (ticket = rules.dui_intersection_target());) {
      const element = this.#elements.get(ticket)!;
      if (unmeasured) recordMissingBrowserApi(`IntersectionObserver.${unmeasured}`);
      const result = unmeasured
        ? unknown(unmeasured)
        : computeIntersection(element, root, layout, "IntersectionObserver");
      const entry = result.status === "unknown" ? undefined : result;
      const checked = rules.dui_intersection_checked(
        ticket,
        seen.get(element) ?? 0,
        result.status === "unknown" ? reasons[result.reason] : 0,
        !!entry?.isIntersecting,
        entry?.thresholdIndex ?? 0,
      );
      seen.set(element, checked);
      if (entry && checked & op.ENTRY) {
        entries.push({
          time: 0,
          target: element,
          boundingClientRect: entry.targetRect,
          rootBounds: entry.rootRect,
          intersectionRect: entry.intersectionRect,
          intersectionRatio: entry.intersectionRatio,
          isIntersecting: entry.isIntersecting,
        });
      }
    }
    if (!rules.dui_intersection_notify(entries.length)) return;
    // Application code may change layout without a mutation record.
    clearSweepLayout();
    const previous = checkingSweep;
    setCheckingSweep(false);
    try {
      this.#notify(entries);
    } catch (error) {
      recordThrown(error, { type: "intersection-observer-error" });
    } finally {
      setCheckingSweep(previous);
    }
  }
}

export function installIntersectionObserver(page = window) {
  define(
    "IntersectionObserver",
    observerInterface(page, (options, notify) => new LayoutIntersectionObserver(options, notify)),
    page,
  );
}

// Ticket ids and paths live in Rust. Hold strong element handles only until
// the pending JS microtask releases them or the subscription drops them.
const code = resize.codes;
type Snapshot = ReturnType<typeof liveDocumentSnapshot>;
type Exchange = { boxes?: ReturnType<typeof requestLayoutSnapshot>; pendingReason?: string };
type Saved = Exchange & {
  digest: string;
  positions: WeakMap<Element, number>;
  cancelled: WeakSet<Element>;
};
type Batch = Exchange & {
  observer: HostObserver;
  revision: number;
  url: string;
  elements: WeakSet<Element>;
};
type Ticket = { element: Element; id: number };
type Entry = NonNullable<ReturnType<typeof resizeEntry>>;
// An element keeps the observers that watch it, and nothing else does.
const watchers = new WeakMap<Element, Map<number, LayoutResizeObserver>>();
/** The sizes that dui found in the last result, while the document is still that one. */
let foundBoxes: Record<string, LayoutBox> | undefined;
let resultIsLive = false;
const handles = new Map<number, Element>();
let batch: Batch | undefined;
let saved: Saved | undefined;
let rejection: string | undefined;
export let deliveryRequested = false;
export let resizeDelivered = false;

function* registrations() {
  for (let id = 0; (id = rules.dui_resize_next(id));) {
    yield { id, element: handles.get(id)! };
  }
}

function connected(element: Element) {
  const attached = !!element.isConnected;
  return !!rules.dui_resize_connected(
    attached,
    attached && element.ownerDocument === window.document,
  );
}

function targets(length: number) {
  return Array.from({ length }, (_, index) => {
    const size = rules.dui_resize_path(index);
    return readUnits(rules.dui_utf16(size), size);
  });
}

function reserve(snapshot: Snapshot, paths: string[], digest: string) {
  const elements = window.document.getElementsByTagName("*");
  const positions = new WeakMap<Element, number>();
  for (let i = 0; i < elements.length; i++) positions.set(elements[i], i);
  saved = { digest, positions, cancelled: new WeakSet() };
  saved.boxes = requestLayoutSnapshot(JSON.stringify({ targets: paths, ...snapshot }), saved);
}

function sameElement(node: Element) {
  // Identical HTML does not distinguish a sibling swap or replacement.
  const index = saved?.positions.get(node);
  return index !== undefined && window.document.getElementsByTagName("*")[index] === node;
}

function delivered(node: Element, key: string, digest: string | null) {
  const same = saved?.digest === digest;
  return rules.dui_resize_saved(same, same && sameElement(node)) ? saved?.boxes?.[key] : null;
}

function requestedDelivery(
  node: Element,
  key: string,
  snapshot: Snapshot,
  digest: string,
  client = false,
) {
  if (rules.dui_resize_plan(client)) {
    for (const { id, element } of registrations()) {
      const current = !client && connected(element);
      putUnits(client ? key : current ? xpath(element) : "");
      if (!rules.dui_resize_target(id, client, element === node, current)) return null;
    }
    const count = rules.dui_resize_commit(client);
    if (count) reserve(snapshot, targets(count), digest);
  }
  return delivered(node, key, digest);
}

function releaseBatch() {
  batch?.observer.disconnect();
  batch = undefined;
}

function invalidateBatch() {
  rules.dui_resize_invalidate();
  releaseBatch();
}

function currentBox(node: Element, key: string): LayoutBox | null {
  if (!batch) return null;
  if (
    !rules.dui_resize_current(
      !!batch.observer.takeRecords().length,
      batch.revision === scrollStyleRevision,
      batch.url === window.location.href,
      hasElementScroll,
      viewportScroll.x,
      viewportScroll.y,
    )
  ) {
    releaseBatch();
    return null;
  }
  const member = batch.elements.has(node);
  return rules.dui_resize_connected(member && node.isConnected, member)
    ? (batch.boxes?.[key] ?? null)
    : null;
}

function captureDelivery(doc: Document) {
  for (const { id, element } of registrations()) {
    if (!connected(element)) continue;
    putUnits(xpath(element));
    rules.dui_resize_capture(id);
  }
  const observer = hostObserver(window, invalidateBatch);
  observer.observe(doc, { subtree: true, childList: true, attributes: true, characterData: true });
  batch = {
    observer,
    revision: scrollStyleRevision,
    url: window.location.href,
    elements: new WeakSet(doc.getElementsByTagName("*")),
  };
  try {
    setCapturingReadTime(true);
    const snapshot = liveDocumentSnapshot(doc);
    const sameUrl = snapshot.settledUrl === batch.url;
    const sameDigest = sameUrl && !!saved && saved.digest === sha256Hex(rectangleBytes(snapshot));
    const action = rules.dui_resize_checkpoint(sameUrl, sameDigest, !!movedIntersections.size);
    if (action === code.INVALID) return invalidateBatch();
    if (action === code.SHARE) {
      for (const { id, element } of registrations()) {
        rules.dui_resize_reuse(id, saved!.cancelled.has(element), sameElement(element));
      }
    } else {
      const paths = targets(rules.dui_resize_paths());
      if (action === code.FRESH) {
        batch.boxes =
          foundBoxes ??
          requestLayoutSnapshot(JSON.stringify({ targets: paths, ...snapshot }), batch);
        return;
      }
      if (action === code.RESERVE) reserve(snapshot, paths, sha256Hex(rectangleBytes(snapshot)));
    }
    batch.boxes = saved!.boxes;
    batch.pendingReason = saved!.pendingReason;
  } catch {
    invalidateBatch();
  } finally {
    setCapturingReadTime(false);
  }
}

function deliverySize({ element, id }: Ticket, found: Found) {
  const doc = window.document;
  const attached = !!element.isConnected;
  const action = rules.dui_resize_request(
    id,
    attached,
    attached && element.ownerDocument === doc,
    hasElementScroll,
    viewportScroll.x,
    viewportScroll.y,
    capturingReadTime,
  );
  deliveryRequested = !!rules.dui_resize_requested();
  if (action === code.SKIP) return;
  if (action === code.BEGIN) {
    rejection = snapshotLimit(doc);
    if (!rules.dui_resize_accept(!!rejection)) {
      found.pendingReason = rejection;
      return;
    }
    captureDelivery(doc);
  } else if (action === code.REJECTED || action === code.OVER_LIMIT) {
    if (action === code.OVER_LIMIT) rejection = "delivery-registration-limit";
    found.pendingReason = rejection;
    return;
  }
  if (!rules.dui_resize_has_target(id)) return;
  const path = xpath(element);
  putUnits(path);
  if (!rules.dui_resize_matches(id)) return;
  const box = currentBox(element, path);
  if (batch?.pendingReason) found.pendingReason = batch.pendingReason;
  return box?.resize;
}

function resizeEntry(ticket: Ticket, found: Found, live: boolean) {
  const { id, element } = ticket;
  const size = live ? deliverySize(ticket, found) : found.box?.resize;
  const mode = rules.dui_resize_delivery_mode(live, !!size, id);
  if (mode & code.LIVE) {
    found.deliveryTime = true;
    if (mode & code.MISSING) found.pendingReason = "delivery-invalidated";
    const row = boxLookups[found.lookupIndex];
    if (row && mode & code.MARK_LOOKUP) row.deliveryTime = true;
    found.box = size ? { resize: size } : null;
  }

  const fields = resize.fields as (keyof NonNullable<LayoutBox["resize"]>)[];
  const [w, h, x, y, bw, bh] = fields.map((key) => numeric(size?.[key]));
  if (!rules.dui_resize_known(w, h, x, y, bw, bh)) {
    notePendingResize();
    recordMeasurementRead(element, "ResizeObserver", { ...found, box: null });
    return;
  }
  if (!rules.dui_resize_tell(id, w, h, bw, bh)) return;
  const contentRect = rectObject(x, y, w, h);
  recordMeasurementRead(element, "ResizeObserver", found, rectMeasurementAnswer(contentRect));
  return {
    target: element,
    contentRect,
    borderBoxSize: [{ inlineSize: bw, blockSize: bh }],
    contentBoxSize: [{ inlineSize: w, blockSize: h }],
    devicePixelContentBoxSize: [
      {
        inlineSize: rules.dui_resize_device(w, window.devicePixelRatio),
        blockSize: rules.dui_resize_device(h, window.devicePixelRatio),
      },
    ],
  };
}

class LayoutResizeObserver {
  readonly #observed = new Map<Element, number>();
  #group = 0;
  callback: (entries: unknown[], observer: LayoutResizeObserver) => void;

  constructor(callback: LayoutResizeObserver["callback"]) {
    this.callback = callback;
  }

  observe(element: Element, options?: { box?: string }) {
    const id = rules.dui_resize_register(this.#group, !!element, this.#observed.get(element) ?? 0);
    if (!id) return;
    handles.set(id, element);
    this.#observed.set(element, id);
    rules.dui_resize_watch(id, options?.box === "border-box");
    const watching = watchers.get(element) ?? new Map<number, LayoutResizeObserver>();
    watchers.set(element, watching.set(id, this));
    if (rules.dui_resize_enqueue(id)) {
      this.#group = id;
      queueMicrotask(() => this.#deliver(id));
    }
  }

  #cancel(element: Element, id: number) {
    saved?.cancelled.add(element);
    handles.delete(id);
    watchers.get(element)?.delete(id);
    if (rules.dui_resize_cancel(id)) releaseBatch();
  }

  unobserve(element: Element) {
    const id = this.#observed.get(element);
    if (!id) return;
    this.#cancel(element, id);
    this.#observed.delete(element);
  }

  disconnect() {
    for (const [element, id] of this.#observed) this.#cancel(element, id);
    this.#observed.clear();
  }

  takeRecords() {
    return [];
  }

  #deliver(group: number) {
    const length = rules.dui_resize_gather(group);
    if (!length) return;
    // Resolve all live handles before a page getter can cancel a ticket.
    const pending = Array.from({ length }, (_, index) => {
      const id = rules.dui_resize_ticket(index);
      return { id, element: handles.get(id)! };
    });
    try {
      const lookups = pending.map(({ element, id }) => {
        const prior = layoutMeasurements.lookups[priorLookupIndex]?.deliveryTime;
        const found = measurementBoxFor(element, true, undefined, id);
        rules.dui_resize_changed(!!prior, !!found.box?.scrollFlow, movedMetrics.has(found.key));
        return found;
      });
      const live = !!rules.dui_resize_live(liveResizeEnabled, boxLookupsAligned);
      const entries = [];
      for (const [index, ticket] of pending.entries()) {
        const entry = resizeEntry(ticket, lookups[index], live);
        if (entry) entries.push(entry);
      }
      if (!rules.dui_resize_enter(entries.length, live)) return;
      resizeDelivered = !!rules.dui_resize_delivered();
      if (live) setResizeCallbackBox(currentBox);
      try {
        this.callback(entries, this);
      } catch (error) {
        recordThrown(error, { type: "resize-observer-error" });
      }
    } finally {
      setResizeCallbackBox(undefined);
      for (const ticket of pending) handles.delete(ticket.id);
      if (rules.dui_resize_finish()) releaseBatch();
    }
  }
}

function* watches() {
  if (!rules.dui_resize_watches()) return;
  for (const element of window.document.getElementsByTagName("*"))
    for (const [id, observer] of watchers.get(element) ?? [])
      if (rules.dui_resize_watched(id)) yield { element, id, observer };
}

/** What the observers in the page were told last. `earlier` belongs to the moment that is shown. */
export function watchedSizes(earlier?: { watchedSizes: object[] } | null): object[] {
  resultIsLive = !earlier;
  return (
    earlier?.watchedSizes ??
    Array.from(watches(), ({ element, id }) => ({
      xpath: xpath(element),
      border: !!rules.dui_resize_border(id),
      width: rules.dui_resize_told(id, false),
      height: rules.dui_resize_told(id, true),
    }))
  );
}

/** Calls the observers whose elements have another size by now. Returns how many entries they got. */
export function tellSizesAgain(boxes: Record<string, LayoutBox> | null): number {
  const pending = Array.from(watches())
    .filter(({ id }) => rules.dui_resize_again(id))
    .sort((one, other) => one.id - other.id);
  const news = new Map<LayoutResizeObserver, { id: number; entry: Entry }[]>();
  let told = 0;
  foundBoxes = (resultIsLive && boxes) || undefined;
  try {
    for (const { element, id } of pending) handles.set(id, element);
    for (const { element, id, observer } of pending) {
      const found = measurementBoxFor(element, true, undefined, id);
      const entry = resizeEntry({ element, id }, found, true);
      if (entry) news.set(observer, [...(news.get(observer) ?? []), { id, entry }]);
    }
    for (const [observer, rows] of news) {
      // An observer that was called before can have let this one go.
      const entries = rows.filter(({ id }) => rules.dui_resize_watched(id));
      if (!rules.dui_resize_enter(entries.length, true)) continue;
      told += entries.length;
      try {
        observer.callback(
          entries.map(({ entry }) => entry),
          observer,
        );
      } catch (error) {
        recordThrown(error, { type: "resize-observer-error" });
      }
    }
  } finally {
    foundBoxes = undefined;
    for (const { id } of pending) handles.delete(id);
    if (rules.dui_resize_finish()) releaseBatch();
  }
  return told;
}

export function installResizeObserver() {
  for (const row of layoutMeasurements.lookups) {
    if (typeof row?.registration !== "number" || typeof row.xpath !== "string") continue;
    putUnits(row.xpath);
    rules.dui_resize_previous(row.registration, !!row.deliveryTime);
  }
  bindResizeDelivery({
    deliveryPossible: () => !!rules.dui_resize_available(),
    deliveryRectangle: requestedDelivery,
    deliveredRectangle: delivered,
  });
  define("ResizeObserver", LayoutResizeObserver);
}
