// Node owns the live objects shared by the table builders. Handles last for one
// synchronous call. The scalar round export needs neither handles nor a copy.
import { readFileSync } from "node:fs";
import { resolve } from "node:path";

const target = process.env.CARGO_TARGET_DIR ?? resolve(__dirname, "../../target");
const file = resolve(target, "wasm32-unknown-unknown/release/examples/look_tools.wasm");

let values: any[] = [];
let failure: string | undefined;
let view: Buffer | undefined;
function memory() {
  const buffer = instance().memory.buffer;
  if (!view || view.buffer !== buffer) view = Buffer.from(buffer);
  return view;
}

function handle(value: unknown) {
  return value === undefined ? 0 : value === null ? 1 : values.push(value) - 1;
}

// Only Rust string literals have stable addresses across calls.
const literals = new Map<number, string>();
const objects = {
  stringify: (value: number) => handle(JSON.stringify(values[value])),
  parse: (value: number) => handle(JSON.parse(values[value])),
  equal: (a: number, b: number) => values[a] === values[b],
  literal(ptr: number, len: number) {
    const key = len * 4294967296 + ptr;
    let value = literals.get(key);
    if (value === undefined) {
      value = memory().toString("utf8", ptr, ptr + len);
      literals.set(key, value);
    }
    return handle(value);
  },
  get: (value: number, key: number) => handle(values[value]?.[values[key]]),
  put(value: number, key: number, item: number) {
    values[value][values[key]] = values[item];
  },
  keys: (value: number) => handle(Object.keys(values[value])),
  object: () => handle({}),
  array: () => handle([]),
  number: handle,
  numeric: (value: number) => Number(values[value]),
  truth: (value: number) => Boolean(values[value]),
  kind(value: number) {
    const v = values[value];
    if (typeof v === "number") return 1;
    return v && typeof v === "object" && !Array.isArray(v) ? 2 : 0;
  },
  string: (ptr: number, len: number): number => handle(memory().toString("utf8", ptr, ptr + len)),
  length(value: number) {
    return Buffer.byteLength(String(values[value]));
  },
  copy_bytes(value: number, ptr: number, len: number) {
    memory().write(String(values[value]), ptr, len, "utf8");
  },
  failure(value: number) {
    failure = values[value];
  },
};

function load() {
  try {
    return new WebAssembly.Instance(new WebAssembly.Module(new Uint8Array(readFileSync(file))), {
      objects,
    });
  } catch (cause) {
    throw new Error("Build the look tools first with npm run build:native-map", { cause });
  }
}
type Operation =
  | "mac_reason_for"
  | "case_sources"
  | "phone_scenes"
  | "build_control"
  | "control_registry"
  | "lookup"
  | "read_channels"
  | "is_near"
  | "composite"
  | "color"
  | "add"
  | "glyph"
  | "text"
  | "probe"
  | "system_token"
  | "changed"
  | "shades";
type LookExports = Record<Operation, () => number> & {
  memory: WebAssembly.Memory;
  look_round(n: number): number;
};

// Several generators import shared table writers without reading any probes.
let wasm: LookExports | undefined;
function instance() {
  return (wasm ??= load().exports as LookExports);
}

function call(
  method: Operation,
  receiver: unknown,
  a?: unknown,
  b?: unknown,
  c?: unknown,
  d?: unknown,
  e?: unknown,
  f?: unknown,
) {
  values = [undefined, null, true, false, receiver, a, b, c, d, e, f];
  try {
    const result = instance()[method]();
    if (failure !== undefined) throw new Error(failure);
    return values[result];
  } finally {
    failure = undefined;
    values.length = 0;
  }
}

export const round = (n: number) => instance().look_round(n);
export const channels = (hex: string) => call("read_channels", null, hex);
export const near = (a: string, b: string) => call("is_near", null, a, b);
export const over = (a: string, b: string) => call("composite", null, a, b);
export const changed = (usual: object, own: object, noise = 0) =>
  call("changed", null, usual, own, noise);
export const shadesOfTint = (colors: object, tints: object, options: object) =>
  call("shades", null, colors, tints, options);

type Measurements = { cases: object; colors?: object; system?: { spacing?: object } };
class Cases {
  cases: object;
  colors?: object;
  constructor(measured: Measurements, colors?: object) {
    this.cases = measured.cases;
    this.colors = colors;
  }
  case(id: string) {
    return call("lookup", this, id);
  }
}

export class Facts extends Cases {
  spacing: object;
  system?: object;
  tokens = {};
  inactive = {};
  glyphs = {};
  constructor(measured: Measurements, system?: object) {
    super(measured, measured.colors);
    this.spacing = measured.system?.spacing ?? {};
    this.system = system;
  }
  frame(id: string) {
    return this.case(id).geometry.frame;
  }
  cell(id: string) {
    return this.case(id).cell;
  }
  text(id: string) {
    return call("text", this, id);
  }
  glyph(name: string, shape: object) {
    return call("glyph", this, name, shape);
  }
  probe(id: string, name: string, scheme = "light") {
    return call("probe", this, id, name, scheme);
  }
  add(token: string, entry: object) {
    return call("add", this, token, entry);
  }
  color(token: string, id: string, name: string, field?: string, under?: object, options?: object) {
    return call("color", this, token, id, name, field, under, options);
  }
  systemToken(seen: object, under?: object) {
    return call("system_token", this, seen, under);
  }
}
export const controlBuilder = (kind: string) => (facts: Facts) =>
  call("build_control", facts, kind);

export const reasonOfMac = (one: object) => call("mac_reason_for", null, one);
export const caseSources = (mac: object, phone: object) => call("case_sources", null, mac, phone);

// Bind live module exports only after the first generator invocation.
type Builder = (facts: Facts) => unknown;
export function controlRegistry(bindings: Record<string, Builder>): [string, Builder][] {
  const rows: [string, string][] = call("control_registry", null);
  return rows.map(([kind, name]) => [kind, name ? bindings[name] : controlBuilder(kind)]);
}

export const phoneScenes = (phone: object, mac?: object) => call("phone_scenes", null, phone, mac);
