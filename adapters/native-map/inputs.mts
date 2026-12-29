// Bindings of the Rust value readers for the Node proof tools. Node keeps the
// identity of live SDK objects, the JSON codec, callbacks and exceptions.
import { call, checkedProject } from "./rust.mts";
import { Missing } from "./missing-fact.mts";

const types = new WeakMap<object, string>();
const problems = new WeakMap<object, string>();
export const typeOf = (value: object) => types.get(value);
export const problemOf = (value: object) => problems.get(value);
/** The token of an Android value that sets nothing. Callers compare its identity. */
export const NOTHING = Symbol("sets nothing");

// JSON calls these hooks for every member. Opaque SDK objects and callbacks
// travel by reference for the duration of one call, and a failed member
// stays a problem on that member alone.
function exchange(request: object, widget: boolean) {
  const refs: unknown[] = [];
  // An explicitly supplied callback without a result still has a name.
  // JSON drops undefined keys, including in widgets nested inside a slot.
  const argumentLists = new WeakSet<object>();
  const missing: [object, string][] = [];
  const result = call(
    request,
    function (this: object, key, v) {
      if (widget) {
        if (key === "arguments" && v && typeof v === "object") argumentLists.add(v);
        if (v === undefined && (key === "result" || argumentLists.has(this)))
          return { "\0undefined": true };
      }
      if (
        typeof v === "function" ||
        (v && typeof v === "object" && (types.has(v) || problems.has(v)))
      )
        return { "\0ref": refs.push(v) - 1 };
      return v;
    },
    function (this: object, key, v) {
      if (v && typeof v === "object") {
        if (widget && "\0undefined" in v) {
          missing.push([this, key]);
          return null;
        }
        if ("\0ref" in v) return refs[Number(v["\0ref"])];
        if ("\0error" in v) return problem(String(v["\0error"])).value;
      }
      return v;
    },
  );
  for (const [owner, key] of missing) Reflect.set(owner, key, undefined);
  return result;
}
// JSON.stringify asks for the SDK type of every object it visits.
function withTypes(_: string, v: unknown) {
  const tag = v && typeof v === "object" && !Array.isArray(v) ? typeOf(v) : undefined;
  return tag ? { ...(v as object), "\0sdk": tag } : v;
}

const ports = {
  none: null,
  nothing: NOTHING,
  call,
  exchange,
  withTypes,
  typeOf,
  tag: (value: object, type: string) => types.set(value, type),
  explain: (value: object, reason: string) => problems.set(value, reason),
  freeze: Object.freeze,
  remove: Reflect.deleteProperty,
  string: String,
  number: (value: any) => +value,
  set: (items: string[]) => new Set(items),
  map: (rows: [unknown, unknown][]) => new Map(rows),
  bind:
    (op: string, ...fixed: unknown[]) =>
    (...args: unknown[]) =>
      readers(op, ...fixed, ...args),
  fail(message: string) {
    throw new Error(message);
  },
  typeError(message: string) {
    throw new TypeError(message);
  },
  missing(message: string) {
    throw new Missing(message);
  },
};
// The operation list of checkedProject belongs to rust.mts.
export const readers = (op: string, ...args: unknown[]) =>
  checkedProject("value_readers" as never, op, args, undefined, undefined, ports);

export const typed = (type: string, value: unknown, unit?: string) =>
  readers("typed", type, value, unit);
export const problem = (reason: string): { value: object } => readers("problem", reason);
// A hot path. The codec runs directly, without a second Wasm call around it.
export const transfer = (reader: { op: string; [key: string]: unknown }, value: unknown) =>
  exchange({ reader, value }, reader.op === "widget");

const [tables, kinds] = call({ reader: { op: "tables" } });
export const nativeAliases = new Map(Object.entries(tables.aliases));
export const nativeBundles = new Map(Object.entries(tables.bundles));
export const nativeGaps = new Map(Object.entries(tables.gaps));
export const SHAPE_KINDS = new Set<string>(kinds);
export const sdkTheme = (platform: string, name: string) =>
  readers("theme", tables.themes, platform, name);

export const throughFamilies = (input: string, known: (s: string) => boolean): string =>
  readers("through", input, known);
export const definingInput = (input?: string) => readers("defining", input);
export const expandBundles = (facts: object[]) => transfer({ op: "expand" }, facts);

type Fact = { platform: string; path: string; value?: unknown };
export const readElements = (
  elements: Fact[][],
  theme: object | undefined,
  construct: (facts: Fact[]) => Fact[],
): Fact[][] => readers("readElements", elements, theme, construct);
export const hasOnly = (record: unknown, keys: string[]): boolean => readers("only", record, keys);
export const argumentNames = (input: string): Set<string> | undefined =>
  readers("arguments", input);
export const hasArguments = (input: string, record: unknown): boolean | null =>
  readers("hasArguments", input, record);
export const filterChain = (value: unknown) => call({ reader: { op: "filterChain" }, value });

export const shapeDeclaration = (
  kind: string,
  value: unknown,
  unit: unknown,
  options: object,
  binding: object,
) => readers("shape", kind, value, unit, options, binding);
export const inputGroups = readers("inputGroups");
export const outlineGap = (record: Record<string, { value?: object }>, size: unknown) =>
  readers("outlineGap", record, size);
export const systemMetrics = (...value: unknown[]) =>
  call({ reader: { op: "fontGap", action: "systemMetrics" }, value }) ?? undefined;
