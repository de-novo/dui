// The JavaScript entry of the Rust DOM trial (issue 2713). Not on any default path.
// Node can start only from JavaScript, and only JavaScript can define the objects that a page
// holds. This file loads the Rust DOM, passes values both ways and runs the built module. What an
// API does is decided in Rust.
import { readFileSync, writeFileSync } from "node:fs";
import path from "node:path";
import vm from "node:vm";

type Realm = Record<PropertyKey, any>;
type Rust = { memory: WebAssembly.Memory } & Record<string, (...values: number[]) => number>;

const [wasm, root, html, address, session, out, click] = process.argv.slice(2);
const realm = vm.createContext() as Realm;
const inRealm = (code: string) => vm.runInContext(code, realm);
const global: object = inRealm("globalThis");
/** What a listener of the page threw. Any error, here or outside a listener, ends the run. */
const errors: unknown[] = [];

// Rust names an object of the DOM by its handle, and a value of the page by its place in `held`.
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

const rust = new WebAssembly.Instance(new WebAssembly.Module(readFileSync(wasm)), {
  host: {
    call(fn: number, self: number, argument: number) {
      try {
        return Number((held[fn] as Function).call(objects[self], object(argument)) === false);
      } catch (error) {
        errors.push(error);
        return 0;
      }
    },
    property(target: number, name: number, length: number) {
      const bytes = new Uint8Array(rust.memory.buffer, name, length);
      put(0, (held[target] as Realm)[String.fromCharCode(...bytes)], start());
    },
    copy: (value: number) => hold(structuredClone(held[value])),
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
const [, NULL, BOOLEAN, NUMBER, TEXT, OBJECT, HELD, FAILED] = [0, 1, 2, 3, 4, 5, 6, 7];

/** Writes one value and answers where the next text can go. */
function put(slot: number, value: unknown, at: number) {
  let tag = 0;
  let first = 0;
  let second = 0;
  if (value === null) tag = NULL;
  else if (typeof value === "boolean") [tag, first] = [BOOLEAN, Number(value)];
  else if (typeof value === "number") [tag, numbers[slot]] = [NUMBER, value];
  else if (typeof value === "string") {
    if (at + value.length > units.length) throw new Error("the text is too long for this trial");
    [tag, first, second] = [TEXT, at, value.length];
    for (let i = 0; i < second; i++) units[at + i] = value.charCodeAt(i);
  } else if (value !== undefined) {
    const handle = handles.get(value as object);
    [tag, first] = handle === undefined ? [HELD, hold(value)] : [OBJECT, handle];
  }
  slots.set([tag, first, second], slot * 3);
  return at + second;
}
function read(): any {
  start();
  const [tag, first, second] = slots;
  if (tag === NULL) return null;
  if (tag === BOOLEAN) return first === 1;
  if (tag === NUMBER) return numbers[0];
  if (tag === OBJECT) return object(first, second);
  if (tag === HELD) return held[first];
  if (tag !== TEXT && tag !== FAILED) return undefined;
  const text = new Uint16Array(rust.memory.buffer, first, second);
  let value = "";
  for (let i = 0; i < second; i += 8192) {
    value += String.fromCharCode(...text.subarray(i, i + 8192));
  }
  if (tag === FAILED) throw new TypeError(value);
  return value;
}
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

// The interfaces and members that Rust lists. A name that no member has ends at a proxy, so that
// Rust can refuse the names of APIs that it lacks.
const kinds = new Map<string, number>();
const constructors = new Map<string, number>();
const shared = inRealm("Object.prototype") as Realm;
const define = (target: object, name: string, descriptor: PropertyDescriptor) =>
  Object.defineProperty(target, name, { configurable: true, enumerable: true, ...descriptor });

function guard(kind: number) {
  const refuse = (name: PropertyKey, own: number, below: number) => {
    if (typeof name === "string" && !(name in shared)) ask(() => rust.absent(own, below), name);
  };
  return new Proxy(shared, {
    get(target, name, receiver) {
      const handle = handles.get(receiver as object);
      refuse(name, handle === undefined ? kind : rust.interface(handle), 0);
      return Reflect.get(target, name, receiver);
    },
    has(target, name) {
      refuse(name, kind, 1);
      return name in target;
    },
  });
}

let member = 0;
for (const line of (ask(rust.describe) as string).split("\n")) {
  const [what, name, detail, own] = line.split(" ");
  if (what === "I") {
    const kind = kinds.size;
    const parent = detail ? prototypes[kinds.get(detail)!] : guard(kind);
    const prototype = (prototypes[kind] = Object.create(parent) as object);
    kinds.set(name, kind);
    const make = {
      [name]: function () {
        const create = constructors.get(name);
        if (create === undefined) throw new TypeError(`the Rust DOM trial has no new ${name}`);
        return ask(() => rust.invoke(create, 0, 0));
      },
    }[name];
    make.prototype = prototype;
    define(prototype, "constructor", { value: make, writable: true, enumerable: false });
    define(global, name, { value: make, writable: true, enumerable: false });
  } else if (what === "M") {
    const index = member++;
    const run = function (this: unknown, ...values: unknown[]) {
      const handle = this === undefined ? 0 : (handles.get(this as object) ?? -1);
      return ask((count) => rust.invoke(index, handle, count), ...values);
    };
    const target = name === "Window" ? global : prototypes[kinds.get(name)!];
    if (detail === "new") constructors.set(name, index);
    else if (detail === "call") define(target, own, { value: run, writable: true });
    else {
      const other = Object.getOwnPropertyDescriptor(target, own);
      define(target, own, { get: other?.get, set: other?.set, [detail]: run });
    }
  } else if (!(name in global)) {
    // The engine's own globals stay.
    const get = () => {
      throw new TypeError(`the Rust DOM trial has no ${name}`);
    };
    define(global, name, { get, enumerable: false });
  }
}
Object.setPrototypeOf(global, prototypes[kinds.get("Window")!]);
// Node's own implementations, which are no part of a document.
Object.assign(global, { AbortController, Request, URL, queueMicrotask });

const settle = () => new Promise((resolve) => setImmediate(resolve));
/** Runs every queued message with its microtasks, and reports the document. */
async function finish(file: string) {
  await settle();
  for (let left = 10_000; ask(rust.task); left--) {
    if (left === 0) throw new Error("the page does not settle");
    await settle();
  }
  if (errors.length) throw errors[0];
  writeFileSync(file, ask(rust.report));
}

const scripts = ask(rust.open, readFileSync(html, "utf8"), address) as string;
for (const [key, value] of Object.entries(JSON.parse(session))) ask(rust.seed, key, value);
for (const script of scripts.split("\n").filter(Boolean)) {
  const file = path.join(root, script);
  const module = new vm.SourceTextModule(readFileSync(file, "utf8"), {
    context: realm,
    identifier: file,
    importModuleDynamically: () => {
      throw new TypeError("the Rust DOM trial has no dynamic import");
    },
  });
  await module.link(() => {
    throw new TypeError("the Rust DOM trial has no import of another module");
  });
  await module.evaluate();
}
await finish(out);
if (click) {
  ask(rust.click, click);
  await finish(`${out}.click`);
}
