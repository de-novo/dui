// The objects that a page holds, in the page's own realm. Only JavaScript can define them. What a
// member does is decided in `crates/dui-dom`: this file passes values both ways.
import vm from "node:vm";

type Realm = Record<PropertyKey, any>;
type Rust = { memory: WebAssembly.Memory } & Record<string, (...values: number[]) => number>;
/** What the document asks from the worker. */
type Worker = {
  /** The text of a file of the build, or null. */
  file(path: string): string | null;
  /** A listener or a callback of the page threw. */
  threw(error: unknown): void;
  /** The page used an API that is not built. It can catch the error and go on. */
  refused(error: Error): void;
};

const [NULL, BOOLEAN, NUMBER, TEXT, OBJECT, HELD, FAILED] = [1, 2, 3, 4, 5, 6, 7];
const NOTHING = 0xffffffff;

/** Creates a document in `realm`. The answer calls one function of the document by name. */
export function createDocument(wasm: Uint8Array<ArrayBuffer>, realm: vm.Context, worker: Worker) {
  const inRealm = (code: string) => vm.runInContext(code, realm);
  const global: Realm = inRealm("globalThis");
  const Type: TypeErrorConstructor = inRealm("TypeError");
  // Rust names an object of the document by its handle, and a value of the page by its place in
  // `held`.
  const objects: object[] = [global];
  const handles = new WeakMap<object, number>([[global, 0]]);
  const held: unknown[] = [];
  const places = new Map<unknown, number>();
  const prototypes: object[] = [];

  function hold(value: unknown) {
    let place = places.get(value);
    if (place === undefined) places.set(value, (place = held.push(value) - 1));
    return place;
  }

  const rust = new WebAssembly.Instance(new WebAssembly.Module(wasm), {
    host: {
      call(fn: number, self: number, count: number) {
        const values = Array.from({ length: count }, (_, slot) => read(slot));
        const target = held[fn] as Realm;
        const receiver = objects[self];
        try {
          const run = typeof target === "function" ? target : target.handleEvent;
          return Number(run.apply(run === target ? receiver : target, values) === false);
        } catch (error) {
          worker.threw(error);
          return 0;
        }
      },
      property(target: number, name: number, length: number) {
        const bytes = new Uint8Array(rust.memory.buffer, name, length);
        put(0, (held[target] as Realm)[String.fromCharCode(...bytes)], start());
      },
      copy: (value: number) => hold(structuredClone(held[value])),
      file(name: number, length: number) {
        const bytes = Buffer.from(rust.memory.buffer, name, length);
        put(0, worker.file(bytes.toString()), start());
      },
      stack: () => put(0, new Error().stack, start()),
    },
  }).exports as unknown as Rust;

  rust.setup();
  let slots: Uint32Array, numbers: Float64Array, units: Uint16Array;
  /** The transfer area. Its views change when the memory of Rust grows. */
  function start() {
    if (slots?.buffer !== rust.memory.buffer) {
      slots = new Uint32Array(rust.memory.buffer, rust.slots(), 18);
      numbers = new Float64Array(rust.memory.buffer, rust.numbers(), 6);
      units = new Uint16Array(rust.memory.buffer, rust.units(), rust.unit_count());
    }
    return 0;
  }

  /** Writes one value and answers where the next text can go. */
  function put(slot: number, value: unknown, at: number) {
    let tag = 0;
    let first = 0;
    let second = 0;
    if (value === null) tag = NULL;
    else if (typeof value === "boolean") [tag, first] = [BOOLEAN, Number(value)];
    else if (typeof value === "number") [tag, numbers[slot]] = [NUMBER, value];
    else if (typeof value === "string") {
      if (at + value.length > units.length) throw refuse("text longer than its transfer area");
      [tag, first, second] = [TEXT, at, value.length];
      for (let i = 0; i < second; i++) units[at + i] = value.charCodeAt(i);
    } else if (value !== undefined) {
      const handle = handles.get(value as object);
      [tag, first] = handle === undefined ? [HELD, hold(value)] : [OBJECT, handle];
    }
    slots.set([tag, first, second], slot * 3);
    return at + second;
  }
  function read(slot = 0): any {
    start();
    const [tag, first, second] = slots.subarray(slot * 3);
    if (tag === NULL) return null;
    if (tag === BOOLEAN) return first === 1;
    if (tag === NUMBER) return numbers[slot];
    if (tag === OBJECT) return object(first, second);
    if (tag === HELD) return held[first];
    if (tag !== TEXT && tag !== FAILED) return undefined;
    const text = new Uint16Array(rust.memory.buffer, first, second);
    let value = "";
    for (let i = 0; i < second; i += 8192) {
      value += String.fromCharCode(...text.subarray(i, i + 8192));
    }
    if (tag === FAILED) throw failed(value);
    return value;
  }
  function failed(message: string) {
    const error = new Type(message);
    if (message.startsWith("the Rust DOM")) worker.refused(error);
    return error;
  }
  const refuse = (what: string) => failed(`the Rust DOM has no ${what}`);
  function object(handle: number, kind = rust.interface(handle)) {
    let known = objects[handle];
    if (!known) {
      objects[handle] = known = Object.create(prototypes[kind]) as object;
      handles.set(known, handle);
    }
    return known;
  }
  /** Calls Rust with a few values. */
  function ask(run: (count: number) => void, ...values: unknown[]) {
    let at = start();
    for (let i = 0; i < values.length; i++) at = put(i, values[i], at);
    run(values.length);
    return read();
  }

  const kinds = new Map<string, number>();
  const constructors = new Map<string, number>();
  const functions: object = inRealm("Function.prototype");
  const define = (target: object, name: PropertyKey, descriptor: PropertyDescriptor) =>
    Object.defineProperty(target, name, { configurable: true, enumerable: true, ...descriptor });
  const handleOf = (value: unknown) => handles.get(value as object) ?? NOTHING;

  /** An index of a list ends here, because no object has a property for it. */
  const indexes = new Proxy(inRealm("Object.prototype") as Realm, {
    get(target, name, receiver) {
      if (typeof name !== "string" || !/^\d+$/.test(name))
        return Reflect.get(target, name, receiver);
      return ask(() => rust.absent(kinds.get("HTMLCollection")!, handleOf(receiver)), name);
    },
  });

  /** The functions of members that are not built. A page can ask what they are, but not use them. */
  const unbuilt = new WeakSet<object>();
  function refusal(kind: number, name: string) {
    const get = function (this: unknown) {
      const self = this === undefined ? 0 : handleOf(this);
      return ask(() => rust.absent(kind, self), name);
    };
    unbuilt.add(get);
    return get;
  }
  const assignment = (name: string) =>
    function (this: unknown, value: unknown) {
      const self = this === undefined ? 0 : handleOf(this);
      ask(() => rust.assign(self), name, value);
    };

  let member = 0;
  for (const line of (ask(rust.describe) as string).split("\n")) {
    const [what, name, detail, own] = line.split(" ");
    const kind = kinds.get(name);
    if (what === "I") {
      const parent = detail
        ? prototypes[kinds.get(detail)!]
        : name === "HTMLCollection"
          ? indexes
          : (inRealm("Object.prototype") as object);
      const prototype = Object.create(parent) as object;
      kinds.set(name, prototypes.push(prototype) - 1);
      const make = {
        [name]: function (...values: unknown[]) {
          const create = constructors.get(name);
          if (create === undefined) throw refuse(`new ${name}`);
          return ask((count) => rust.invoke(create, 0, count), ...values);
        },
      }[name];
      make.prototype = prototype;
      Object.setPrototypeOf(make, functions);
      define(prototype, "constructor", { value: make, writable: true, enumerable: false });
      define(prototype, Symbol.toStringTag, { value: name, enumerable: false });
      define(global, name, { value: make, writable: true, enumerable: false });
      continue;
    }
    const target = name === "Window" ? global : prototypes[kind!];
    if (what === "U") {
      // The engine's own globals stay.
      if (detail in global && target === global) continue;
      define(target, detail, { get: refusal(kind!, detail), set: assignment(detail) });
      continue;
    }
    const index = member++;
    const run = function (this: unknown, ...values: unknown[]) {
      const self = this === undefined ? 0 : handleOf(this);
      return ask((count) => rust.invoke(index, self, count), ...values);
    };
    Object.setPrototypeOf(run, functions);
    if (detail === "new") constructors.set(name, index);
    else if (detail === "call") define(target, own, { value: run, writable: true });
    else {
      // Rust lists the accessors that are built. The other half of one is refused.
      const other = Object.getOwnPropertyDescriptor(target, own);
      define(target, own, {
        get: other?.get ?? refusal(kind!, own),
        set: other?.set ?? assignment(own),
        [detail]: run,
      });
    }
  }
  Object.setPrototypeOf(global, prototypes[kinds.get("Window")!]);
  const list = prototypes[kinds.get("HTMLCollection")!];
  define(list, Symbol.iterator, { value: inRealm("Array.prototype.values"), enumerable: false });

  // A descriptor would show an accessor where a browser has a method, so it is refused as well.
  function reveal(found: PropertyDescriptor | undefined, name: PropertyKey) {
    if (found?.get && unbuilt.has(found.get)) throw refuse(`description of ${String(name)}`);
    return found;
  }
  for (const owner of [inRealm("Object"), inRealm("Reflect")] as Realm[]) {
    owner.getOwnPropertyDescriptor = new Proxy(owner.getOwnPropertyDescriptor, {
      apply: (run, self, values) => reveal(Reflect.apply(run, self, values), values[1]),
    });
  }
  const { Object: Objects } = global as typeof globalThis;
  Objects.getOwnPropertyDescriptors = new Proxy(Objects.getOwnPropertyDescriptors, {
    apply(run, self, values) {
      const found: PropertyDescriptorMap = Reflect.apply(run, self, values);
      for (const [name, one] of Object.entries(found)) reveal(one, name);
      return found;
    },
  });

  /** Calls one function of the document by its name in `wasm.rs`. */
  return (name: string, ...values: unknown[]) => ask(rust[name], ...values);
}
