// The rules for the platforms' motion inputs, as rules/input/motion.v1.json has them.
import { readFileSync } from "node:fs";

const { gaps, platforms } = JSON.parse(
  readFileSync(new URL("../../rules/input/motion.v1.json", import.meta.url), "utf8"),
);
export const own = (object, key) => (object && Object.hasOwn(object, key) ? object[key] : undefined);
export const isRecord = (value) => !!value && typeof value === "object" && !Array.isArray(value);
/** A call or object of the source: its type and the arguments by name. */
export const isNode = (value) => isRecord(value) && typeof value.type === "string";

/** What the documentation or the model does not decide. The converter reports it as the
 * reason why a motion input stays unresolved. */
export class MotionGap extends Error {}
export function gap(key, detail) {
  throw new MotionGap((own(gaps, key) ?? key) + (detail ? ": " + detail : ""));
}

const GROUPS = ["constants", "curves", "timings", "properties", "transitions", "widgets", "effects", "shared", "resizes", "levels", "paths", "simulations", "builders", "drives", "behaviors", "symbols", "starts", "routes"];

function tableOf(name) {
  const table = own(platforms, name);
  if (!table) gap("The platform has no motion table", name);
  if (!table.extends) return table;
  const base = tableOf(table.extends);
  const merged = { ...base, ...table };
  for (const group of GROUPS) merged[group] = { ...base[group], ...table[group] };
  return merged;
}

const tables = new Map();
/** The table of a platform by the name the style facts use, such as `iOS`. */
export function motionTable(platform) {
  const name = platform.toLowerCase();
  if (!tables.has(name)) tables.set(name, tableOf(name));
  return tables.get(name);
}

// A rule with `same` is another rule with some fields changed.
function merged(rules, rule) {
  if (!rule?.same) return rule;
  const { same, ...changes } = rule;
  const base = merged(rules, rules[same]);
  return { ...base, ...changes, defaults: { ...base.defaults, ...changes.defaults } };
}

/** The rule for a name of the source, with or without the package it lives in. */
export function ruleOf(platform, group, name) {
  const table = motionTable(platform);
  const rules = table[group] ?? {};
  const names = [name];
  for (const prefix of table.prefixes)
    names.push(...names.filter((known) => known.startsWith(prefix)).map((known) => known.slice(prefix.length)));
  return merged(rules, rules[names.find((known) => own(rules, known) !== undefined)]);
}

const strings = (value) =>
  typeof value === "string" ? [value] : value && typeof value === "object" ? Object.values(value).flatMap(strings) : [];

/** The arguments of a call with the defaults of its declaration. An argument no field of the
 * rule names would change the picture unseen, so it is a gap. */
export function argumentsOf(rule, given = {}) {
  const renamed = Object.fromEntries(
    Object.entries(given).map(([name, value]) => [own(rule.rename, name) ?? name, value]),
  );
  const written = Object.keys(renamed).filter((name) => renamed[name] !== undefined);
  const forms = rule.forms ?? [];
  const form =
    forms.find(({ when }) => when.some((name) => written.includes(name))) ??
    (written.some((name) => rule.defaults && name in rule.defaults) ? undefined : forms.find(({ when }) => !when.length));
  const defaults = { ...(form ? undefined : rule.defaults), ...own(form, "defaults") };
  // A form replaces the values it is an alternative to; the others keep their defaults.
  if (form) for (const [name, value] of Object.entries(rule.defaults ?? {})) if (!springArguments(rule).includes(name)) defaults[name] ??= value;
  const values = { ...defaults, ...renamed };
  // An argument that is on can choose other defaults.
  for (const [name, chosen] of Object.entries(rule.switches ?? {})) if (values[name] === true) Object.assign(values, chosen, renamed);
  for (const name of written) {
    const reason = isRecord(rule.open) && own(rule.open, name);
    if (reason) gap(reason, name);
  }
  const fields = Object.entries(rule).filter(([field]) => !["ignore", "fixed", "kind", "type"].includes(field));
  // `controlPoint1.x` in a rule reads a member of the argument `controlPoint1`.
  const named = strings(Object.fromEntries(fields)).map((name) => name.replace(/^\$/, "").split(".")[0]);
  const known = new Set([...named, ...Object.keys(rule.defaults ?? {}), ...Object.keys(rule.switches ?? {}), ...(rule.ignore ?? [])]);
  const extra = written.filter((name) => !known.has(name));
  if (extra.length) gap("The motion rule does not read an argument", extra.join(", "));
  return values;
}

const SPRING_FIELDS = ["duration", "bounce", "response", "ratio", "mass", "stiffness", "damping"];
const springArguments = (rule) => (rule.kind === "spring" ? SPRING_FIELDS.map((field) => rule[field]).filter(Boolean) : []);

/** A list the arguments give, or the gap that names it. */
export const listOf = (values, name) => (Array.isArray(values[name]) ? values[name] : gap("The list is not known", name));

/** A number of the source, or of a constant the platform documents. */
export function numberOf(platform, value, what) {
  const constant = typeof value === "string" ? ruleOf(platform, "constants", value) : undefined;
  if (constant?.open) gap(constant.open, value);
  const number = constant ?? value;
  if (number === "infinite" || number === Infinity) return Infinity;
  if (typeof number !== "number" || !Number.isFinite(number)) gap("A motion value is not known", what);
  return number;
}
