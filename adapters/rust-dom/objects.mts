// The objects that a page holds, in the page's own realm. Only JavaScript can define them. What a
// member does is decided in `crates/dui-dom`: this file passes values both ways.
import { types } from "node:util";
import vm from "node:vm";
import { realmFor } from "../browserless-execute/host/observer-realm.mts";
import { compileHandler } from "../browserless-execute/dom/compile-handler.mts";
import type { HostRecord } from "../browserless-execute/host/observers.mts";

export type Realm = Record<PropertyKey, any>;
type Rust = { memory: WebAssembly.Memory } & Record<string, (...values: number[]) => number>;
/** What the document asks from the worker. */
export type Worker = {
  /** A listener of the page threw. */
  report(error: unknown, target?: object): void;
  /** Calls `part`, and `end` in a later turn. No script may run at that moment. */
  collect(): void;
  /** Runs a task of the document after those of the page that are due already. */
  later(run: () => void): void;
  prepareFrame?(child: Window & typeof globalThis, detached: () => boolean): void;
  /** The page used an API that is not built. It can catch the error and go on. */
  refused(error: Error): void;
  /** Does what a click on this element does. */
  activate(element: object, event: object): void;
  /** A measured box dimension, if the worker has one. */
  usedSize(element: Element, name: string, borderBox: boolean): number | undefined;
  /** Whether a list of keywords in this attribute knows this one. */
  supports(element: object, attribute: string, keyword: string): boolean;
  notImplemented(what: string): void;
  /** Goes to another address. `navigate` of the document moves inside it. */
  leave(address: string, replace: boolean): void;
  reload(): void;
  /** Moves in the history. `go_by` of the document does it. */
  traverse(delta: number): void;
  /** How far the page is scrolled, to the right for 0 and down for 1. */
  scroll(axis: number): number;
  /** Calls `fix_focus` in a later task. */
  loseFocus(): void;
};

const isObject = (value: unknown): value is object =>
  (typeof value === "object" && value !== null) || typeof value === "function";
const [UNDEFINED, NULL, BOOLEAN, NUMBER, TEXT, OBJECT, HELD, FAILED, OBJECTS, TEXTS, BYTES] = [
  0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10,
];
const ASCII = 11;
const NOTHING = 0xffffffff;
const RECORD = [0, 1, 2, 3, 4, 5, 6];
const SLOTS = 256;
const LARGE = 1 << 16;
/** A list of texts for Rust, or one of objects. */
export class List {
  constructor(
    readonly items: readonly unknown[],
    readonly isText: boolean,
  ) {}
  #own = true;
  /** `instanceof` would ask a proxy of the page for its prototype. */
  static is = (value: unknown): value is List => isObject(value) && #own in value && value.#own;
}

/** The parts of a `Blob` for Rust. `blob.rs` says what each head has. */
class Parts {
  #own = true;
  static is = (value: unknown): value is Parts => isObject(value) && #own in value && value.#own;
  readonly size: number;
  constructor(readonly all: readonly (readonly [kind: number, own: Uint8Array | number])[]) {
    const sizes = all.map(([, own]) => 5 + (typeof own === "number" ? 0 : own.length));
    this.size = sizes.reduce((sum, size) => sum + size, 0);
  }
  write(target: Uint8Array) {
    const view = new DataView(target.buffer, target.byteOffset);
    let at = 0;
    for (const [kind, own] of this.all) {
      view.setUint8(at, kind);
      view.setUint32(at + 1, typeof own === "number" ? own : own.length, true);
      at += 5;
      if (typeof own === "number") continue;
      target.set(own, at);
      at += own.length;
    }
  }
}

/** How many places one page of a `Table` has, and the shift that gives the page of a number. */
const PAGE = 512;
const SHIFT = 9;
/**
 * Values by a number that is never used again. A page that stays open needs numbers without end,
 * so the places are in pages, and one that is empty goes. An empty place is `undefined`, so that is
 * no value here.
 */
class Table<T extends NonNullable<unknown>> {
  readonly #pages: ((T | undefined)[] | undefined)[] = [];
  readonly #left: number[] = [];

  get(at: number) {
    return this.#pages[at >>> SHIFT]?.[at & (PAGE - 1)];
  }
  set(at: number, value: T) {
    const number = at >>> SHIFT;
    // A hole would make V8 keep a page in a larger form.
    const page = (this.#pages[number] ??= Array.from<T | undefined>({ length: PAGE }));
    if (page[at & (PAGE - 1)] === undefined) this.#left[number] = (this.#left[number] ?? 0) + 1;
    page[at & (PAGE - 1)] = value;
  }
  delete(at: number) {
    const number = at >>> SHIFT;
    const page = this.#pages[number];
    if (!page || page[at & (PAGE - 1)] === undefined) return;
    page[at & (PAGE - 1)] = undefined;
    if (!--this.#left[number]) this.#pages[number] = undefined;
  }
  /** What is there, with its number. */
  entries() {
    const all: [number, T][] = [];
    for (const [number, page] of this.#pages.entries()) {
      for (let at = 0; page && at < PAGE; at++) {
        const value = page[at];
        if (value !== undefined) all.push([number * PAGE + at, value]);
      }
    }
    return all;
  }
}

/** The interfaces whose objects have indexes, and names if the second value says so. */
const LISTS: Record<string, boolean> = {
  CSSRuleList: false,
  CSSStyleDeclaration: false,
  DOMStringMap: true,
  DOMTokenList: false,
  HTMLCollection: true,
  HTMLFormElement: true,
  HTMLSelectElement: false,
  MediaList: false,
  NamedNodeMap: true,
  NodeList: false,
  Storage: true,
  StyleSheetList: false,
};
const PAIRS = ["FormData"];
/** A walk through one of these gets all its objects at once. */
const WALKED = ["HTMLCollection", "NamedNodeMap", "NodeList"];
/** These have all methods of an array that only read. */
const ITERABLE = ["DOMTokenList", "NodeList"];
const PARTS = [
  "href",
  "protocol",
  "username",
  "password",
  "host",
  "hostname",
  "port",
  "pathname",
  "search",
  "hash",
  "origin",
] as const;

/** These come from the platform of the worker. */
const PLATFORM = { Headers };
/** What a `Blob` gives in a promise, from an array with its bytes. */
const READS: Record<string, (bytes: Uint8Array) => unknown> = {
  arrayBuffer: (bytes) => bytes.buffer,
  bytes: (bytes) => bytes,
  text: (bytes) => new TextDecoder().decode(bytes),
};

export type Document = ReturnType<typeof createDocument>;

/** The generated calls of the page objects, which are in the same module. */
type PageObjects = WebAssembly.ModuleImports & { __wbg_set_wasm(exports: object): void };
let pageObjects: PageObjects;
let started = false;
/** Comes before the first document, which makes the module. */
export function usePageObjects(bindings: PageObjects) {
  pageObjects = bindings;
}

/**
 * Makes the objects of a document in `realm`. The document opens with `open`. The scope of a
 * `Worker` says which interfaces are `exposed`, and opens with `open_worker`.
 */
export function createDocument(
  compiled: WebAssembly.Module,
  realm: vm.Context,
  worker: Worker,
  exposed?: readonly string[],
) {
  const inRealm = (code: string) => vm.runInContext(code, realm);
  const global: Realm = inRealm("globalThis");
  const page = {
    Array: inRealm("Array") as ArrayConstructor,
    Error: inRealm("Error") as ErrorConstructor,
    TypeError: inRealm("TypeError") as TypeErrorConstructor,
    Function: inRealm("Function.prototype") as object,
    Object: inRealm("Object.prototype") as object,
    Iterator: inRealm(
      "Object.getPrototypeOf(Object.getPrototypeOf([][Symbol.iterator]()))",
    ) as object,
    Uint8Array: inRealm("Uint8Array") as Uint8ArrayConstructor,
    promise: inRealm("Promise.withResolvers.bind(Promise)") as () => PromiseWithResolvers<unknown>,
    values: inRealm("Array.prototype") as Realm,
  };
  // Rust names an object of the document by its handle, and a value of the page by its place in
  // `held`.
  const objects = new Table<object>();
  objects.set(0, global);
  const handles = new WeakMap<object, number>([[global, 0]]);
  const held = new Table<NonNullable<unknown>>();
  /** How many places of `held` were given out. */
  let handed = 0;
  const places = new WeakMap<object, number>();
  /** What a collection found that only the page can need. See `part`. */
  class Knot {
    known?: object;
    keeps: unknown[] = [];
  }
  const parted = new Map<number, WeakRef<object>>();
  const lent = new Map<number, WeakRef<object>>();
  let kept = new WeakMap<object, Knot>();
  let count = 0;
  const prototypes: object[] = [];
  const names: string[] = [];
  const kinds = new Map<string, number>();
  const parents = new Map<string, string>();
  /** The interfaces whose objects are proxies, with whether they have names. */
  const lists = new Map<number, boolean>();
  // The callback's realm determines the records array and the destination of a thrown error.
  type Delivery = { local: Intrinsics; target: object };
  const functions = new WeakMap<object, Delivery>();
  const roots = new WeakMap<object, Delivery>();
  const deliveries = new WeakMap<object, Delivery>();
  const top = { local: page, target: global };
  functions.set(page.Function, top);
  roots.set(page.Object, top);
  function remember(observer: object, callback: MutationCallback, fallback: Delivery) {
    deliveries.set(observer, realmFor(callback, fallback, functions, roots));
  }
  let thrown: unknown;
  let errorTarget: object | undefined;
  // A full stack can stop even the call to refused. Keep the first failure until
  // the callback unwinds, before reporting an event could enter the broken DOM.
  let fatal: Error | undefined;

  /** The page still has what it gives. During a collection that decides. */
  function handleIn(value: object) {
    const handle = handles.get(value);
    if (handle !== undefined && parted.has(handle)) objects.set(handle, value);
    return handle;
  }
  const heldAt = (place: number) => held.get(place) ?? lent.get(place)?.deref();
  function hold(value: NonNullable<unknown>) {
    const known = isObject(value) ? places.get(value) : undefined;
    const place = known ?? handed++;
    if (known === undefined || lent.has(place)) held.set(place, value);
    if (known === undefined && isObject(value)) places.set(value, place);
    return place;
  }
  /** Runs a script of the page, or keeps what it throws. */
  function guarded(run: () => unknown, target?: object) {
    let value;
    try {
      value = run();
    } catch (error) {
      thrown = error;
      errorTarget = target;
      start();
      put(0, "thrown", 0);
      slots[0] = FAILED;
      return;
    }
    start();
    put(0, value, 0);
  }

  const rust = new WebAssembly.Instance(compiled, {
    "./bindings_bg.js": pageObjects,
    host: {
      compile_handler() {
        const source = read() as string;
        guarded(() => compileHandler(realm, source, "onformdata"));
      },
      call(fn: number, handle: number, count: number) {
        // An import gets its numbers with a sign.
        const self = handle >>> 0;
        const delivery = count === 2 && self !== NOTHING ? deliveries.get(object(self)) : undefined;
        const values = Array.from({ length: count }, (_, slot) =>
          readIn(delivery?.local ?? page, slot),
        );
        const target = heldAt(fn) as Realm;
        guarded(() => {
          if (typeof target === "function") {
            return Reflect.apply(target, self === NOTHING ? undefined : object(self), values);
          }
          const name = self === NOTHING ? "acceptNode" : "handleEvent";
          const run = target[name];
          if (typeof run !== "function") throw new page.TypeError(`${name} is not a function`);
          return Reflect.apply(run, target, values);
        }, delivery?.target);
      },
      construct: (fn: number) =>
        guarded(() => Reflect.construct(heldAt(fn) as new () => object, [])),
      promise: () => guarded(page.promise),
      property(target: number, kind: number) {
        const name = read() as string;
        guarded(() => {
          const letter = String.fromCharCode(kind);
          const value = (heldAt(target) as Realm)[name];
          // An option with a list has texts.
          if (letter === "L" && value !== undefined) return new List([...value].map(text), true);
          return convert(letter, value, name);
        });
      },
      flags(target: number) {
        const names = (read() as string).split(" ");
        guarded(() => {
          let all = 0;
          for (const [at, name] of names.entries()) {
            const value = (heldAt(target) as Realm)[name];
            if (value !== undefined) all |= (value ? 3 : 1) << (at * 2);
          }
          return all;
        });
      },
      report: () => {
        const target = errorTarget;
        errorTarget = undefined;
        worker.report(thrown, target);
      },
      microtask: (own: number) => queueMicrotask(() => void ask(() => rust.notify(own))),
      leave(replace: number) {
        const to = read() as string;
        guarded(() => worker.leave(to, replace === 1));
      },
      reload: () => guarded(() => worker.reload()),
      traverse: (delta: number) => guarded(() => worker.traverse(delta)),
      now: () => performance.now(),
      scroll: (axis: number) => worker.scroll(axis),
      date: () => performance.timeOrigin + performance.now(),
      activate(element: number, event: number) {
        guarded(() => worker.activate(object(element), object(event)));
      },
      matches_pattern() {
        const pattern = read(0) as string;
        const value = read(1) as string;
        try {
          // Check the pattern alone before grouping it (HTML, the pattern attribute).
          const expression = new RegExp(pattern, "v");
          return new RegExp(`^(?:${expression.source})$`, "v").test(value);
        } catch (error) {
          if (error instanceof SyntaxError) return true;
          throw error;
        }
      },
      buffer() {
        const bytes = read() as Uint8Array;
        guarded(() => bytes.buffer);
      },
      decode(address: number, length: number) {
        const label = read() as string;
        guarded(() => {
          let decoder: TextDecoder;
          try {
            decoder = new TextDecoder(label);
          } catch (error) {
            if (error instanceof RangeError) return undefined;
            throw error;
          }
          return decoder.decode(new Uint8Array(rust.memory.buffer, address >>> 0, length));
        });
      },
      used_size(element: number, border: number) {
        const name = read() as string;
        guarded(() => worker.usedSize(object(element) as Element, name, !!border));
      },
      supports(element: number) {
        const [attribute, keyword] = [read(0), read(1)] as string[];
        guarded(() => worker.supports(object(element), attribute, keyword));
      },
      address() {
        const [text, base, part, value] = [read(0), read(1), read(2), read(3)] as string[];
        start();
        put(0, address(text, base, part, value), 0);
      },
      queue(task: number, delay: number) {
        const run = () => void ask(() => rust.run(task));
        if (delay) global.setTimeout(run, delay);
        else worker.later(run);
      },
      throw: () => void (thrown = read()),
      lose_focus: () => worker.loseFocus(),
      collect: () => worker.collect(),
      full: () => worker.refused(new Error("the Rust DOM cannot get more memory")),
      not_implemented: () => worker.notImplemented(read() as string),
    },
  }).exports as unknown as Rust;

  /** The URL standard is the platform's. */
  function address(text: string, base: string, part: string, value: string) {
    try {
      const url = base ? new URL(text, base) : new URL(text);
      if (part) (url as unknown as Record<string, string>)[part] = value;
      return new List(
        PARTS.map((name) => url[name]),
        true,
      );
    } catch {
      return null;
    }
  }

  // The page objects live in the first instance. That of a later window only has its document.
  if (!started) {
    started = true;
    pageObjects.__wbg_set_wasm(rust);
    rust.__wbindgen_start();
  }
  // An instance needs this much before it makes anything. For the page it is in no count.
  const base = exposed ? rust.memory.buffer.byteLength : 0;
  rust.setup();
  let slots: Uint32Array, numbers: Float64Array, units: Uint16Array;
  /**
   * The transfer area. Its views change when the memory of Rust grows, and Rust takes the room of
   * a large text back.
   */
  function start(room = LARGE) {
    if (fatal) worker.refused(fatal);
    if (room !== units?.length || slots?.buffer !== rust.memory.buffer) {
      const place = rust.units(room);
      slots = new Uint32Array(rust.memory.buffer, rust.slots(), SLOTS * 3);
      numbers = new Float64Array(rust.memory.buffer, rust.numbers(), SLOTS);
      units = new Uint16Array(rust.memory.buffer, place, room);
    }
  }

  function putText(text: string, at: number) {
    const end = at + text.length;
    if (end > units.length) start(end + (end >> 3));
    for (let i = 0; i < text.length; i++) units[at + i] = text.charCodeAt(i);
    return end;
  }
  function putPair(value: number, at: number) {
    if (at + 2 > units.length) start(at + 2 + (at >> 3));
    units[at] = value;
    units[at + 1] = value >>> 16;
    return at + 2;
  }
  /** Writes one value and answers where the next text can go. */
  function put(slot: number, value: unknown, at: number) {
    let tag = UNDEFINED;
    let first = 0;
    let second = 0;
    let end = at;
    if (value === null) tag = NULL;
    else if (typeof value === "boolean") [tag, first] = [BOOLEAN, Number(value)];
    else if (typeof value === "number") [tag, numbers[slot]] = [NUMBER, value];
    else if (typeof value === "string") {
      end = putText(value, at);
      [tag, first, second] = [TEXT, at, value.length];
    } else if (List.is(value)) {
      const { isText } = value;
      for (const item of value.items) {
        end = isText
          ? putText(item as string, putPair((item as string).length, end))
          : putPair(handleIn(item as object)!, end);
      }
      [tag, first, second] = [isText ? TEXTS : OBJECTS, at, value.items.length];
    } else if (Parts.is(value)) {
      end = at + Math.ceil(value.size / 2);
      if (end > units.length) start(end);
      value.write(new Uint8Array(units.buffer, units.byteOffset + at * 2, value.size));
      [tag, first, second] = [BYTES, at, value.size];
    } else if (value !== undefined) {
      const handle = handleIn(value as object);
      [tag, first] = handle === undefined ? [HELD, hold(value)] : [OBJECT, handle];
    }
    slots.set([tag, first, second], slot * 3);
    return end;
  }
  function textAt(from: number, length: number) {
    const at = rust.out() + from * 2;
    return Buffer.from(rust.memory.buffer, at, length * 2).toString("utf16le");
  }
  function read(slot = 0): any {
    return readIn(page, slot);
  }
  type Intrinsics = Pick<typeof page, "Array" | "TypeError">;
  function readIn(local: Intrinsics, slot: number): any {
    start();
    const [tag, first, second] = slots.subarray(slot * 3, slot * 3 + 3);
    switch (tag) {
      case UNDEFINED:
        return undefined;
      case NULL:
        return null;
      case BOOLEAN:
        return first === 1;
      case NUMBER:
        return numbers[slot];
      case TEXT:
        return textAt(first, second);
      case ASCII:
        return Buffer.from(rust.memory.buffer, rust.out() + first * 2, second).toString("latin1");
      case OBJECT:
        return object(first, second);
      case HELD:
        return heldAt(first);
      case BYTES: {
        const bytes = new page.Uint8Array(second);
        bytes.set(new Uint8Array(rust.memory.buffer, rust.out() + first * 2, second));
        return bytes;
      }
      case FAILED:
        throw failed(textAt(first, second), local.TypeError);
    }
    const all = new local.Array();
    const list = new Uint16Array(rust.memory.buffer, rust.out());
    const pair = (at: number) => list[at] | (list[at + 1] << 16);
    let at = first;
    for (let i = 0; i < second; i++) {
      if (tag === OBJECTS) {
        all.push(object(pair(at) >>> 0, pair(at + 2)));
        at += 4;
      } else {
        const length = pair(at);
        all.push(textAt(at + 2, length));
        at += 2 + length;
      }
    }
    return all;
  }
  /** The exception of the page for an answer of Rust that is none. */
  function failed(message: string, Type = page.TypeError): unknown {
    if (message === "thrown") return thrown;
    const [name, ...rest] = message.split(": ");
    if (name === "TypeError") return new Type(rest.join(": "));
    if (/^[A-Za-z]+Error$/.test(name)) {
      return new global.DOMException(rest.join(": "), name) as unknown;
    }
    const error = new page.TypeError(message);
    worker.refused(error);
    return error;
  }
  const refuse = (what: string) => failed(`the Rust DOM has no ${what}`);

  const knownOf = (own?: object) => (own instanceof Knot ? own.known : own);
  function object(handle: number, kind = rust.interface(handle)) {
    const own = parted.get(handle)?.deref();
    let known = objects.get(handle) ?? knownOf(own);
    if (known) objects.set(handle, known);
    else {
      const target =
        names[kind] === "Window"
          ? frameWindow(handle)
          : (Object.create(prototypes[kind]) as object);
      const named = lists.get(kind);
      known = named === undefined ? target : new Proxy(target, traps(handle, kind, named));
      objects.set(handle, known);
      handles.set(known, handle);
      if (own instanceof Knot) {
        own.known = known;
        kept.set(known, own);
      }
    }
    return known;
  }
  function numbersOf(count: number) {
    const all = new Uint16Array(rust.memory.buffer, rust.out(), count * 2);
    return Array.from({ length: count }, (_, at) => all[at * 2] + all[at * 2 + 1] * 65536);
  }
  /** Names every object that is strong here. */
  function putObjects() {
    start();
    put(
      0,
      new List(
        objects.entries().map(([, known]) => known),
        false,
      ),
      0,
    );
  }
  /**
   * Leaves it to V8 what the page still holds. Each object that the document does not need, but
   * that keeps others, gets a knot, which holds what Rust says that it keeps. V8 finds a knot
   * through the object only. A weak reference needs a turn of the host and a collection before
   * `end`.
   */
  function part() {
    putObjects();
    const all = numbersOf(rust.part());
    const owns = new Map<number, object>();
    for (let at = 0; at < all.length;) {
      const handle = all[at++];
      const known = objects.get(handle);
      const edges = all[at++];
      at += edges;
      const values = all[at++];
      at += values;
      let own = known;
      if (!own || edges || values) {
        const knot = new Knot();
        knot.known = known;
        if (known) kept.set(known, knot);
        own = knot;
      }
      owns.set(handle, own);
      parted.set(handle, new WeakRef(own));
      objects.delete(handle);
    }
    for (let at = 0; at < all.length;) {
      const own = owns.get(all[at++]) as Knot;
      for (let left = all[at++]; left; left--) own.keeps.push(owns.get(all[at++]));
      for (let left = all[at++]; left; left--) {
        const place = all[at++];
        const value = heldAt(place);
        own.keeps.push(value);
        if (!isObject(value)) continue;
        lent.set(place, new WeakRef(value));
        held.delete(place);
      }
    }
    count = handed;
  }
  /** Ends what V8 did not find. */
  function end() {
    for (const [handle, own] of parted) {
      const known = knownOf(own.deref());
      if (known) objects.set(handle, known);
    }
    // The page went on since `part`: it can also hold what the document needed then.
    putObjects();
    const [ended, ...all] = numbersOf(rust.end());
    for (const handle of all.slice(0, ended)) objects.delete(handle);
    const needed = new Set(all.slice(ended));
    for (const [place, own] of lent) {
      const value = own.deref();
      if (value) held.set(place, value);
    }
    for (const [place, value] of held.entries()) {
      if (place >= count || needed.has(place)) continue;
      // The next time it gets another place.
      if (isObject(value) && places.get(value) === place) places.delete(value);
      held.delete(place);
    }
    kept = new WeakMap();
    parted.clear();
    lent.clear();
  }
  /** Calls Rust with a few values. */
  function ask(run: (count: number) => void, ...values: unknown[]) {
    return askIn(page, run, values);
  }
  function askIn(local: Intrinsics, run: (count: number) => void, values: unknown[]) {
    start();
    let at = 0;
    for (let i = 0; i < values.length; i++) at = put(i, values[i], at);
    try {
      run(values.length);
    } catch (error) {
      // Rust stopped in the middle, so its document can be half changed. No page can go on with it.
      fatal ??= error as Error;
      worker.refused(fatal);
    }
    return readIn(local, 0);
  }

  /** What an object has beside its members: its indexes and its names. */
  function traps(handle: number, kind: number, named: boolean): ProxyHandler<object> {
    const isMap = names[kind] === "DOMStringMap";
    const writes = isMap || names[kind] === "Storage";
    // A control with the name of a member hides it.
    const hides = isMap || names[kind] === "HTMLFormElement";
    const index = (key: PropertyKey) =>
      typeof key === "string" && /^(0|[1-9]\d{0,9})$/.test(key) ? Number(key) : -1;
    const own = (target: object, key: PropertyKey): PropertyDescriptor | undefined => {
      if (typeof key === "symbol") return undefined;
      const at = writes ? -1 : index(key);
      let value;
      if (at >= 0) value = ask(() => rust.at(handle, at));
      else if (named && (hides || !(key in target))) {
        value = ask(() => rust.named(handle), String(key));
      }
      if (value === undefined) return undefined;
      return { value, configurable: true, enumerable: at >= 0 || writes, writable: writes };
    };
    const walks = WALKED.includes(names[kind]);
    let walk: { version: number; all: object[]; next: number } | undefined;
    /** The answer for the walk that goes on, unless the document changed since it began. */
    const walked = (key: PropertyKey) => {
      if (!walk || rust.version() !== walk.version) return (walk = undefined);
      const { all, next } = walk;
      const at = index(key);
      if (at >= 0) walk.next = at + 1;
      // The walk ends with the length after the last object.
      else if (key === "length" && next >= all.length) walk = undefined;
      return at >= 0 ? all[at] : key === "length" ? all.length : undefined;
    };
    return {
      get(target, key, receiver) {
        if (walks && key === Symbol.iterator) {
          const all = ask(() => rust.items(handle)) as object[];
          walk = { version: rust.version(), all, next: 0 };
        }
        const known = walk && walked(key);
        if (known !== undefined) return known;
        return (own(target, key) ?? { value: Reflect.get(target, key, receiver) }).value;
      },
      has: (target, key) => key in target || own(target, key) !== undefined,
      getOwnPropertyDescriptor: (target, key) =>
        Reflect.getOwnPropertyDescriptor(target, key) ?? own(target, key),
      ownKeys(target) {
        const keys = named ? (ask(() => rust.names(handle)) as string[]) : [];
        const count = writes ? 0 : (ask(() => rust.length(handle)) as number);
        const indexes = Array.from({ length: count }, (_, at) => String(at));
        return [...new Set([...indexes, ...keys, ...Reflect.ownKeys(target)])];
      },
      set(target, key, value, receiver) {
        if (writes && typeof key === "string" && (isMap || !(key in target))) {
          return ask(() => rust.put(handle), key, text(value)) as boolean;
        }
        if (!writes && index(key) >= 0) {
          if (kind === kinds.get("HTMLSelectElement")) throw refuse("index of a select to write");
          return false;
        }
        const setter = findSetter(target, key);
        if (setter) {
          Reflect.apply(setter, receiver, [value]);
          return true;
        }
        return Reflect.set(target, key, value);
      },
      defineProperty(target, key, descriptor) {
        if (writes && typeof key === "string" && "value" in descriptor) {
          return ask(() => rust.put(handle), key, text(descriptor.value)) as boolean;
        }
        return Reflect.defineProperty(target, key, descriptor);
      },
      deleteProperty(target, key) {
        if (writes && typeof key === "string" && own(target, key)) {
          return ask(() => rust.delete(handle), key) as boolean;
        }
        return Reflect.deleteProperty(target, key);
      },
    };
  }
  function findSetter(target: object, key: PropertyKey) {
    for (let at: object | null = target; at; at = Object.getPrototypeOf(at)) {
      const found = Object.getOwnPropertyDescriptor(at, key);
      if (found) return found.set;
    }
  }

  function isKind(value: unknown, name: string) {
    const handle = handles.get(value as object);
    if (handle === undefined) return false;
    let own: string | undefined = names[rust.interface(handle)];
    while (own && own !== name) own = parents.get(own);
    return own === name;
  }
  function text(value: unknown) {
    if (typeof value === "symbol") {
      throw new page.TypeError("Cannot convert a Symbol value to a string");
    }
    return `${value as string}`;
  }
  const wrong = (what: string, kind: string) =>
    new page.TypeError(`${what} is not of type '${kind}'.`);
  /** Converts one argument as its letter says. `members.rs` lists the letters. */
  function convert(letter: string, value: any, what: string): unknown {
    const lower = letter.toLowerCase();
    if (letter !== lower && value === undefined) return undefined;
    switch (lower) {
      case "s":
        return text(value);
      case "z":
        return value === null ? "" : text(value);
      case "n":
        return value === null || value === undefined ? null : text(value);
      case "b":
        return Boolean(value);
      case "i":
        return Number(value) | 0;
      case "u":
        return Number(value) >>> 0;
      case "e":
        return Number(value);
      case "d": {
        const number = Number(value);
        if (!Number.isFinite(number)) {
          throw new page.TypeError(`${what} is not a finite floating-point value.`);
        }
        return number;
      }
      case "o":
        if (value === null || value === undefined) return null;
        if (!handles.has(value)) throw wrong(what, "Node");
        return value;
      case "f":
        if (value === null || value === undefined) return null;
        if (typeof value !== "object" && typeof value !== "function") throw wrong(what, "Function");
        return value;
      case "l": {
        const all = [...value];
        if (!all.every((item) => handles.has(item))) throw wrong(what, "sequence");
        return new List(all, false);
      }
      case "x":
        return isKind(value, "Blob") ? value : text(value);
      case "p": {
        if (!isObject(value) || typeof (value as Realm)[Symbol.iterator] !== "function") {
          throw wrong(what, "sequence");
        }
        const all: [number, Uint8Array | number][] = [];
        for (const part of value as Iterable<any>) {
          if (types.isAnyArrayBuffer(part)) all.push([0, new Uint8Array(part)]);
          else if (ArrayBuffer.isView(part)) {
            all.push([0, new Uint8Array(part.buffer, part.byteOffset, part.byteLength)]);
          } else if (isKind(part, "Blob")) all.push([2, handles.get(part)!]);
          else all.push([1, new TextEncoder().encode(text(part))]);
        }
        return new Parts(all);
      }
      case "m":
        return handles.has(value) ? value : text(value);
      case "v":
        return value === null || handles.has(value) ? value : Number(value) | 0;
    }
    return value;
  }

  const define = (target: object, name: PropertyKey, descriptor: PropertyDescriptor) =>
    Object.defineProperty(target, name, { configurable: true, enumerable: true, ...descriptor });
  /** Converts the arguments of a member and calls it. */
  function invoke(
    member: number,
    handle: number,
    form: string,
    values: ArrayLike<unknown>,
    name: string,
  ) {
    const rest = form.startsWith("+") ? form.slice(1) : "";
    const count = rest ? values.length : form.length;
    if (count > SLOTS) throw refuse(`${name} with more than ${SLOTS} arguments`);
    const all: unknown[] = [];
    for (let i = 0; i < count; i++) {
      const value = values[i];
      const letter = rest || form[i];
      if (letter === "D") {
        if (value === undefined || value === null) all.push(undefined);
        else if (typeof value === "object" || typeof value === "function") all.push(value);
        else throw wrong(`parameter ${i + 1} of '${name}'`, "dictionary");
      } else all.push(convert(letter, value, `parameter ${i + 1} of '${name}'`));
    }
    return ask((count) => rust.invoke(member, handle, count), ...all);
  }
  const handleOf = (value: unknown) => {
    if (value === undefined || value === null) return 0;
    const handle = handleIn(value as object);
    if (handle === undefined) throw new page.TypeError("Illegal invocation");
    return handle;
  };
  const asPage = <T extends object>(value: T, parent = page.Function): T =>
    Object.setPrototypeOf(value, parent);

  /** What constructs an object of each interface, also if the page replaced it. */
  const makers = new Map<string, new (...values: unknown[]) => object>();
  function constructor(name: string, kind: number, index: number, form: string, parent: object) {
    const make = {
      [name]: function (this: unknown, ...values: unknown[]) {
        if (!new.target) throw new page.TypeError(`Constructor ${name} requires 'new'`);
        if (index < 0) throw refuse(`${name} constructor`);
        const needed = /^[a-z*]*/.exec(name === "AbortController" ? "" : form)![0].length;
        const least = form === "sD" ? 1 : needed;
        if (values.length < least) {
          throw new page.TypeError(`Failed to construct '${name}': ${least} argument required.`);
        }
        const given = form === "T" ? [new.target] : values;
        const made = invoke(index, NOTHING, form, given, name) as object;
        if (name === "MutationObserver") remember(made, values[0] as MutationCallback, top);
        if ((new.target as unknown) !== make) {
          // The engine read `prototype` for `this`. A page may count or answer each read.
          const own = Object.getPrototypeOf(this) as object;
          // It takes this one when `prototype` is no object. The class keeps its own then.
          if (own !== page.Object) Object.setPrototypeOf(made, own);
        }
        return made;
      },
    }[name] as unknown as new () => object;
    makers.set(name, make);
    asPage(make, parent);
    Object.defineProperty(make, "prototype", {
      value: prototypes[kind],
      writable: false,
      enumerable: false,
      configurable: false,
    });
    define(global, name, { value: make, writable: true, enumerable: false });
    return make;
  }

  function defineAll(described: string) {
    for (const line of described.split("\n")) {
      const [what, interfaceName, name, ...rest] = line.split("\t");
      const kind = kinds.get(interfaceName)!;
      if (what !== "I" && exposed && !exposed.includes(interfaceName)) continue;
      switch (what) {
        case "I":
          defineInterface(interfaceName, name, Number(rest[0]), rest[1]);
          continue;
        case "A":
          constructor(interfaceName, kinds.get(name)!, Number(rest[0]), rest[1], page.Function);
          continue;
        case "C": {
          const own = name.replace("^", "");
          const value = { value: Number(rest[0]), configurable: false, writable: false };
          define(global[interfaceName], own, value);
          if (own === name) define(prototypes[kind], own, value);
          continue;
        }
        case "F":
          defineFunction(interfaceName, name, Number(rest[0]), rest[1], Number(rest[2]));
          continue;
        case "G":
          defineAccessor(interfaceName, name, rest);
      }
    }
  }
  function defineInterface(name: string, parent: string, index: number, form: string) {
    const above = parent ? prototypes[kinds.get(parent)!] : page.Object;
    const prototype = Object.create(above) as object;
    const kind = prototypes.push(prototype) - 1;
    names.push(name);
    kinds.set(name, kind);
    if (parent) parents.set(name, parent);
    if (exposed && !exposed.includes(name)) return;
    for (let at: string | undefined = name; at; at = parents.get(at)) {
      if (Object.hasOwn(LISTS, at)) lists.set(kind, LISTS[at]);
    }
    if (name === "CSS") {
      define(global, name, { value: asPage({}, page.Object), writable: true, enumerable: false });
    } else {
      const make = constructor(name, kind, index, form, parent ? global[parent] : page.Function);
      define(prototype, "constructor", { value: make, writable: true, enumerable: false });
    }
    define(prototype, Symbol.toStringTag, { value: name, writable: false, enumerable: false });
    const isList = Object.hasOwn(LISTS, name) && !["DOMStringMap", "Storage"].includes(name);
    if (isList) {
      const { values } = page.values;
      define(prototype, Symbol.iterator, { value: values, writable: true, enumerable: false });
    }
    if (PAIRS.includes(name)) definePairs(prototype, kind);
    if (name === "Blob") defineReads(prototype);
    if (ITERABLE.includes(name)) {
      for (const method of ["entries", "forEach", "keys", "values"]) {
        define(prototype, method, { value: page.values[method], writable: true });
      }
    }
  }
  /** The bytes come in a promise of the page. */
  function defineReads(prototype: object) {
    for (const [name, make] of Object.entries(READS)) {
      const run = {
        [name](this: object) {
          const { promise, resolve, reject } = page.promise();
          try {
            const handle = handleOf(this);
            resolve(make(ask(() => rust.bytes(handle)) as Uint8Array));
          } catch (error) {
            reject(error);
          }
          return promise;
        },
      }[name];
      define(prototype, name, { value: asPage(run), writable: true });
    }
  }
  /** The names and values of a `FormData`. */
  function* entries(handle: number) {
    for (let index = 0; ; index++) {
      rust.pair(handle, index);
      const name = read(0) as string | undefined;
      if (name === undefined) return;
      yield { name, value: read(1) as string | object };
    }
  }
  /** V8 owns the iterator. Rust supplies one current entry at a time. */
  function definePairs(prototype: object, kind: number) {
    function owner(self: object) {
      const id = handleOf(self);
      if (rust.interface(id) !== kind) throw new page.TypeError("Illegal invocation");
      return id;
    }
    const cursors = new WeakMap<object, { self: object; index: number; method: string }>();
    const iterator = Object.create(page.Iterator) as object;
    const next = {
      next(this: object) {
        const cursor = cursors.get(this);
        if (!cursor) throw new page.TypeError("Illegal invocation");
        if (cursor.index >= 0) {
          rust.pair(owner(cursor.self), cursor.index);
          const key = read(0) as string | undefined;
          if (key !== undefined) {
            cursor.index++;
            const item = read(1) as string;
            const value =
              cursor.method === "keys"
                ? key
                : cursor.method === "values"
                  ? item
                  : new page.Array(key, item);
            return asPage({ value, done: false }, page.Object);
          }
          cursor.index = -1;
        }
        return asPage({ value: undefined, done: true }, page.Object);
      },
    }.next;
    define(iterator, "next", { value: asPage(next), writable: true });
    for (const method of ["entries", "keys", "values"]) {
      const run = asPage(
        {
          [method](this: object) {
            owner(this);
            const result = Object.create(iterator) as object;
            cursors.set(result, { self: this, index: 0, method });
            return result;
          },
        }[method],
      );
      define(prototype, method, { value: run, writable: true });
      if (method === "entries")
        define(prototype, Symbol.iterator, { value: run, writable: true, enumerable: false });
    }
    const forEach = {
      forEach(this: object, callback: unknown, ...args: unknown[]) {
        const id = owner(this);
        if (typeof callback !== "function") throw new page.TypeError("Expected a callback");
        for (let index = 0; ; index++) {
          rust.pair(id, index);
          const key = read(0) as string | undefined;
          if (key === undefined) return;
          Reflect.apply(callback, args[0], [read(1), key, this]);
        }
      },
    }.forEach;
    define(prototype, "forEach", { value: asPage(forEach), writable: true });
    // The values can be texts and files, so Rust cannot hand them over as one list.
    const getAll = {
      getAll(this: object, name: unknown) {
        const id = owner(this);
        if (!arguments.length) throw new page.TypeError("1 argument required");
        const wanted = text(name);
        const all = new page.Array();
        for (const { name, value } of entries(id)) if (name === wanted) all.push(value);
        return all;
      },
    }.getAll;
    define(prototype, "getAll", { value: asPage(getAll), writable: true });
  }
  /** Window members are on the global itself. */
  const holder = (name: string) => (name === "Window" ? global : prototypes[kinds.get(name)!]);
  function defineFunction(owner: string, name: string, index: number, form: string, count: number) {
    const own = name.replace("^", "");
    const target = own !== name || owner === "CSS" ? global[owner] : holder(owner);
    // An array of the page iterates over a list.
    if (
      (ITERABLE.includes(owner) || PAIRS.includes(owner)) &&
      ["entries", "forEach", "keys", "values"].includes(own)
    )
      return;
    if (PAIRS.includes(owner) && own === "getAll") return;
    if (owner === "Blob" && Object.hasOwn(READS, own)) return;
    if (owner === "Window" && own in given) return;
    const full = `${owner}.${own}`;
    const run = {
      [own](this: unknown, ...values: unknown[]) {
        const handle = target === global[owner] ? NOTHING : handleOf(this);
        if (index < 0) throw refuse(full);
        if (values.length < count) {
          throw new page.TypeError(
            `Failed to execute '${own}' on '${owner}': ${count} arguments required, but only ${values.length} present.`,
          );
        }
        return invoke(index, handle, form, values, own);
      },
    }[own];
    define(run, "length", { value: count, enumerable: false, writable: false });
    define(target, own, { value: asPage(run), writable: true });
  }
  // Web IDL observable arrays keep their identity across assignment. Only Rust
  // validates the proposed list and updates the cascade.
  const adopted = new WeakMap<object, { target: object[]; view: object[] }>();
  function observable(root: object, target: object[], assign: (next: object[]) => void) {
    const view = new Proxy(target, {
      set(list, key, value) {
        if (typeof key !== "string" || (key !== "length" && !/^(0|[1-9]\d*)$/.test(key))) {
          return Reflect.set(list, key, value);
        }
        if (key !== "length" && Number(key) > list.length) return false;
        if (key === "length") {
          value = Number(value);
          if (value > list.length) return false;
        }
        const next = [...list];
        if (!Reflect.set(next, key, value)) return false;
        assign(next);
        return Reflect.set(list, key, value);
      },
      deleteProperty(list, key) {
        if (typeof key !== "string" || !/^(0|[1-9]\d*)$/.test(key))
          return Reflect.deleteProperty(list, key);
        if (Number(key) !== list.length - 1) return false;
        assign(list.slice(0, -1));
        list.length--;
        return true;
      },
      defineProperty(list, key, descriptor) {
        if (typeof key === "string" && (key === "length" || /^(0|[1-9]\d*)$/.test(key)))
          return false;
        return Reflect.defineProperty(list, key, descriptor);
      },
      preventExtensions: () => false,
    });
    adopted.set(root, { target, view });
    return view;
  }

  // Use the installed getters even if a page later replaces a property of its global.
  const frameMembers: PropertyDescriptorMap = Object.create(null);
  function defineAccessor(owner: string, name: string, rest: string[]) {
    const [get, set, writable] = [Number(rest[0]), Number(rest[1]), rest[3] === "1"];
    const target = holder(owner);
    const full = `${owner}.${name}`;
    const found = Object.getOwnPropertyDescriptors({
      get [name]() {
        const handle = handleOf(this);
        if (get < 0) throw refuse(full);
        const read = () => ask(() => rust.invoke(get, handle, 0));
        if (name !== "adoptedStyleSheets") return read();
        return (
          adopted.get(this)?.view ??
          observable(this, read() as object[], (next) => {
            invoke(set, handleOf(this), rest[2], [next], name);
          })
        );
      },
      set [name](value: unknown) {
        const handle = handleOf(this);
        if (set >= 0) {
          invoke(set, handle, rest[2], [value], name);
          const live = name === "adoptedStyleSheets" && adopted.get(this);
          if (live) {
            const sheets = ask(() => rust.invoke(get, handle, 0)) as object[];
            live.target.length = 0;
            for (const sheet of sheets) live.target.push(sheet);
          }
        }
        // Web IDL lets a page replace these properties of its window.
        else if (owner === "Window") define(global, name, { value, writable: true });
        else throw refuse(`${full} to write`);
      },
    } as Realm)[name];
    asPage(found.get!);
    asPage(found.set!);
    define(target, name, writable ? { get: found.get, set: found.set } : { get: found.get });
    if (
      owner === "Window" &&
      ["window", "self", "frames", "parent", "top", "frameElement", "length", "document"].includes(
        name,
      )
    ) {
      frameMembers[name] = { get: found.get, configurable: true, enumerable: true };
    }
  }

  /** What the platform itself gives a page, instead of the document. */
  const failedText = (error: unknown) =>
    new global.DOMException((error as Error).message, "InvalidCharacterError") as unknown;
  const coded = (code: (value: string) => string) => (value: unknown) => {
    const given = text(value);
    try {
      return code(given);
    } catch (error) {
      throw failedText(error);
    }
  };
  const given: Record<string, (...values: any[]) => unknown> = {
    atob: coded(atob),
    btoa: coded(btoa),
    queueMicrotask(run: () => void) {
      if (typeof run !== "function") throw wrong("parameter 1", "Function");
      queueMicrotask(() => {
        try {
          Reflect.apply(run, undefined, []);
        } catch (error) {
          worker.report(error);
        }
      });
    },
    reportError: (error: unknown) => worker.report(error),
  };

  defineAll(ask(rust.describe) as string);
  if (!exposed) defineWindow();
  function namedWindow(handle: number) {
    // A script finds an element by its `id` alone.
    const element = (key: PropertyKey) =>
      typeof key === "string" && key ? ask(() => rust.named(handle), key) : undefined;
    const found = Object.create(prototypes[kinds.get("EventTarget")!]) as object;
    return new Proxy(found, {
      get: (target, key, receiver) =>
        key in target ? Reflect.get(target, key, receiver) : element(key),
      has: (target, key) => key in target || element(key) !== undefined,
    });
  }
  // fixRealms installs the page clock, random stream and collection hooks on new contexts.
  // The window stays in the existing handle table. No second document instance or task queue.
  function frameWindow(handle: number) {
    const child = vm.createContext(vm.constants.DONT_CONTEXTIFY);
    const local: Intrinsics = { Array: child.Array, TypeError: child.TypeError };
    const delivery = { local, target: child };
    functions.set(child.Function.prototype, delivery);
    roots.set(child.Object.prototype, delivery);
    Object.setPrototypeOf(child, namedWindow(handle));
    Object.defineProperties(child, frameMembers);
    const call = (name: string, receiver: object, ...args: unknown[]) => {
      if (name && !isKind(receiver, "MutationObserver"))
        throw new local.TypeError("Illegal invocation");
      const id = name ? handleOf(receiver) : NOTHING;
      const index = memberIndex("MutationObserver", name);
      const result = askIn(local, (count) => rust.invoke(index, id, count), args);
      if (!name) remember(result, args[0] as MutationCallback, delivery);
      return result;
    };
    // Create the interface in the child itself. The bridge is lexical and never a global.
    const make = vm.runInContext(
      `(call, node, Type, setPrototype = Object.setPrototypeOf, getPrototype = Object.getPrototypeOf) => class MutationObserver {
      constructor(callback) {
        if (typeof callback !== "function") throw new Type("Expected a callback");
        return setPrototype(call("", null, callback), getPrototype(this));
      }
      observe(target, ...rest) {
        if (!node(target)) throw new Type("Expected a Node");
        const options = rest[0];
        if (options != null && typeof options !== "object" && typeof options !== "function")
          throw new Type("Expected an options dictionary");
        return call("observe", this, target, options ?? undefined);
      }
      disconnect() { return call("disconnect",this); }
      takeRecords() { return call("takeRecords",this); }
    }`,
      child,
    );
    const observer = make(call, (value: unknown) => isKind(value, "Node"), local.TypeError);
    const prototype = observer.prototype;
    for (const method of ["observe", "disconnect", "takeRecords"]) {
      Object.defineProperty(prototype, method, { enumerable: true });
    }
    define(prototype, Symbol.toStringTag, { value: "MutationObserver", enumerable: false });
    define(child, "MutationObserver", { value: observer, writable: true, enumerable: false });
    const frameElement = frameMembers.frameElement.get!;
    worker.prepareFrame?.(child as Window & typeof globalThis, () => !frameElement.call(child));
    return child;
  }
  function defineWindow() {
    Object.setPrototypeOf(prototypes[kinds.get("Window")!], namedWindow(0));
    Object.setPrototypeOf(global, prototypes[kinds.get("Window")!]);
    for (const [name, run] of Object.entries(given)) {
      define(global, name, { value: asPage({ [name]: run }[name]), writable: true });
    }
    // Its bytes are of the page: a page asks whether they are a `Uint8Array`.
    const { Uint8Array: Bytes } = global as unknown as typeof globalThis;
    const encoder = class TextEncoder extends globalThis.TextEncoder {
      override encode(input?: string) {
        const own = super.encode(input);
        const bytes = new Bytes(own.length);
        bytes.set(own);
        return bytes;
      }
    };
    for (const [name, value] of Object.entries({ ...PLATFORM, TextEncoder: encoder })) {
      define(global, name, { value, writable: true, enumerable: false });
    }
  }

  const members = new Map<string, number>();
  function memberIndex(owner: string, name: string) {
    const key = `${owner}.${name}`;
    let index = members.get(key);
    if (index === undefined) members.set(key, (index = ask(rust.find, owner, name) as number));
    return index;
  }
  return {
    global,
    page,
    /** The object for a handle. */
    object,
    handle: (value: unknown) => handles.get(value as object),
    isKind,
    refuse,
    entries,
    /** The bytes that Rust uses. */
    used: () => base + rust.used(),
    /** Constructs an object as a script does. */
    make: (name: string, values: unknown[]) => Reflect.construct(makers.get(name)!, values),
    /** `plain` takes the place of `made`, which nobody has yet. */
    become(plain: object, made: object) {
      const handle = handles.get(made)!;
      objects.set(handle, plain);
      handles.set(plain, handle);
      handles.delete(made);
    },
    part,
    end,
    /** Calls one function of `wasm.rs` with values in the slots. */
    call: (name: string, handles: number[], ...values: unknown[]) =>
      ask(() => rust[name](...handles), ...values),
    /** What an observer of the worker heard since the last time. No page holds these. */
    heard: (observer: number): HostRecord[] =>
      Array.from({ length: rust.hear(observer) }, () => {
        rust.heard();
        const [type, target, addedNodes, removedNodes, ...rest] = RECORD.map(read);
        const [attributeName, attributeNamespace, oldValue] = rest;
        return {
          type,
          target,
          addedNodes,
          removedNodes,
          attributeName,
          attributeNamespace,
          oldValue,
        };
      }),
    /** Calls a member without the prototypes of the page. */
    member(owner: string, name: string, handle: number, ...values: unknown[]) {
      const index = memberIndex(owner, name);
      return ask((count) => rust.invoke(index, handle, count), ...values);
    },
  };
}
