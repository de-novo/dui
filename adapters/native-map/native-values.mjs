// Named values of an SDK: constants, enum cases and the functions that build a value.
//
// A resolved fact may name such a value instead of spelling it out:
//
//   { api: "UIKit.UIColor.systemBlue" }
//   { api: "UIKit.UIColor.init(white:alpha:)", args: { white: { value: 0.5 }, alpha: { value: 1 } } }
//
// Argument names are the parameter names of the declaration; `self` is the receiver of a
// method. `rules/input/native-values/*.v1.json` states what each name means. A value that
// depends on the appearance, text size or accent color needs the fact's `environment`:
// `{colorScheme, contrast, level, contentSize, accentColor}`. Without it the value stays
// unresolved and names what is missing.
import { bind, request } from "./constructor-host.mjs";
export { fitArguments, withDeclared } from "./constructor-host.mjs";
import { throughFamilies, hasOnly, problem, problemOf, typed, typeOf } from "./inputs.mts";
import { FONT_RECIPES } from "./font-host.mjs";
import { PREPARED_RECIPES } from "./prepared-values.mjs";
import { call } from "./rust.mts";

const isRecord = (value) => value !== null && typeof value === "object" && !Array.isArray(value);

// The host supplies the type tags attached to resolved objects and retains
// their identity when the constructor selects an existing argument.
function appearance({ colorScheme, contrast, level, accentColor }) {
  return { colorScheme, contrast, level, accentColor };
}

function variantOf(variants, environment, follows) {
  const result = call({ recipe: "variant", value: { variants, follows, environment: appearance(environment) } });
  if (!result) return problem("Unresolved color variant");
  return result.reason ? problem(result.reason) : typed(result.kind, result.value);
}

function construct(recipe, args, { platform, environment, written, labels, shares }) {
  const types = Object.fromEntries(Object.entries(args).map(([name, arg]) => [name, typeOf(arg.value)]));
  const stopTypes = Array.isArray(args.stops?.value) ? args.stops.value.map(typeOf) : undefined;
  const receiver = written.self?.value?.api;
  const value = { args, types, stopTypes, receiver, labels, shares, environment: appearance(environment) };
  const result = call({ recipe, value });
  if (!result) return;
  if (result.reason) return problem(result.reason);
  if (result.parameter) return args[result.parameter];
  if (result.api) return resolveArg({ value: { api: result.api } }, platform, environment, 0);
  // Reuse the input colors, including their tags in the host's WeakMap.
  if (result.source === "gradient") result.value.colors = args.gradient.value.colors;
  if (result.source === "colors") result.value.colors = args.colors.value;
  if (result.source === "stops") result.value.colors = args.stops.value.map((stop) => stop.color.value);
  return typed(result.kind, result.value);
}

const constructors = [
  "rgb", "gray", "hsb", "timesAlpha", "withAlpha", "prominence", "mix", "byAppearance",
  "gradientColors", "gradientStops", "ownGradient", "linearGradient", "radialGradient", "ellipticalGradient", "angularGradient",
  "angle", "rect", "affine", "affineTranslate", "affineRotate", "affineScale", "affineConcat", "affineInvert",
  "matrix", "matrixTranslate", "matrixScale", "matrixRotate", "matrixConcat", "matrixInvert", "matrixProjection", "matrixFrom",
];

// The selected fields remain the host's own objects. In particular a
// repeated color or a copied argument keeps the original SDK tags.
function make(name, args, { platform, environment, type, members }) {
  const border = environment.buttonBorderShape;
  const result = request("make", {
    make: name, args, options: { type, members }, receiver: typeOf(args.self?.value),
    border: border == null ? border : true,
  });
  if (!result) return;
  if (result.reason) return problem(result.reason);
  if (result.border || result.api) return resolveArg({ value: result.border ? border : { api: result.api } }, platform, {}, 0);
  if (result.copy !== undefined) return result.copy ? { ...args.value } : args.value;
  if (result.record) return typed(result.kind, args);
  if (result.members) return typed(result.kind, Object.fromEntries(result.members.map((key) => [key, args.value])));
  if (result.member) return typed(result.kind, { [result.member]: args });
  if (result.tint) return typed(result.kind, { ...args.self.value, tint: args.color });
  if (result.image) return typed("imagePaint", {
    image: args[result.image]?.value, part: result.part ?? args.sourceRect?.value, scale: result.scale,
  });
  if (result.colors) {
    result.value.colors = args[result.colors].value;
    result.value.background = args.background?.value ?? result.value.background;
  }
  return typed(result.kind, result.value);
}

const records = [
  "same", "record", "textTab", "uniform", "passed", "buttonBorder", "glassTint", "gridFlexible", "meshGradient", "imagePaint",
];
const recipes = (names, read) => Object.fromEntries(names.map((name) => [name, (args, context) => read(name, args, context)]));
const RECIPES = {
  ...recipes(constructors, construct),
  ...recipes(records, make),
  ...PREPARED_RECIPES,
  ...FONT_RECIPES,
};

export const nativeValues = new Map();
for (const [input, entry] of request("entries", null)) {
  if (nativeValues.has(input)) throw new Error("Duplicate native value " + input);
  if (entry.make && !Object.hasOwn(RECIPES, entry.make)) throw new Error("Unknown value recipe " + entry.make);
  nativeValues.set(input, entry);
}

function resolveNode({ api, args = {} }, platform, environment, depth) {
  const entry = nativeValues.get(throughFamilies(platform + "/" + api, (name) => nativeValues.has(name)));
  if (entry?.same) return resolveNode({ api: entry.same, args }, platform, environment, depth + 1);
  if (!entry) return problem("Unknown SDK value " + api);
  if (entry.variants) return variantOf(entry.variants, environment, entry.follows);
  if (entry.list) {
    const items = entry.list.map(({ variants, follows }) => variantOf(variants, environment, follows));
    return items.find(({ value }) => problemOf(value)) ?? { value: items.map(({ value }) => value) };
  }
  if (!entry.make) {
    const value = structuredClone(entry.constant);
    return entry.type ? typed(entry.type, resolveIn(value, platform, environment, depth + 1), entry.unit) : { value, unit: entry.unit };
  }
  if (!isRecord(args)) return problem("Unreadable arguments of " + api);
  const given = Object.create(null);
  for (const [name, arg] of Object.entries(args)) {
    if (!hasOnly(arg, ["value", "unit"]) || !Object.hasOwn(arg, "value")) return problem("Unreadable arguments of " + api);
    const resolved = resolveArg(arg, platform, environment, depth + 1);
    const reason = problemOf(resolved.value);
    if (reason) return problem(reason);
    given[name] = resolved;
  }
  const named = bind(entry, given);
  return RECIPES[entry.make](named, { ...entry.options, written: args, platform, environment }) ?? problem("Unresolved arguments of " + api);
}

function resolveArg(arg, platform, environment, depth) {
  if (isRecord(arg.value) && typeof arg.value.api === "string" && arg.unit === undefined) {
    if (depth > 16 || !hasOnly(arg.value, ["api", "args"])) return problem("Unreadable SDK value");
    return resolveNode(arg.value, platform, environment, depth);
  }
  return { ...arg, value: resolveIn(arg.value, platform, environment, depth) };
}

function resolveIn(value, platform, environment, depth) {
  if (depth > 16 || value === null || typeof value !== "object") return value;
  if (typeOf(value) !== undefined || problemOf(value) !== undefined) return value;
  const inner = (item) => {
    if (isRecord(item) && typeof item.api === "string" && !Object.hasOwn(item, "value"))
      return resolveArg({ value: item }, platform, environment, depth + 1).value;
    if (isRecord(item) && Object.hasOwn(item, "value") && hasOnly(item, ["value", "unit"]))
      return resolveArg(item, platform, environment, depth + 1);
    return resolveIn(item, platform, environment, depth + 1);
  };
  if (Array.isArray(value)) {
    const items = value.map(inner);
    return items.find((item) => problemOf(item)) ?? items;
  }
  return Object.fromEntries(Object.entries(value).map(([key, item]) => [key, inner(item)]));
}

const mentionsApi = (value, depth = 0) =>
  value !== null && typeof value === "object" && depth < 24
    ? typeof value.api === "string" || Object.values(value).some((item) => mentionsApi(item, depth + 1))
    : false;

// Unpaired UTF-16 surrogates and bigint values cannot cross the
// JSON-to-Rust boundary. Report the affected fact so one malformed
// argument cannot abort the entire batch.
function readable(value, depth = 0) {
  if (typeof value === "string") return value.isWellFormed();
  if (typeof value === "bigint") return false;
  if (!value || typeof value !== "object") return true;
  // Leave room for the request envelope and the enclosing fact below
  // serde_json's nesting limit, even for a cyclic argument.
  if (depth > 96) return false;
  return Object.entries(value).every(([key, item]) => key.isWellFormed() && readable(item, depth + 1));
}

function checked(fact) {
  if (readable(fact.value) && readable(fact.environment)) return fact;
  const { environment: _, ...rest } = fact;
  const reason = "Unreadable SDK value";
  return { ...rest, ...problem(reason), problem: reason };
}

export const checkedSdkFact = (fact) => mentionsApi(fact.value) ? checked(fact) : fact;

// Replaces every named value inside the facts of one element. A fact without one is
// returned as it is.
export function resolveValues(facts) {
  return facts.map((fact) => {
    if (!mentionsApi(fact.value)) return fact;
    const input = checked(fact);
    if (input !== fact) return input;
    const { value, unit } = resolveArg({ value: fact.value, unit: fact.unit }, fact.platform, fact.environment ?? {}, 0);
    const next = { ...fact, value };
    if (unit === undefined) delete next.unit;
    else next.unit = unit;
    return next;
  });
}

// Why a fact could not be resolved, when one of its values says so.
export function factProblem(fact) {
  const own = problemOf(fact.value);
  if (own) return own;
  if (isRecord(fact.value))
    for (const arg of Object.values(fact.value)) {
      const reason = problemOf(arg?.value);
      if (reason) return reason;
    }
}
