// Node keeps the values of a call in a table. Handles last for one synchronous call.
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

const objects = {
  look_hypot: Math.hypot,
  look_cos: Math.cos,
  look_sin: Math.sin,
  look_atan2: Math.atan2,
  stringify: (value: number) => handle(JSON.stringify(values[value])),
  parse: (value: number) => handle(JSON.parse(values[value])),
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
  | "adwaita_table"
  | "gtk_table"
  | "appkit_table"
  | "uikit_table"
  | "uikit_table_of_mac"
  | "uikit_names"
  | "limit_of_phone"
  | "limit_of_mac"
  | "changed";

type LookExports = Record<Operation, () => number> & {
  memory: WebAssembly.Memory;
};

// Several generators import shared table writers without reading any probes.
let wasm: LookExports | undefined;
function instance() {
  return (wasm ??= load().exports as LookExports);
}

function call(method: Operation, ...args: unknown[]) {
  const outer = values;
  values = [undefined, null, true, false, ...args];
  try {
    const result = instance()[method]();
    if (failure !== undefined) throw new Error(failure);
    return values[result];
  } finally {
    failure = undefined;
    values = outer;
  }
}

export const changed = (usual: object, own: object, noise = 0) =>
  call("changed", null, usual, own, noise);

export const reasonOfMac = (one: object) => call("mac_reason_for", null, one);

// Whole looks, for the scripts that draw or compare their pictures.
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
/// `known` is the recorded table, which has the kinds that the host does not draw.
export const adwaitaTable = (measured: object, known: object): Table =>
  call("adwaita_table", measured, known);
export const gtkTable = (measured: object): Table => call("gtk_table", measured);
export const appkitTable = (measured: object): Table => call("appkit_table", measured);
export const uikitTable = (files: Partial<Files>): Table => call("uikit_table", files);
export const uikitTableOfMac = (files: Partial<Files> = uikitFiles()): Table =>
  call("uikit_table_of_mac", files);
export const shapedByPhone = () => names().shapedByPhone;
export const limitOfPhone = (id: string, one: object): string | undefined =>
  call("limit_of_phone", null, id, one);
export const limitOfMac = (_id: string, one: object): string | undefined =>
  call("limit_of_mac", null, one);
