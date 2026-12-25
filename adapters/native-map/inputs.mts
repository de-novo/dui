// Node proof tools only. Rust owns the tables and conversions. The remaining
// JS readers still associate SDK types and unresolved reasons with object identity.
import { call } from "./rust.mts";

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
function transfer(reader: object, value: unknown, batch = false) {
  const refs: unknown[] = [];
  return call(
    batch && Array.isArray(value)
      ? value.map((item) => ({ reader, value: item }))
      : { reader, value },
    (_, v) => {
      if (
        typeof v === "function" ||
        (v && typeof v === "object" && (types.has(v) || problems.has(v)))
      )
        return { "\0ref": refs.push(v) - 1 };
      return v;
    },
    (_, v) => {
      if (v && typeof v === "object") {
        if ("\0ref" in v) return refs[Number(v["\0ref"])];
        if ("\0error" in v) return problem(String(v["\0error"])).value;
      }
      return v;
    },
  );
}

const [tables, kinds, sets] = call({ reader: { op: "tables" } });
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

type Names = [candidates: string[], family: string, defining: string];
const names = new Map<string, Names>();
function lookup(value: string): Names {
  const previous = names.get(value);
  if (previous) return previous;
  const result: Names = call({ reader: { op: "lookup" }, value });
  if (names.size >= 16384) names.clear();
  names.set(value, result);
  return result;
}

export const throughFamilies = (input: string, known: (s: string) => boolean) =>
  lookup(input)[0].find(known) ?? input;
export const familyInput = (input?: string) => (input === undefined ? undefined : lookup(input)[1]);
export const definingInput = (input?: string) =>
  input === undefined ? undefined : lookup(input)[2];
export const canonicalPath = (platform: string, value: string) =>
  call({ reader: { op: "canonical", platform }, value });
export const inEveryState = (fact: object) => transfer({ op: "everyState" }, fact);
export const resolveNamedValues = (facts: object[], theme = {}) =>
  transfer({ op: "resolve", theme }, facts);
export const expandBundles = (facts: object[]) => transfer({ op: "expand" }, facts);

// Remaining SDK constructors run between the two Rust passes. A batch
// keeps each element separate, including its source order and typed objects.
type Fact = { platform: string; path: string };
export function readElements(
  elements: Fact[][],
  theme: object = {},
  construct: (facts: Fact[]) => Fact[],
) {
  const resolved: Fact[][] = transfer({ op: "resolve", theme }, elements, true);
  if (elements.length > 1) {
    const keys = [
      ...new Set(resolved.flatMap((row) => row.map((f) => f.platform + "/" + f.path))),
    ].filter((k) => !names.has(k));
    const records = call(keys.map((value) => ({ reader: { op: "lookup" }, value })));
    keys.forEach((k, i) => names.set(k, records[i]));
  }
  return transfer({ op: "expand" }, resolved.map(construct), true);
}

export function hasOnly(record: unknown, keys: string[]) {
  const names =
    record && typeof record === "object" && !Array.isArray(record)
      ? Object.fromEntries(Object.keys(record).map((k) => [k, null]))
      : null;
  return call({ reader: { op: "only", keys }, value: names });
}

export const hex = (value: unknown) => call({ reader: { op: "hex" }, value }) ?? undefined;
export const isColor = (value: unknown) => hex(value) !== undefined;
export const length = (value: unknown, options = {}) =>
  call({ reader: { op: "length", ...options }, value }) ?? undefined;
export function textTab(value: unknown) {
  const result = call({ reader: { op: "textTab" }, value });
  return result ? typed("textTab", result) : undefined;
}

type Context = {
  direction?: string;
  siblings?: (input: string | string[], options: { own: boolean }) => unknown;
};
type Options = Context & Record<string, unknown>;
type Entry = { fact: Context; rule: Options };
function element(options: Options, { direction, siblings }: Context) {
  const facts: Record<string, unknown> = {};
  if (siblings)
    for (const key of ["translation", "first", "width", "height", "surface"]) {
      const name = options[key];
      if (typeof name === "string" || Array.isArray(name))
        facts[key] = siblings(name, { own: true });
    }
  return { direction, siblings: facts };
}

export function convertShape(kind: string, value: unknown, unit?: string, options: Options = {}) {
  const reader = { op: "shape", kind, unit, options, element: element(options, options) };
  return call({ reader, value }) ?? undefined;
}

function group(kind: string, value: Entry[]) {
  const first = value[0];
  const reader = { op: "group", kind, element: first ? element(first.rule, first.fact) : {} };
  return call({ reader, value }) ?? undefined;
}

export const SET_GROUPS = Object.fromEntries(
  sets.map(([kind, reason]: [string, string]) => [
    kind,
    [(entries: Entry[]) => group(kind, entries), reason],
  ]),
);
