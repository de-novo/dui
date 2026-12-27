// Motion rules and gap text are compiled into the native converter.
import { call } from "./rust.mts";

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

// JSON normally drops explicit undefined, which would restore a declaration
// default. Pass those keys separately, including on nested source calls.
function observed(_, value) {
  if (["bigint", "function", "symbol"].includes(typeof value)) return null;
  if (!isNode(value)) return value;
  const args = isRecord(value.arguments) ? value.arguments : {};
  const unset = Object.keys(args).filter((name) => args[name] === undefined);
  if (!unset.length && !Object.hasOwn(value, "unset")) return value;
  return { ...value, unset };
}

// One bad JS string or an excessively deep argument must not abort the
// other facts in the batch. Do not catch unrelated converter failures.
export function motion(action, value) {
  let result;
  try {
    const encode = ["curve", "time", "number"].includes(action) || action?.scroll ? observed : undefined;
    result = call({ motion: action, value }, encode);
  } catch (error) {
    if ((error instanceof Error && error.message === "Invalid native-map tool request") ||
        (error instanceof TypeError && error.message.startsWith("Converting circular structure to JSON")) ||
        (error instanceof RangeError && error.message === "Maximum call stack size exceeded"))
      throw new MotionGap("Unreadable motion input");
    throw error;
  }
  if (Object.hasOwn(result, "Err")) throw new MotionGap(result.Err);
  return result.Ok;
}

const gaps = motion("gaps");
const tables = new Map();
export function motionTable(platform) {
  if (typeof platform !== "string") gap("The platform has no motion table");
  const name = platform.toLowerCase();
  if (!tables.has(name)) tables.set(name, motion("table", { platform: name }));
  return tables.get(name);
}

export function ruleOf(platform, group, name) {
  return motion("rule", { platform, group, name }) ?? undefined;
}

// Callbacks, nodes and explicit undefined overrides retain their identity.
// The binding plan only needs to distinguish missing values and true switches.
function bound(action, fields, given) {
  const entries = Object.entries(given ?? {});
  const flags = Object.fromEntries(entries.map(([name, value]) => [name, value === undefined ? null : value === true]));
  const result = motion(action, { ...fields, given: flags });
  for (const [name, index] of Object.entries(result.indices ?? {})) result.values[name] = entries[index][1];
  return result;
}

export const argumentsOf = (rule, given) => bound("arguments", { rule }, given).values;
export const widgetPlan = ({ platform, type, backwards, arguments: given }) =>
  bound({ assemble: "widget" }, { platform, type, backwards: !!backwards }, given);

/** A list the arguments give, or the gap that names it. */
export const listOf = (values, name) => (Array.isArray(values[name]) ? values[name] : gap("The list is not known", name));

/** A number of the source, or of a constant the platform documents. */
export function numberOf(platform, value, what) {
  const n = motion("number", { platform, value: value === Infinity ? "infinite" : value, what });
  return n === "infinite" ? Infinity : n;
}

// Only the scalar observations named by a solver rule cross the bridge.
// Ignored SDK objects can contain functions and circular references.
export function solverValues(rule, values) {
  const entries = [];
  for (const name of Object.values(rule)) {
    if (typeof name !== "string") continue;
    const value = own(values, name);
    if (value !== undefined) entries.push([name, ["string", "number", "boolean"].includes(typeof value) ? value : null]);
  }
  return Object.fromEntries(entries);
}

export const prepare = (action, input) => motion({ prepare: action }, input);
