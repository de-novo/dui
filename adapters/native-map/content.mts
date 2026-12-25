// The Node tools supply the directory listing. Rust joins the tables and
// prepares the class, package, constructor and inherited argument indexes.
import { readFileSync, readdirSync } from "node:fs";
import { call } from "./rust.mts";

const folder = new URL("../../rules/input/content/", import.meta.url);
export const conceptTables = () =>
  readdirSync(folder)
    .sort()
    .map((key) => [key, JSON.parse(readFileSync(new URL(key, folder), "utf8"))]);
const { tables, index, platforms, inputs } = call({
  reader: { op: "content" },
  value: conceptTables().map(([, v]) => v),
});
export { platforms, inputs };

const own = (obj: Record<string, unknown> | undefined, key: string) =>
  obj && Object.hasOwn(obj, key) ? obj[key] : undefined;
const table = (p: string) => (Object.hasOwn(tables, p) ? tables[p] : undefined);
const db = (p: string) => (Object.hasOwn(index, p) ? index[p] : undefined);
export const changeRules = (p: string) => table(p) ?? {};
export const themeRules = (p: string) => table(p)?.themes;
export const namedEntries = (p: string, k: string) => own(table(p)?.entries, k);
export const environmentInputs = (p: string): string[] => db(p)?.environment_inputs ?? [];
export const lookOf = (p: string) => db(p)?.look;

export function bindingFor(platform: string, type: string) {
  const data = db(platform);
  const key = own(data?.aliases, type);
  if (typeof key === "string") return { ...data.bindings[key], shared: data.shared };
}

const extra = new Map<string, string[]>();
function names(p: string, type: string): string[] {
  if (!type) return [];
  const list = own(db(p)?.names, type);
  if (Array.isArray(list)) return list;
  const prefixes = table(p)?.prefixes;
  if (!prefixes) return [type];
  const key = JSON.stringify([p, type]);
  const previous = extra.get(key);
  if (previous) return previous;
  const result = call({ reader: { op: "candidates", prefixes }, value: type });
  if (extra.size >= 4096) extra.clear();
  extra.set(key, result);
  return result;
}

export const nameIn = (p: string, type: string, rules: Record<string, unknown>) =>
  names(p, type).find((k) => own(rules, k)) ?? type;
export const composedRule = (p: string, type: string) => {
  const rules = table(p)?.composes;
  return own(rules, nameIn(p, type, rules));
};

export function contentRules(p: string, type: string, kind: string) {
  const types = table(p)?.types;
  const name = names(p, type).find((k) => k !== "*" && own(types, k));
  const common = db(p)?.common;
  return { exact: name ? types[name] : undefined, any: own(common, kind) ?? common?.["*"] ?? {} };
}

export function contentRule(p: string, type: string, key: string, kind: string) {
  const { exact, any } = contentRules(p, type, kind);
  const value = { exact: own(exact, key), any: own(any, key) };
  const result = call({ reader: { op: "argument" }, value });
  return { rule: result.rule, exact: result.exact };
}

// Send only the shape. The caller keeps the original SDK object, even
// for a result containing nested opaque values.
export function returned(value: unknown) {
  const shape =
    typeof value === "string"
      ? ""
      : value && typeof value === "object" && !Array.isArray(value)
        ? Object.fromEntries(Object.keys(value).map((k) => [k, null]))
        : null;
  const references = {
    original: value,
    result: (value as { result?: unknown })?.result,
    missing: undefined,
  };
  const source: keyof typeof references = call({ reader: { op: "returned" }, value: shape });
  return references[source];
}
