// Synchronous calls for the Node proof tools. The shipped CLI does not load this module.
import { readFileSync } from "node:fs";
import { resolve } from "node:path";

const target = process.env.CARGO_TARGET_DIR ?? resolve(import.meta.dirname, "../../target");
const file = resolve(target, "wasm32-unknown-unknown/release/examples/native_map_tools.wasm");
function load() {
  try {
    return new WebAssembly.Instance(new WebAssembly.Module(new Uint8Array(readFileSync(file))));
  } catch (cause) {
    throw new Error("Build the converter first with npm run build:native-map", { cause });
  }
}
const wasm = load().exports as {
  memory: WebAssembly.Memory;
  reserve(length: number): number;
  convert_value(): number;
  result(): number;
  six_decimals(n: number): number;
};
const encoder = new TextEncoder();
const decoder = new TextDecoder();

function call(input: object) {
  const bytes = encoder.encode(JSON.stringify(input));
  const start = wasm.reserve(bytes.byteLength);
  new Uint8Array(wasm.memory.buffer, start, bytes.length).set(bytes);
  const length = wasm.convert_value();
  if (!length) throw new Error("Invalid native-map tool request");
  return JSON.parse(decoder.decode(new Uint8Array(wasm.memory.buffer, wasm.result(), length)));
}

const kinds = new Set<string>(call({ kind: "$names" }));
export const color = (value: unknown): string | undefined =>
  call({ kind: "$color", value }) ?? undefined;

// false delegates to the remaining JS converter, undefined means an unresolved value.
export function rustValue(
  kind: string,
  value: unknown,
  unit: unknown,
  values: unknown,
  options: Record<string, unknown> = {},
) {
  if (!kinds.has(kind) && !values) return false;
  const { units, signed, factor, add, plus, range, then: keyword, constant } = options;
  return (
    call({
      kind,
      value,
      unit,
      values,
      units,
      signed,
      factor,
      add,
      plus,
      range,
      keyword,
      constant,
    }) ?? undefined
  );
}

export const sixDecimals = wasm.six_decimals;
export const plainFields = (value: unknown) =>
  value === undefined ? undefined : call({ kind: "$fields", value });
export const identity = () => call({ matrix: "identity" });
export const translation = (...translation: number[]) => call({ matrix: { translation } });
export const scaling = (...scaling: number[]) => call({ matrix: { scaling } });
export const rotation = (...rotation: number[]) => call({ matrix: { rotation } });
export const concat = (...concat: number[][]) => call({ matrix: { concat } });
export const invert = (invert: number[]) => call({ matrix: { invert } }) ?? undefined;
