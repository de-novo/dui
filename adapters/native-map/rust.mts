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
  radians(angle: number, degrees: boolean): number;
  six_decimals(n: number): number;
};
const encoder = new TextEncoder();
const decoder = new TextDecoder();

// Small identical requests recur across elements (especially rule constants).
// Cache wire text only. Decode against this call's reference table even on
// a hit. Keep short batches separate so they do not evict the constants.
const constants = new Map<string, string>();
const batches = new Map<string, string>();
const maxWireLength = 512;
// Widget requests include their child arguments. Bound their cache by
// total wire size as well as entry count, independently of constants.
const maxBatchLength = 8192;
const batchBudget = 12 * 1024 * 1024;
const batchLimit = 32768;
let batchSize = 0;
function remember(cache: Map<string, string>, key: string, reply: string) {
  if (cache === batches) {
    const size = key.length + reply.length;
    if (size > maxBatchLength) return;
    if (cache.size >= batchLimit || batchSize + size > batchBudget) {
      // Evict a tranche of the least recently used replies. Clearing
      // everything makes every repeated widget cross into Wasm again.
      for (const [old, value] of cache) {
        cache.delete(old);
        batchSize -= old.length + value.length;
        if (batchSize < batchBudget * 0.9 && cache.size < batchLimit * 0.9) break;
      }
    }
    batchSize += size;
  } else {
    if (reply.length > maxWireLength) return;
    if (cache.size >= 4096) cache.clear();
  }
  cache.set(key, reply);
}

type Transfer = (key: string, value: unknown) => unknown;
export function call(
  input: object,
  encode?: Transfer,
  parse: (wire: string) => ReturnType<typeof JSON.parse> = JSON.parse,
) {
  const request = JSON.stringify(input, encode);
  const replies = encode ? batches : constants;
  const cacheable = request.length <= (encode ? maxBatchLength : maxWireLength);
  const hit = cacheable ? replies.get(request) : undefined;
  if (hit !== undefined) {
    if (replies === batches) {
      replies.delete(request);
      replies.set(request, hit);
    }
    return parse(hit);
  }
  const bytes = encoder.encode(request);
  const start = wasm.reserve(bytes.byteLength);
  new Uint8Array(wasm.memory.buffer, start, bytes.length).set(bytes);
  const length = wasm.convert_value();
  if (!length) throw new Error("Invalid native-map tool request");
  const reply = decoder.decode(new Uint8Array(wasm.memory.buffer, wasm.result(), length));
  if (cacheable) remember(replies, request, reply);
  return parse(reply);
}

// A later SDK constructor can change a record. Reuse an answer only
// when the final request has exactly the same wire representation.
export function prefetch(inputs: object[]) {
  const pending = new Map<string, object>();
  for (const input of inputs) {
    const key = JSON.stringify(input);
    if (key.length <= maxWireLength && !constants.has(key)) pending.set(key, input);
  }
  if (pending.size < 2) return;
  const replies = call([...pending.values()]);
  let i = 0;
  for (const key of pending.keys()) remember(constants, key, JSON.stringify(replies[i++]));
}

const kinds = new Set<string>(call({ kind: "$names" }));
const colorRequest = (value: unknown) => ({ kind: "$color", value });
export const color = (value: unknown): string | undefined =>
  geometry(colorRequest(value)) ?? undefined;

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
      space: options.space,
      aspect: options.aspect,
      yAxis: options.yAxis,
      coordinates: options.coordinates,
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

export const imageSource = (picture: unknown, options: unknown) =>
  call({ kind: "$particle", value: [picture, options] }) ?? undefined;
export const composeMesh = (value: unknown) => call({ kind: "$mesh", value }) ?? undefined;
export const parsePathData = (value: string) => call({ kind: "$parse", value });
export const pathDataSegments = (value: unknown) => call({ kind: "$segments", value });

type Angles = { angles?: string };
export const TURN = 2 * Math.PI;
export const rad = (angle: number, rule: Angles) => wasm.radians(angle, rule.angles === "degrees");
const arcRequest = (value: unknown, start: number, sweep: number) => ({
  value,
  shape: { arc: [start, sweep] },
});
const rectRequest = (value: unknown) => ({ value, shape: "rect" });
const roundRequest = (roundBox: Arguments) => ({ value: roundBox.rect, shape: { roundBox } });
export const ellipseArc = (value: unknown, start: number, sweep: number) =>
  geometry(arcRequest(value, start, sweep));
export const rectSegments = (value: unknown) => geometry(rectRequest(value));
export const roundBox = (value: Arguments) => geometry(roundRequest(value));
export const cornerRadii = (value: unknown, corners: unknown) =>
  call({ value, shape: { corners } });
export const roundRectSegments = (value: unknown, rounded: unknown) =>
  call({ value, shape: { rounded } });
export const superellipseSegments = (value: unknown, superellipse: unknown) =>
  call({ value, shape: { superellipse } });
const pathRequest = (value: unknown, rule: Angles) => ({
  value,
  shape: { path: rule?.angles === "degrees" },
});
export const pathOf = (value: unknown, rule: Angles) => geometry(pathRequest(value, rule));

// Group independent requests into one call. A nested drawing gets its own
// results. Shapes created later by a script-side effect are read on demand.
type Geometry = { value: unknown; shape: unknown } | ReturnType<typeof colorRequest>;
type Rule = Angles & { op: string };
type VectorGroup = {
  clip?: unknown;
  children?: { group?: VectorGroup; path?: { path: unknown; fill?: object; stroke?: object } }[];
};
type Arguments = { paint?: object; path?: unknown; root?: VectorGroup; rect?: unknown };
let prepared: Map<string, unknown> | undefined;

function geometry(request: Geometry) {
  if (prepared) {
    const key = JSON.stringify(request);
    if (prepared.has(key)) return prepared.get(key);
  }
  return call(request);
}

function collectPaths(path: unknown, add: (value: unknown) => void) {
  if (!path || typeof path !== "object") return;
  if ("segments" in path || "data" in path || Array.isArray(path)) {
    add(path);
    return;
  }
  for (const child of Object.values(path)) collectPaths(child, add);
}

function vector(group: VectorGroup, add: (value: unknown) => void, paint: (p?: object) => void) {
  const pending = [group];
  const seen = new Set<VectorGroup>();
  for (const item of pending) {
    if (seen.has(item)) continue;
    seen.add(item);
    if (item.clip) add(item.clip);
    for (const child of item.children ?? []) {
      if (child.group) pending.push(child.group);
      else if (child.path) {
        add(child.path.path);
        if (child.path.fill) paint(child.path.fill);
        if (child.path.stroke) paint(child.path.stroke);
      }
    }
  }
}

export function withGeometry<T>(
  entries: [Rule | undefined, Arguments][],
  solidColor: (paint?: object) => unknown,
  run: () => T,
): T {
  const requests = new Map<string, Geometry>();
  function put(request: Geometry) {
    requests.set(JSON.stringify(request), request);
  }
  function paint(p?: object) {
    const ink = solidColor(p);
    if (ink !== undefined) put(colorRequest(ink));
  }
  for (const [rule, v] of entries) {
    if (!rule || !v) continue;
    if (
      v.paint ||
      ["path", "strokePath", "rect", "oval", "roundRect", "rectFrame"].includes(rule.op)
    )
      paint(v.paint);
    const path = (value: unknown) => put(pathRequest(value, rule));
    switch (rule.op) {
      case "path":
      case "strokePath":
      case "clipPath":
        collectPaths(v.path, path);
        break;
      case "vectorImage":
        if (v.root) vector(v.root, path, paint);
        break;
      case "rect":
      case "clipRect":
      case "rectFrame":
        put(rectRequest(v.rect));
        break;
      case "oval":
        put(arcRequest(v.rect, 0, TURN));
        break;
      case "roundRect":
        put(roundRequest(v));
        break;
    }
  }
  const saved = prepared;
  const results = requests.size ? call([...requests.values()]) : [];
  prepared = new Map([...requests.keys()].map((key, i) => [key, results[i]]));
  try {
    return run();
  } finally {
    prepared = saved;
  }
}
