// Node proof tools only. Rust owns the tables and conversions. The remaining
// JS readers still associate SDK types and unresolved reasons with object identity.
import { call, prefetch } from "./rust.mts";

const types = new WeakMap<object, string>();
const problems = new WeakMap<object, string>();
export const typeOf = (value: object) => types.get(value);
export const problemOf = (value: object) => problems.get(value);

export function typed(type: string, value: unknown, unit?: string) {
  if (value !== null && typeof value === "object") types.set(value, type);
  return unit === undefined ? { value } : { value, unit };
}

export function problem(reason: string) {
  const value = Object.freeze({});
  problems.set(value, reason);
  return { value };
}

// Opaque SDK objects and callbacks travel by reference for the duration of
// one call. A failed member stays a problem on that member alone.
export function transfer(reader: object, value: unknown, batch = false, keys: string[] = []) {
  const refs: unknown[] = [];
  // An explicitly supplied callback without a result still has a name.
  // JSON drops undefined keys, including in widgets nested inside a slot.
  const argumentLists = new WeakSet<object>();
  const missing: [Record<string, unknown>, string][] = [];
  const widget = "op" in reader && reader.op === "widget";
  const request =
    batch && Array.isArray(value)
      ? value.map((item) => ({ reader, value: item }))
      : { reader, value };
  if (Array.isArray(request)) {
    for (const name of keys) request.push(lookupRequest(name));
  }
  function restore(this: Record<string, unknown>, key: string, v: unknown) {
    if (v && typeof v === "object") {
      if (widget && "\0undefined" in v) {
        missing.push([this, key]);
        return null;
      }
      if ("\0ref" in v) return refs[Number(v["\0ref"])];
      if ("\0error" in v) return problem(String(v["\0error"])).value;
    }
    return v;
  }
  const result = call(
    request,
    function (this: object, key, v) {
      if (widget) {
        if (key === "arguments" && v && typeof v === "object") argumentLists.add(v);
        if (v === undefined && argumentLists.has(this)) return { "\0undefined": true };
      }
      if (
        typeof v === "function" ||
        (v && typeof v === "object" && (types.has(v) || problems.has(v)))
      )
        return { "\0ref": refs.push(v) - 1 };
      return v;
    },
    // The three reference markers all contain an escaped NUL. A plain
    // record needs no per-property reviver, even on a cache hit.
    (wire) => JSON.parse(wire, wire.includes("\\u0000") ? restore : undefined),
  );
  for (const [obj, key] of missing) obj[key] = undefined;
  if (keys.length) {
    const records = result.splice(result.length - keys.length);
    keys.forEach((key, i) => rememberName(key, records[i]));
  }
  return result;
}

const [tables, kinds, sets, nearby, owned] = call({ reader: { op: "tables" } });
export const nativeAliases = new Map(Object.entries(tables.aliases));
export const nativeBundles = new Map(Object.entries(tables.bundles));
export const nativeGaps = new Map(Object.entries(tables.gaps));
export const namedValues = new Map(Object.entries(tables.values));
export const namedCalls = new Map(Object.entries(tables.calls));
export const SHAPE_KINDS = new Set<string>(kinds);

export function sdkTheme(platform: string, name: string) {
  const key = platform + "/" + name;
  if (!Object.hasOwn(tables.themes, key)) throw new Error("Unknown theme " + key);
  return tables.themes[key];
}

type Fields = { fit: string[] | null; allowed: string[] };
type Names = [
  candidates: string[],
  family: string,
  defining: string,
  layer: boolean,
  fields: Fields | null,
];
const names = new Map<string, Names>();

// Cache misses leave the drawing pass enabled. A modifier can have
// synthesized an input after the name lookup.
export const mayHaveLayer = (input: string) => names.get(input)?.[3] !== false;

function rememberName(value: string, result: Names) {
  if (names.size >= 16384) names.clear();
  names.set(value, result);
}

const lookupRequest = (value: string) => ({ reader: { op: "lookup" }, value });

function lookup(value: string): Names {
  const previous = names.get(value);
  if (previous) return previous;
  const result: Names = call(lookupRequest(value));
  rememberName(value, result);
  return result;
}

export const throughFamilies = (input: string, known: (s: string) => boolean) =>
  lookup(input)[0].find(known) ?? input;
export const familyInput = (input?: string) => (input === undefined ? undefined : lookup(input)[1]);
export const definingInput = (input?: string) =>
  input === undefined ? undefined : lookup(input)[2];
export const expandBundles = (facts: object[]) => transfer({ op: "expand" }, facts);

// Remaining SDK constructors run between the two Rust passes. A batch
// keeps each element separate, including its source order and typed objects.
type Fact = { platform: string; path: string; value?: unknown };
export function readElements(
  elements: Fact[][],
  theme: object = {},
  construct: (facts: Fact[]) => Fact[],
) {
  // Resolve the names in the same Wasm call as their facts. New names
  // introduced by SDK constructors still go through lookup on demand.
  const keys = [
    ...new Set(elements.flatMap((row) => row.map((f) => f.platform + "/" + f.path))),
  ].filter((k) => !names.has(k));
  // The remaining SDK readers replace every changed fact. Reuse the Rust
  // expansion only for rows whose members and order stayed identical.
  const pairs: [Fact[], Fact[] | null][] = transfer({ op: "resolve", theme }, elements, true, keys);
  const changed: number[] = [];
  const rows = pairs.map(([facts, expanded], index) => {
    const built = construct(facts);
    if (built.length === facts.length && built.every((f, i) => f === facts[i]))
      return expanded ?? facts;
    changed.push(index);
    return built;
  });
  if (changed.length) {
    const next = transfer(
      { op: "expand" },
      changed.map((i) => rows[i]),
      true,
    );
    changed.forEach((index, i) => {
      rows[index] = next[i];
    });
  }
  if (rows.length > 1 || rows[0]?.length > 1) {
    const checks = [];
    for (const row of rows)
      for (const fact of row) {
        const key = fact.platform + "/" + fact.path;
        if (!names.has(key)) checks.push(lookupRequest(key));
        const fields = names.get(key)?.[4];
        if (fields) checks.push(onlyRequest(fact.value, fields.allowed));
        if (Array.isArray(fact.value)) checks.push(hexRequest(fact.value));
      }
    prefetch(checks);
  }
  return rows;
}

function onlyRequest(record: unknown, keys: string[]) {
  const names =
    record && typeof record === "object" && !Array.isArray(record)
      ? Object.fromEntries(Object.keys(record).map((k) => [k, null]))
      : null;
  return { reader: { op: "only", keys }, value: names };
}

export function hasOnly(record: unknown, keys: string[]) {
  return call(onlyRequest(record, keys));
}

export function argumentNames(input: string) {
  const fields = lookup(input)[4]?.fit;
  return fields ? new Set(fields) : undefined;
}

export function hasArguments(input: string, record: unknown) {
  const fields = lookup(input)[4];
  return fields && hasOnly(record, fields.allowed);
}

const hexRequest = (value: unknown) => ({ reader: { op: "hex" }, value });
export const hex = (value: unknown) => call(hexRequest(value)) ?? undefined;
export const isColor = (value: unknown) => hex(value) !== undefined;
export const length = (value: unknown, options = {}) =>
  call({ reader: { op: "length", ...options }, value }) ?? undefined;
export function textTab(value: unknown) {
  const result = call({ reader: { op: "textTab" }, value });
  return result ? typed("textTab", result) : undefined;
}

type Context = {
  platform?: string;
  direction?: string;
  siblings?: (input: string | string[], options?: { own: boolean }) => unknown;
};
type Options = Context & Record<string, unknown>;
type Entry = { fact: Context; rule: Options };
function element(kind: string, options: Options, { direction, siblings, platform }: Context) {
  const facts: Record<string, unknown> = {};
  if (siblings)
    for (const key of ["translation", "first", "width", "height", "surface"]) {
      const name = options[key];
      if (typeof name === "string" || Array.isArray(name))
        facts[key] = siblings(name, { own: true });
    }
  if (siblings)
    for (const [role, names] of Object.entries<string | string[]>(nearby[kind] ?? {})) {
      facts[role] = siblings(
        typeof names === "string"
          ? names.replace(/\{(\w+)\}/g, (_, key: string) =>
              String((key === "platform" ? platform : options[key]) ?? ""),
            )
          : names,
      );
    }
  if (siblings)
    for (const [role, names] of Object.entries<string | string[]>(owned[kind] ?? {}))
      facts[role] = siblings(names, { own: true });
  return { direction, siblings: facts };
}

export function convertShape(kind: string, value: unknown, unit?: string, options: Options = {}) {
  const reader = {
    op: "shape",
    kind,
    unit,
    options,
    element: { ...element(kind, options, options), sdkType: typeOf(value as object) },
  };
  // Preserve nested constructor identities when a shape contains other shapes.
  const encode = ["shapePath", "outlineClip", "outlineBox"].includes(kind) ? withTypes : undefined;
  return call({ reader, value }, encode) ?? undefined;
}

function group(kind: string, value: Entry[]) {
  const first = value[0];
  const reader = {
    op: "group",
    kind,
    element: first ? element(kind, first.rule, first.fact) : {},
  };
  return call({ reader, value }) ?? undefined;
}

export const inputGroups = Object.fromEntries(
  sets.map(([kind, reason]: [string, string]) => [
    kind,
    [(entries: Entry[]) => group(kind, entries), reason],
  ]),
);

function withTypes(_: string, v: unknown) {
  const tag = v && typeof v === "object" && !Array.isArray(v) ? typeOf(v) : undefined;
  return tag ? { ...(v as object), "\0sdk": tag } : v;
}

export function outlineGap(record: Record<string, { value?: object }>, size: unknown) {
  const value = Object.values(record ?? {}).map((arg) => arg?.value && typeOf(arg.value));
  return call({ reader: { op: "outlineGap", size }, value }) ?? undefined;
}

const gap =
  (action: string) =>
  (...value: unknown[]) =>
    call({ reader: { op: "fontGap", action }, value }) ?? undefined;
export const gapAt = gap("gapAt");
export const gapWith = gap("gapWith");
export const styleGap = gap("styleGap");
