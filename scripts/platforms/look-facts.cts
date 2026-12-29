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
  required: (object: number, key: number) => handle(values[object][values[key]]),
  look_hypot: Math.hypot,
  look_cos: Math.cos,
  look_sin: Math.sin,
  look_atan2: Math.atan2,
  parse_channel: (hex: number, start: number) => parseInt(values[hex].slice(start, start + 2), 16),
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
  type_error(message: number) {
    throw new TypeError(values[message]);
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
  | "gtk_faded"
  | "gtk_resolve"
  | "gtk_marks"
  | "gtk_fit"
  | "gtk_kinds"
  | "gtk_control"
  | "gtk_alias"
  | "gtk_palette"
  | "gtk_font"
  | "gtk_node"
  | "gtk_probe"
  | "gtk_radius"
  | "gtk_shows"
  | "gtk_paint"
  | "gtk_dims"
  | "gtk_share"
  | "gtk_ink"
  | "gtk_shown"
  | "gtk_box"
  | "mac_reason_for"
  | "lookup"
  | "appkit_table"
  | "uikit_table"
  | "uikit_table_of_mac"
  | "uikit_names"
  | "limit_of_phone"
  | "limit_of_mac"
  | "changed";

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
  const outer = values;
  values = [undefined, null, true, false, receiver, a, b, c, d, e, f];
  try {
    const result = instance()[method]();
    if (failure !== undefined) throw new Error(failure);
    return values[result];
  } finally {
    failure = undefined;
    values = outer;
  }
}

export const round = (n: number) => instance().look_round(n);
export const changed = (usual: object, own: object, noise = 0) =>
  call("changed", null, usual, own, noise);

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

// Node enumerates the builders and retains the current measurement objects.
export function gtkControls(gtk: boolean) {
  const kinds: string[] = call("gtk_kinds", null);
  return Object.fromEntries(
    kinds.map((kind) => [kind, (facts: GtkFacts) => call("gtk_control", facts, gtk, kind)]),
  );
}
export const gtkAlias = (kind: string) => (entry: object) => call("gtk_alias", entry, kind);
export const gtkPalette = (facts: GtkFacts, gtk: boolean) => call("gtk_palette", facts, gtk);
export const gtkMarks = () => call("gtk_marks", null);
export const gtkFit = (series: unknown, durations: unknown) => call("gtk_fit", series, durations);

export class GtkFacts extends Cases {
  radiusScale = 2;
  size(id: string) {
    return this.case(id).geometry.frame;
  }
  node(id: string, name: string, at = 0) {
    return call("gtk_node", this, id, name, at);
  }
  label(id: string, at = 0) {
    return this.case(id).parts.labels[at];
  }
  font(id: string, at = 0) {
    return call("gtk_font", this, id, at);
  }
  probe(id: string, name: string, scene = "light") {
    return call("gtk_probe", this, id, name, scene);
  }
  radius(id: string, name = "radius") {
    return call("gtk_radius", this, id, name, this.radiusScale);
  }
  resolve(color: string, scheme: string) {
    return call("gtk_resolve", this, color, scheme);
  }
  faded(color: string, opacity: number, scheme: string) {
    return call("gtk_faded", this, color, opacity, scheme);
  }
  shows(color: string, paint: string, scheme: string) {
    return call("gtk_shows", this, color, paint, scheme);
  }
  paint(id: string, name: string, color: string, options?: object) {
    return call("gtk_paint", this, id, name, color, options);
  }
  dims(id: string, color: string, opacity: number) {
    return call("gtk_dims", this, id, color, opacity);
  }
  share(id: string, name: string, token = "text") {
    return call("gtk_share", this, id, name, token);
  }
  ink(id: string, node: string, color: string, at = 0, inactive = false) {
    return call("gtk_ink", this, id, node, color, at, inactive);
  }
}
export class GtkBoxFacts extends GtkFacts {
  override radiusScale = 1;
  shown(id: string, places: object, options?: object) {
    return call("gtk_shown", this, id, places, options);
  }
  box(id: string, spec: object, options?: object) {
    return call("gtk_box", this, id, spec, options);
  }
}

export const reasonOfMac = (one: object) => call("mac_reason_for", null, one);

// Whole looks of the Apple toolkits, for the scripts that draw or compare their pictures.
type Files = Record<"mac" | "phone" | "panels" | "pad" | "tints", any>;
type Table = {
  colors: Record<string, object>;
  controls: Record<string, any>;
  [field: string]: unknown;
};
const recorded = resolve(__dirname, "../../rules/controls/measured");
const names = (): { files: Files; shapedByPhone: string[] } => call("uikit_names", null);
/// The recorded files as `uikitTable` takes them.
export const uikitFiles = () =>
  Object.fromEntries(
    Object.entries(names().files).map(([name, file]) => [
      name,
      JSON.parse(readFileSync(resolve(recorded, `${file}.v1.json`), "utf8")),
    ]),
  ) as Files;
export const appkitTable = (measured: object): Table => call("appkit_table", measured);
export const uikitTable = (files: Partial<Files>): Table => call("uikit_table", files);
export const uikitTableOfMac = (files: Partial<Files> = uikitFiles()): Table =>
  call("uikit_table_of_mac", files);
export const shapedByPhone = () => names().shapedByPhone;
export const limitOfPhone = (id: string, one: object): string | undefined =>
  call("limit_of_phone", null, id, one);
export const limitOfMac = (_id: string, one: object): string | undefined =>
  call("limit_of_mac", null, one);
