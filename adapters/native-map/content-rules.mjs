// The rules of rules/input/content.v1.json: what each argument of a native widget means.
import { readFileSync } from "node:fs";

const { platforms } = JSON.parse(
  readFileSync(new URL("../../rules/input/content.v1.json", import.meta.url), "utf8"),
);
const own = (object, key) => (object && Object.hasOwn(object, key) ? object[key] : undefined);

/** The rules of a platform by name, a class or a kind of control, with those of the platform it
 * builds on. A name with `$also` changes only some of the rules that it has there. */
function layered(base, own) {
  const changed = Object.entries(own).map(([name, { $also, ...rules }]) => [name, $also ? { ...base[name], ...rules } : rules]);
  return { ...base, ...Object.fromEntries(changed) };
}

/** The rules of a platform, with those of the platform it builds on. */
function tableOf(platform) {
  const table = own(platforms, platform);
  if (!table?.extends) return table;
  const base = tableOf(table.extends);
  return {
    prefixes: [...(table.prefixes ?? []), ...(base.prefixes ?? [])],
    types: { ...layered(base.types, table.types), "*": { ...base.types["*"], ...table.types["*"] } },
    kinds: layered(base.kinds, table.kinds ?? {}),
    calls: { ...base.calls, ...table.calls },
    modifiers: { ...base.modifiers, ...table.modifiers },
    entries: { ...base.entries, ...table.entries },
    composes: { ...base.composes, ...table.composes },
  };
}
const tables = new Map();
function table(platform) {
  if (!tables.has(platform)) tables.set(platform, tableOf(platform));
  return tables.get(platform);
}

/** What the calls and the modifiers of a platform mean (widget-changes.mjs). */
export const changeRules = (platform) => table(platform) ?? {};

/** What the platform's own names of one kind show, such as those of the system tab items. */
export const namedEntries = (platform, kind) => own(table(platform)?.entries, kind);

/** The control that a class builds into itself (composed-widgets.mjs). */
export const composedRule = (platform, type) => own(table(platform)?.composes, type);

/** The rules of one class, by its full name or its name in a known package, and those of
 * every class that is the same `kind` of control. */
export function contentRules(platform, type, kind) {
  const { types = {}, kinds = {}, prefixes = [] } = table(platform) ?? {};
  const bare = prefixes.filter((prefix) => type?.startsWith(prefix)).map((prefix) => type.slice(prefix.length));
  const full = [type, ...bare].flatMap((short) => prefixes.map((prefix) => prefix + short));
  const name = [type, ...bare, ...full].find((candidate) => own(types, candidate) && candidate !== "*");
  return { exact: own(types, name), any: { ...types["*"], ...own(kinds, kind) } };
}

/** The rule of one argument: `exact` when the class itself has it. */
export function contentRule(platform, type, argument, kind) {
  const { exact, any } = contentRules(platform, type, kind);
  const rule = own(exact, argument);
  return rule !== undefined ? { rule, exact: true } : { rule: own(any, argument), exact: false };
}
